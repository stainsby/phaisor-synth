//! Tests of the algorithm, against `docs/specifications/CMP.ENGINE.GRAPH.md`, named as the
//! specification names them.
//!
//! The helpers the tests share are here; the tests are in one submodule per subject.

use super::{
    Algorithm, Chunk, Divisor, FeedbackState, OPERATORS, Operator, OperatorLevels, OperatorParams,
    PreparedAlgorithm,
};
use crate::op::{Frequency, FrequencyRatio, ModulationIndex, Moment, Tuning};
use crate::test_support::{amount, count_to_f64, moment, pitch, shape_of, zero_phase};
use crate::wave::{Phase, Waveform};

mod dx7_table;
mod evaluation;
mod feedback;
mod routing;
mod skipping;

/// A waveform to test with. Any will do: these tests concern the routing, not the waveform.
fn a_shape() -> Waveform {
    shape_of(0.5, 0.5, 0.5, 0.5)
}

/// A frequency ratio.
fn ratio(multiple: f64) -> FrequencyRatio {
    FrequencyRatio::new(multiple).expect("ratios in these tests are positive")
}

/// One operator's settings as these tests set them: what holds for a block, and the modulation
/// index, level and feedback amount that the renderer would otherwise fill moment by moment.
#[derive(Debug, Clone, Copy)]
struct Settings<'shape> {
    shape: &'shape Waveform,
    tuning: Tuning,
    start: Phase,
    amount: ModulationIndex,
    level: f64,
    feedback: ModulationIndex,
}

/// Every operator with the same waveform, at a modulation index of 1, Level 1 and no feedback, and
/// each at a different ratio, so that no two operators are interchangeable and a test cannot pass
/// by accident.
fn settings_for(shape: &Waveform) -> [Settings<'_>; OPERATORS] {
    core::array::from_fn(|which| Settings {
        shape,
        tuning: Tuning::from_ratio(ratio(count_to_f64(which + 1))),
        start: zero_phase(),
        amount: amount(1.0),
        level: 1.0,
        feedback: ModulationIndex::NONE,
    })
}

/// What holds for a block, from these settings.
fn block_settings<'shape>(
    settings: &[Settings<'shape>; OPERATORS],
) -> [OperatorParams<'shape>; OPERATORS] {
    settings.map(|own| OperatorParams {
        shape: own.shape,
        tuning: own.tuning,
        start: own.start,
        feedback: own.feedback,
    })
}

/// The algorithm's output at one moment: [`PreparedAlgorithm::values`] for a chunk of one, with
/// each operator's levels at that moment taken from its settings and `pitch_offset` as the pitch
/// modulation every key-tracking operator receives.
#[expect(
    clippy::too_many_arguments,
    reason = "a test's whole description of one moment: the routing, the settings, the divisor, \
              the note, the moment, the pitch modulation, the operators computed and the feedback \
              state"
)]
fn value(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    divisor: Divisor,
    note: Frequency,
    at: Moment,
    pitch_offset: f64,
    working: [bool; OPERATORS],
    history: &mut FeedbackState,
) -> f64 {
    let prepared =
        PreparedAlgorithm::new(algorithm, block_settings(settings), note, divisor, working);
    let levels = settings.map(|own| {
        let mut levels = OperatorLevels::SILENT;
        levels.level[0] = own.level;
        levels.amount[0] = own.amount;
        levels.feedback[0] = own.feedback;
        levels
    });
    let chunk = Chunk {
        at: &[at],
        levels: &levels,
        pitch_offset: &[pitch_offset],
        own_pitch_offset: None,
    };
    let mut out = [0.0];
    prepared.values(&chunk, history, &mut out);
    out[0]
}

/// [`value`] in the common case: the divisor from the settings' levels, [`a_note`], no pitch
/// modulation, and every operator computed.
fn value_at(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    at: Moment,
    history: &mut FeedbackState,
) -> f64 {
    value(
        algorithm,
        settings,
        by_their_levels(algorithm, settings),
        a_note(),
        at,
        0.0,
        EVERY_OPERATOR,
        history,
    )
}

/// Operator `which`, from 1 to 6.
fn op(which: u8) -> Operator {
    Operator::new(which).expect("operators one to six exist")
}

/// Which operators can reach the output by the routing alone, taking every connection to carry
/// something and every carrier to add something.
fn contributing(algorithm: &Algorithm) -> [bool; OPERATORS] {
    algorithm.reaching([true; OPERATORS], [true; OPERATORS])
}

/// The divisor for these settings, taking each operator's level as its Level setting, as it is
/// with no envelope or velocity in play, and a level of 1 as a carrier at full Level, as in these
/// tests: the total of the carriers' levels, never less than one.
fn by_their_levels(algorithm: &Algorithm, settings: &[Settings<'_>; OPERATORS]) -> Divisor {
    Divisor::of(
        algorithm,
        &core::array::from_fn(|which| settings[which].level),
        1.0,
    )
}

/// Compute every operator, skipping none.
///
/// Tests that do not concern skipping pass this, so they assert what [`value`] computes with
/// nothing skipped. That skipping gives the same output is asserted by
/// `skipping_an_operator_that_cannot_be_heard_changes_no_sample`.
const EVERY_OPERATOR: [bool; OPERATORS] = [true; OPERATORS];

/// The note most tests play: 440 Hz.
fn a_note() -> Frequency {
    pitch(440.0)
}

/// The moment of sample `step` at 48 kHz.
fn at_sample(step: u32) -> Moment {
    moment(f64::from(step) / 48_000.0)
}

/// Every operator appears in the algorithm's order exactly once, after every operator that
/// modulates it.
fn assert_order_is_workable(algorithm: &Algorithm) {
    let order = algorithm.order();
    let mut seen = [false; OPERATORS];
    for which in order {
        assert!(
            !seen[which.index()],
            "operator {which} appears twice in the order {order:?}"
        );
        seen[which.index()] = true;
        // Every operator that modulates this one must already have been placed.
        for other in Operator::ALL {
            if algorithm.modulates(other, which) {
                assert!(
                    seen[other.index()],
                    "operator {which} is worked out before operator {other}, which modulates it, \
                     in {order:?}"
                );
            }
        }
    }
    assert!(
        seen.iter().all(|placed| *placed),
        "the order {order:?} does not contain all six operators"
    );
}
