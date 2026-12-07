//! Skipping the operators that cannot be heard, and the walks that decide which those are.

use super::{
    EVERY_OPERATOR, Settings, a_note, a_shape, at_sample, by_their_levels, contributing, op,
    settings_for, value,
};
use crate::graph::{Algorithm, FeedbackState, OPERATORS, Operator};
use crate::test_support::amount;

/// The chain 1 → 2 → 3 → 4 → 5 → 6, with only operator 6 a carrier: all six reach the output, five
/// of them only through the chain.
fn chain_heard_at_six() -> Algorithm {
    let mut chain = Algorithm::empty()
        .set_carrier(op(1), false)
        .set_carrier(op(6), true);
    for step in 1..6u8 {
        chain = chain
            .connect(op(step), op(step + 1))
            .expect("a straight chain never loops");
    }
    chain
}

/// 256 samples of an algorithm computing only the operators `working` names, from a fresh feedback
/// state.
fn sound_of(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    working: [bool; OPERATORS],
) -> Vec<f64> {
    let mut remembered = FeedbackState::new();
    (0..256)
        .map(|step| {
            value(
                algorithm,
                settings,
                by_their_levels(algorithm, settings),
                a_note(),
                at_sample(step),
                0.0,
                working,
                &mut remembered,
            )
        })
        .collect()
}

/// Skipping the operators that cannot reach the output changes no sample.
///
/// This makes the saving free rather than a trade-off. Every algorithm of one connection, with each
/// operator in turn as a further carrier, is rendered twice over 256 samples: once with every
/// operator computed, and once skipping those `contributing` says cannot reach the
/// output. The two are compared bit for bit; a tolerance would hide the fault this test exists to
/// catch.
///
/// Feedback is off in these settings, which is the case the renderer skips. An operator with
/// feedback is never skipped, for the reason given where the renderer decides.
#[test]
fn skipping_an_operator_that_cannot_be_heard_changes_no_sample() {
    let shape = a_shape();
    let settings = settings_for(&shape);

    let mut checked = 0usize;
    let mut skipped_something = 0usize;
    for first_from in 1..=6u8 {
        for first_to in 1..=6u8 {
            if first_from == first_to {
                continue;
            }
            let Ok(one) = Algorithm::empty().connect(op(first_from), op(first_to)) else {
                panic!("a single connection between two different operators cannot loop");
            };
            for heard in 1..=6u8 {
                let algorithm = one.set_carrier(op(heard), true);
                let contributing = contributing(&algorithm);
                if contributing.iter().any(|working| !*working) {
                    skipped_something += 1;
                }
                assert_eq!(
                    sound_of(&algorithm, &settings, EVERY_OPERATOR),
                    sound_of(&algorithm, &settings, contributing),
                    "algorithm with {first_from} feeding {first_to} and {heard} heard sounds \
                     different when the operators that cannot reach the output are skipped"
                );
                checked += 1;
            }
        }
    }
    println!(
        "{checked} algorithms rendered both ways and compared bit for bit; {skipped_something} \
         of them had at least one operator to skip"
    );
    assert!(
        skipped_something > 100,
        "the test must actually exercise skipping, and only {skipped_something} algorithms had \
         anything to skip"
    );
}

/// Every carrier, and every operator that reaches one, is computed.
///
/// The other half of the guarantee: the test above would still pass if `contributing` reported
/// that nothing contributes and every output were silent. This one checks that the answer is
/// correct as well as safe: a carrier is always in it, and so is every operator that modulates
/// one, however long the chain.
#[test]
fn everything_that_reaches_the_output_is_worked_out() {
    assert_eq!(
        contributing(&chain_heard_at_six()),
        [true; OPERATORS],
        "every operator in a chain ending at the heard one reaches the output"
    );

    // Nothing connected and only operator 1 a carrier: the other five cannot reach the output.
    let alone = Algorithm::empty();
    assert_eq!(
        contributing(&alone),
        [true, false, false, false, false, false],
        "with nothing connected, only the heard operator reaches the output"
    );
}

/// A connection from an operator with a modulation index of zero is not a route, and the
/// operators that reach the output only through it need not be computed.
///
/// Every one of the DX7's 32 algorithms connects all six operators to a carrier, so the routing
/// alone never lets anything be skipped on an imported patch. What decides it is whether anything
/// is sent: an operator with a modulation index of exactly zero sends exactly zero, however it is
/// connected. Counted across the collection of 41 DX7 banks (1,312 patches).
#[test]
fn a_wire_that_carries_nothing_is_not_a_route() {
    let chain = chain_heard_at_six();

    // Operator 3 sends nothing. Operators 4, 5 and 6 still reach the output; 1 and 2 reach it only
    // through 3, so they do not. Operator 3 itself reaches the output only through its own
    // connection, so it does not either.
    let carries = [true, true, false, true, true, true];
    assert_eq!(
        chain.reaching(carries, [true; OPERATORS]),
        [false, false, false, true, true, true],
        "a chain broken by a wire carrying nothing still works out everything below the break"
    );

    // With every operator sending something, the answer is the routing's own, unchanged.
    assert_eq!(
        chain.reaching([true; OPERATORS], [true; OPERATORS]),
        contributing(&chain),
        "told that everything carries, this must give exactly what the wiring alone gives"
    );
}

/// A carrier at an output level of zero is not a starting point for the walk.
///
/// It adds nothing to the sum, so neither it nor any operator reaching the output only through it
/// need be computed. The divisor does not change either: `value` is given it from `Divisor::of`,
/// which reads the algorithm and the Level settings rather than this walk, and a Level of zero adds
/// nothing to it. So the output does not change.
#[test]
fn an_operator_heard_at_nothing_is_not_a_starting_point() {
    let two_carriers = Algorithm::empty()
        .set_carrier(op(1), true)
        .set_carrier(op(2), true)
        .connect(op(3), op(1))
        .expect("one connection cannot loop")
        .connect(op(4), op(2))
        .expect("a second connection to a different operator cannot loop");

    // Operator 2 is a carrier at level zero, so it and its only modulator drop out. Operator 1 is
    // a carrier at a non-zero level, so it and its modulator stay.
    let adds = [true, false, true, true, true, true];
    assert_eq!(
        two_carriers.reaching([true; OPERATORS], adds),
        [true, false, true, false, false, false],
        "a carrier at a level of nothing takes its own modulator out with it"
    );
}

/// Treating a connection that sends nothing as no route changes no sample, over every algorithm of
/// one connection with each operator in turn as a further carrier.
///
/// The same form as `skipping_an_operator_that_cannot_be_heard_changes_no_sample`, for the same
/// reason, but with the skipping coming from the settings rather than the routing: one operator in
/// turn has a modulation index of exactly zero, and the output rendered both ways is compared bit
/// for bit. A tolerance would hide the fault this test exists to catch.
#[test]
fn treating_what_carries_nothing_as_no_route_changes_no_sample() {
    let shape = a_shape();

    let mut checked = 0usize;
    let mut skipped_something = 0usize;
    for silent in 1..=6u8 {
        let mut settings = settings_for(&shape);
        settings[usize::from(silent) - 1].amount = amount(0.0);
        let carries: [bool; OPERATORS] =
            core::array::from_fn(|which| settings[which].amount.get() != 0.0);
        for from in 1..=6u8 {
            for to in 1..=6u8 {
                if from == to {
                    continue;
                }
                let Ok(one) = Algorithm::empty().connect(op(from), op(to)) else {
                    panic!("a single connection between two different operators cannot loop");
                };
                for heard in 1..=6u8 {
                    let algorithm = one.set_carrier(op(heard), true);
                    let reaching = algorithm.reaching(carries, [true; OPERATORS]);
                    let contributing = contributing(&algorithm);
                    if reaching != contributing {
                        skipped_something += 1;
                    }
                    assert_eq!(
                        sound_of(&algorithm, &settings, EVERY_OPERATOR),
                        sound_of(&algorithm, &settings, reaching),
                        "with operator {silent} modulating by nothing, the algorithm with \
                         {from} feeding {to} and {heard} heard sounds different when what carries \
                         nothing is treated as no route"
                    );
                    checked += 1;
                }
            }
        }
    }
    println!(
        "{checked} algorithms rendered both ways and compared bit for bit; {skipped_something} \
         of them skipped something the wiring alone would have worked out"
    );
    // 45 of the 1,080 exercise the tighter rule, as the test prints. The bar is set below that
    // figure, so that a change to the algorithms swept does not fail this for the wrong reason.
    assert!(
        skipped_something > 40,
        "the test must actually exercise the tighter rule, and only {skipped_something} \
         algorithms skipped anything the wiring alone would not have"
    );
}

/// The walk that keeps the modulators of an operator with feedback starts from the seeds it is
/// given, not from the carriers.
///
/// The renderer keeps every operator that modulates an operator with feedback, so that the feedback
/// state cannot advance as though its modulator were silent. `Algorithm::reaching` cannot give that
/// answer: it intersects its `adds` mask with the carriers, and an operator with feedback is often
/// not a carrier, so the answer would be empty. `Algorithm::feeding` is the walk from given seeds.
#[test]
fn what_feeds_a_loop_is_found_even_when_the_loop_is_not_heard() {
    // Operator 3 modulates operator 2, operator 2 modulates operator 1, and only operator 1 is a
    // carrier. Operator 2 is the one with feedback.
    let algorithm = Algorithm::empty()
        .connect(op(3), op(2))
        .expect("one connection cannot loop")
        .connect(op(2), op(1))
        .expect("a chain cannot loop");

    let everything_carries = [true; OPERATORS];
    let only_two_has_feedback = [false, true, false, false, false, false];

    // The wrong walk: `reaching` starts only at carriers, so a mask naming operator 2 gives back
    // nothing.
    assert_eq!(
        algorithm.reaching(everything_carries, only_two_has_feedback),
        [false; OPERATORS],
        "`reaching` starts only at carriers, so seeded with an operator that is not one it must \
         find nothing; that is why `feeding` exists"
    );

    // The right walk: starting at operator 2, operator 3 modulates it and is kept.
    assert_eq!(
        algorithm.feeding(everything_carries, only_two_has_feedback),
        [false, true, true, false, false, false],
        "an operator feeding a loop must be worked out even when nothing in the chain is heard"
    );

    // An operator that sends nothing still breaks the walk, as it does for `reaching`.
    let three_carries_nothing = [true, true, false, true, true, true];
    assert_eq!(
        algorithm.feeding(three_carries_nothing, only_two_has_feedback),
        [false, true, false, false, false, false],
        "an operator that sends nothing is not kept, however it is connected"
    );

    // The seeds are always in the answer, so an operator with feedback is always computed.
    assert_eq!(
        Algorithm::empty().feeding(everything_carries, only_two_has_feedback),
        only_two_has_feedback,
        "with nothing connected, the answer is the seeds themselves"
    );
}

/// `reaching` is `feeding` seeded with the carriers: on a chain, the two walks give the same
/// answer.
#[test]
fn reaching_is_feeding_from_what_is_heard() {
    let chain = chain_heard_at_six();
    let everything = [true; OPERATORS];
    let heard = Operator::ALL.map(|which| chain.is_carrier(which));
    assert_eq!(
        chain.reaching(everything, everything),
        chain.feeding(everything, heard),
        "the two walks must be the same walk, or the decomposition is wrong"
    );
}
