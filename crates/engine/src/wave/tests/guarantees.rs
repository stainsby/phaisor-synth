//! The guarantees the specification's table numbers 1 to 9 and 11: the mean and the RMS level,
//! morph, distance, repeatability, the ends of the range, headroom, and exact mirrors.

use super::{
    CREST_BOUND, DISTANCE_RELATIVE_BOUND, MEAN_BOUND, MEAN_SQUARE_BOUND, MORPH_END_BOUND, Seeded,
    make, sweep,
};
use crate::test_support::{count_to_f64, unit};
use crate::wave::basis::prepare_from_point;
use crate::wave::sphere::sphere_point;
use crate::wave::{
    Controls, Orientation, Phase, Unit, Waveform, distance, distance_oriented, fold, morph,
    morph_oriented, prepare, unfold,
};

/// The mean and mean square by direct numerical integration of the evaluated waveform,
/// rather than through the layer's own matrices.
///
/// This is the independent path. It integrates each of the two pieces of the cycle separately,
/// because the waveform is only C² continuous where they join, and a rule that straddled the join
/// would lose accuracy there.
fn by_integration(shape: &Waveform, interior: f64, panels: usize) -> (f64, f64) {
    let simpson = |lo: f64, hi: f64, f: &dyn Fn(f64) -> f64| {
        let h = (hi - lo) / count_to_f64(panels);
        let mut total = f(lo) + f(hi);
        for i in 1..panels {
            let weight = if i % 2 == 0 { 2.0 } else { 4.0 };
            total += weight * f(lo + count_to_f64(i) * h);
        }
        total * h / 3.0
    };
    let value = |t: f64| shape.evaluate(Phase::new(t.min(1.0 - f64::EPSILON)).expect("in cycle"));
    let square = |t: f64| value(t) * value(t);
    let mean = simpson(0.0, interior, &value) + simpson(interior, 1.0, &value);
    let mean_square = simpson(0.0, interior, &square) + simpson(interior, 1.0, &square);
    (mean, mean_square)
}

/// Test 1: the mean over one cycle is zero, within the bound, for 2000 seeded shapes across the
/// control range. A DC offset is inaudible and only uses headroom.
#[test]
fn the_average_over_a_cycle_is_zero() {
    let mut rng = Seeded::new(20_260_808);
    let mut worst = 0.0_f64;
    for _ in 0..2000 {
        let measured = prepare(rng.controls()).measure();
        worst = worst.max(measured.mean.abs());
    }
    assert!(
        worst <= MEAN_BOUND,
        "largest average was {worst:e}, over the bound of {MEAN_BOUND:e}"
    );
}

/// Test 2: the RMS level is one, within the bound, for the same 2000 shapes. Changing the waveform
/// changes the timbre and not the level.
#[test]
fn the_loudness_is_one() {
    let mut rng = Seeded::new(20_260_808);
    let mut worst = 0.0_f64;
    for _ in 0..2000 {
        let measured = prepare(rng.controls()).measure();
        worst = worst.max((measured.mean_square - 1.0).abs());
    }
    assert!(
        worst <= MEAN_SQUARE_BOUND,
        "mean square was off by {worst:e}, over the bound of {MEAN_SQUARE_BOUND:e}"
    );
}

/// Test 3: the mean and mean square agree with direct numerical integration of the evaluated
/// waveform, for 40 shapes.
///
/// Tests 1, 2 and 4 compute their quantities through the same matrices. If those matrices were
/// wrong, all three would agree with each other and all three would be wrong. This integrates the
/// evaluated waveform instead, and is the only guard against a transcription error that would
/// leave the suite passing while measuring the wrong thing. It is slower than the others, so it
/// uses fewer shapes.
#[test]
fn the_average_and_loudness_agree_with_direct_integration() {
    let mut rng = Seeded::new(31_415_926);
    for _ in 0..40 {
        let controls = rng.controls();
        let shape = prepare(controls);
        let exact = shape.measure();
        let (mean, mean_square) = by_integration(&shape, shape.interior(), 4000);
        assert!(
            (mean - exact.mean).abs() < 1e-10,
            "integrated average {mean:e} disagrees with the exact {:e}",
            exact.mean
        );
        assert!(
            (mean_square - exact.mean_square).abs() < 1e-8,
            "integrated mean square {mean_square:e} disagrees with the exact {:e}",
            exact.mean_square
        );
    }
}

/// Test 4: the mean stays zero and the RMS level one at every point along a morph, not only at its
/// ends, over 200 morphs at 21 points each.
///
/// So a change of waveform does not jump in level partway through.
#[test]
fn the_loudness_holds_all_along_a_path() {
    let mut rng = Seeded::new(27_182_818);
    let mut worst_mean = 0.0_f64;
    let mut worst_square = 0.0_f64;
    for _ in 0..200 {
        let (from, to) = (rng.controls(), rng.controls());
        for step in 0..=20 {
            let blend = unit(f64::from(step) / 20.0);
            let measured = prepare(morph(from, to, blend)).measure();
            worst_mean = worst_mean.max(measured.mean.abs());
            worst_square = worst_square.max((measured.mean_square - 1.0).abs());
        }
    }
    assert!(
        worst_mean <= MEAN_BOUND,
        "average along a path reached {worst_mean:e}"
    );
    assert!(
        worst_square <= MEAN_SQUARE_BOUND,
        "mean square along a path was off by {worst_square:e}"
    );
}

/// A morph at blend 0 and at blend 1 is exactly the settings it morphs between.
#[test]
fn a_move_starts_and_ends_exactly_where_it_was_asked_to() {
    let mut rng = Seeded::new(16_180_339);
    for _ in 0..200 {
        let (from, to) = (rng.controls(), rng.controls());
        let start = morph(from, to, Unit::ZERO);
        let end = morph(from, to, Unit::ONE);
        assert_eq!(
            start, from,
            "a move at blend 0 must be exactly where it started"
        );
        assert_eq!(
            end, to,
            "a move at blend 1 must be exactly where it was going"
        );
    }
}

/// A morph arrives where it was heading: a blend a millionth from either end gives a waveform
/// within `MORPH_END_BOUND` of that end, so the path does not jump at the end it returns exactly.
///
/// Over 200 random pairs, a quarter of them a setting and its own inversion: the two are opposite
/// points on the sphere, where no shortest path is preferred. Half of all random pairs are more
/// than a quarter turn apart, the case where a path that headed for the nearer of the target and
/// its inversion would end within a millionth of the inverted waveform, an RMS distance of nearly 2
/// from the target. The same for a morph with the switches.
#[test]
fn a_move_arrives_where_it_was_heading() {
    let inverted = Orientation {
        inverted: true,
        reversed: false,
    };
    let (near, far) = (unit(1e-6), unit(1.0 - 1e-6));
    let mut rng = Seeded::new(14_142_135);
    let (mut worst, mut worst_oriented) = (0.0_f64, 0.0_f64);
    for index in 0..200 {
        let from = rng.controls();
        let to = if index % 4 == 0 {
            unfold(from, inverted)
        } else {
            rng.controls()
        };
        worst = worst
            .max(distance(morph(from, to, near), from))
            .max(distance(morph(from, to, far), to));

        let (a, b) = (fold(from), fold(to));
        worst_oriented = worst_oriented
            .max(distance_oriented(morph_oriented(a, b, near), a))
            .max(distance_oriented(morph_oriented(a, b, far), b));
    }
    println!(
        "a millionth from either end, the largest distance from that end: {worst:.3e}, and with \
         the switches {worst_oriented:.3e}"
    );
    assert!(
        worst <= MORPH_END_BOUND,
        "a morph a millionth from an end was {worst:e} from it"
    );
    assert!(
        worst_oriented <= MORPH_END_BOUND,
        "a morph with the switches a millionth from an end was {worst_oriented:e} from it"
    );
}

/// Test 5: with the interior control the same in both settings, the distance between the
/// waveforms equals the distance between the controls' points on the sphere, to one part in 10^10.
///
/// Across the interior control it does not, and the specification does not claim it does.
#[test]
fn distance_matches_control_movement_at_a_fixed_interior_point() {
    let mut rng = Seeded::new(14_142_135);
    let mut worst = 0.0_f64;
    for _ in 0..2000 {
        let interior = rng.unit();
        let a = make(interior, rng.unit(), rng.unit(), rng.unit());
        let b = make(interior, rng.unit(), rng.unit(), rng.unit());
        let in_sound = distance(a, b);
        let in_controls = control_distance(a, b);
        if in_controls > 1e-9 {
            worst = worst.max((in_sound - in_controls).abs() / in_controls);
        }
    }
    assert!(
        worst <= DISTANCE_RELATIVE_BOUND,
        "relative error reached {worst:e}, over the bound of {DISTANCE_RELATIVE_BOUND:e}"
    );
}

/// The Euclidean distance between two settings' points on the sphere, the coordinates in which the
/// isometry is stated.
fn control_distance(a: Controls, b: Controls) -> f64 {
    let (na, nb) = (sphere_point(a), sphere_point(b));
    na.iter()
        .zip(nb.iter())
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt()
}

/// Test 6: distance is a metric: zero for identical settings and non-zero for different ones,
/// symmetric, and satisfying the triangle inequality.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a setting is exactly no distance from itself, as a metric requires"
)]
fn distance_behaves_as_a_distance() {
    let mut rng = Seeded::new(11_235_813);
    for _ in 0..500 {
        let (a, b, c) = (rng.controls(), rng.controls(), rng.controls());
        assert_eq!(distance(a, a), 0.0, "a setting is no distance from itself");
        assert!(
            distance(a, b) > 0.0,
            "two different settings are some distance apart"
        );

        let there = distance(a, b);
        let back = distance(b, a);
        assert!(
            (there - back).abs() <= 1e-12 * there.max(1.0),
            "distance differed by direction: {there:e} against {back:e}"
        );

        let direct = distance(a, c);
        let detour = distance(a, b) + distance(b, c);
        assert!(
            direct <= detour * (1.0 + 1e-9),
            "the detour {detour:e} was shorter than the direct route {direct:e}"
        );
    }
}

/// Test 7: the same settings give the same prepared shape, waveform, measurement, distance and
/// morph, bit for bit.
///
/// Story `ST.WAVEFORM.03` asks for this, and it is what lets a saved patch load as the patch that
/// was saved. It is asserted exactly rather than to a tolerance, because the same arithmetic on the
/// same inputs on the same machine has no reason to differ; if it does, something depends on
/// evaluation order or on state left over from before.
#[test]
#[expect(clippy::float_cmp, reason = "repeatability is asserted bit for bit")]
fn the_same_settings_give_the_same_result_every_time() {
    let mut rng = Seeded::new(9_876_543);
    for _ in 0..500 {
        let controls = rng.controls();
        let first = prepare(controls);
        let second = prepare(controls);
        assert_eq!(first, second, "preparing the same controls twice differed");

        assert_eq!(
            sweep(&first, 64),
            sweep(&second, 64),
            "the two waveforms differed"
        );
        assert_eq!(
            first.measure(),
            second.measure(),
            "the two measurements differed"
        );

        let other = rng.controls();
        assert_eq!(distance(controls, other), distance(controls, other));
        let blend = unit(0.375);
        assert_eq!(morph(controls, other, blend), morph(controls, other, blend));
    }
}

/// Test 8: the guarantees hold at all sixteen corners of the four-control range and at the exact
/// limits of the interior control, where the waveform also stays finite.
///
/// The design document the layer started from, `docs/reference/neo-dx7-design-v0.2.md`, restricts
/// the interior control to 0.02 to 0.98. That restriction is a musical judgement rather than a
/// numerical necessity, so the layer accepts the full range and the guarantees must hold there too.
#[test]
fn the_limits_of_the_control_range_work() {
    for corner in 0..16 {
        let bit = |n: u32| f64::from((corner >> n) & 1);
        let controls = make(bit(0), bit(1), bit(2), bit(3));
        let measured = prepare(controls).measure();
        assert!(
            measured.mean.abs() <= MEAN_BOUND,
            "corner {corner} had an average of {:e}",
            measured.mean
        );
        assert!(
            (measured.mean_square - 1.0).abs() <= MEAN_SQUARE_BOUND,
            "corner {corner} had a mean square off by {:e}",
            measured.mean_square - 1.0
        );
    }

    for interior in [0.0, f64::EPSILON, 0.5, 1.0 - f64::EPSILON, 1.0] {
        let shape = prepare(make(interior, 0.3, 0.6, 0.9));
        let measured = shape.measure();
        assert!(
            measured.mean.abs() <= MEAN_BOUND,
            "interior control at {interior} gave an average of {:e}",
            measured.mean
        );
        assert!(
            (measured.mean_square - 1.0).abs() <= MEAN_SQUARE_BOUND,
            "interior control at {interior} gave a mean square off by {:e}",
            measured.mean_square - 1.0
        );
        assert!(
            sweep(&shape, 512).iter().all(|v| v.is_finite()),
            "interior control at {interior} produced a value that was not a real number"
        );
    }
}

/// Test 9: the output stays within the headroom the rest of the engine assumes: always finite,
/// and the peak never more than `CREST_BOUND` times the RMS level, over 1000 shapes.
///
/// The settings that produce the highest peaks, with the interior point close to an end of the
/// cycle, are included deliberately rather than left to chance: a sweep of only the middle of the
/// interior control's range under-reports the peak.
#[test]
fn the_output_stays_within_headroom() {
    let mut rng = Seeded::new(24_680_135);
    let mut worst_crest = 0.0_f64;
    let extremes = [0.0, 0.001, 0.01, 0.99, 0.999, 1.0];
    for round in 0..1000 {
        let controls = if round < extremes.len() * 40 {
            // The ends of the interior control's range, where the peak is highest.
            let interior = extremes[round % extremes.len()];
            make(interior, rng.unit(), rng.unit(), rng.unit())
        } else {
            rng.controls()
        };
        let shape = prepare(controls);
        let loudness = shape.measure().mean_square.sqrt();
        let peak = sweep(&shape, 2000).into_iter().fold(0.0_f64, |worst, v| {
            assert!(
                v.is_finite(),
                "the waveform produced {v}, which is not a real number"
            );
            worst.max(v.abs())
        });
        worst_crest = worst_crest.max(peak / loudness);
    }
    assert!(
        worst_crest <= CREST_BOUND,
        "the peak reached {worst_crest} times the loudness, over the bound of {CREST_BOUND}"
    );
}

/// Test 11: a shape and its opposite are exact mirror images of one another.
///
/// Asserted exactly rather than to a tolerance. The difference is exactly zero, and the reason is
/// structural: the map from the point on the sphere to the waveform is linear, so negating the
/// point negates the waveform with no rounding error anywhere. A tolerance here would hide a
/// guarantee.
///
/// The opposite point is given directly rather than reached through the controls. Reaching it
/// through the controls takes a sine and a cosine of an angle half a turn away, which is correct
/// to within a rounding step but not exact, so a test written that way would measure the
/// trigonometry, not the guarantee. The second half of this test checks that limit.
#[test]
#[expect(clippy::float_cmp, reason = "the mirror is exact by construction")]
fn a_shape_and_its_opposite_are_exact_mirrors() {
    let mut rng = Seeded::new(86_420_975);
    for _ in 0..200 {
        let controls = rng.controls();
        let point = sphere_point(controls);
        let one = prepare_from_point(controls.interior, point);
        let other = prepare_from_point(controls.interior, point.map(|value| -value));

        for (a, b) in sweep(&one, 256).into_iter().zip(sweep(&other, 256)) {
            assert_eq!(a, -b, "a shape and its opposite were not exact mirrors");
        }
    }

    // Reached through the controls instead, the mirror holds to within a rounding step or two
    // rather than exactly. Checked so that the limit is recorded by a test rather than only by a
    // comment.
    let mut rng = Seeded::new(86_420_975);
    let mut worst = 0.0_f64;
    for _ in 0..200 {
        let controls = rng.controls();
        let half_turn = |u: Unit| (u.get() + 0.5).rem_euclid(1.0);
        let opposite = make(
            controls.interior.get(),
            controls.shape[0].get(),
            half_turn(controls.shape[1]),
            half_turn(controls.shape[2]),
        );
        let (one, other) = (prepare(controls), prepare(opposite));
        for (a, b) in sweep(&one, 256).into_iter().zip(sweep(&other, 256)) {
            worst = worst.max((a + b).abs());
        }
    }
    assert!(
        worst < 1e-12,
        "through the controls the mirror was off by {worst:e}, which is more than rounding"
    );
}
