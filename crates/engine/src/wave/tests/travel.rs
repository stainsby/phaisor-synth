//! The controls' travel: the smallest step a control can express, and the even layouts of
//! `CAP.ENGINE.WAVE.TRAVEL`.

use super::{KNOT_EVEN_BOUND, STEPS_A_CONTROL_NEEDS, Seeded, make, phase};
use crate::test_support::{count_to_f64, unit};
use crate::wave::travel::with;
use crate::wave::{
    Control, DEPARTURE_REACH, FromSine, KNOT_REACH, Travel, controls_from_sine, distance, prepare,
};

/// The four raw controls, in the order of [`crate::wave::Controls`]' fields.
const RAW_CONTROLS: [Control; 4] = [
    Control::Interior,
    Control::FirstShape,
    Control::SecondShape,
    Control::ThirdShape,
];

/// Moving any control by `STEPS_A_CONTROL_NEEDS` ulps changes the waveform, in its distance and in
/// its samples.
///
/// Criterion 4 of story `ST.WAVEFORM.03` asks that settings one part in a thousand of a control's
/// travel apart give different tones; this asserts a resolution about twelve orders of magnitude
/// finer. A test comparing random, far-apart pairs would say nothing about the smallest step.
///
/// Across three settings and all four controls, eleven of the twelve cases respond to a single
/// ulp. One does not: the first shape control at 0.1 needs four ulps before the waveform changes,
/// a relative move of 8.9e-16 rather than 2.2e-16. The test asserts four ulps rather than one, as
/// measured.
#[test]
fn the_smallest_change_a_control_can_express_changes_the_sound() {
    let bases = [
        make(0.5, 0.5, 0.5, 0.5),
        make(0.25, 0.1, 0.9, 0.4),
        make(0.75, 0.8, 0.2, 0.6),
    ];

    let mut worst_steps = 0_u64;
    for base in bases {
        for control in 0..4 {
            let original = [
                base.interior.get(),
                base.shape[0].get(),
                base.shape[1].get(),
                base.shape[2].get(),
            ];
            let mut moved = original;
            moved[control] =
                f64::from_bits(f64::to_bits(original[control]) + STEPS_A_CONTROL_NEEDS);
            let nudged = make(moved[0], moved[1], moved[2], moved[3]);

            let apart = distance(base, nudged);
            assert!(
                apart > 0.0,
                "moving control {control} from {} by {STEPS_A_CONTROL_NEEDS} steps of the \
                 arithmetic left the waveform unchanged",
                original[control]
            );

            // The change shows in the samples themselves, not only in the distance measure;
            // otherwise this would test the measure rather than the waveform.
            let before = prepare(base);
            let after = prepare(nudged);
            let differs = (0..512).any(|step| {
                let at = phase(f64::from(step) / 512.0);
                before.evaluate(at).to_bits() != after.evaluate(at).to_bits()
            });
            assert!(
                differs,
                "moving control {control} changed the distance but not one of 512 samples"
            );

            // How few ulps this control needed, so that the tabled figure stays accurate as the
            // layer changes.
            let mut needed = 1_u64;
            while needed < STEPS_A_CONTROL_NEEDS {
                let mut smaller = original;
                smaller[control] = f64::from_bits(f64::to_bits(original[control]) + needed);
                if distance(base, make(smaller[0], smaller[1], smaller[2], smaller[3])) > 0.0 {
                    break;
                }
                needed += 1;
            }
            worst_steps = worst_steps.max(needed);
        }
    }
    println!("worst case: a control needed {worst_steps} step(s) of the arithmetic to respond");
    assert!(
        worst_steps <= STEPS_A_CONTROL_NEEDS,
        "some control needed more than the {STEPS_A_CONTROL_NEEDS} steps recorded in the \
         tolerance table; the table is now wrong"
    );
}

/// With the even-travel layout, a step of each raw control changes the waveform by about the same
/// amount anywhere on its travel: the largest step is less than 1.5 times the smallest, and no
/// worse than without the layout.
///
/// Without it, a step of the interior control changes the waveform 2.9 times as much at the top of
/// its travel as in the middle, and a step of the first shape control 6.3 times as much at its
/// ends; the other two are even.
///
/// The bar is stated at the size of a real movement, a fortieth of the travel, for a reason. The
/// path a control takes through the waveforms is curved, so the straight-line distance between two
/// settings is shorter than the distance travelled between them, and the two differ more the larger
/// the step; equalising one cannot equalise the other exactly. A fortieth of a control's travel is
/// about one small adjustment by hand, which is what the story means by "moved by a small fixed
/// amount".
#[test]
fn an_even_travel_changes_the_sound_by_the_same_amount_everywhere() {
    let base = make(0.05, 0.9, 0.1, 0.6);

    for which in RAW_CONTROLS {
        let travel = Travel::through(which, base);
        let steps = 40;
        let mut sizes = Vec::new();
        for step in 0..steps {
            let from = travel.value_at(f64::from(step) / f64::from(steps));
            let to = travel.value_at(f64::from(step + 1) / f64::from(steps));
            sizes.push(distance(with(base, which, from), with(base, which, to)));
        }
        let smallest = sizes.iter().copied().fold(f64::INFINITY, f64::min);
        let largest = sizes.iter().copied().fold(0.0_f64, f64::max);
        let ratio = largest / smallest;

        // The same without the layout, for the same controls and step size, so that the
        // improvement is shown rather than claimed.
        let mut raw_sizes = Vec::new();
        for step in 0..steps {
            let from = f64::from(step) / f64::from(steps);
            let to = f64::from(step + 1) / f64::from(steps);
            raw_sizes.push(distance(with(base, which, from), with(base, which, to)));
        }
        let raw_ratio = raw_sizes.iter().copied().fold(0.0_f64, f64::max)
            / raw_sizes.iter().copied().fold(f64::INFINITY, f64::min);

        println!("control {which:?}: {raw_ratio:.2} times uneven before, {ratio:.2} times after");
        assert!(
            ratio < 1.5,
            "control {which:?} still changes the sound {ratio:.2} times as much in one place as \
             another"
        );
        assert!(
            ratio <= raw_ratio + 1e-9,
            "laying control {which:?} out evenly made it worse, not better: {raw_ratio:.2} before \
             and {ratio:.2} after"
        );
    }
}

/// At both ends of an even travel, a step changes the waveform by within a factor of 1.5 of a step
/// in the middle.
#[test]
fn the_ends_of_an_even_travel_are_not_wasted() {
    let base = make(0.05, 0.9, 0.1, 0.6);
    let nudge = 1.0 / 40.0;

    for which in RAW_CONTROLS {
        let travel = Travel::through(which, base);
        let step_at = |along: f64| {
            let from = travel.value_at(along);
            let to = travel.value_at(along + nudge);
            distance(with(base, which, from), with(base, which, to))
        };
        let bottom = step_at(0.0);
        let middle = step_at(0.5);
        let top = step_at(1.0 - nudge);
        let worst = (bottom / middle)
            .max(middle / bottom)
            .max(top / middle)
            .max(middle / top);
        // The same bar for the same reason as the test above: the path curves, so equal distance
        // travelled does not give exactly equal straight-line change at a step this size. Without
        // the layout the interior control changes the waveform 2.8 times as much at its top as in
        // its middle, and the first shape control 6.3 times as much at its ends.
        println!("control {which:?}: the worst end is {worst:.2} times the middle");
        assert!(
            worst < 1.5,
            "control {which:?} is worth {worst:.2} times as much at one end as in the middle; the \
             ends are wasted travel"
        );
    }
}

/// An even travel still reaches both ends of the control, and handle positions beyond the ends are
/// clamped to them.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a handle beyond an end gives exactly the end's value"
)]
fn an_even_travel_still_covers_the_whole_range() {
    let base = make(0.05, 0.9, 0.1, 0.6);
    for which in RAW_CONTROLS {
        let travel = Travel::through(which, base);
        assert!(
            travel.value_at(0.0).abs() < 1e-9,
            "control {which:?} does not reach its bottom"
        );
        assert!(
            (travel.value_at(1.0) - 1.0).abs() < 1e-9,
            "control {which:?} does not reach its top"
        );
        // Handle positions beyond the ends are clamped to the ends.
        assert_eq!(travel.value_at(-5.0), travel.value_at(0.0));
        assert_eq!(travel.value_at(5.0), travel.value_at(1.0));
    }
}

/// The Knot's layout is even along the path a player dragging it travels, at five departures and
/// three step sizes: within `KNOT_EVEN_BOUND`, and more even than with no layout.
///
/// This is the guarantee `CAP.ENGINE.WAVE.TRAVEL` states, measured on the mapping the interface
/// uses for the Knot. `an_even_travel_changes_the_sound_by_the_same_amount_everywhere` measures it
/// on `Travel::through`, which sweeps one control with the other three held at fixed raw values.
/// That is the right question for a raw shape control and the wrong one for the Knot: the three
/// shape controls on screen are measured from the sine, and which sine that is depends on the Knot,
/// so the raw values beneath them change at every step of a Knot drag.
#[test]
fn the_knots_own_layout_is_even_along_the_path_a_person_travels() {
    // Four directions away from the sine, and one at it. A layout even only near the opening tone
    // would pass a test that stayed there.
    let directions = [
        (0.0, 0.5, 0.5),
        (0.1, 0.5, 0.5),
        (0.4, 0.8, 0.3),
        (0.7, 0.2, 0.6),
        (0.9, 0.4, 0.7),
    ];

    for (departure, bearing, tilt) in directions {
        let from = FromSine {
            departure: unit(departure),
            bearing: unit(bearing),
            tilt: unit(tilt),
        };
        let travel = Travel::along_the_knot(from);
        let along = |value: f64| controls_from_sine(unit(value.clamp(0.0, 1.0)), from);

        // Read at three step sizes, not one. A fortieth of the travel is about one small
        // adjustment by hand, which is what the story means; the two finer readings are there
        // because a mapping can be even at the size it was built for and uneven at another, and a
        // single step size would not show it.
        for steps in [40_usize, 128, 512] {
            let mut sizes = Vec::new();
            let mut raw_sizes = Vec::new();
            for step in 0..steps {
                let here = count_to_f64(step) / count_to_f64(steps);
                let next = count_to_f64(step + 1) / count_to_f64(steps);
                sizes.push(distance(
                    along(travel.value_at(here)),
                    along(travel.value_at(next)),
                ));
                raw_sizes.push(distance(along(here), along(next)));
            }
            let (after, before) = (spread(&sizes), spread(&raw_sizes));

            println!(
                "departure {departure:.2} at {steps} steps: {before:.3} times uneven before, \
                 {after:.3} after"
            );
            assert!(
                after < KNOT_EVEN_BOUND,
                "at departure {departure:.2}, read at {steps} steps, the Knot still changes the \
                 sound {after:.3} times as much in one place as another"
            );
            assert!(
                after < before,
                "at departure {departure:.2}, read at {steps} steps, laying the Knot out made it \
                 no better: {before:.3} before and {after:.3} after"
            );
        }
    }
}

/// The largest of a run of step sizes over the smallest.
fn spread(values: &[f64]) -> f64 {
    values.iter().copied().fold(0.0_f64, f64::max)
        / values.iter().copied().fold(f64::INFINITY, f64::min)
}

/// Test 32: the Knot's narrowed travel runs from the start of the cycle exactly to its middle,
/// never turns back, maps back from value to handle position to within 1e-9, and is laid out
/// evenly: a small movement of the handle changes the sound by about the same amount wherever it
/// stands, within the bar `the_knots_own_layout_is_even_along_the_path_a_person_travels` sets for
/// the whole Knot, and more evenly than with no layout.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the narrowed travel starts at exactly zero, and ends at exactly the middle"
)]
fn the_narrowed_knot_ends_at_the_middle_of_the_cycle() {
    let mut rng = Seeded::new(4_210_006);
    let mut worst_round_trip = 0.0_f64;
    for _ in 0..6 {
        let from = FromSine {
            departure: unit(rng.unit() * DEPARTURE_REACH),
            bearing: unit(rng.unit()),
            tilt: unit(rng.unit()),
        };
        let travel = Travel::along_the_narrowed_knot(from);
        assert_eq!(travel.value_at(0.0), 0.0);
        assert_eq!(travel.value_at(1.0).to_bits(), KNOT_REACH.to_bits());
        let mut last = -1.0;
        for step in 0..=100 {
            let along = f64::from(step) / 100.0;
            let value = travel.value_at(along);
            assert!(
                value >= last && value <= KNOT_REACH,
                "the travel turned back at {along}"
            );
            last = value;
            worst_round_trip = worst_round_trip.max((travel.along_for(value) - along).abs());
        }
    }
    println!("the narrowed Knot's handle came back to within {worst_round_trip:.3e}");
    assert!(worst_round_trip < 1e-9);

    // The layout, read as the whole Knot's is: along the path a person travels, at three step
    // sizes, in directions across the narrowed Departure's reach.
    for (departure, bearing, tilt) in [
        (0.0, 0.5, 0.5),
        (0.1, 0.5, 0.5),
        (0.3, 0.8, 0.3),
        (0.45, 0.2, 0.6),
    ] {
        let from = FromSine {
            departure: unit(departure),
            bearing: unit(bearing),
            tilt: unit(tilt),
        };
        let travel = Travel::along_the_narrowed_knot(from);
        let along = |value: f64| controls_from_sine(unit(value.clamp(0.0, 1.0)), from);
        for steps in [40_usize, 128, 512] {
            let mut sizes = Vec::new();
            let mut raw_sizes = Vec::new();
            for step in 0..steps {
                let here = count_to_f64(step) / count_to_f64(steps);
                let next = count_to_f64(step + 1) / count_to_f64(steps);
                sizes.push(distance(
                    along(travel.value_at(here)),
                    along(travel.value_at(next)),
                ));
                raw_sizes.push(distance(along(here * KNOT_REACH), along(next * KNOT_REACH)));
            }
            let (after, before) = (spread(&sizes), spread(&raw_sizes));
            println!(
                "narrowed, departure {departure:.2} at {steps} steps: {before:.3} times uneven \
                 before, {after:.3} after"
            );
            assert!(
                after < KNOT_EVEN_BOUND,
                "at departure {departure:.2}, read at {steps} steps, the narrowed Knot changes \
                 the sound {after:.3} times as much in one place as another"
            );
            assert!(
                after < before,
                "at departure {departure:.2}, read at {steps} steps, laying the narrowed Knot out \
                 made it no better: {before:.3} before and {after:.3} after"
            );
        }
    }
}
