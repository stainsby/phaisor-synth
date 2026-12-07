//! The two switches and the narrowed dials: Invert and Reverse (tests 26 and 27), folding onto the
//! narrowed dials (tests 28 and 29), the modulator sounds the switches reach (test 30), and morph
//! and distance with switches (test 31).

use super::{
    ARRANGEMENTS, FOLD_CARRIER_BOUND, FOLD_MODULATOR_BOUND, MEAN_BOUND, MEAN_SQUARE_BOUND,
    REVERSE_BOUND, SWITCHES, Seeded, carriers, harmonics, modulated, phase, redundancy, worst_gap,
    worst_sample_gap,
};
use crate::test_support::unit;
use crate::wave::{
    Controls, DEPARTURE_REACH, FromSine, KNOT_REACH, Orientation, Travel, Waveform,
    controls_from_sine, distance, distance_oriented, fold, fold_oriented, is_on_the_narrowed_dials,
    morph, morph_oriented, prepare, prepare_oriented, sine_of, unfold,
};

/// Test 26: the Invert switch inverts the waveform exactly, sample for sample, negates its mean,
/// keeps its mean square, and is its own inverse. It costs nothing per sample, because it returns
/// an ordinary prepared shape.
#[test]
#[expect(clippy::float_cmp, reason = "inversion is exact, value for value")]
fn the_invert_switch_turns_the_waveform_upside_down_exactly() {
    let mut rng = Seeded::new(4_210_001);
    let mut compared = 0_u64;
    for _ in 0..500 {
        let shape = prepare(rng.controls());
        let upside_down = shape.inverted();
        for step in 0..1024 {
            let at = phase(f64::from(step) / 1024.0);
            // Equal as numbers, which is exact equality. The bits differ only at the start of the
            // cycle, where the waveform is pinned at 0.0 and stays 0.0 rather than becoming -0.0;
            // the two are the same sample.
            let (there, negated) = (upside_down.evaluate(at), -shape.evaluate(at));
            assert!(
                there == negated,
                "the inverted shape is not the original negated, exactly, at {at:?}: {there} \
                 against {negated}"
            );
            compared += 1;
        }
        let (was, now) = (shape.measure(), upside_down.measure());
        assert!(now.mean == -was.mean, "{} against {}", now.mean, -was.mean);
        assert_eq!(now.mean_square, was.mean_square);
        assert_eq!(
            upside_down.inverted(),
            shape,
            "inverting twice is not the original"
        );
    }
    println!("{compared} samples compared: every one the original negated, exactly");
}

/// Test 27: the Reverse switch reads the cycle backwards, to within rounding, keeps the layer's
/// guarantees, and reversed twice returns the original.
///
/// To within rounding and not to the bit, because the reversed waveform is built once as a shape
/// of its own, with its join at one minus the original's, so that it costs nothing per sample;
/// that one subtraction is rounded. Reflecting the phase at every sample instead would be exact
/// and would cost a subtraction and a branch per sample for every operator.
#[test]
fn the_reverse_switch_reads_the_cycle_backwards() {
    let mut rng = Seeded::new(4_210_002);
    let (mut worst, mut worst_mean, mut worst_square, mut worst_twice) =
        (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
    for _ in 0..500 {
        let shape = prepare(rng.controls());
        let backwards = shape.reversed();
        for step in 0..1024 {
            let at = (f64::from(step) + 0.5) / 1024.0;
            let there = backwards.evaluate(phase(at));
            let back = shape.evaluate(phase(1.0 - at));
            worst = worst.max((there - back).abs());
        }
        let measured = backwards.measure();
        worst_mean = worst_mean.max(measured.mean.abs());
        worst_square = worst_square.max((measured.mean_square - 1.0).abs());
        worst_twice = worst_twice.max(worst_sample_gap(&backwards.reversed(), &shape));
    }
    println!(
        "reversed against the cycle read backwards: {worst:.3e}; its mean {worst_mean:.3e}; its \
         mean square off one by {worst_square:.3e}; reversed twice against the original \
         {worst_twice:.3e}"
    );
    assert!(
        worst <= REVERSE_BOUND,
        "reversed is {worst} from the cycle read backwards"
    );
    assert!(
        worst_mean <= MEAN_BOUND,
        "a reversed shape's mean is {worst_mean}"
    );
    assert!(
        worst_square <= MEAN_SQUARE_BOUND,
        "a reversed shape's mean square is {worst_square} from one"
    );
    assert!(
        worst_twice <= REVERSE_BOUND,
        "reversed twice is {worst_twice} from the original"
    );
}

/// Test 28: each of 2,000 settings across the whole travel of the four controls folds onto the
/// narrowed dials, with switches, and plays the same: heard alone, as a modulator, and as a
/// carrier.
///
/// This is what lets every saved patch be shown on the narrowed dials. A setting already on them
/// folds to itself, bit for bit, with both switches off, so the dials never change a setting they
/// made.
#[test]
fn every_setting_folds_onto_the_narrowed_dials_and_plays_the_same() {
    let mut rng = Seeded::new(4_210_003);
    let mut by_switches = [0_usize; 4];
    let (mut worst_alone, mut worst_unfolded, mut worst_composed) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut untouched = 0;
    let mut settings = Vec::new();
    for _ in 0..2000 {
        let controls = rng.controls();
        let (folded, switches) = fold(controls);
        assert!(
            is_on_the_narrowed_dials(folded),
            "{controls:?} folded to {folded:?}, which is not on the narrowed dials"
        );
        let index = SWITCHES
            .iter()
            .position(|known| *known == switches)
            .expect("one of the four");
        by_switches[index] += 1;
        let original = prepare(controls);
        let played = prepare_oriented(folded, switches);
        worst_alone = worst_alone.max(worst_sample_gap(&original, &played));
        worst_unfolded = worst_unfolded.max(worst_sample_gap(
            &original,
            &prepare(unfold(folded, switches)),
        ));

        // Folding a setting that already carries switches adds to them.
        let carried = SWITCHES[(index + 1) % 4];
        let (refolded, together) = fold_oriented(controls, carried);
        worst_composed = worst_composed.max(worst_sample_gap(
            &original.oriented(carried),
            &prepare_oriented(refolded, together),
        ));

        if is_on_the_narrowed_dials(controls) {
            assert_untouched(controls, folded, switches);
            untouched += 1;
        }
        if settings.len() < 60 {
            settings.push((original, played));
        }
    }
    let (worst_modulator, worst_carrier) = worst_in_a_modulated_note(&settings);

    println!(
        "2000 settings over the whole travel: {} needed no switch, {} Invert, {} Reverse, {} both; \
         {untouched} already on the narrowed dials came back to the bit",
        by_switches[0], by_switches[1], by_switches[2], by_switches[3]
    );
    println!(
        "folded and played with its switches, against the original: heard alone {worst_alone:.3e}; \
         unfolded again {worst_unfolded:.3e}; folded over switches it already carried \
         {worst_composed:.3e}"
    );
    println!(
        "in a modulated note over 60 settings, three arrangements and two partners: as the \
         modulator {worst_modulator:.3e}, as the carrier {worst_carrier:.3e}"
    );
    assert!(
        by_switches.iter().all(|count| *count > 0),
        "a switch setting was never needed"
    );
    assert!(
        worst_alone <= FOLD_CARRIER_BOUND,
        "heard alone the fold moved a sample by {worst_alone}"
    );
    assert!(
        worst_unfolded <= FOLD_CARRIER_BOUND,
        "unfolding moved a sample by {worst_unfolded}"
    );
    assert!(
        worst_composed <= FOLD_CARRIER_BOUND,
        "folding over switches moved a sample by {worst_composed}"
    );
    assert!(
        worst_modulator <= FOLD_MODULATOR_BOUND,
        "as a modulator the fold moved a sample of the note by {worst_modulator}"
    );
    assert!(
        worst_carrier <= FOLD_MODULATOR_BOUND,
        "as a carrier the fold moved a sample of the note by {worst_carrier}"
    );
}

/// A setting already on the narrowed dials folds to itself, to the bit, with both switches off.
fn assert_untouched(controls: Controls, folded: Controls, switches: Orientation) {
    assert_eq!(switches, Orientation::AS_IS);
    assert_eq!(
        folded.interior.get().to_bits(),
        controls.interior.get().to_bits()
    );
    for (a, b) in folded.shape.iter().zip(controls.shape.iter()) {
        assert_eq!(a.get().to_bits(), b.get().to_bits());
    }
}

/// The largest difference a fold makes to the samples of a modulated note, in the arrangements of
/// test 17 and against both of its carriers as partners: as the modulator, and as the carrier.
///
/// Each pair is a setting as it was and as it plays folded, with its switches.
fn worst_in_a_modulated_note(settings: &[(Waveform, Waveform)]) -> (f64, f64) {
    let partners = carriers();
    let (mut worst_modulator, mut worst_carrier) = (0.0_f64, 0.0_f64);
    for (original, played) in settings {
        for (_, other) in &partners {
            for (ratio, depth) in ARRANGEMENTS {
                worst_modulator = worst_modulator.max(worst_gap(
                    &modulated(other, original, ratio, depth),
                    &modulated(other, played, ratio, depth),
                ));
                worst_carrier = worst_carrier.max(worst_gap(
                    &modulated(original, other, ratio, depth),
                    &modulated(played, other, ratio, depth),
                ));
            }
        }
    }
    (worst_modulator, worst_carrier)
}

/// Test 29: exactly one of the four copies of a shape is on the narrowed dials, the fold finds that
/// one, and it lies within the Knot's first half of the cycle and Departure's first quarter turn.
/// Each copy sits where the specification says, measured from the sine.
///
/// Where the four copies lie, measured from the sine: inverting a shape mirrors Departure (one
/// minus it) and leaves the Knot alone. Reversing it mirrors the Knot and also mirrors Departure,
/// because a sine played backwards is that sine inverted. Both together leave Departure alone and
/// mirror the Knot. So Departure's near half removes two of the three copies and the Knot's first
/// half removes the third.
#[test]
fn each_shape_is_on_the_narrowed_dials_exactly_once() {
    let mut rng = Seeded::new(4_210_004);
    let held = FromSine {
        departure: unit(0.0),
        bearing: unit(0.5),
        tilt: unit(0.5),
    };
    let (mut worst_apart, mut furthest_knot, mut furthest_departure) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut worst_moves = 0.0_f64;
    for _ in 0..500 {
        let controls = rng.controls();
        let family = redundancy::orbit(controls);
        let on: Vec<&Controls> = family
            .iter()
            .filter(|member| is_on_the_narrowed_dials(**member))
            .collect();
        assert_eq!(
            on.len(),
            1,
            "{} of the four copies of {controls:?} are on the dials",
            on.len()
        );
        worst_apart = worst_apart.max(redundancy::apart(*on[0], fold(controls).0));
        furthest_knot = furthest_knot.max(on[0].interior.get());
        furthest_departure = furthest_departure.max(sine_of(*on[0], held).departure.get());

        // Where each copy sits on the dials measured from the sine, as the specification states:
        // Invert mirrors Departure and Tilt and turns Bearing half a turn; Reverse mirrors the Knot
        // and Departure and runs Bearing the other way. Checked away from the poles, where Bearing
        // and Tilt are defined.
        let [d, b, t] = {
            let at = sine_of(family[0], held);
            [at.departure.get(), at.bearing.get(), at.tilt.get()]
        };
        if (0.01..0.99).contains(&d) {
            let turn_gap = |x: f64, y: f64| {
                let gap = (x - y).rem_euclid(1.0);
                gap.min(1.0 - gap)
            };
            let k = family[0].interior.get();
            let expected = [
                (1.0 - d, b + 0.5, 1.0 - t, k),
                (1.0 - d, -b, t, 1.0 - k),
                (d, 0.5 - b, 1.0 - t, 1.0 - k),
            ];
            for (member, (ed, eb, et, ek)) in family[1..].iter().zip(expected) {
                let at = sine_of(*member, held);
                worst_moves = worst_moves
                    .max((at.departure.get() - ed).abs())
                    .max(turn_gap(at.bearing.get(), eb))
                    .max((at.tilt.get() - et).abs())
                    .max((member.interior.get() - ek).abs());
            }
        }
    }
    println!(
        "500 groups of four, exactly one of each on the narrowed dials; the fold finds that one \
         to {worst_apart:.3e}; furthest Knot {furthest_knot:.4} and Departure \
         {furthest_departure:.4}; each copy where the specification says it is on the dials, to \
         {worst_moves:.3e}"
    );
    assert!(
        worst_moves < 1e-6,
        "a copy is not where the specification says on the dials: {worst_moves}"
    );
    assert!(
        worst_apart < 1e-9,
        "the fold found a different copy, {worst_apart} away"
    );
    assert!(furthest_knot <= KNOT_REACH);
    assert!(furthest_departure <= DEPARTURE_REACH + 1e-9);
}

/// Test 29, continued: the narrowed dials' region has no gaps along any handle. From 100 settings
/// folded onto the narrowed dials, each handle swept across its whole narrowed travel, in 50 steps,
/// with the other three held, gives a setting on the narrowed dials at every step: the Knot along
/// its narrowed travel, Departure up to its reach, and Bearing and Tilt across their whole travel.
/// Test 29 checks where the copies lie; this checks that the region is one piece along each handle.
#[test]
fn every_handle_position_of_the_narrowed_dials_is_on_them() {
    let mut rng = Seeded::new(4_210_007);
    let held = FromSine {
        departure: unit(0.0),
        bearing: unit(0.5),
        tilt: unit(0.5),
    };
    let mut checked = 0usize;
    for _ in 0..100 {
        let (on, _) = fold(rng.controls());
        let from = sine_of(on, held);
        let knot = on.interior;
        let knot_travel = Travel::along_the_narrowed_knot(from);
        for step in 0..=50 {
            let along = f64::from(step) / 50.0;
            let swept = [
                (
                    "the Knot",
                    controls_from_sine(unit(knot_travel.value_at(along)), from),
                ),
                (
                    "Departure",
                    controls_from_sine(
                        knot,
                        FromSine {
                            departure: unit(along * DEPARTURE_REACH),
                            ..from
                        },
                    ),
                ),
                (
                    "Bearing",
                    controls_from_sine(
                        knot,
                        FromSine {
                            bearing: unit(along),
                            ..from
                        },
                    ),
                ),
                (
                    "Tilt",
                    controls_from_sine(
                        knot,
                        FromSine {
                            tilt: unit(along),
                            ..from
                        },
                    ),
                ),
            ];
            for (handle, controls) in swept {
                assert!(
                    is_on_the_narrowed_dials(controls),
                    "{handle} at {along} of its travel, from {on:?}, left the narrowed dials"
                );
                checked += 1;
            }
        }
    }
    println!("{checked} handle positions, every one on the narrowed dials");
}

/// Test 30: the switches reach the modulator outputs test 17 measures: the copies that sound alike
/// alone differ as modulators, and the switches reproduce each of them to within the fold bound.
///
/// The same seed, settings, carriers and arrangements as test 17, so the table this prints is that
/// test's table reached through the switches rather than through the whole travel of the controls.
#[test]
fn the_switches_reach_the_modulator_sounds_the_whole_travel_did() {
    let mut rng = Seeded::new(77_712_345);
    let carriers = carriers();
    let names = ["itself", "inverted", "reversed", "both"];
    let mut worst_against_travel = 0.0_f64;
    let mut worst_modulating = [[0.0_f64; 4]; 2];
    for _ in 0..12 {
        let controls = rng.controls();
        let family = redundancy::orbit(controls);
        let (folded, switches) = fold(controls);
        let by_switch = SWITCHES.map(|extra| prepare_oriented(folded, switches.then(extra)));
        for ((_, carrier), worst) in carriers.iter().zip(worst_modulating.iter_mut()) {
            for (ratio, depth) in ARRANGEMENTS {
                let outputs = by_switch
                    .iter()
                    .map(|shape| modulated(carrier, shape, ratio, depth))
                    .collect::<Vec<_>>();
                for (output, member) in outputs.iter().zip(family.iter()) {
                    worst_against_travel = worst_against_travel.max(worst_gap(
                        output,
                        &modulated(carrier, &prepare(*member), ratio, depth),
                    ));
                }
                let base = harmonics(&outputs[0]);
                let loudest = base.iter().fold(0.0_f64, |a, b| a.max(*b));
                for (which, output) in outputs.iter().enumerate().skip(1) {
                    let theirs = harmonics(output);
                    for (there, back) in base.iter().zip(theirs.iter()) {
                        worst[which] = worst[which].max((there - back).abs() / loudest);
                    }
                }
            }
        }
    }
    println!(
        "each switch setting against the copy over the whole travel it stands for, in the \
         modulated note: {worst_against_travel:.3e}"
    );
    for ((carrier_name, _), worst) in carriers.iter().zip(&worst_modulating) {
        for which in 1..4 {
            println!(
                "modulating {carrier_name}, the switch setting {} differs by up to {:.1}% of the \
                 strongest harmonic",
                names[which],
                worst[which] * 100.0
            );
        }
    }
    assert!(
        worst_against_travel <= FOLD_MODULATOR_BOUND,
        "a switch setting does not play the copy it stands for: {worst_against_travel}"
    );
    for which in 1..4 {
        assert!(
            worst_modulating[1][which] > 0.01,
            "modulating an ordinary tone the switch setting {} changes nothing",
            names[which]
        );
    }
}

/// Test 31: morph and distance stay correct with the switches.
///
/// Distance is between the waveforms actually played, and a shape and its inversion are 2 apart;
/// morph follows the path between them, lands on the narrowed dials at every point, and holds the
/// mean at zero and the RMS level at one all the way.
#[test]
fn the_switches_keep_morph_and_distance_correct() {
    let mut rng = Seeded::new(4_210_005);
    let (mut worst_distance, mut worst_opposite, mut worst_path) = (0.0_f64, 0.0_f64, 0.0_f64);
    let (mut worst_mean, mut worst_square) = (0.0_f64, 0.0_f64);
    for index in 0..200 {
        let a = fold(rng.controls());
        let b = fold(rng.controls());
        let b = (b.0, b.1.then(SWITCHES[index % 4]));
        let oriented = distance_oriented(a, b);
        let unfolded = distance(unfold(a.0, a.1), unfold(b.0, b.1));
        worst_distance = worst_distance.max((oriented - unfolded).abs());
        let flipped = (a.0, a.1.then(SWITCHES[1]));
        worst_opposite = worst_opposite.max((distance_oriented(a, flipped) - 2.0).abs());

        assert_eq!(morph_oriented(a, b, unit(0.0)), a);
        assert_eq!(morph_oriented(a, b, unit(1.0)), b);
        if index < 50 {
            for step in 1..10 {
                let blend = unit(f64::from(step) / 10.0);
                let (controls, switches) = morph_oriented(a, b, blend);
                assert!(is_on_the_narrowed_dials(controls));
                let shape = prepare_oriented(controls, switches);
                let measured = shape.measure();
                worst_mean = worst_mean.max(measured.mean.abs());
                worst_square = worst_square.max((measured.mean_square - 1.0).abs());
                let expected = prepare(morph(unfold(a.0, a.1), unfold(b.0, b.1), blend));
                worst_path = worst_path.max(worst_sample_gap(&shape, &expected));
            }
        }
    }
    println!(
        "distance with switches against distance over the whole travel {worst_distance:.3e}; a \
         shape and itself upside down are two apart to {worst_opposite:.3e}; the morph's path \
         against the whole travel's {worst_path:.3e}; along it the mean {worst_mean:.3e} and the \
         mean square off one by {worst_square:.3e}"
    );
    assert!(worst_distance <= FOLD_CARRIER_BOUND);
    assert!(worst_opposite <= FOLD_CARRIER_BOUND);
    assert!(worst_path <= FOLD_CARRIER_BOUND);
    assert!(worst_mean <= MEAN_BOUND);
    assert!(worst_square <= MEAN_SQUARE_BOUND);
}
