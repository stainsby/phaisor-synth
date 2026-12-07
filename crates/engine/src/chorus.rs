//! The chorus on the instrument's summed output, modelled on the Roland Juno-106's.
//!
//! Component `CMP.ENGINE.CHORUS`.
//!
//! The signal is fed to a delay line of a few milliseconds whose delay is swept by a slow
//! triangle, and the delayed copy is summed with the dry signal. A swept delay shifts pitch in
//! proportion to its rate of change (the Doppler effect), so the copy drifts alternately sharp and
//! flat around the dry signal, and the sum is heard as an ensemble rather than a single voice.
//!
//! There are two delay lines, one per channel, swept in opposite directions, as on the Juno-106.
//! This makes the effect wide rather than only thick. Summed to mono the two copies partially
//! cancel, which is why a Juno-106 sounds thin through a mono desk and wide through two
//! loudspeakers.
//!
//! The settings are chosen, not measured. The DX7, the reference for the rest of the engine, has
//! no chorus, and no Juno-106 is available to measure. The rates and depths follow the
//! Juno-106's published character and ordinary chorus practice, and were set by ear.
//!
//! Off is bypass at no cost: the block is not touched, no second channel is produced, and the
//! signal path is exactly what it is without the chorus.

use crate::OutOfRange;
use crate::convert::{count_to_f64, whole_count};
use crate::delay_line::DelayLine;
use crate::render::SampleRate;

/// The longest delay any setting can ask for, in seconds.
///
/// 6 ms: longer than any setting uses, so the delay lines are allocated once and never grow, and
/// short enough to stay a chorus. Past about 30 ms a delayed copy is heard as a separate echo
/// rather than as thickening.
const LONGEST: f64 = 0.006;

/// The chorus setting: off, I or II.
///
/// Switches rather than dials, as on the Juno-106, which has two buttons and no rate or depth
/// control. The Juno-106's third setting, I and II pressed together (a much faster rate rather than
/// a greater depth), is deliberately not offered.
///
/// Each setting has a number, its discriminant and its place in [`ChorusMode::ALL`]: 0 off, 1 I,
/// 2 II. `TryFrom<u8>` refuses any other number with [`OutOfRange`], and `From<ChorusMode> for u8`
/// gives the number back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ChorusMode {
    /// Bypass: the block is not touched and no second channel is produced.
    #[default]
    Off = 0,
    /// The gentler setting: a slow rate, and shallow enough to widen without audible vibrato.
    One = 1,
    /// A faster rate and greater depth: the setting most associated with the Juno-106's sound.
    Two = 2,
}

impl ChorusMode {
    /// Every setting, in the order of their numbers.
    pub const ALL: [Self; 3] = [Self::Off, Self::One, Self::Two];

    /// Whether this setting changes anything at all.
    #[must_use]
    pub const fn changes_nothing(self) -> bool {
        matches!(self, Self::Off)
    }

    /// The setting's name: I and II, as the Juno-106 labels its two buttons, and Off.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::One => "I",
            Self::Two => "II",
        }
    }

    /// The sweep rate, in hertz.
    ///
    /// Chosen, not measured. Both are slow, as a chorus's modulation is.
    #[must_use]
    pub const fn sweep_rate(self) -> f64 {
        match self {
            Self::Off => 0.0,
            Self::One => 0.5,
            Self::Two => 0.83,
        }
    }

    /// The centre delay and the sweep depth either side of it, both in seconds.
    ///
    /// Chosen, not measured, and kept so that the two together never exceed the longest delay the
    /// line holds, `LONGEST`.
    ///
    /// The pitch shift is proportional to the delay's rate of change, which is sweep depth times
    /// sweep rate: the same depth at ten times the rate shifts pitch ten times as far, so a faster
    /// setting needs a smaller depth. The sweep is a triangle, so the shift is constant over each
    /// half-cycle at ±4 × rate × depth: about 3 cents at I and 10 at II. The specification and
    /// `no_setting_moves_the_pitch_further_than_a_chorus_should` compute the peak shift of a sine
    /// sweep, 2π × rate × depth, which gives about 5 and 16 cents. Both are within that test's
    /// bound of a quarter of a semitone.
    #[must_use]
    pub const fn centre_and_depth(self) -> (f64, f64) {
        match self {
            Self::Off => (0.0, 0.0),
            Self::One => (0.0032, 0.0009),
            Self::Two => (0.0032, 0.0018),
        }
    }
}

impl TryFrom<u8> for ChorusMode {
    type Error = OutOfRange;

    /// The setting with this number: 0 off, 1 I, 2 II.
    fn try_from(number: u8) -> Result<Self, OutOfRange> {
        Self::ALL
            .get(usize::from(number))
            .copied()
            .ok_or(OutOfRange { value: number })
    }
}

impl From<ChorusMode> for u8 {
    /// The setting's number: its discriminant.
    fn from(setting: ChorusMode) -> Self {
        setting as Self
    }
}

/// The one-pole smoothing coefficient with which the delay and the copy's gain follow a change of
/// setting.
///
/// A time constant of 20 ms, expressed as the fraction of the remaining distance covered each
/// sample so that it is the same at every sample rate. Short enough that a switch feels immediate,
/// long enough that nothing steps.
fn smoothing(sample_rate: f64) -> f64 {
    const SECONDS: f64 = 0.02;
    1.0 - (-1.0 / (SECONDS * sample_rate)).exp()
}

/// The copy's gain below which, with the setting Off, the chorus flushes its delay lines and stops
/// touching the block.
const FADED: f64 = 1e-4;

/// Push one sample into a delay line and read the line `delay` samples behind the newest, where
/// `delay` may be fractional.
///
/// Linear interpolation between the two neighbouring samples makes the delay continuously
/// variable: an integer delay would step rather than glide, and a step in a delay clicks. It is
/// also the cheapest interpolation that works, two reads and a weighted sum, which matters on a
/// per-sample path. The delay is held between one sample and two short of the line's length, so
/// both reads are of samples the line holds.
fn swept(line: &mut DelayLine, put: f64, delay: f64) -> f64 {
    line.push(put);
    let held = delay.clamp(1.0, count_to_f64(line.len() - 2));
    let whole = whole_count(held);
    let part = held - count_to_f64(whole);
    line.back(whole) * (1.0 - part) + line.back(whole + 1) * part
}

/// A running chorus.
///
/// All allocation happens in [`Chorus::new`], as for the reverb: the two delay lines are sized
/// once, for the longest delay any setting uses at the sample rate the device granted.
#[derive(Debug)]
pub struct Chorus {
    left: DelayLine,
    right: DelayLine,
    /// The sample rate, in hertz.
    sample_rate: f64,
    /// The sweep's phase, from 0 to 1 over one cycle.
    ///
    /// Kept between blocks, because a sweep cycle is much longer than a block: at setting I one
    /// cycle takes two seconds, and a block about a hundredth of a second.
    phase: f64,
    /// The current centre delay and sweep depth, in samples, and the current gain of the copy.
    ///
    /// All three are smoothed towards the setting's values rather than set to them, because both
    /// changes click otherwise. I and II differ in sweep depth, and stepping between them moves the
    /// read position by about forty samples in one sample; switching off drops the copy from full
    /// gain to zero, a louder click. `switching_between_settings_makes_no_click` bounds the largest
    /// step between samples across both changes.
    centre_now: f64,
    depth_now: f64,
    wet_now: f64,
    /// Whether anything has been written to the delay lines since they were last flushed.
    ///
    /// Switching the chorus off must not leave the last few milliseconds in the delay lines to be
    /// heard when it is switched on again; the first block after it is engaged starts from
    /// silence.
    sounding: bool,
}

impl Chorus {
    /// A chorus for the given sample rate.
    ///
    /// Each delay line holds two samples more than the longest delay, at least three in all,
    /// which the interpolated read needs.
    #[must_use]
    pub fn new(rate: SampleRate) -> Self {
        let longest = whole_count((LONGEST * rate.get()).ceil()).saturating_add(2);
        Self {
            left: DelayLine::new(longest),
            right: DelayLine::new(longest),
            sample_rate: rate.get(),
            phase: 0.0,
            centre_now: 0.0,
            depth_now: 0.0,
            wet_now: 0.0,
            sounding: false,
        }
    }

    /// Flush the delay lines and reset the sweep.
    fn silence(&mut self) {
        self.left.silence();
        self.right.silence();
        self.phase = 0.0;
        self.wet_now = 0.0;
        self.sounding = false;
    }

    /// Produce two chorused channels from one.
    ///
    /// `block` arrives holding the dry signal and leaves holding the left channel; `other` is
    /// filled with the right. Returns whether a right channel was produced. Nothing is allocated.
    ///
    /// Off and faded out, it touches neither buffer and returns false, so the caller can skip the
    /// second channel and the signal path is exactly what it is without the chorus.
    ///
    /// A change of setting is smoothed: the centre delay and sweep depth follow a change between I
    /// and II over about 20 ms, and switching off fades the copy out at the delay it had. Switching
    /// on from off starts the delay lines from silence and fades the copy in.
    ///
    /// implements: CAP.ENGINE.CHORUS.APPLY
    pub fn apply(&mut self, block: &mut [f64], other: &mut [f64], setting: ChorusMode) -> bool {
        // Off and faded out: bypass, the block is not touched. This is the default state, and
        // `ST.PLAY.18`'s first criterion.
        if setting.changes_nothing() && !self.sounding {
            return false;
        }
        // One channel in: the right channel starts as a copy of the left.
        let samples = block.len().min(other.len());
        other[..samples].copy_from_slice(&block[..samples]);
        self.chorus_both(block, other, setting);
        // Past the end of `block`, `other` is given silence, so a caller passing a longer second
        // buffer never hears stale contents.
        other[samples..].fill(0.0);
        true
    }

    /// Chorus a block that already has two channels, each from its own input.
    ///
    /// `left` and `right` arrive holding two channels, as keyboard spread produces them, and each
    /// leaves chorused: the left delay line is fed the left channel and the right delay line the
    /// right. Where the two arrive equal, the result is bit for bit what [`Self::apply`] gives,
    /// because `apply` does exactly this once it has copied its one channel to both.
    ///
    /// Off and faded out, it touches neither buffer and returns false, leaving the caller's two
    /// channels as they were.
    ///
    /// implements: CAP.ENGINE.CHORUS.APPLY
    pub fn apply_to_both(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
        setting: ChorusMode,
    ) -> bool {
        if setting.changes_nothing() && !self.sounding {
            return false;
        }
        self.chorus_both(left, right, setting);
        true
    }

    /// The chorus itself, over two channels that each hold their own input.
    fn chorus_both(&mut self, left: &mut [f64], right: &mut [f64], setting: ChorusMode) {
        let (centre, depth) = setting.centre_and_depth();
        if !self.sounding {
            // Engaging from off: the delay lines are empty, so the copy fades in from silence.
            self.silence();
            self.sounding = true;
            self.centre_now = centre * self.sample_rate;
            self.depth_now = depth * self.sample_rate;
        }
        // Off fades the copy out at the delay it already has rather than moving to zero delay:
        // moving the read position while the copy is audible is the click the smoothing prevents.
        let (centre, depth) = if setting.changes_nothing() {
            (self.centre_now, self.depth_now)
        } else {
            (centre * self.sample_rate, depth * self.sample_rate)
        };
        let wet = if setting.changes_nothing() { 0.0 } else { 1.0 };
        let step = setting.sweep_rate() / self.sample_rate;
        let ease = smoothing(self.sample_rate);
        for (left_sample, right_sample) in left.iter_mut().zip(right.iter_mut()) {
            self.centre_now += (centre - self.centre_now) * ease;
            self.depth_now += (depth - self.depth_now) * ease;
            self.wet_now += (wet - self.wet_now) * ease;
            // A triangle, because the delay must reverse rather than jump. A sawtooth would step
            // the delay by its whole depth at each wrap, and a step in a delay clicks.
            let up = if self.phase < 0.5 {
                self.phase * 4.0 - 1.0
            } else {
                3.0 - self.phase * 4.0
            };
            let (dry_left, dry_right) = (*left_sample, *right_sample);
            // The two channels sweep in opposite directions, which is what makes the effect wide:
            // while one copy drifts sharp the other drifts flat.
            let wet_left = swept(
                &mut self.left,
                dry_left,
                self.centre_now + self.depth_now * up,
            );
            let wet_right = swept(
                &mut self.right,
                dry_right,
                self.centre_now - self.depth_now * up,
            );
            // Scaled by 1 / (1 + copy gain) so that the sum cannot peak above the dry signal. At
            // full gain the copy doubles the peaks where the two agree (a chord measured 2.15
            // chorused against 1.51 dry), and the clipping that follows is heard as crackling,
            // worse under pitch bend, which sweeps the partials through the copy's comb-filter
            // peaks. The scale follows the smoothed copy gain, so engaging the chorus does not
            // step the level; at zero copy gain it is exactly 1 and the signal is untouched.
            let scale = 1.0 / (1.0 + self.wet_now);
            *left_sample = (dry_left + wet_left * self.wet_now) * scale;
            *right_sample = (dry_right + wet_right * self.wet_now) * scale;
            self.phase += step;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
        }
        // Once the copy has faded out, the delay lines are flushed and the chorus stops touching
        // the block. Until then it goes on producing two channels, because a fade cut short would
        // be the step it exists to avoid.
        if setting.changes_nothing() && self.wet_now < FADED {
            self.silence();
        }
    }
}

#[cfg(test)]
mod tests;
