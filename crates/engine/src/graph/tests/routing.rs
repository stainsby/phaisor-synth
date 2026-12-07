//! Routing: connections, the loops they may not close, and the order of computation.

use std::collections::HashSet;

use super::{a_shape, assert_order_is_workable, at_sample, op, settings_for, value_at};
use crate::graph::{Algorithm, FeedbackState, Operator, classic};

/// Every algorithm reachable from empty by one or two connections has a valid order of
/// computation: every operator appears exactly once, after every operator that modulates it.
#[test]
fn every_algorithm_has_a_workable_order() {
    let mut checked = 0usize;
    // Every single connection, and every ordered pair of connections, from empty: 30 single
    // connections and 870 accepted pairs. That covers every loop two connections can make and
    // every ordering question three connected operators can raise.
    for first_from in 1..=6u8 {
        for first_to in 1..=6u8 {
            if first_from == first_to {
                continue;
            }
            let Ok(one) = Algorithm::empty().connect(op(first_from), op(first_to)) else {
                panic!("a single connection between two different operators cannot loop");
            };
            assert_order_is_workable(&one);
            checked += 1;
            for second_from in 1..=6u8 {
                for second_to in 1..=6u8 {
                    if second_from == second_to {
                        continue;
                    }
                    if let Ok(two) = one.connect(op(second_from), op(second_to)) {
                        assert_order_is_workable(&two);
                        checked += 1;
                    }
                }
            }
        }
    }
    println!("{checked} algorithms checked for a workable order");
    assert!(
        checked > 800,
        "the sweep must actually cover the space, and only reached {checked} algorithms"
    );
}

/// Of all 36 connections tried on the chain 1 → 2 → 3 → 4 → 5 → 6, exactly those that would close
/// a loop are refused: the six self-connections and the fifteen backward ones.
///
/// Whether a routing has an order of computation depends only on the connections, not on any
/// signal, so connections can be enumerated and tried rather than sampled. The specification calls
/// this the strongest test in the component.
#[test]
fn no_connection_that_closes_a_loop_is_accepted() {
    // Build a chain 1 -> 2 -> 3 -> 4 -> 5 -> 6 and try every connection on it.
    let mut chain = Algorithm::empty();
    for step in 1..6u8 {
        chain = chain
            .connect(op(step), op(step + 1))
            .expect("a straight chain never loops");
    }

    let mut refused = 0usize;
    let mut accepted = 0usize;
    for from in 1..=6u8 {
        for to in 1..=6u8 {
            match chain.connect(op(from), op(to)) {
                Err(loops) => {
                    refused += 1;
                    assert_eq!(loops.from, op(from));
                    assert_eq!(loops.to, op(to));
                    // Every refusal must be a real loop: `to` already reaches `from`.
                    assert!(
                        to <= from,
                        "operator {from} feeding operator {to} was refused, but nothing in a \
                         chain 1 to 6 lets operator {to} reach operator {from}"
                    );
                }
                Ok(wider) => {
                    accepted += 1;
                    assert_order_is_workable(&wider);
                    assert!(
                        to > from,
                        "operator {from} feeding operator {to} was accepted, and it closes a loop"
                    );
                }
            }
        }
    }
    println!("{refused} connections refused, {accepted} accepted, out of 36");
    assert_eq!(refused + accepted, 36);
    // Every operator modulating itself, and every backward connection in the chain.
    assert_eq!(
        refused, 21,
        "the six self-connections and fifteen backwards ones must be refused"
    );
}

/// Every connection tried from every algorithm of up to five connections, which takes in the
/// thirty-two DX7 algorithms: each is refused exactly when it would close a loop, judged here by a
/// transitive closure of the connections rather than by the code under test, and each one accepted
/// leaves a workable order. `no_connection_that_closes_a_loop_is_accepted` starts from one chain
/// only.
///
/// Five connections, because no DX7 algorithm has more and the count of algorithms grows fast
/// beyond it; the algorithms reached are counted so that a walk that stopped early fails.
#[test]
fn from_every_algorithm_of_up_to_five_connections_no_loop_is_accepted() {
    /// The connections as bits, `from` × 6 + `to`, counting from nought.
    fn mask_of(algorithm: &Algorithm) -> u64 {
        let mut mask = 0;
        for from in 1..=6u8 {
            for to in 1..=6u8 {
                if algorithm.modulates(op(from), op(to)) {
                    mask |= 1 << (usize::from(from - 1) * 6 + usize::from(to - 1));
                }
            }
        }
        mask
    }
    /// Whether `from` reaches `to` through the connections in `mask`, by closing the relation
    /// under composition until it stops growing.
    fn reaches(mask: u64, from: u8, to: u8) -> bool {
        let mut closed = mask;
        loop {
            let mut grown = closed;
            for a in 0..6 {
                for b in 0..6 {
                    if closed & (1 << (a * 6 + b)) != 0 {
                        for c in 0..6 {
                            if closed & (1 << (b * 6 + c)) != 0 {
                                grown |= 1 << (a * 6 + c);
                            }
                        }
                    }
                }
            }
            if grown == closed {
                break;
            }
            closed = grown;
        }
        closed & (1 << (usize::from(from - 1) * 6 + usize::from(to - 1))) != 0
    }

    let mut seen: HashSet<u64> = HashSet::new();
    let mut layer = vec![Algorithm::empty()];
    seen.insert(0);
    let mut tried = 0usize;
    for _ in 0..=5 {
        let mut next = Vec::new();
        for algorithm in &layer {
            let mask = mask_of(algorithm);
            for from in 1..=6u8 {
                for to in 1..=6u8 {
                    tried += 1;
                    let loops = from == to || reaches(mask, to, from);
                    match algorithm.connect(op(from), op(to)) {
                        Err(_) => assert!(
                            loops,
                            "{from} into {to} was refused from {mask:#b}, and closes no loop"
                        ),
                        Ok(wider) => {
                            assert!(!loops, "{from} into {to} was accepted from {mask:#b}");
                            assert_order_is_workable(&wider);
                            let bigger = mask_of(&wider);
                            if seen.insert(bigger) {
                                next.push(wider);
                            }
                        }
                    }
                }
            }
        }
        layer = next;
    }
    println!(
        "{} algorithms of up to six connections reached, {tried} connections tried",
        seen.len()
    );
    for which in 1..=32u8 {
        let algorithm = classic(which).expect("thirty-two exist");
        assert!(
            seen.contains(&mask_of(&algorithm)),
            "DX7 algorithm {which} was not among those tried"
        );
    }
}

/// Removing a connection restores the output, bit for bit, and the algorithm, to what they were
/// before it was made.
///
/// Compared bit for bit, because a routing change that cannot be undone exactly is a fault only an
/// exact comparison finds.
#[test]
fn undoing_a_connection_restores_the_sound() {
    let shape = a_shape();
    let settings = settings_for(&shape);
    let before = Algorithm::empty().set_carrier(op(2), true);

    let sound_of = |algorithm: &Algorithm| -> Vec<f64> {
        // A fresh feedback state per render: a note starts from a defined state, so two renders
        // of the same algorithm are comparable.
        let mut remembered = FeedbackState::new();
        (0..256)
            .map(|step| value_at(algorithm, &settings, at_sample(step), &mut remembered))
            .collect()
    };

    let original = sound_of(&before);
    let connected = before
        .connect(op(3), op(1))
        .expect("operator 3 feeding operator 1 cannot loop in an empty algorithm");
    let disturbed = sound_of(&connected);
    let after = connected.disconnect(op(3), op(1));
    let restored = sound_of(&after);

    assert_ne!(
        original, disturbed,
        "making a connection must change the sound, or the test proves nothing"
    );
    assert_eq!(
        original, restored,
        "undoing a connection must restore the sound bit for bit"
    );
    assert_eq!(
        before, after,
        "undoing a connection must restore the algorithm itself"
    );
}

/// An operator number outside 1 to 6 cannot be built, and each of 1 to 6 reads back as itself.
#[test]
fn an_operator_outside_one_to_six_cannot_be_built() {
    assert!(Operator::new(0).is_none());
    assert!(Operator::new(7).is_none());
    assert!(Operator::new(255).is_none());
    for which in 1..=6u8 {
        assert_eq!(Operator::new(which).map(Operator::get), Some(which));
    }
}

/// The refusal names both operators involved and says that the connection would make a loop.
#[test]
fn a_refusal_names_both_operators() {
    let chain = Algorithm::empty()
        .connect(op(1), op(2))
        .expect("one connection cannot loop");
    let refused = chain
        .connect(op(2), op(1))
        .expect_err("operator 2 feeding operator 1 closes a loop");
    let said = refused.to_string();
    println!("the refusal a sound designer would see: {said}");
    assert!(said.contains('1') && said.contains('2'));
    assert!(
        said.contains("would make a loop"),
        "the refusal must say why, and said instead: {said}"
    );
}

/// `Algorithm` and `Operator` are `Copy`, so nothing in an algorithm can grow: a `Copy` type owns
/// no memory elsewhere, and replacing an array with a growable collection would stop this
/// compiling. That evaluating an algorithm allocates nothing is asserted by counting allocations,
/// in `crates/engine/tests/producing_samples_asks_for_no_memory.rs`, which renders every DX7
/// algorithm.
#[test]
fn an_algorithm_is_a_fixed_size_copy_value() {
    fn only_values_owning_nothing_elsewhere_can_be_copied<T: Copy>() {}
    only_values_owning_nothing_elsewhere_can_be_copied::<Algorithm>();
    only_values_owning_nothing_elsewhere_can_be_copied::<Operator>();

    // And an algorithm held as that value evaluates.
    let shape = a_shape();
    let settings = settings_for(&shape);
    let algorithm = Algorithm::empty()
        .connect(op(2), op(1))
        .expect("one connection cannot loop");
    let mut remembered = FeedbackState::new();
    for step in 0..256 {
        core::hint::black_box(value_at(
            &algorithm,
            &settings,
            at_sample(step),
            &mut remembered,
        ));
    }
}
