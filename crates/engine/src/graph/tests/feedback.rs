//! Feedback: an operator's feedback onto itself, and the two loops through more than one operator.

use super::{Settings, a_note, a_shape, at_sample, op, ratio, settings_for, value_at};
use crate::graph::{
    Algorithm, FeedbackState, LongLoop, OPERATORS, Operator, classic, classic_detail,
};
use crate::op::{Frequency, ModulationIndex, Moment, Tuning};
use crate::test_support::{amount, count_to_f64, moment, shape_of, zero_phase};
use crate::wave::Waveform;

/// The algorithm's value at one moment with no feedback path at all, written out independently of
/// the code under test: every operator computed with plain `op::value`, in the algorithm's order,
/// each modulator's output times its modulation index added to the phase offset of the operator it
/// modulates, and the carriers' outputs, each times its level, summed and divided by the number of
/// carriers.
///
/// The oracle for `zero_feedback_changes_no_algorithm`. Every Level that test uses is 1, so the
/// number of carriers equals the total of the carriers' Levels, which is what the carrier sum is
/// divided by.
fn value_without_feedback(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    note: Frequency,
    when: Moment,
) -> f64 {
    let mut produced = [0.0f64; OPERATORS];
    for here in algorithm.order() {
        let mut modulation = 0.0;
        for other in Operator::ALL {
            if algorithm.modulates(other, here) {
                modulation += settings[other.index()].amount.get() * produced[other.index()];
            }
        }
        let own = &settings[here.index()];
        let its_pitch = own
            .tuning
            .sounding_at(note)
            .expect("these tests use workable pitches");
        produced[here.index()] =
            crate::op::value(own.shape, its_pitch, own.start, when, modulation);
    }
    let mut total = 0.0;
    let mut heard = 0u32;
    for which in Operator::ALL {
        if algorithm.is_carrier(which) {
            total += produced[which.index()] * settings[which.index()].level;
            heard += 1;
        }
    }
    if heard == 0 {
        0.0
    } else {
        total / f64::from(heard)
    }
}

/// With every feedback amount at exactly zero, an algorithm's value is bit-identical to the
/// computation with no feedback path at all.
#[test]
fn zero_feedback_changes_no_algorithm() {
    let shape = a_shape();
    let settings = settings_for(&shape);
    let chain = Algorithm::empty()
        .connect(op(3), op(2))
        .and_then(|a| a.connect(op(2), op(1)))
        .expect("a three-operator chain has no loop");
    let two_into_one = Algorithm::empty()
        .connect(op(2), op(1))
        .and_then(|a| a.connect(op(3), op(1)))
        .expect("two modulators into one carrier has no loop")
        .set_carrier(op(4), true);
    for algorithm in [Algorithm::empty(), chain, two_into_one] {
        for seconds in [0.0, 0.0007, 0.013, 0.37, 1.618] {
            let computed = value_at(
                &algorithm,
                &settings,
                moment(seconds),
                &mut FeedbackState::new(),
            );
            let without_feedback =
                value_without_feedback(&algorithm, &settings, a_note(), moment(seconds));
            assert_eq!(
                computed.to_bits(),
                without_feedback.to_bits(),
                "zero feedback must leave an algorithm's value identical to the bit, \
                 at {seconds} seconds"
            );
        }
    }
}

/// Feedback on a modulator changes the carrier it modulates, so feedback acts through the routing
/// and not only on carriers.
#[test]
fn a_feedback_operator_is_felt_through_what_it_feeds() {
    let shape = a_shape();
    let plain = settings_for(&shape);
    let mut with_feedback = settings_for(&shape);
    with_feedback[1].feedback = amount(0.05);
    // Operator 2 modulates operator 1, and only operator 1 is a carrier, so any difference in the
    // output can only have come through the routing.
    let algorithm = Algorithm::empty()
        .connect(op(2), op(1))
        .expect("one connection cannot loop");
    // Sampled as a continuous run rather than at scattered moments, because feedback steps forward
    // in time: a jump of a tenth of a second leaves the loop with no recent history, so it starts
    // again from silence and the moment sampled is one where feedback has barely built up.
    let mut largest = 0.0f64;
    let mut without_history = FeedbackState::new();
    let mut with_history = FeedbackState::new();
    for step in 0..2048 {
        let when = at_sample(step);
        let without = value_at(&algorithm, &plain, when, &mut without_history);
        let with = value_at(&algorithm, &with_feedback, when, &mut with_history);
        largest = largest.max((with - without).abs());
    }
    assert!(
        largest > 1e-3,
        "feedback on the modulator must reach the carrier it feeds, and the largest \
         difference across the sampled moments was only {largest:e}"
    );
}

/// An algorithm whose feedback returns to the operator it is tapped from renders exactly as the
/// same routing built by hand, which has no feedback loop through more than one operator.
///
/// Only two of the 32 algorithms have a loop through more than one operator. This asserts that the
/// other 30 take the self-loop path, by rendering algorithm 3 both ways and requiring them to be
/// bit-identical.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the two routes to the same routing must give identical values"
)]
fn a_wiring_whose_feedback_returns_to_itself_is_worked_out_as_it_was() {
    let shape = a_shape();
    let mut settings = settings_for(&shape);
    // Algorithm 3: the same connections as algorithm 4, and a self-loop on operator 6.
    let ready_made = classic(3).expect("thirty-two exist");
    assert_eq!(ready_made.long_loop(), None, "algorithm 3 has no long loop");
    let detail = classic_detail(3).expect("thirty-two exist");
    settings[detail.feedback().index()].feedback = amount(0.08);

    let mut by_hand = Algorithm::empty();
    for which in Operator::ALL {
        by_hand = by_hand.set_carrier(which, false);
    }
    for &(from, to) in detail.connections() {
        by_hand = by_hand
            .connect(from, to)
            .expect("the thirty-two are loop-free");
    }
    for &carrier in detail.carriers() {
        by_hand = by_hand.set_carrier(carrier, true);
    }

    let mut one = FeedbackState::new();
    let mut two = FeedbackState::new();
    for step in 0..400 {
        let when = at_sample(step);
        let a = value_at(&ready_made, &settings, when, &mut one);
        let b = value_at(&by_hand, &settings, when, &mut two);
        assert_eq!(a, b, "the two differ at step {step}");
    }
}

/// The feedback loop through more than one operator is closed: the operator it returns into is
/// modulated by the operator it is tapped from.
///
/// In algorithm 4 nothing else modulates operator 6, so without the loop its output cannot depend
/// on operator 4's settings by any route. The test makes operator 6 the only carrier and changes
/// operator 4's waveform; if the output changes, the loop is closed. It also checks that this does
/// not happen in algorithm 3, whose feedback returns to the operator it is tapped from.
#[test]
fn the_long_loop_reaches_round() {
    let plain = a_shape();
    let other = shape_of(0.9, 0.2, 0.2, 0.2);

    let heard_at_six_alone = |number: u8| {
        let mut algorithm = classic(number).expect("thirty-two exist");
        for which in 1..=6u8 {
            algorithm = algorithm.set_carrier(op(which), which == 6);
        }
        algorithm
    };

    let render = |algorithm: &Algorithm, tapped_shape: &Waveform, feedback_on: u8| {
        let plain_shape = a_shape();
        let settings: [Settings<'_>; OPERATORS] = core::array::from_fn(|which| Settings {
            shape: if which == 3 {
                tapped_shape
            } else {
                &plain_shape
            },
            tuning: Tuning::from_ratio(ratio(count_to_f64(which + 1))),
            start: zero_phase(),
            amount: amount(1.0),
            level: 1.0,
            feedback: if which + 1 == usize::from(feedback_on) {
                amount(0.08)
            } else {
                ModulationIndex::NONE
            },
        });
        let mut remembered = FeedbackState::new();
        (0..300)
            .map(|step| value_at(algorithm, &settings, at_sample(step), &mut remembered))
            .collect::<Vec<_>>()
    };

    let four = heard_at_six_alone(4);
    assert_eq!(
        four.long_loop(),
        Some(LongLoop {
            tapped: op(4),
            into: op(6)
        }),
        "algorithm 4's loop runs 4 into 6"
    );
    let with_plain = render(&four, &plain, 4);
    let with_other = render(&four, &other, 4);
    assert_ne!(
        with_plain, with_other,
        "operator 6 must hear operator 4 through the long loop, and does not"
    );

    // In an algorithm whose feedback is a self-loop, operator 6 gets nothing from operator 4.
    let three = heard_at_six_alone(3);
    assert_eq!(three.long_loop(), None);
    assert_eq!(
        render(&three, &plain, 6),
        render(&three, &other, 6),
        "operator 6 must not hear operator 4 in an algorithm with no long loop"
    );
}
