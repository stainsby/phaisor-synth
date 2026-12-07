//! The six waveforms: their numbers, and the form of each.

use super::lfo;
use crate::OutOfRange;
use crate::lfo::dx7::LEAD;
use crate::lfo::{LfoClock, LfoRate, LfoWaveform, PreparedLfo};
use crate::test_support::{largest_step, moment};

/// Each waveform's number is its place in the DX7's order, 0 to 5, and converts back to the same
/// waveform; every other number is refused.
#[test]
fn each_waveform_is_its_setting_number_and_back() {
    for (place, shape) in LfoWaveform::ALL.into_iter().enumerate() {
        let number = u8::from(shape);
        assert_eq!(
            usize::from(number),
            place,
            "the {} shape's number",
            shape.name()
        );
        assert_eq!(LfoWaveform::try_from(number), Ok(shape));
    }
    for number in 6..=u8::MAX {
        assert_eq!(
            LfoWaveform::try_from(number),
            Err(OutOfRange { value: number })
        );
    }
}

/// Every waveform stays within 0 to 1 and has the form its name says: triangle and sine smooth,
/// with one and two turning points in a cycle; each sawtooth with one discontinuity; the square
/// with two values only; sample-and-hold with one value per cycle.
#[test]
fn each_shape_is_the_shape_it_is_named_for() {
    let steps = 4096;
    for shape in LfoWaveform::ALL {
        let values: Vec<f64> = (0..steps)
            .map(|n| shape.at(f64::from(n) / f64::from(steps)))
            .collect();
        for (n, &value) in values.iter().enumerate() {
            assert!(
                (0.0..=1.0).contains(&value),
                "the {} shape reaches {value} a {n}/{steps} of the way round",
                shape.name()
            );
        }
        match shape {
            // Both rise and fall smoothly with no discontinuity. They have different numbers of
            // turning points within a cycle: the triangle starts at its trough, so the trough falls
            // on the join between cycles, outside the window; the sine starts at its midpoint, so
            // both its peak and its trough are inside.
            LfoWaveform::Triangle | LfoWaveform::Sine => {
                let turns = values
                    .windows(3)
                    .filter(|w| (w[1] - w[0]).signum() != (w[2] - w[1]).signum())
                    .count();
                let expected = if shape == LfoWaveform::Triangle { 1 } else { 2 };
                assert_eq!(
                    turns,
                    expected,
                    "the {} shape turns {turns} times within a cycle and should turn {expected}",
                    shape.name()
                );
                let largest = largest_step(&values);
                assert!(
                    largest < 0.01,
                    "the {} shape jumps by {largest} somewhere, and it should be smooth",
                    shape.name()
                );
            }
            // A sawtooth moves in one direction except at its one discontinuity.
            LfoWaveform::SawtoothDown | LfoWaveform::SawtoothUp => {
                let jumps = values
                    .windows(2)
                    .filter(|w| (w[1] - w[0]).abs() > 0.5)
                    .count();
                assert_eq!(jumps, 1, "the {} shape jumps {jumps} times", shape.name());
            }
            // The square: two values and nothing else.
            LfoWaveform::Square => {
                let distinct: Vec<f64> = {
                    let mut seen = values.clone();
                    seen.sort_by(f64::total_cmp);
                    seen.dedup();
                    seen
                };
                assert_eq!(
                    distinct,
                    vec![0.0, 1.0],
                    "the square shape has other values"
                );
            }
            // Sample-and-hold: one value for the whole cycle.
            LfoWaveform::Random => {
                let distinct = {
                    let mut seen = values.clone();
                    seen.sort_by(f64::total_cmp);
                    seen.dedup();
                    seen.len()
                };
                assert_eq!(distinct, 1, "the random shape moved within a single cycle");
            }
        }
    }
}

/// Sample-and-hold holds one value for each whole cycle, and twenty cycles give more than ten
/// distinct values.
#[test]
fn the_random_shape_holds_each_value_for_one_whole_cycle() {
    let prepared = PreparedLfo::of(&lfo(60, 0, 99, 0, 7, LfoWaveform::Random));
    let frequency = LfoRate::new(60).expect("a real rate").cycles_per_second();
    let mut held = Vec::new();
    for cycle in 0..20 {
        // A quarter, a half and three quarters of the way through each cycle give the same value.
        let base = f64::from(cycle) / frequency;
        let values: Vec<f64> = [0.25, 0.5, 0.75]
            .iter()
            .map(|part| {
                prepared
                    .state_at(
                        moment((base + part / frequency - LEAD).max(0.0)),
                        LfoClock::AT_THE_BEGINNING,
                    )
                    .value
            })
            .collect();
        assert!(
            (values[0] - values[1]).abs() < 1e-12 && (values[1] - values[2]).abs() < 1e-12,
            "cycle {cycle} did not hold one value: {values:?}"
        );
        held.push(values[0]);
    }
    let mut distinct = held.clone();
    distinct.sort_by(f64::total_cmp);
    distinct.dedup();
    assert!(
        distinct.len() > 10,
        "twenty cycles gave only {} distinct values, which is not a random shape",
        distinct.len()
    );
}
