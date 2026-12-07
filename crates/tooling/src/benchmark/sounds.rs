//! The patches the benchmark times, and the voices built from them.

use phaisor_engine::graph::{Algorithm, Operator};
use phaisor_engine::op::{
    Envelope, Frequency, FrequencyRatio, ModulationIndex, Rate, RateScaling, Tuning,
};
use phaisor_engine::render::{Level, Voice};
use phaisor_engine::wave::{Phase, Unit, Waveform};

use crate::convert::count_to_f64;

/// The patch being timed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    /// Two operators and no feedback: the floor of what a note costs.
    Cheap,
    /// All six operators, in two stacks of three, the top operator of each with feedback, but
    /// with every envelope flat.
    ///
    /// [`Voice::single`] fills every operator's envelope with `Envelope::HELD`, at its level
    /// instantly and never moving, and the function that builds this patch sets everything about
    /// an operator except its envelope. So this is not what an imported DX7 voice costs: four-stage
    /// envelopes add 18% of a block at every oversampling setting.
    ///
    /// Beside [`Sound::Played`], which differs from it only in its envelopes, it shows what the
    /// envelopes cost. [`Sound::Played`] is the one to read for what playing costs.
    Full,
    /// The same six-operator patch with a four-stage envelope on every operator: what an imported
    /// voice carries, and what playing one costs.
    ///
    /// The envelopes do not reach silence within the block being timed, deliberately. An operator
    /// the engine knows has gone silent is skipped entirely, which is a separate saving, measured
    /// by [`Benchmark::time_struck_sound`](super::Benchmark::time_struck_sound); a row in which
    /// that saving applies would not show what an envelope costs.
    Played,
}

impl Sound {
    /// How many operators each note renders: two for the cheap patch, six for both six-operator
    /// patches.
    #[must_use]
    pub const fn operators(self) -> usize {
        match self {
            Self::Cheap => 2,
            Self::Full | Self::Played => 6,
        }
    }

    /// Its name in a report.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cheap => "two operators",
            Self::Full => "six operators, flat envelopes",
            Self::Played => "six operators, played",
        }
    }

    /// A voice of this patch for the note at `index` in a chord.
    pub(super) fn voice(self, shape: &Waveform, index: usize) -> Voice<'_> {
        match self {
            Self::Cheap => two_operators(shape, index),
            Self::Full => six_operators(shape, index),
            Self::Played => played(shape, index),
        }
    }
}

/// A two-operator voice for the note at `index`, spread across the keyboard so that the notes are
/// not identical.
///
/// Identical notes would let the processor's caches flatter the result; spreading them is closer
/// to a chord. The waveform is the one the aliasing table uses, so the two measurements describe
/// the same signal.
fn two_operators(shape: &Waveform, index: usize) -> Voice<'_> {
    Voice::carrier_and_modulator(
        shape,
        pitch_of(index),
        start(),
        half_level(),
        shape,
        FrequencyRatio::ONE,
        amount(),
    )
}

/// A patch shaped like those this instrument plays: all six operators, in two stacks of three,
/// with the top operator of each stack having feedback.
///
/// A two-operator patch with no feedback understates the polyphony cost of imported DX7 voices:
/// those use all six operators, and 63% of the factory bank uses feedback.
///
/// It stands beside the two-operator reading rather than replacing it: the two-operator patch is
/// the floor of what a note costs.
pub(super) fn six_operators(shape: &Waveform, index: usize) -> Voice<'_> {
    let mut voice = Voice::single(shape, pitch_of(index), start(), half_level());
    let some_feedback = ModulationIndex::new(0.25).expect("a quarter is a finite amount");
    for (which, operator) in voice.operators.iter_mut().enumerate() {
        operator.shape = shape;
        // Integer frequency ratios, as most DX7 voices use.
        operator.tuning = Tuning::from_ratio(
            FrequencyRatio::new(1.0 + count_to_f64(which % 3))
                .expect("ratios from 1 up are positive"),
        );
        operator.amount = amount();
        operator.feedback = ModulationIndex::NONE;
        // Two carriers and four modulators, the usual arrangement.
        operator.level = if which == 0 || which == 3 {
            half_level()
        } else {
            Level::SILENT
        };
    }
    // Two stacks of three: 3 → 2 → 1 and 6 → 5 → 4, with 1 and 4 the carriers.
    let op = |which: u8| Operator::new(which).expect("six operators exist");
    let mut algorithm = Algorithm::empty();
    for (from, to) in [(3_u8, 2_u8), (2, 1), (6, 5), (5, 4)] {
        algorithm = algorithm
            .connect(op(from), op(to))
            .expect("two chains close no loop");
    }
    voice.algorithm = algorithm.set_carrier(op(1), true).set_carrier(op(4), true);
    // Feedback on the top operator of each stack, as most of the factory bank has.
    voice.operators[2].feedback = some_feedback;
    voice.operators[5].feedback = some_feedback;
    voice
}

/// The six-operator patch with a four-stage envelope on every operator.
///
/// Identical to [`six_operators`] except for the envelopes, so the difference between the two is
/// the envelopes' cost and nothing else.
pub(super) fn played(shape: &Waveform, index: usize) -> Voice<'_> {
    let mut voice = six_operators(shape, index);
    for operator in &mut voice.operators {
        operator.envelope = played_envelope();
    }
    voice
}

/// An envelope with all four stages moving, which never reaches silence while the key is held.
///
/// The sustain level is above zero, so the note sounds for as long as the key is held and the
/// engine's skipping of silent operators never applies. That saving is real and large, and it is
/// measured separately by `time_struck_sound`; combining the two in one row would show neither.
fn played_envelope() -> Envelope {
    let unit = |value: f64| Unit::new(value).expect("a fraction");
    let rate = |setting: u8| Rate::new(setting).expect("a setting");
    Envelope {
        levels: [unit(1.0), unit(0.7), unit(0.5), unit(0.0)],
        rates: [rate(90), rate(60), rate(40), rate(50)],
        scaling: RateScaling::NONE,
    }
}

/// A percussive envelope: a fast attack, then a decay to exactly zero that stays there.
///
/// The second, third and fourth levels are exactly zero, as on a marimba or harp patch, which is
/// the point of the measurement that uses it: after the decay, the operator contributes nothing and
/// the engine has nothing to compute.
pub(super) const fn struck_envelope() -> Envelope {
    Envelope {
        levels: [Unit::ONE, Unit::ZERO, Unit::ZERO, Unit::ZERO],
        rates: [Rate::FASTEST; 4],
        scaling: RateScaling::NONE,
    }
}

/// The pitch of the note at `index` in a chord: a spread around the middle of the keyboard, about
/// a semitone apart.
fn pitch_of(index: usize) -> Frequency {
    Frequency::new(220.0 * (1.0 + count_to_f64(index) * 0.06))
        .expect("every benchmark pitch is above zero")
}

/// Where every operator's cycle starts.
pub(super) fn start() -> Phase {
    Phase::new(0.0).expect("zero is a position within the cycle")
}

/// Half the DX7's full output level, the level of every carrier timed.
pub(super) fn half_level() -> Level {
    Level::new(0.5).expect("half the DX7's full output level is a level")
}

/// The modulation index of every modulator timed.
fn amount() -> ModulationIndex {
    ModulationIndex::new(2.0).expect("two is a finite modulation amount")
}
