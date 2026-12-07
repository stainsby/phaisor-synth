//! The LFO's settings as a patch holds them, and the waveform's value at a phase.

use super::dx7::{CYCLES_PER_SECOND_PER_UNIT, RANDOM_WALK, RATE_TABLE};
use crate::OutOfRange;
use crate::convert::whole_count;

crate::bounded! {
    /// The LFO rate, one of the DX7's hundred settings, 0 to 99.
    #[derive(Default)]
    pub struct LfoRate(u8) in 0..=99;
}

impl LfoRate {
    /// The slowest setting, about 0.06 Hz.
    pub const SLOWEST: Self = Self(0);
    /// The fastest setting, about 50 Hz.
    pub const FASTEST: Self = Self(99);

    /// The frequency this setting runs at, in hertz.
    #[must_use]
    pub fn cycles_per_second(self) -> f64 {
        RATE_TABLE[usize::from(self.0)] * CYCLES_PER_SECOND_PER_UNIT
    }
}

crate::bounded! {
    /// The LFO delay, 0 to 99: how long after the first note of a phrase the modulation waits and
    /// then fades in.
    ///
    /// 0 is no delay.
    #[derive(Default)]
    pub struct LfoDelay(u8) in 0..=99;
}

impl LfoDelay {
    /// No delay: full modulation from the first sample.
    pub const NONE: Self = Self(0);
    /// The longest delay, about 3.3 seconds to full modulation.
    pub const LONGEST: Self = Self(99);
}

crate::bounded! {
    /// An LFO modulation depth, pitch or amplitude, one of the DX7's hundred settings, 0 to 99.
    ///
    /// A separate type from [`crate::op::ScalingDepth`], the keyboard level scaling depth. The two
    /// are different quantities that share a range.
    #[derive(Default)]
    pub struct LfoDepth(u8) in 0..=99;
}

impl LfoDepth {
    /// No modulation.
    pub const NONE: Self = Self(0);
    /// The greatest depth.
    pub const LARGEST: Self = Self(99);

    /// The same depth on the DX7's internal scale, which has a different range.
    ///
    /// It multiplies the setting by 165 and shifts down six bits, which maps 0 to 99 onto 0 to
    /// 255.
    pub(super) fn scaled(self) -> f64 {
        f64::from((u32::from(self.0) * 165) >> 6)
    }
}

/// The LFO waveform.
///
/// Each waveform's number, its discriminant and its place in [`LfoWaveform::ALL`], is the DX7's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum LfoWaveform {
    /// Triangle. The DX7's first setting and its default.
    #[default]
    Triangle = 0,
    /// Falling sawtooth.
    SawtoothDown = 1,
    /// Rising sawtooth.
    SawtoothUp = 2,
    /// Square.
    Square = 3,
    /// Sine.
    Sine = 4,
    /// Sample-and-hold: a value from a fixed sequence, taken at the start of each cycle and held
    /// for the whole of it.
    Random = 5,
}

/// The waveform a patch's setting names, 0 to 5 in the DX7's order; any other number is refused.
impl TryFrom<u8> for LfoWaveform {
    type Error = OutOfRange;

    fn try_from(setting: u8) -> Result<Self, Self::Error> {
        Self::ALL
            .get(usize::from(setting))
            .copied()
            .ok_or(OutOfRange { value: setting })
    }
}

/// The waveform's number in the DX7's order, 0 to 5: its discriminant.
impl From<LfoWaveform> for u8 {
    fn from(waveform: LfoWaveform) -> Self {
        waveform as Self
    }
}

impl LfoWaveform {
    /// The six waveforms, in the DX7's order.
    pub const ALL: [Self; 6] = [
        Self::Triangle,
        Self::SawtoothDown,
        Self::SawtoothUp,
        Self::Square,
        Self::Sine,
        Self::Random,
    ];

    /// The waveform's name as a saved patch spells it, in lower case.
    ///
    /// A patch file names the waveform rather than numbering it, so that a file read or edited by
    /// hand says `triangle` rather than 0. That makes the name part of the setting's stored form,
    /// and it does not change; the labels on the screen are the interface's own.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Triangle => "triangle",
            Self::SawtoothDown => "sawtooth down",
            Self::SawtoothUp => "sawtooth up",
            Self::Square => "square",
            Self::Sine => "sine",
            Self::Random => "random",
        }
    }

    /// The waveform's value, from 0 to 1, at a phase in cycles.
    ///
    /// `cycles` is the whole phase including completed cycles, because sample-and-hold needs to
    /// know how many there have been. Every other waveform uses only the fractional part.
    pub(super) fn at(self, cycles: f64) -> f64 {
        let round = cycles.floor();
        let along = cycles - round;
        match self {
            Self::Triangle => {
                if along < 0.5 {
                    2.0 * along
                } else {
                    2.0 - 2.0 * along
                }
            }
            // Both sawtooths start halfway up, where the DX7's bit arithmetic puts them: it flips
            // the top bit of the phase before reporting it.
            Self::SawtoothDown => (0.5 - along).rem_euclid(1.0),
            Self::SawtoothUp => (along + 0.5).rem_euclid(1.0),
            Self::Square => {
                if along < 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Sine => 0.5 + 0.5 * (std::f64::consts::TAU * along).sin(),
            Self::Random => {
                // The counter steps once per completed cycle, so the number of completed cycles is
                // the index. A phase before the first cycle, which no note reaches, counts as none.
                let held = RANDOM_WALK[whole_count(round) % RANDOM_WALK.len()] ^ 0x80;
                (f64::from(held) + 1.0) / 256.0
            }
        }
    }

    /// The waveform's value, as [`LfoWaveform::at`], with each discontinuity crossed by a linear
    /// ramp over `edge` cycles after it rather than between two samples. Amplitude modulation
    /// follows this version of the waveform.
    ///
    /// The square has two discontinuities a cycle, each sawtooth one, and sample-and-hold one at
    /// the start of every cycle; the triangle and the sine have none and are returned unchanged. A
    /// ramp runs from the value just before the discontinuity to the waveform's value at the end
    /// of the ramp, so it meets the waveform at both ends. At an `edge` of zero this is
    /// [`LfoWaveform::at`], to the bit. Sample-and-hold's first cycle has no value before it and is
    /// not ramped.
    pub(super) fn crossed(self, cycles: f64, edge: f64) -> f64 {
        if edge <= 0.0 {
            return self.at(cycles);
        }
        let round = cycles.floor();
        let along = cycles - round;
        // Where the ramp starts, the value just before the discontinuity, and the waveform's value
        // where the ramp ends.
        let crossing = match self {
            Self::Triangle | Self::Sine => None,
            Self::Square => {
                if along < edge {
                    Some((0.0, 0.0, 1.0))
                } else if (0.5..0.5 + edge).contains(&along) {
                    Some((0.5, 1.0, 0.0))
                } else {
                    None
                }
            }
            Self::SawtoothUp => (0.5..0.5 + edge)
                .contains(&along)
                .then(|| (0.5, 1.0, self.at(round + 0.5 + edge))),
            Self::SawtoothDown => (0.5..0.5 + edge)
                .contains(&along)
                .then(|| (0.5, 0.0, self.at(round + 0.5 + edge))),
            Self::Random => {
                (along < edge && round >= 1.0).then(|| (0.0, self.at(round - 0.5), self.at(cycles)))
            }
        };
        match crossing {
            None => self.at(cycles),
            Some((starts, before, reached)) => {
                before + (reached - before) * (along - starts) / edge
            }
        }
    }

    /// The waveform's bipolar value, from −1 to 1: [`LfoWaveform::at`] measured from the middle of
    /// its range rather than from the bottom.
    pub(super) fn swing(self, cycles: f64) -> f64 {
        2.0 * self.at(cycles) - 1.0
    }
}

crate::bounded! {
    /// Pitch modulation sensitivity, 0 to 7. One per patch.
    #[derive(Default)]
    pub struct PitchSensitivity(u8) in 0..=7;
}

impl PitchSensitivity {
    /// No pitch modulation.
    pub const NONE: Self = Self(0);
    /// The highest sensitivity.
    pub const STRONGEST: Self = Self(7);
}

crate::bounded! {
    /// Amplitude modulation sensitivity of one operator, 0 to 3.
    ///
    /// One per operator, not one per patch, as on the DX7, so that the LFO can apply tremolo to
    /// one operator and leave another steady.
    #[derive(Default)]
    pub struct AmpModSensitivity(u8) in 0..=3;
}

impl AmpModSensitivity {
    /// No amplitude modulation on this operator.
    pub const NONE: Self = Self(0);
    /// The highest sensitivity.
    pub const STRONGEST: Self = Self(3);
}

/// A patch's LFO settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lfo {
    /// The rate.
    pub rate: LfoRate,
    /// The delay, timed from the first note of a phrase.
    pub delay: LfoDelay,
    /// The pitch modulation depth, applied to every operator not set to a fixed frequency.
    pub pitch_depth: LfoDepth,
    /// The amplitude modulation depth, applied to each operator with a non-zero amplitude
    /// modulation sensitivity.
    pub amp_depth: LfoDepth,
    /// The pitch modulation sensitivity.
    pub pitch_sensitivity: PitchSensitivity,
    /// The waveform.
    pub waveform: LfoWaveform,
    /// Key sync: on, the LFO phase restarts at the first note of a phrase; off, the LFO runs
    /// freely.
    pub key_sync: bool,
}

impl Lfo {
    /// An LFO that modulates nothing.
    ///
    /// A patch carrying it renders exactly as a patch with no LFO, sample for sample.
    /// [`PreparedLfo::STILL`] keeps that guarantee; `an_lfo_at_rest_moves_nothing` asserts it of
    /// this component's output, and `a_sound_with_no_lfo_renders_exactly_as_it_did` of a whole
    /// rendered patch.
    ///
    /// [`PreparedLfo::STILL`]: super::PreparedLfo::STILL
    pub const STILL: Self = Self {
        rate: LfoRate(0),
        delay: LfoDelay(0),
        pitch_depth: LfoDepth(0),
        amp_depth: LfoDepth(0),
        pitch_sensitivity: PitchSensitivity(0),
        waveform: LfoWaveform::Triangle,
        key_sync: false,
    };

    /// Whether this LFO modulates nothing.
    ///
    /// Pitch modulation needs both a depth and a sensitivity, so either at zero means none;
    /// amplitude modulation is none when its depth is zero.
    #[must_use]
    pub fn moves_nothing(&self) -> bool {
        let pitch =
            self.pitch_depth == LfoDepth::NONE || self.pitch_sensitivity == PitchSensitivity::NONE;
        pitch && self.amp_depth == LfoDepth::NONE
    }
}

/// LFO depth from a performance control such as the mod wheel, rather than from the patch.
///
/// It applies at once, whatever the patch's LFO delay, while the patch's own depth waits out the
/// delay. At each moment the larger of the two is used. This is the DX7's arrangement, read from
/// `Dx7Note::compute` in `msfa/dx7note.cc` at the commit `docs/reference/dx7-reference-renderer.md`
/// names: there the patch's pitch depth is multiplied by the delay ramp and the controls' is not,
/// both are multiplied by the patch's pitch modulation sensitivity and the LFO value, and the
/// larger is taken; amplitude modulation depth is treated the same way.
///
/// Everything else comes from the patch: the LFO's rate, waveform and Key sync, and the pitch
/// modulation sensitivity. A patch with a pitch modulation sensitivity of 0 therefore gets no
/// pitch modulation however far a control reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ControlDepth {
    /// The pitch modulation depth the controls reach, on the patch's scale of 0 to 99.
    pub pitch: LfoDepth,
    /// The amplitude modulation depth the controls reach, on the same scale.
    pub amp: LfoDepth,
}

impl ControlDepth {
    /// No depth from any control. With this the LFO is exactly the patch's own, bit for bit.
    pub const NONE: Self = Self {
        pitch: LfoDepth::NONE,
        amp: LfoDepth::NONE,
    };
}
