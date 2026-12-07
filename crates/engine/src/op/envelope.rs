//! The envelope generator: how one operator's level changes over a note.
//!
//! The DX7's scheme of four levels and four rates, with the segment shapes the DX7 uses. The
//! reason is audible and was measured: an envelope linear in amplitude cannot produce a struck or
//! plucked note at any setting.
//!
//! # The shape
//!
//! A note starts silent. While the key is held the envelope travels to levels 1, 2 and 3 in turn,
//! at rates 1, 2 and 3, and stays at level 3. On key release it travels from wherever it has
//! reached to level 4, at rate 4. Every decay is linear in decibels (the level halves in a fixed
//! time, then halves again in the same time), and every rise has a different shape again, not a
//! decay in reverse.
//!
//! # Where the numbers come from
//!
//! Every figure here was read out of the DX7 reference rather than chosen. What each rate setting
//! does, and where a rise starts and aims, were measured on 2026-08-14 with the reference
//! renderer's `envelope` mode, which prints the DX7's envelope value once per 64-sample block with
//! no audio (`render envelope <rates> <levels> <output level> <release> <length>`). The wider
//! background, including the DX7's level table and the linear fits that establish the decay is
//! exponential, is `docs/reference/dx7-envelope-rates.md`.
//!
//! These tables describe another instrument; they are not tolerances on this one. The tolerances
//! on how closely this engine reproduces them live in the component's tolerance table, in
//! `op/tests.rs`, with every other bound.
//!
//! The module is divided as the work is: `dx7` holds the DX7's envelope arithmetic, `segment` turns
//! two levels and a rate into a segment's duration and trajectory, and `prepared` computes a whole
//! envelope once per block and reads it at each moment.

use crate::op::Frequency;
use crate::wave::Unit;

mod dx7;
mod prepared;
mod segment;

use dx7::{BLOCKS_PER_SECOND, FASTEST_STEP, FULL, UNITS_PER_DOUBLING, step_of, units_per_block};
#[cfg(test)]
pub(super) use dx7::{fall_units_per_block, units_at_setting};
pub(crate) use prepared::PreparedEnvelope;
pub use prepared::{envelope_level, stage_ends, tail_after, time_to_settle};
pub use segment::{longest_tail, seconds_between};

/// The top of this engine's envelope scale, in doublings above the DX7's silence.
///
/// For code outside this module that compares the two instruments' scales. Only the LFO's
/// amplitude modulation does, because the DX7's is a fraction of a count rather than a number of
/// decibels.
pub(crate) const ENVELOPE_FULL: f64 = FULL;

/// The click bound: the largest step in envelope level between one sample and the next, as a
/// fraction of full level.
///
/// The DX7's own steepest envelope step, 1/64 of full level per sample, rather than a number
/// chosen here. At its fastest rate the DX7's envelope reaches full within the first 64-sample
/// block, which averages 1/64 of full per sample and cannot be less at its steepest point; read
/// from the reference renderer's envelope trace (`render envelope 99,50,50,50 99,99,99,0 99`) on
/// 2026-08-17. The step is read from the envelope, because reading it out of rendered audio
/// through a smoothing window under-reports it.
///
/// This component's tolerance table keeps its own copy, and
/// `the_engine_and_the_tolerance_table_hold_one_click_bound` fails if the two disagree.
pub const CLICK_BOUND: f64 = 0.015_62;

/// The shortest time an envelope segment is played over, in seconds.
///
/// The envelope's own floor, deliberately separate from [`Span::SHORTEST`](super::Span::SHORTEST)
/// though it holds the same number. That constant is the floor under the audio device's fade, a
/// different protection against a different discontinuity; as one constant, a change meant for
/// the envelope would move the device's fade with it.
///
/// It is 0.003 rather than shorter because a shorter floor gains nothing measurable. At one DX7
/// envelope block, 1.451 ms, the attack of `E.PIANO 1` stays at 5.85 ms, because what limits the
/// attack is the stretch that keeps [`CLICK_BOUND`], not this floor; and it would change patches
/// judged by ear to match the DX7.
pub const SHORTEST_SEGMENT: f64 = 0.003;

crate::bounded! {
    /// A key number, as MIDI counts keys: 60 is middle C, and each step is a semitone. 0 to 127,
    /// the keys MIDI sends.
    ///
    /// Here because an envelope's rate depends on it, through rate scaling; it is the only thing
    /// in this module that depends on the note played.
    pub struct Key(u8) in 0..=127;
}

impl Key {
    /// Middle C.
    pub const MIDDLE_C: Self = Self(60);

    /// The lowest key of an 88-key piano.
    pub const LOWEST_ON_A_PIANO: Self = Self(21);

    /// The highest key of an 88-key piano.
    pub const HIGHEST_ON_A_PIANO: Self = Self(108);

    /// The key nearest a frequency.
    ///
    /// The engine must compute this rather than be told: a note reaches the audio path as a
    /// frequency, every operator takes its own frequency from that, and the key is not carried
    /// separately. It is exact in the standard tuning this instrument uses, its only tuning; a bent
    /// or retuned note lands on the nearest key, as on the DX7, which scales by the key pressed,
    /// not by the resulting frequency.
    #[must_use]
    pub fn nearest_to(pitch: Frequency) -> Self {
        // 69 is A4, which standard tuning puts at 440 Hz.
        let number = 69.0 + 12.0 * (pitch.get() / 440.0).log2();
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "rounded and held within 0 to 127 first"
        )]
        Self(number.round().clamp(0.0, 127.0) as u8)
    }
}

crate::bounded! {
    /// Rate scaling, 0 to 7: how strongly an operator's envelope speeds up towards the top of the
    /// keyboard.
    ///
    /// At 0 the envelope runs the same everywhere on the keyboard. Two thirds of the operators in
    /// the DX7's factory patches use another value.
    #[derive(Default)]
    pub struct RateScaling(u8) in 0..=7;
}

impl RateScaling {
    /// No rate scaling: the envelope runs at its own rates everywhere on the keyboard.
    pub const NONE: Self = Self(0);

    /// The strongest rate scaling.
    pub const STRONGEST: Self = Self(7);

    /// The rate steps this setting adds at a given key.
    ///
    /// The DX7's rule, read from `ScaleRate` in msfa's `dx7note.cc`. The keyboard is divided into
    /// groups of three semitones, counted from three semitones below the lowest key of an 88-key
    /// piano; the group number stops rising at 31, reached at a key above the top of a piano.
    ///
    /// The DX7 has an optional refinement of this rule for settings 3 and 7, worth one step either
    /// way at some keys. It is disabled in the build every measurement here was taken against, so
    /// it is not reproduced; that was checked, not assumed.
    ///
    /// msfa is under the Apache License 2.0; its copyright notices are in `THIRD-PARTY-NOTICES`.
    const fn steps_at(self, key: Key) -> u8 {
        let group = (key.0 / 3).saturating_sub(7);
        let group = if group > 31 { 31 } else { group };
        (self.0 * group) >> 3
    }
}

/// An envelope rate, one of the DX7's settings from 0 to 99. Higher is faster.
///
/// A setting, not a time. What each setting means in seconds is measured rather than chosen, and
/// differs between a rise and a decay, which is why this is a setting and the conversion belongs
/// here rather than in the patch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Rate {
    /// The patch's setting, from 0 to 99.
    setting: u8,
    /// The rate steps rate scaling adds at the key played, set by [`Envelope::played_at`]; zero
    /// until then.
    added: u8,
}

impl Rate {
    /// The slowest setting.
    pub const SLOWEST: Self = Self {
        setting: 0,
        added: 0,
    };
    /// The fastest setting.
    pub const FASTEST: Self = Self {
        setting: 99,
        added: 0,
    };

    /// Wraps a setting, or returns `None` above 99.
    #[must_use]
    pub const fn new(setting: u8) -> Option<Self> {
        if setting <= 99 {
            Some(Self { setting, added: 0 })
        } else {
            None
        }
    }

    /// The setting.
    ///
    /// The patch's setting, not the rate it plays at. Rate scaling is not part of the patch, and
    /// this is what is saved to a file and shown on screen.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.setting
    }

    /// The same setting, with rate scaling applied.
    const fn sped_up_by(self, steps: u8) -> Self {
        Self {
            setting: self.setting,
            added: steps,
        }
    }

    /// How far a decay at this rate travels in one second, in doublings.
    fn doublings_per_second(self) -> f64 {
        let step = step_of(self.setting)
            .saturating_add(self.added)
            .min(FASTEST_STEP);
        f64::from(units_per_block(step)) / UNITS_PER_DOUBLING * BLOCKS_PER_SECOND
    }
}

/// An operator's envelope generator settings.
///
/// Four levels and four rates, the DX7's scheme, and therefore how every DX7 patch already
/// describes itself. While the key is held the level travels to levels 1, 2 and 3 in turn, at
/// rates 1, 2 and 3, and stays at level 3. On key release it travels to level 4 at rate 4.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Envelope {
    /// The four levels, in order.
    pub levels: [Unit; 4],
    /// The rate to each level.
    pub rates: [Rate; 4],
    /// Rate scaling, applied to all four rates.
    ///
    /// One setting for the whole envelope, as on the DX7, which keeps one per operator and applies
    /// it to all four rates alike.
    pub scaling: RateScaling,
}

impl Envelope {
    /// An envelope that reaches full level at once, holds it, and stops at key release.
    ///
    /// The behaviour of an operator with no envelope to speak of; the engine's tests use it where
    /// the envelope is not under test.
    pub const HELD: Self = Self {
        levels: [Unit::ONE, Unit::ONE, Unit::ONE, Unit::ZERO],
        rates: [Rate::FASTEST; 4],
        scaling: RateScaling::NONE,
    };

    /// This envelope as played at a given key.
    ///
    /// Everything that plays an envelope goes through here first, and nothing that only describes
    /// one (saving, drawing, comparing two) does. An envelope's levels and rates belong to the
    /// patch; the rate it actually runs at also depends on the key, and this is where the two
    /// combine. At [`RateScaling::NONE`] it returns exactly what it was given.
    ///
    /// Applying it twice is the same as applying it once: the key's contribution is set, never
    /// added to what is already there.
    #[must_use]
    pub fn played_at(&self, key: Key) -> Self {
        let steps = self.scaling.steps_at(key);
        Self {
            levels: self.levels,
            rates: self.rates.map(|rate| rate.sped_up_by(steps)),
            scaling: self.scaling,
        }
    }
}
