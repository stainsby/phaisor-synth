//! Reverb on the instrument's summed output.
//!
//! Component `CMP.ENGINE.REVERB`.
//!
//! A basic reverb, off by default. It is global, not part of a patch: the dry signal is kept and
//! the reverb is summed with it. The topology is Schroeder–Moorer, with Freeverb's tuning: eight
//! parallel comb filters, each with a feedback gain and a one-pole lowpass in its feedback path,
//! feeding four series allpass filters.
//!
//! It runs on the audio thread: allocation-free, lock-free, and containing nothing that can fail.
//! This governs the whole module. The delay lines are allocated once, when the player is
//! constructed, sized from the granted sample rate.
//!
//! A wet mix of zero is bypass, not attenuation: the block is returned untouched, bit for bit, with
//! no arithmetic performed on it. This makes the default free, and
//! `nothing_is_changed_while_it_is_off` asserts it.

use std::array;

use crate::convert::{count_to_f64, whole_count};
use crate::delay_line::DelayLine;
use crate::ramp::ramp;
use crate::render::SampleRate;
use crate::wave::Unit;

#[cfg(test)]
mod tests;

/// How many comb filters run in parallel.
///
/// A structural constant, not a tolerance: no measurement would change it, and a different count
/// would be a different reverb.
const COMBS: usize = 8;

/// How many allpass filters run in series after them.
const ALLPASSES: usize = 4;

/// The comb delays, in samples at 44.1 kHz.
///
/// Freeverb's figures, unchanged. They are close to each other and mutually prime, so their echoes
/// do not coincide into a resonant pitch; rounder figures would lose that property.
const COMB_SAMPLES: [f64; COMBS] = [
    1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0, 1557.0, 1617.0,
];

/// The allpass delays, in samples at 44.1 kHz. Freeverb's figures, unchanged.
const ALLPASS_SAMPLES: [f64; ALLPASSES] = [556.0, 441.0, 341.0, 225.0];

/// The sample rate the delays are quoted at.
const QUOTED_AT: f64 = 44_100.0;

/// How much longer every delay of the right channel's network is than the left's, in samples at
/// 44.1 kHz.
///
/// Freeverb's stereo spread, unchanged. Two networks whose delays differ by a few samples resonate
/// at different moments, so the two tails are decorrelated and the reverb is heard around the
/// listener rather than between the ears; decay and colour are the same. The left network keeps
/// the standard lengths, so the left channel is identical to the mono reverb.
/// `the_two_sides_of_the_room_differ` measures how far apart they are.
const RIGHT_IS_LONGER_BY: f64 = 23.0;

/// How far each comb delay of the full-width network is offset from the left network's, in
/// samples at 44.1 kHz, each by a different amount and in either direction.
///
/// Offset unevenly so that the tail is not the left's shifted in time. One offset for every delay,
/// as in Freeverb's spread, leaves the echo pattern the same and only later; an offset per delay
/// changes the pattern itself, which makes the two tails independent rather than one tail heard
/// twice.
///
/// Chosen by measurement among five candidate sets. Every comb-filter reverb resonates strongly at
/// some pitches, and new delay lengths move those resonances. With full-scale held notes at the
/// largest room size, at eight pitches from A2 to C5, the largest peak added is: the left network
/// 0.84; Freeverb's 23-sample offset 1.09; a 101-sample offset throughout 0.80; this set 0.45; the
/// other two uneven sets 1.74 and 4.00. The interaural cross-correlation of this set's tail
/// against the left network's, on an impulse, at room sizes 0, 0.5 and 1, is 0.060, 0.045 and
/// 0.031, against 0.122, 0.104 and 0.058 for Freeverb's offset.
const WIDE_COMBS_MOVED_BY: [f64; COMBS] = [-61.0, 79.0, -23.0, 113.0, -97.0, 41.0, -71.0, 53.0];

/// How far each allpass delay of the full-width network is offset, for the same reason.
const WIDE_ALLPASSES_MOVED_BY: [f64; ALLPASSES] = [-37.0, 59.0, -27.0, 43.0];

/// The allpass filters' feedback gain.
///
/// Fixed at the established value for this topology. It sets the density of the reflections rather
/// than the decay time, and a basic reverb does not expose it.
const ALLPASS_FEEDBACK: f64 = 0.5;

/// The damping coefficient: the pole of the one-pole lowpass in each comb's feedback path.
///
/// Fixed. As in a real room, high frequencies decay faster than low ones; without damping the tail
/// sounds metallic.
const DAMPING: f64 = 0.35;

/// The input gain into the comb bank.
///
/// Without it the reverb accumulates rather than only getting loud. A comb filter with a feedback
/// gain of 0.98, fed a sustained input, settles at fifty times that input, so a held chord would
/// build for a second and then sit far past full scale. The comb bank is therefore fed a small
/// fraction of the input and the wet signal is brought back up by [`ROOM_AGAINST_INSTRUMENT`];
/// this is the established arrangement for this reverb and why the figure is small.
/// `the_room_adds_no_more_than_its_stated_share` measures the result.
const INPUT_GAIN: f64 = 0.015;

/// The wet signal's gain against the dry signal at the largest wet mix.
///
/// A chosen figure, restoring the level that [`INPUT_GAIN`] removed. The two together set how much
/// the reverb can add, and `the_room_adds_no_more_than_its_stated_share` measures it: at the
/// largest wet mix and room size, a held 220 Hz note already at full scale gains a third again.
/// That is a full hall, which is what the top of the dial should give. At a key near one of the
/// comb filters' resonances it gains several times more,
/// `the_room_adds_no_more_than_its_stated_share_at_any_key`.
///
/// The reverb's output can therefore exceed full scale. What the device receives is held inside it
/// by `CMP.IO`'s output peak limiter. The reverb defaults to off and then adds nothing.
const ROOM_AGAINST_INSTRUMENT: f64 = 8.0;

/// The comb filters' feedback gain at the smallest room size.
const SMALLEST_FEEDBACK: f64 = 0.7;

/// How much the comb feedback gain rises from the smallest room size to the largest.
const FEEDBACK_SPAN: f64 = 0.28;

/// The reverb's three parameters, each from 0 to 1.
///
/// Three, deliberately: the reverb is a basic effect, and every further control is one more thing
/// to set before a note can be played. Damping, diffusion and the input gain are fixed above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReverbSettings {
    /// The wet mix.
    ///
    /// Zero is bypass: the block is not touched at all.
    pub amount: Unit,
    /// The room size, which sets the comb feedback gain and so the decay time.
    ///
    /// It has no effect while the wet mix is zero.
    pub size: Unit,
    /// The stereo width. At 0 the right channel's tail is the left's, a mono reverb; at 0.5, the
    /// default, a moderate width; at 1 the right channel's tail is independent of the left's. See
    /// [`Reverb`].
    pub width: Unit,
}

/// The default width, also given to a reverb setting saved without one: a moderate width, the
/// right channel's tail wholly from the network whose delays are each 23 samples longer, which is
/// Freeverb's stereo spread.
pub const OPENING_WIDTH: Unit = Unit::HALF;

impl Default for ReverbSettings {
    /// Off.
    fn default() -> Self {
        Self::OFF
    }
}

impl ReverbSettings {
    /// Bypass: the output is the dry signal, unchanged.
    pub const OFF: Self = Self {
        amount: Unit::ZERO,
        size: Unit::HALF,
        width: OPENING_WIDTH,
    };

    /// The settings nearest the given wet mix and room size: each clamped to 0 to 1, at the default
    /// width.
    ///
    /// The conversion for values arriving from a dial, a settings file or another thread. A
    /// non-finite wet mix becomes 0, bypass, the one value that cannot carry a fault into the
    /// audio; a non-finite room size becomes 0.5.
    #[must_use]
    pub fn nearest(amount: f64, size: f64) -> Self {
        Self {
            amount: nearest(amount, Unit::ZERO),
            size: nearest(size, Unit::HALF),
            width: OPENING_WIDTH,
        }
    }

    /// The same reverb at the given width, clamped to 0 to 1; a non-finite width becomes
    /// [`OPENING_WIDTH`].
    #[must_use]
    pub fn with_width(self, width: f64) -> Self {
        Self {
            width: nearest(width, OPENING_WIDTH),
            ..self
        }
    }

    /// Whether this is bypass: a wet mix of zero.
    #[must_use]
    pub fn changes_nothing(&self) -> bool {
        self.amount.get() <= 0.0
    }

    /// The comb filters' feedback gain at this room size.
    fn comb_feedback(&self) -> f64 {
        SMALLEST_FEEDBACK + FEEDBACK_SPAN * self.size.get()
    }
}

/// A value clamped to 0 to 1, or `fallback` if it is not finite.
fn nearest(value: f64, fallback: Unit) -> Unit {
    if value.is_finite() {
        Unit::new(value.clamp(0.0, 1.0)).unwrap_or(fallback)
    } else {
        fallback
    }
}

/// A comb filter with a one-pole lowpass in its feedback path, which is the damping.
#[derive(Debug)]
struct Comb {
    line: DelayLine,
    /// The lowpass's output, the signal fed back.
    lowpass: f64,
}

impl Comb {
    fn new(length: usize) -> Self {
        Self {
            line: DelayLine::new(length),
            lowpass: 0.0,
        }
    }

    /// Step one sample through the filter: the output is the input of a whole line's length ago,
    /// plus what it fed back.
    ///
    /// There is no guard against subnormal numbers: a guard would change samples, however deep in
    /// a tail, and the largest cost measured is about 1% of a block. Measured on 2026-12-01 on an
    /// AMD Ryzen 9 5950X, optimised, [`Reverb`] at 48 kHz, wet mix 1, 512-sample blocks
    /// (10.67 ms): 32 to 33 µs a block. In silence the state first holds subnormals after 50 s at
    /// room size 0, 100 s at 0.5 and 830 s at 1, and never returns to zero (after 40 minutes every
    /// non-zero value is among the smallest subnormals, at 32 to 44 µs a block). With the state set
    /// just above the subnormal boundary the median block costs 67 to 86 µs and the slowest
    /// 108 µs. Not measured: processors that penalise subnormal arithmetic more heavily, as many
    /// Intel processors do, where the penalty would last as long as the reverb runs in silence.
    fn step(&mut self, value: f64, feedback: f64) -> f64 {
        let out = self.line.oldest();
        self.lowpass = out * (1.0 - DAMPING) + self.lowpass * DAMPING;
        self.line.push(value + self.lowpass * feedback);
        out
    }

    fn silence(&mut self) {
        self.line.silence();
        self.lowpass = 0.0;
    }
}

/// One of Freeverb's allpass stages, which diffuses the reflections.
///
/// It is Freeverb's approximation, not a true allpass filter: its transfer function is
/// ((1 + g)z^-N - 1) / (1 - g z^-N), whose magnitude varies with frequency. At
/// [`ALLPASS_FEEDBACK`] of 0.5 it is 1 at multiples of the reciprocal of its delay and 5/3 halfway
/// between them; measured on one stage on 2026-11-30 at 1.0000 and 1.6667.
#[derive(Debug)]
struct Allpass {
    line: DelayLine,
}

impl Allpass {
    fn new(length: usize) -> Self {
        Self {
            line: DelayLine::new(length),
        }
    }

    /// Step one sample through the stage.
    fn step(&mut self, value: f64) -> f64 {
        let held = self.line.oldest();
        self.line.push(value + held * ALLPASS_FEEDBACK);
        held - value
    }

    fn silence(&mut self) {
        self.line.silence();
    }
}

/// A running mono reverb network: the comb bank and the allpass chain. [`Reverb`] runs four.
///
/// Built once, before any audio is produced. Everything it needs is allocated here, so running it
/// allocates nothing and cannot fail.
#[derive(Debug)]
struct Network {
    combs: [Comb; COMBS],
    allpasses: [Allpass; ALLPASSES],
}

impl Network {
    /// A reverb network for the given sample rate.
    ///
    /// All allocation happens here, as for the renderer: the delay lines are sized once, for the
    /// sample rate the device granted.
    fn new(rate: SampleRate) -> Self {
        Self::longer_by(rate, 0.0)
    }

    /// The network for the right channel: the same network with every delay 23 samples longer at
    /// 44.1 kHz, Freeverb's stereo spread.
    ///
    /// Fed the same input, it produces a tail decorrelated from the left's, which makes the reverb
    /// stereo from a mono input.
    fn right(rate: SampleRate) -> Self {
        Self::longer_by(rate, RIGHT_IS_LONGER_BY)
    }

    /// The network for the right channel at full width: every delay offset by its own amount, so
    /// that fed the same input its tail is independent of the left's.
    fn independent(rate: SampleRate) -> Self {
        Self::moved_by(rate, &WIDE_COMBS_MOVED_BY, &WIDE_ALLPASSES_MOVED_BY)
    }

    fn longer_by(rate: SampleRate, extra: f64) -> Self {
        Self::moved_by(rate, &[extra; COMBS], &[extra; ALLPASSES])
    }

    fn moved_by(rate: SampleRate, combs: &[f64; COMBS], allpasses: &[f64; ALLPASSES]) -> Self {
        let scale = rate.get() / QUOTED_AT;
        let length = |quoted: f64, extra: f64| whole_count(((quoted + extra) * scale).round());
        Self {
            combs: array::from_fn(|index| Comb::new(length(COMB_SAMPLES[index], combs[index]))),
            allpasses: array::from_fn(|index| {
                Allpass::new(length(ALLPASS_SAMPLES[index], allpasses[index]))
            }),
        }
    }

    /// One sample through the network: the wet output, before the wet mix is applied.
    fn wet_of(&mut self, dry: f64, feedback: f64) -> f64 {
        let fed = dry * INPUT_GAIN;
        let mut wet = 0.0;
        for comb in &mut self.combs {
            wet += comb.step(fed, feedback);
        }
        // Eight parallel combs sum to eight times the input, so the sum is scaled back down
        // before the allpass chain.
        wet /= count_to_f64(COMBS);
        for allpass in &mut self.allpasses {
            wet = allpass.step(wet);
        }
        wet
    }

    /// Flush every delay line.
    fn silence(&mut self) {
        for comb in &mut self.combs {
            comb.silence();
        }
        for allpass in &mut self.allpasses {
            allpass.silence();
        }
    }
}

/// A stereo reverb with variable width.
///
/// Four networks. The left channel goes through the left network, which has the standard delays.
/// The right channel goes through three: one with the left network's delays, one with every delay
/// slightly longer, and one with delays of its own. The width crossfades along them: at 0 the right
/// channel's tail comes from a network identical to the left's, a mono reverb, bit for bit; at 0.5
/// ([`OPENING_WIDTH`]) wholly from the slightly longer network, Freeverb's moderate width; at 1
/// wholly from the independent network, so the two tails are as unrelated as two reverbs of the
/// same size can be.
///
/// The mono sum is never louder than the mono reverb: the left tail is unchanged, and the right is
/// a crossfade, with gains summing to one, between that same tail and less correlated ones, so the
/// halved sum can only lose energy as the width rises.
/// `the_two_sides_together_are_no_louder_than_one` measures it.
#[derive(Debug)]
pub struct Reverb {
    left: Network,
    narrow: Network,
    moderate: Network,
    wide: Network,
    /// Whether anything has been written to the delay lines since they were last flushed.
    ///
    /// Turning the wet mix down to zero must not leave a tail held in delay lines that are no
    /// longer being run. The first block after the reverb is turned back up starts from silence,
    /// which is what a player expects of a control just turned off.
    sounding: bool,
}

impl Reverb {
    /// The four networks for the given sample rate. All allocation happens here.
    #[must_use]
    pub fn new(rate: SampleRate) -> Self {
        Self {
            left: Network::new(rate),
            narrow: Network::new(rate),
            moderate: Network::right(rate),
            wide: Network::independent(rate),
            sounding: false,
        }
    }

    /// The four networks, for what is done to each alike.
    fn networks(&mut self) -> [&mut Network; 4] {
        [
            &mut self.left,
            &mut self.narrow,
            &mut self.moderate,
            &mut self.wide,
        ]
    }

    /// Apply the reverb to two channels, each in place.
    ///
    /// With the wet mix at zero before and after, neither buffer is touched, so the default costs
    /// nothing and cannot alter one bit of the output; and the networks are flushed, so that
    /// turning the reverb up again starts from silence rather than from the tail left behind.
    ///
    /// The wet mix and the width are each ramped linearly across the block from `from` to `to`, as
    /// the master gain is: a step between two samples is a click, and a dial being turned produces
    /// a new value every few milliseconds.
    ///
    /// Given two channels of different lengths, it reverberates as many samples as the shorter
    /// holds, ramping across that many, and leaves the rest of the longer channel dry.
    ///
    /// implements: CAP.ENGINE.REVERB.APPLY
    pub fn apply(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        from: &ReverbSettings,
        to: &ReverbSettings,
    ) {
        if from.changes_nothing() && to.changes_nothing() {
            self.silence();
            return;
        }
        self.sounding = true;
        let feedback = to.comb_feedback();
        let samples = left.len().min(right.len());
        let amounts = ramp(from.amount.get(), to.amount.get(), samples);
        let widths = ramp(from.width.get(), to.width.get(), samples);
        let opening = OPENING_WIDTH.get();
        for (((left_sample, right_sample), amount), width) in left
            .iter_mut()
            .zip(right.iter_mut())
            .zip(amounts)
            .zip(widths)
        {
            let (dry_left, dry_right) = (*left_sample, *right_sample);
            let wet_left = self.left.wet_of(dry_left, feedback);
            let narrow = self.narrow.wet_of(dry_right, feedback);
            let moderate = self.moderate.wet_of(dry_right, feedback);
            let wide = self.wide.wet_of(dry_right, feedback);
            // Every network runs at every width, so moving the width crossfades to a tail that is
            // already sounding rather than one starting from silence.
            let wet_right = if width <= opening {
                let across = width / opening;
                narrow * (1.0 - across) + moderate * across
            } else {
                let across = (width - opening) / (1.0 - opening);
                moderate * (1.0 - across) + wide * across
            };
            // The dry signal is not reduced as the wet mix rises: the reverb is added behind the
            // playing, not crossfaded with it.
            *left_sample = dry_left + wet_left * amount * ROOM_AGAINST_INSTRUMENT;
            *right_sample = dry_right + wet_right * amount * ROOM_AGAINST_INSTRUMENT;
        }
    }

    /// Flush the four networks' delay lines, if anything has been written to them since they were
    /// last flushed.
    pub fn silence(&mut self) {
        if self.sounding {
            for network in self.networks() {
                network.silence();
            }
            self.sounding = false;
        }
    }
}
