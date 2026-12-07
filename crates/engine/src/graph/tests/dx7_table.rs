//! The 32 DX7 algorithms, as transcribed into the table.

use super::{assert_order_is_workable, op};
use crate::graph::{Operator, classic, classic_detail};

/// Operators as their numbers, for comparing with a table written in numbers.
fn numbers(operators: &[Operator]) -> Vec<u8> {
    operators.iter().map(|which| which.get()).collect()
}

/// All 32 DX7 algorithms have a valid order of computation, keep every connection in their table,
/// and have exactly the carriers their table lists.
///
/// The 32 are transcribed from a diagram, and `classic` drops a connection that would close a loop
/// rather than refusing it, so a transcription error that closed a loop would otherwise pass
/// unnoticed. This test catches it.
#[test]
fn every_classic_algorithm_can_be_worked_out() {
    for which in 1..=32u8 {
        let algorithm = classic(which).expect("algorithms one to thirty-two exist");
        assert_order_is_workable(&algorithm);

        // Every connection in the table is present in the algorithm built from it. A connection
        // dropped for closing a loop would show here.
        let detail = classic_detail(which).expect("the same range exists both ways");
        for &(from, to) in detail.connections() {
            assert!(
                algorithm.modulates(from, to),
                "algorithm {which} lost the connection {from} to {to}, which means the table \
                 contains a loop and it was dropped rather than refused"
            );
        }
        for &carrier in detail.carriers() {
            assert!(
                algorithm.is_carrier(carrier),
                "algorithm {which} does not hear operator {carrier}, which its table says is \
                 heard"
            );
        }
        // No operator is a carrier that the table does not list as one.
        for candidate in 1..=6u8 {
            let should_hear = detail.carriers().contains(&op(candidate));
            assert_eq!(
                algorithm.is_carrier(op(candidate)),
                should_hear,
                "algorithm {which} disagrees with its table about whether operator {candidate} \
                 is heard"
            );
        }
    }
}

/// The 32 DX7 algorithms have the properties that can be checked without the diagram they were
/// transcribed from.
///
/// It cannot re-read the diagram, so it cannot prove a routing was transcribed correctly. It checks
/// the table against what is true of the DX7's 32 and would be broken by a plausible slip: every
/// algorithm has a carrier; every connection joins two different operators that exist, and no
/// modulator is also a carrier; the operator the feedback is tapped from and the operator it
/// returns into exist, and the second is not modulated by any other operator; algorithms 1 and 32
/// have their well-known forms; exactly algorithms 4 and 6 have a feedback loop through more
/// than one operator; and every one of the six operators takes part, heard or modulating another,
/// as on every DX7 algorithm.
#[test]
fn the_classic_algorithms_match_the_reference() {
    for which in 1..=32u8 {
        let detail = classic_detail(which).expect("thirty-two exist");
        assert!(
            !detail.carriers().is_empty(),
            "algorithm {which} hears nothing, so it would be silent"
        );
        for operator in Operator::ALL {
            assert!(
                detail.carriers().contains(&operator)
                    || detail
                        .connections()
                        .iter()
                        .any(|&(from, _)| from == operator),
                "algorithm {which} leaves operator {operator} neither heard nor modulating \
                 anything, which no DX7 algorithm does"
            );
        }
        assert!(
            (1..=6).contains(&detail.feedback().get()),
            "algorithm {which} records feedback on operator {}, which does not exist",
            detail.feedback()
        );
        for &(from, to) in detail.connections() {
            assert!((1..=6).contains(&from.get()) && (1..=6).contains(&to.get()));
            assert_ne!(
                from, to,
                "algorithm {which} has operator {from} feeding itself, which is feedback and \
                 belongs in the feedback field, not in the connections"
            );
            assert!(
                !detail.carriers().contains(&from),
                "algorithm {which} has operator {from} both feeding operator {to} and being \
                 heard. That is possible on the real instrument but appears nowhere in the \
                 thirty-two, so it is far more likely a transcription slip"
            );
        }
    }
    // Algorithm 32 is the well-known all-carriers algorithm, and the easiest to check by eye
    // against the diagram.
    let last = classic_detail(32).expect("thirty-two exist");
    assert!(last.connections().is_empty());
    assert_eq!(numbers(last.carriers()), [1, 2, 3, 4, 5, 6]);
    // Algorithm 1 is the well-known four-operator stack beside a pair.
    let first = classic_detail(1).expect("thirty-two exist");
    assert_eq!(numbers(first.carriers()), [1, 3]);
    assert_eq!(first.feedback().get(), 6);

    // The operator a feedback loop returns into is never modulated by another operator. The DX7
    // applies feedback only to an operator with no other modulation input, and every entry in the
    // table satisfies this.
    //
    // Algorithms 4 and 6 have a loop through three and two operators. The table records both the
    // operator each loop is tapped from and the operator it returns into, so the property holds
    // for all 32 without exception.
    for which in 1..=32u8 {
        let detail = classic_detail(which).expect("thirty-two exist");
        let modulated: Vec<Operator> = detail.connections().iter().map(|&(_, to)| to).collect();
        assert!(
            !modulated.contains(&detail.feedback_into()),
            "algorithm {which} returns its feedback into operator {}, which operator {} already \
             modulates. A loop cannot arrive where something else is already arriving",
            detail.feedback_into(),
            detail
                .connections()
                .iter()
                .find(|&&(_, to)| to == detail.feedback_into())
                .map_or(0, |&(from, _)| from.get())
        );
        assert!(
            (1..=6).contains(&detail.feedback_into().get()),
            "algorithm {which} returns its feedback into operator {}, which does not exist",
            detail.feedback_into()
        );
    }
    // Exactly two of the 32, algorithms 4 and 6, have a feedback loop through more than one
    // operator. Pinned so that adding a third, or losing one, is deliberate.
    let long: Vec<u8> = (1..=32u8)
        .filter(|&which| {
            let detail = classic_detail(which).expect("thirty-two exist");
            detail.feedback() != detail.feedback_into()
        })
        .collect();
    assert_eq!(
        long,
        vec![4, 6],
        "the long loops are algorithms 4 and 6 and no others"
    );
}

/// No two of the 32 DX7 algorithms are identical, routing and feedback operator together.
///
/// Some pairs share a routing and differ only in which operator has feedback. The algorithm picker
/// applies the feedback placement, so those pairs differ in sound. The test counts the shared
/// routings and prints the number, as a measure of how much of the set's character lies in the
/// feedback path.
#[test]
fn the_classic_algorithms_are_all_different() {
    let mut seen_with_feedback = Vec::new();
    let mut seen_without = Vec::new();
    let mut collapsed = 0;
    for which in 1..=32u8 {
        let detail = classic_detail(which).expect("thirty-two exist");
        let mut connections = detail.connections().to_vec();
        connections.sort_unstable();
        let routing = (connections, detail.carriers().to_vec());
        let with_feedback = (routing.clone(), detail.feedback());

        assert!(
            !seen_with_feedback.contains(&with_feedback),
            "algorithm {which} is identical to an earlier one, feedback and all, which means \
             the table was transcribed wrongly"
        );
        seen_with_feedback.push(with_feedback);

        if seen_without.contains(&routing) {
            collapsed += 1;
        } else {
            seen_without.push(routing);
        }
    }
    println!(
        "{collapsed} of the thirty-two share a routing with an earlier one and differ only in \
         where feedback sits"
    );
    assert_eq!(
        seen_without.len() + collapsed,
        32,
        "every algorithm must be accounted for"
    );
}
