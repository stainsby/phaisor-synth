//! The sine: the most sine-like waveform (test 12), where it sits on the sphere (test 18), and the
//! three controls measured from it (tests 19 to 22).

use std::f64::consts::{PI, TAU};

use super::{Seeded, default_controls, make, phase};
use crate::test_support::{count_to_f64, unit};
use crate::wave::basis::prepare_from_point;
use crate::wave::sphere::sphere_point;
use crate::wave::travel::with;
use crate::wave::{
    Control, Controls, FromSine, MOST_LIKE_A_SINE, Unit, Waveform, point_from_sine, prepare,
    sine_from_point,
};

/// The fraction of a waveform's amplitude at the fundamental, from 0 to 1; 1 is a pure sine.
///
/// Maximised over the phase of the comparison sine, so a waveform is not penalised for starting at
/// a different point in its cycle, which is inaudible; this layer starts every waveform at a zero
/// crossing in any case.
///
/// Measured by fine sampling rather than exactly: a quintic multiplied by a sine has no closed
/// form. `the_sineness_measure_is_fine_enough` checks that the sampling does not decide the answer.
fn sineness(shape: &Waveform, points: usize) -> f64 {
    let (mut sine, mut cosine) = (0.0, 0.0);
    for index in 0..points {
        let at = (count_to_f64(index) + 0.5) / count_to_f64(points);
        let value = shape.evaluate(phase(at));
        sine += value * (TAU * at).sin();
        cosine += value * (TAU * at).cos();
    }
    let scale = std::f64::consts::SQRT_2 / count_to_f64(points);
    ((sine * scale).powi(2) + (cosine * scale).powi(2)).sqrt()
}

/// The overlap of a waveform with a sine at the fundamental, per unit RMS level, by sampling at a
/// number of points.
fn overlap_with_sine(shape: &Waveform, points: i32) -> f64 {
    let mut total = 0.0;
    for index in 0..points {
        let at = (f64::from(index) + 0.5) / f64::from(points);
        total += shape.evaluate(phase(at)) * (TAU * at).sin();
    }
    total * 2.0 / f64::from(points)
}

/// The unit point on the sphere whose waveform is the most sine-like at a given Knot, found by
/// projecting a sampled sine onto the four coordinates.
fn sine_direction(knot: Unit, points: i32) -> [f64; 4] {
    let mut found = [0.0; 4];
    for (axis, entry) in found.iter_mut().enumerate() {
        let mut point = [0.0; 4];
        point[axis] = 1.0;
        *entry = overlap_with_sine(&prepare_from_point(knot, point), points);
    }
    let length = found.iter().map(|v| v * v).sum::<f64>().sqrt();
    found.map(|v| v / length)
}

/// The sineness measure agrees at 4,096 and 65,536 points to within 1e-9, so the sampling does not
/// decide it.
#[test]
fn the_sineness_measure_is_fine_enough() {
    let shape = prepare(default_controls());
    let coarse = sineness(&shape, 1 << 12);
    let fine = sineness(&shape, 1 << 16);
    println!("sineness at 4096 points {coarse:.12}, at 65536 points {fine:.12}");
    assert!(
        (coarse - fine).abs() < 1e-9,
        "the answer moved by {} when the sampling was refined, so the sampling is deciding it",
        (coarse - fine).abs()
    );
}

/// Test 12: the default waveform is the most sine-like this layer can produce: more than 99.99% of
/// its energy is at the fundamental, and no shape in a 4,000-setting random sweep beats it by more
/// than 1e-6.
///
/// It searches rather than comparing with a stored number, because a stored number would stay true
/// if the layer's arithmetic changed and the true best moved.
///
/// "Most sine-like" is defined by [`sineness`], and the definition is a choice: the share of the
/// waveform's amplitude at the fundamental, maximised over the sine's phase. A different
/// definition would give a different best; this one matches the fault it guards against, since a
/// note is heard an octave high exactly when this number is small.
#[test]
fn the_default_shape_is_the_most_sine_like_one() {
    let best = sineness(&prepare(default_controls()), 1 << 14);
    println!(
        "the default shape scores {best:.9} ({:.4}% in the note)",
        best * best * 100.0
    );
    assert!(
        best > 0.9999,
        "the default shape has only {:.2}% of its energy in the note it names",
        best * best * 100.0
    );

    // A sweep wide enough to catch a better waveform if one exists, at a resolution the search
    // that chose the default did not use, so that it does not repeat that search's own steps.
    let mut rng = Seeded::new(51_226_631);
    let mut best_found: (f64, Controls) = (best, default_controls());
    for _ in 0..4000 {
        let controls = rng.controls();
        let score = sineness(&prepare(controls), 1 << 12);
        if score > best_found.0 {
            best_found = (score, controls);
        }
    }
    assert!(
        best_found.0 <= best + 1e-6,
        "a random sweep found a shape scoring {:.9}, better than the default's {best:.9}, at \
         interior {} shape [{}, {}, {}] — the default is no longer the most sine-like setting",
        best_found.0,
        best_found.1.interior.get(),
        best_found.1.shape[0].get(),
        best_found.1.shape[1].get(),
        best_found.1.shape[2].get()
    );
}

/// Test 18: where the most sine-like point sits on the sphere, and how it moves as the Knot moves.
/// It asserts that the projected direction agrees with `MOST_LIKE_A_SINE`, and prints how far the
/// direction swings across the Knot's range.
///
/// A departure is measured from the most sine-like waveform. Whether that is a fixed point or a
/// moving one decides what the controls measured from it can be:
///
/// - if it sits at the same place on the sphere at every Knot, they are a fixed change of
///   coordinates and cost nothing;
/// - if it moves with the Knot, the change of coordinates must be recomputed whenever the Knot
///   moves, and the Knot then changes what the other three mean.
///
/// Finding it is cheap. The four coordinates are orthonormal in the mean-square sense, which is
/// what the whitening does, so the nearest unit vector to a sine is the sine projected onto them
/// and normalised. This agrees with treating it as an eigenvector problem: a rank-one eigenvector
/// problem is a projection.
#[test]
fn where_the_sine_sits_on_the_sphere() {
    let points = 1 << 13;

    // At the Knot the instrument opens with, this must agree with the constant the whole project
    // reads for its opening tone. If it does not, one of the two is wrong.
    let opening = sine_direction(unit(MOST_LIKE_A_SINE[0]), points);
    let known = sphere_point(default_controls());
    // The two may point opposite ways and still be the same waveform inverted, so compare the
    // magnitude of the overlap rather than the coordinates.
    let agreement: f64 = opening.iter().zip(known.iter()).map(|(a, b)| a * b).sum();
    println!("agreement between the projected sine direction and MOST_LIKE_A_SINE: {agreement:.9}");
    assert!(
        agreement.abs() > 1.0 - 1e-6,
        "the projected sine direction and the constant this project opens with disagree by \
         {}. One of them is wrong, and everything about departure-from-sine rests on them agreeing",
        1.0 - agreement.abs()
    );

    // How far the sine direction swings as the Knot crosses its range.
    let anchor = sine_direction(unit(0.5), points);
    let mut worst_swing: f64 = 0.0;
    let mut worst_at = 0.0;
    println!("  knot   angle from the sine direction at knot 0.5   sineness there");
    for step in 0..=10 {
        let knot = f64::from(step) / 10.0;
        let here = sine_direction(unit(knot), points);
        let along: f64 = here
            .iter()
            .zip(anchor.iter())
            .map(|(a, b)| a * b)
            .sum::<f64>()
            .clamp(-1.0, 1.0);
        let degrees = along.abs().acos().to_degrees();
        let shape = prepare_from_point(unit(knot), here);
        let sineness = overlap_with_sine(&shape, points).powi(2) / 2.0;
        println!(
            "  {knot:.1}    {degrees:9.3} degrees                     {:.6}%",
            sineness * 100.0
        );
        if degrees > worst_swing {
            worst_swing = degrees;
            worst_at = knot;
        }
    }
    println!(
        "the sine direction swings {worst_swing:.3} degrees across the Knot's range, worst at {worst_at:.1}"
    );
}

/// Test 19: a departure-from-sine control is even by construction: over twenty equal steps from
/// the sine to its opposite, the largest step changes the waveform by less than 1.05 times the
/// smallest, and more evenly than the raw first shape control.
///
/// "Even" is what `ST.WAVEFORM.02` asks for: moving a control by a small amount changes the sound
/// by about the same amount anywhere on its travel. Two of the four raw controls are uneven on
/// their own, and `CAP.ENGINE.WAVE.TRAVEL` lays out a control by walking its travel measuring
/// distances, 512 per control, every time the current waveform changes.
///
/// A departure-from-sine control needs none of that. The waveform is linear in the point on the
/// sphere and every point has RMS level one, so a departure is a walk along a great circle: a step
/// of the angle covers the same distance everywhere on it, by arithmetic rather than measurement.
///
/// It prints both spreads, so that the gain is a figure rather than an argument.
#[test]
fn departure_from_a_sine_is_an_even_control_by_construction() {
    /// How far apart two waveforms are, as the RMS of their difference.
    fn apart(one: &Waveform, other: &Waveform) -> f64 {
        let points = 1 << 12;
        let mut total = 0.0;
        for index in 0..points {
            let at = phase((f64::from(index) + 0.5) / f64::from(points));
            let gap = one.evaluate(at) - other.evaluate(at);
            total += gap * gap;
        }
        (total / f64::from(points)).sqrt()
    }

    let knot = unit(MOST_LIKE_A_SINE[0]);
    let pole = sine_direction(knot, 1 << 12);
    // Any direction at right angles to the pole will do; this one is built from the pole itself so
    // the test carries no arbitrary numbers.
    let mut away = [pole[1], -pole[0], pole[3], -pole[2]];
    let along: f64 = away.iter().zip(pole.iter()).map(|(a, b)| a * b).sum();
    for (value, base) in away.iter_mut().zip(pole.iter()) {
        *value -= along * base;
    }
    let length = away.iter().map(|v| v * v).sum::<f64>().sqrt();
    let away = away.map(|v| v / length);

    // Walk the whole half turn from the sine to its opposite in twenty steps, and measure how far
    // the waveform moves at each.
    let at_angle = |angle: f64| {
        let point =
            std::array::from_fn(|index| angle.cos() * pole[index] + angle.sin() * away[index]);
        prepare_from_point(knot, point)
    };
    let steps = 20;
    let mut moves = Vec::with_capacity(steps);
    for step in 0..steps {
        let (from, to) = (
            PI * count_to_f64(step) / count_to_f64(steps),
            PI * count_to_f64(step + 1) / count_to_f64(steps),
        );
        moves.push(apart(&at_angle(from), &at_angle(to)));
    }
    let (least, most) = (
        moves.iter().copied().fold(f64::MAX, f64::min),
        moves.iter().copied().fold(0.0_f64, f64::max),
    );
    let departure_spread = most / least;

    // The same measure on the raw first shape control, the control that most needs the even-travel
    // layout.
    let base = make(
        MOST_LIKE_A_SINE[0],
        0.5,
        MOST_LIKE_A_SINE[2],
        MOST_LIKE_A_SINE[3],
    );
    let mut raw_moves = Vec::with_capacity(steps);
    for step in 0..steps {
        let (from, to) = (
            count_to_f64(step) / count_to_f64(steps),
            count_to_f64(step + 1) / count_to_f64(steps),
        );
        raw_moves.push(apart(
            &prepare(with(base, Control::FirstShape, from)),
            &prepare(with(base, Control::FirstShape, to)),
        ));
    }
    let (raw_least, raw_most) = (
        raw_moves.iter().copied().fold(f64::MAX, f64::min),
        raw_moves.iter().copied().fold(0.0_f64, f64::max),
    );
    let raw_spread = raw_most / raw_least;

    println!(
        "over twenty equal steps: departure-from-sine moves the sound between {least:.5} and \
         {most:.5} — a spread of {departure_spread:.2} times"
    );
    println!(
        "the same measure on the raw first shape control: between {raw_least:.5} and \
         {raw_most:.5} — a spread of {raw_spread:.2} times"
    );

    assert!(
        departure_spread < 1.05,
        "a departure-from-sine control moved the sound {departure_spread} times as far at one end \
         of its travel as at the other. It is supposed to be even by construction, so either the \
         reasoning is wrong or the waveform is not linear in the point on the sphere"
    );
    assert!(
        departure_spread < raw_spread,
        "departure-from-sine is no more even than the raw control it replaces on screen, which \
         removes the case for it"
    );
}

/// Test 20: the controls measured from a sine are a change of coordinates and nothing more: three
/// controls to a point on the sphere and back return the controls, and any point on the sphere read
/// as three controls and rebuilt returns the point, to within 1e-9.
///
/// The range must not narrow: it is the same sphere in different coordinates, so every timbre
/// reachable with the raw controls must be reachable with these. A round trip that lost anything
/// would be a change of instrument, not of coordinates.
#[test]
fn the_controls_measured_from_a_sine_are_a_change_of_coordinates_and_nothing_more() {
    let mut rng = Seeded::new(60_912_345);
    let held = FromSine {
        departure: unit(0.0),
        bearing: unit(0.0),
        tilt: unit(0.5),
    };

    let (mut worst_point, mut worst_control) = (0.0_f64, 0.0_f64);
    for _ in 0..400 {
        let knot = unit(rng.unit());
        let from = FromSine {
            departure: unit(rng.unit()),
            bearing: unit(rng.unit()),
            tilt: unit(rng.unit()),
        };

        // Three controls to a point on the sphere and back again.
        let point = point_from_sine(knot, from);
        let length = point.iter().map(|v| v * v).sum::<f64>().sqrt();
        assert!(
            (length - 1.0).abs() < 1e-12,
            "the point must sit on the sphere, and this one is {length} from the middle"
        );
        let back = sine_from_point(knot, point, held);
        worst_control = worst_control
            .max((back.departure.get() - from.departure.get()).abs())
            .max((back.tilt.get() - from.tilt.get()).abs());
        // Bearing wraps, so its two ends are the same angle.
        let turn = (back.bearing.get() - from.bearing.get()).abs();
        worst_control = worst_control.max(turn.min(1.0 - turn));

        // And any point on the sphere read as three controls and built again.
        let raw = sphere_point(rng.controls());
        let rebuilt = point_from_sine(knot, sine_from_point(knot, raw, held));
        for (there, back) in raw.iter().zip(rebuilt.iter()) {
            worst_point = worst_point.max((there - back).abs());
        }
    }

    println!(
        "round trip: controls back to within {worst_control:.3e}, points back to within {worst_point:.3e}"
    );
    assert!(
        worst_control < 1e-9,
        "the three controls did not come back: worst {worst_control}"
    );
    assert!(
        worst_point < 1e-9,
        "a point on the sphere did not come back: worst {worst_point}. Every tone reachable with \
         the raw controls must be reachable with these"
    );
}

/// Test 21: Departure at 0 gives the most sine-like waveform, at 0.5 no energy at the
/// fundamental, and at 1 the waveform at 0 inverted, exactly.
///
/// These are the three readings the Departure control is designed around.
#[test]
fn departure_runs_from_the_sine_through_nothing_to_the_sine_upside_down() {
    /// The share of a waveform's energy at the fundamental.
    fn share_at_the_note(shape: &Waveform) -> f64 {
        overlap_with_sine(shape, 1 << 13).powi(2) / 2.0
    }

    let knot = unit(MOST_LIKE_A_SINE[0]);
    let at = |departure: f64| {
        point_from_sine(
            knot,
            FromSine {
                departure: unit(departure),
                bearing: unit(0.3),
                tilt: unit(0.4),
            },
        )
    };

    let sine = prepare_from_point(knot, at(0.0));
    let across = prepare_from_point(knot, at(0.5));
    let upside_down = prepare_from_point(knot, at(1.0));

    let (a, b, c) = (
        share_at_the_note(&sine),
        share_at_the_note(&across),
        share_at_the_note(&upside_down),
    );
    println!("share of the tone's energy at the note pressed — 0: {a:.6}, 0.5: {b:.3e}, 1: {c:.6}");

    assert!(
        a > 0.9999,
        "at a departure of nothing the tone must be the most sine-like the layer can make, and \
         only {a} of its energy is at the note"
    );
    assert!(
        b < 1e-6,
        "halfway along the departure there must be no energy at the note at all, and there is {b}"
    );
    assert!(
        (c - a).abs() < 1e-9,
        "at the far end the tone must be the near end upside down, so the same share of its energy \
         is at the note — {a} against {c}"
    );

    // And inverted exactly, not merely with the same energy at the fundamental.
    let mut worst = 0.0_f64;
    for step in 0..256 {
        let position = phase((f64::from(step) + 0.5) / 256.0);
        worst = worst.max((sine.evaluate(position) + upside_down.evaluate(position)).abs());
    }
    println!("the two ends differ from being exact opposites by {worst:.3e}");
    assert!(
        worst < 1e-9,
        "the far end of the departure is not the near end turned upside down: {worst}"
    );
}

/// Test 22: Departure is even across its whole travel at twelve Knots sampled across the range:
/// the largest step is less than 1.01 times the smallest.
///
/// Test 19 measures this at one Knot; this holds it across the range, and it is what allows the
/// even-travel layout to be skipped for this control, saving 512 distance measurements each time
/// it moves.
#[test]
fn departure_is_even_at_every_knot() {
    let mut rng = Seeded::new(31_337_007);
    let mut worst_spread = 0.0_f64;
    let mut worst_at = 0.0;

    for _ in 0..12 {
        let raw = rng.unit();
        let knot = unit(raw);
        let (bearing, tilt) = (unit(rng.unit()), unit(rng.unit()));
        let at = |departure: f64| FromSine {
            departure: unit(departure),
            bearing,
            tilt,
        };

        let steps = 20;
        let mut moves = Vec::with_capacity(steps);
        for step in 0..steps {
            let (from, to) = (
                count_to_f64(step) / count_to_f64(steps),
                count_to_f64(step + 1) / count_to_f64(steps),
            );
            let one = prepare_from_point(knot, point_from_sine(knot, at(from)));
            let other = prepare_from_point(knot, point_from_sine(knot, at(to)));
            let mut total = 0.0;
            for index in 0..1024 {
                let position = phase((f64::from(index) + 0.5) / 1024.0);
                let gap = one.evaluate(position) - other.evaluate(position);
                total += gap * gap;
            }
            moves.push((total / 1024.0).sqrt());
        }
        let least = moves.iter().copied().fold(f64::MAX, f64::min);
        let most = moves.iter().copied().fold(0.0_f64, f64::max);
        if most / least > worst_spread {
            worst_spread = most / least;
            worst_at = raw;
        }
    }

    println!(
        "the widest spread across a departure's travel, over twelve Knots: {worst_spread:.4} at knot {worst_at:.3}"
    );
    assert!(
        worst_spread < 1.01,
        "departure moved the sound {worst_spread} times as far at one end of its travel as at the \
         other, at knot {worst_at}. It is supposed to be even by arithmetic at every Knot, and the \
         even-travel layer is skipped for it on that promise"
    );
}
