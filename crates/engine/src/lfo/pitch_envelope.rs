//! The pitch envelope.
//!
//! Part of `CMP.ENGINE.LFO`, with the LFO. The pitch envelope runs per voice. A patch's operators
//! share one (All Ops, the DX7's arrangement), or each operator has its own. A shared envelope
//! leaves a fixed-frequency operator unaffected; an operator's own envelope modulates it even at a
//! fixed frequency. Like the LFO's pitch modulation, it reaches the signal as a phase offset.
//!
//! # What it is
//!
//! Four levels and four rates. The pitch starts at level 4, moves to level 1, then level 2, then
//! level 3, and holds there while the key is down. On key release it moves from wherever it has
//! reached to level 4. Each segment is linear in octaves at a constant rate, and stops on arrival
//! with no easing.
//!
//! Most patches leave it flat: 14.5% of the DX7's 256 factory patches use it, and 24.7% of the
//! collection of 1,312 DX7 patches described in `docs/reference/dx7-parameter-coverage.md`. Bells,
//! percussion and sound effects rely on it heavily; a struck bell's pitch falls in its first
//! moments, which is much of what makes it sound struck.
//!
//! # Why it is exact
//!
//! The engine computes an operator's phase as its frequency times the moment, which is the
//! integrated frequency only while the frequency is constant. Pitch modulation therefore cannot be
//! applied as a change of frequency; it goes in as a phase offset, the integral of the frequency
//! change, on the path one operator already uses to modulate another.
//!
//! For the LFO the sine waveform has no elementary integral, because the integral of two raised to
//! a sine is not an elementary function, so a bounded series is used there.
//!
//! Here each segment is linear in octaves. The frequency is therefore two raised to a linear
//! function of time, an ordinary exponential, whose integral is itself divided by its growth rate.
//! So this is computed exactly, with no approximation.
//!
//! # The one DX7 behaviour not reproduced exactly
//!
//! The DX7 advances this envelope once per 64-sample block by an integer number of its internal
//! units, rounded down. At 44.1 kHz the rounding makes its segments about 0.008% slower than its
//! own constant states. That is not reproduced, because it would tie this engine to a block size
//! and a sample rate, neither of which it has. A rate error of 0.008% is far below anything a
//! measurement here can detect.

use crate::op::Moment;

/// The number of stages in a pitch envelope.
///
/// A structural constant: the DX7's pitch envelope has four, and no measurement would change it.
pub const STAGES: usize = 4;

/// The level at which the pitch is unmodulated.
///
/// The middle of the DX7's range, and the value every DX7 patch with no pitch envelope carries.
pub const RESTING_LEVEL: u8 = 50;

/// The largest value of a rate or a level.
pub const LARGEST: u8 = 99;

/// The pitch offset of each level, in the reference's units.
///
/// Transcribed from `msfa/pitchenv.cc` at the commit `docs/reference/dx7-reference-renderer.md`
/// names, the version this project measures against. Its units are thirty-seconds of an octave, so
/// the range is four octaves down to just under four octaves up, and entry 50 is exactly zero.
///
/// Not linear: the ends are stretched, so levels near the middle are fine-grained and those at the
/// extremes coarse. msfa is under the Apache License 2.0; its copyright notices are in
/// `THIRD-PARTY-NOTICES`.
const LEVEL_TABLE: [i8; 100] = [
    -128, -116, -104, -95, -85, -76, -68, -61, -56, -52, -49, -46, -43, -41, -39, -37, -35, -33,
    -32, -31, -30, -29, -28, -27, -26, -25, -24, -23, -22, -21, -20, -19, -18, -17, -16, -15, -14,
    -13, -12, -11, -10, -9, -8, -7, -6, -5, -4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11,
    12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35,
    38, 40, 43, 46, 49, 53, 58, 65, 73, 82, 92, 103, 115, 127,
];

/// The speed of each rate setting, in the reference's units.
///
/// Transcribed from the same file. Speed rises steeply with the setting: at the slowest setting a
/// segment takes about 21 seconds to cover an octave, at the fastest about 84 ms.
const RATE_TABLE: [u8; 100] = [
    1, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 16,
    16, 17, 18, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 30, 31, 33, 34, 36, 37, 38, 39, 41, 42,
    44, 46, 47, 49, 51, 53, 54, 56, 58, 60, 62, 64, 66, 68, 70, 72, 74, 76, 79, 82, 85, 88, 91, 94,
    98, 102, 106, 110, 115, 120, 125, 130, 135, 141, 147, 153, 159, 165, 171, 178, 185, 193, 202,
    211, 232, 243, 254, 255,
];

/// The number of level-table units in one octave.
///
/// The reference holds pitch on a logarithmic scale with 2^24 units to the octave, and shifts each
/// level up 19 bits into it, so 32 level units make an octave.
const UNITS_PER_OCTAVE: f64 = 32.0;

/// The constant the reference divides a rate by to get octaves per second.
///
/// The reference's `21.3`, which appears in one line of `msfa/pitchenv.cc` and nowhere else, with
/// no derivation given there or here.
const SECONDS_PER_OCTAVE_UNIT: f64 = 21.3;

/// A pitch envelope: four rates and four levels, as the DX7 holds them.
///
/// Kept in the DX7's units rather than converted on import, so that an imported patch is stored as
/// written and can be checked against its source file. The conversion happens once per block, in
/// [`PreparedPitchEnvelope::of`].
///
/// Every rate and level is from 0 to [`LARGEST`]; [`PitchEnvelope::new`] is the only way to build
/// one, and refuses anything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchEnvelope {
    /// The four rates.
    rates: [u8; STAGES],
    /// The four levels: each segment's target.
    levels: [u8; STAGES],
}

impl Default for PitchEnvelope {
    fn default() -> Self {
        Self::FLAT
    }
}

impl PitchEnvelope {
    /// A flat pitch envelope.
    ///
    /// A patch carrying it renders exactly as a patch with no pitch envelope, sample for sample.
    /// [`PreparedPitchEnvelope::STILL`] keeps that guarantee, and
    /// `a_sound_with_no_pitch_envelope_is_unchanged_to_the_bit` asserts it.
    pub const FLAT: Self = Self {
        rates: [LARGEST; STAGES],
        levels: [RESTING_LEVEL; STAGES],
    };

    /// Whether this envelope is flat.
    ///
    /// Every level at rest, not only the first. An envelope whose levels are all at rest is flat
    /// whatever its rates, and most patches leave a flat envelope's rates at arbitrary values.
    #[must_use]
    pub fn moves_nothing(&self) -> bool {
        self.levels.iter().all(|level| *level == RESTING_LEVEL)
    }

    /// Wraps four rates and four levels, or returns `None` if any is above [`LARGEST`].
    #[must_use]
    pub fn new(rates: [u8; STAGES], levels: [u8; STAGES]) -> Option<Self> {
        if rates
            .iter()
            .chain(levels.iter())
            .any(|value| *value > LARGEST)
        {
            return None;
        }
        Some(Self { rates, levels })
    }

    /// The four rates, each from 0 to [`LARGEST`].
    #[must_use]
    pub const fn rates(&self) -> [u8; STAGES] {
        self.rates
    }

    /// The four levels, each segment's target, each from 0 to [`LARGEST`].
    #[must_use]
    pub const fn levels(&self) -> [u8; STAGES] {
        self.levels
    }
}

/// The pitch offset of a level from a [`PitchEnvelope`], in octaves.
fn octaves_of(level: u8) -> f64 {
    f64::from(LEVEL_TABLE[usize::from(level)]) / UNITS_PER_OCTAVE
}

/// The speed of a rate from a [`PitchEnvelope`], in octaves per second.
fn octaves_per_second(rate: u8) -> f64 {
    f64::from(RATE_TABLE[usize::from(rate)]) / SECONDS_PER_OCTAVE_UNIT
}

/// The integral of the change in frequency ratio, `2^x - 1`, over `seconds` held at `octaves`.
///
/// One fused multiply-add, so every flat stretch of the envelope rounds alike.
fn flat_area(octaves: f64, seconds: f64) -> f64 {
    seconds.mul_add(octaves.exp2(), -seconds)
}

/// One segment of a pitch envelope, with its duration and end points computed.
#[derive(Debug, Clone, Copy)]
struct Stage {
    /// The start pitch, in octaves from the note's pitch.
    from: f64,
    /// The target pitch, in octaves.
    to: f64,
    /// The start time, in seconds from the note's onset, or from key release for the release
    /// segment.
    starts: f64,
    /// The duration, in seconds. Zero where start and target are equal.
    lasts: f64,
    /// The integral of the pitch up to the start of this segment.
    ///
    /// This is what lets a moment be computed without the moments before it: four values
    /// computed once per block stand in for every sample's accumulation.
    area_before: f64,
}

impl Stage {
    /// A segment that stays at one pitch.
    const fn still(at: f64, starts: f64, area_before: f64) -> Self {
        Self {
            from: at,
            to: at,
            starts,
            lasts: 0.0,
            area_before,
        }
    }

    /// Compute a segment's duration once.
    #[expect(
        clippy::float_cmp,
        reason = "a segment between two equal pitches is still, and any difference has a duration"
    )]
    fn of(from: f64, to: f64, rate: u8, starts: f64, area_before: f64) -> Self {
        let speed = octaves_per_second(rate);
        if speed <= 0.0 || to == from {
            return Self::still(to, starts, area_before);
        }
        Self {
            from,
            to,
            starts,
            lasts: (to - from).abs() / speed,
            area_before,
        }
    }

    /// The pitch reached, at a time measured from this segment's start.
    fn octaves_at(&self, since: f64) -> f64 {
        if self.lasts <= 0.0 || since >= self.lasts {
            return self.to;
        }
        let along = since / self.lasts;
        self.from + (self.to - self.from) * along
    }

    /// The integral of the pitch over this whole segment.
    fn whole_area(&self) -> f64 {
        self.area_at(self.lasts)
    }

    /// The integral of the pitch from this segment's start to a time within it.
    ///
    /// The frequency ratio is two raised to a linear function, so this is exact. Where the segment
    /// is flat the integral is the ratio times the time; otherwise the integral of two raised to a
    /// linear function is the difference of its end values divided by the slope times ln 2. The
    /// elapsed time is then subtracted, because the engine wants the integral of the change in
    /// frequency ratio, `2^x - 1`: the phase it offsets already counts the note's own frequency
    /// times the moment.
    ///
    /// A time before the segment's start counts as its start. A segment of no length holds its
    /// pitch for as long as it is asked about.
    #[expect(
        clippy::float_cmp,
        reason = "only a segment between two equal pitches is flat; any difference has a slope"
    )]
    fn area_at(&self, since: f64) -> f64 {
        let since = if self.lasts > 0.0 {
            since.clamp(0.0, self.lasts)
        } else if since < 0.0 {
            0.0
        } else {
            since
        };
        let here = self.octaves_at(since);
        if self.lasts <= 0.0 || self.to == self.from {
            return flat_area(self.from, since);
        }
        let slope = (self.to - self.from) / self.lasts;
        (here.exp2() - self.from.exp2()) / (slope * std::f64::consts::LN_2) - since
    }
}

/// A pitch envelope with everything independent of the moment already computed.
///
/// Built once per block, never per sample. Finding the pitch a segment has reached needs the
/// segment's duration, which needs the levels either side of it and the rate between them, none of
/// which changes within a block. The same arrangement as the amplitude envelope's
/// `PreparedEnvelope`, for the same reason.
#[derive(Debug, Clone, Copy)]
pub struct PreparedPitchEnvelope {
    /// The three segments while the key is held, then the release segment.
    stages: [Stage; STAGES],
    /// When the key was released, or `None` while it is held.
    released: Option<f64>,
    /// The pitch once the three held segments are done, in octaves.
    settled: f64,
    /// When those three segments end, in seconds from the note's onset.
    settles_at: f64,
    /// The integral of the pitch up to that moment.
    settled_area: f64,
    /// Whether this envelope is flat. A flat one returns zero for every query at the cost of one
    /// comparison.
    still: bool,
}

impl PreparedPitchEnvelope {
    /// A flat pitch envelope: what [`PreparedPitchEnvelope::of`] gives for [`PitchEnvelope::FLAT`]
    /// with the key held.
    pub const STILL: Self = Self {
        stages: [Stage::still(0.0, 0.0, 0.0); STAGES],
        released: None,
        settled: 0.0,
        settles_at: 0.0,
        settled_area: 0.0,
        still: true,
    };

    /// Compute everything about a pitch envelope that does not depend on the moment.
    ///
    /// `released` is the key-release time, measured from the note's onset, or `None` while the key
    /// is held.
    #[must_use]
    pub fn of(envelope: &PitchEnvelope, released: Option<Moment>) -> Self {
        let released = released.map(Moment::get);
        if envelope.moves_nothing() {
            return Self {
                released,
                ..Self::STILL
            };
        }

        // The pitch starts at level 4, as on the DX7. This is easily missed: level 4 is both where
        // a released note goes and where a note begins.
        let mut at = octaves_of(envelope.levels[STAGES - 1]);
        let mut starts = 0.0;
        let mut area = 0.0;
        let mut stages = [Stage::still(at, 0.0, 0.0); STAGES];
        for ((stage, level), rate) in stages[..STAGES - 1]
            .iter_mut()
            .zip(&envelope.levels[..STAGES - 1])
            .zip(&envelope.rates[..STAGES - 1])
        {
            *stage = Stage::of(at, octaves_of(*level), *rate, starts, area);
            at = stage.to;
            starts += stage.lasts;
            area += stage.whole_area();
        }

        // The release segment runs from wherever the pitch had reached at key release, so it is
        // computed here, where that moment is known, as the amplitude envelope does.
        let settled = at;
        let settles_at = starts;
        let settled_area = area;
        if let Some(when) = released {
            let (from, area_before) =
                Self::held_at(&stages, settled, settles_at, settled_area, when);
            stages[STAGES - 1] = Stage::of(
                from,
                octaves_of(envelope.levels[STAGES - 1]),
                envelope.rates[STAGES - 1],
                when,
                area_before,
            );
        }

        Self {
            stages,
            released,
            settled,
            settles_at,
            settled_area,
            still: false,
        }
    }

    /// The pitch while the key is held, and its integral up to that moment.
    fn held_at(
        stages: &[Stage; STAGES],
        settled: f64,
        settles_at: f64,
        settled_area: f64,
        at: f64,
    ) -> (f64, f64) {
        for stage in &stages[..STAGES - 1] {
            if at < stage.starts + stage.lasts {
                let since = at - stage.starts;
                return (
                    stage.octaves_at(since),
                    stage.area_before + stage.area_at(since),
                );
            }
        }
        let since = at - settles_at;
        (settled, settled_area + flat_area(settled, since))
    }

    /// When the three held segments end, in seconds from the note's onset.
    ///
    /// Used by the interface, which draws this envelope as a line and needs its length; a guessed
    /// length would draw a shape the envelope does not have. Nothing in the audio path uses this.
    #[must_use]
    pub const fn settles_at(&self) -> f64 {
        self.settles_at
    }

    /// The pitch offset at a moment, in octaves.
    ///
    /// This is the modulation itself, not how it is applied. Applying it to an operator as a
    /// multiplier on its frequency is wrong; [`PreparedPitchEnvelope::phase_offset_per_hz`] is how
    /// it is applied.
    ///
    /// implements: CAP.ENGINE.LFO.SWOOP
    #[must_use]
    pub fn octaves(&self, at: Moment) -> f64 {
        self.reached(at.get()).0
    }

    /// The pitch envelope as a phase offset, per hertz of the frequency it modulates.
    ///
    /// The same path the LFO's pitch modulation uses, for the same reason: an operator's phase is
    /// its frequency integrated up to a moment, so a frequency multiplied by a time-varying factor
    /// is a phase offset by the integral of that factor. The caller multiplies the result by the
    /// modulated operator's frequency, because a given pitch change is a larger phase offset for a
    /// higher-frequency operator.
    ///
    /// Nothing here is approximated: the integral is in closed form, because each segment is
    /// linear in octaves; see the module documentation.
    ///
    /// implements: CAP.ENGINE.LFO.SWOOP
    #[must_use]
    pub fn phase_offset_per_hz(&self, at: Moment) -> f64 {
        self.reached(at.get()).1
    }

    /// The pitch at a moment and its integral, computed together because finding the segment a
    /// moment falls in answers both. Both are exactly zero, without arithmetic, for an envelope
    /// that does not move.
    fn reached(&self, at: f64) -> (f64, f64) {
        if self.still {
            return (0.0, 0.0);
        }
        match self.released {
            Some(when) if at > when => {
                let stage = &self.stages[STAGES - 1];
                let since = at - when;
                if since >= stage.lasts {
                    let after = since - stage.lasts;
                    (
                        stage.to,
                        stage.area_before + stage.whole_area() + flat_area(stage.to, after),
                    )
                } else {
                    (
                        stage.octaves_at(since),
                        stage.area_before + stage.area_at(since),
                    )
                }
            }
            _ => Self::held_at(
                &self.stages,
                self.settled,
                self.settles_at,
                self.settled_area,
                at,
            ),
        }
    }
}

#[cfg(test)]
mod tests;
