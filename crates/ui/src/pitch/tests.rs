//! Tests for `CAP.UI.OPERATOR.PITCH`, one per guarantee the specification makes.
//!
//! There is no test that a value can be landed on: the coarse band steps, so it cannot rest
//! between two values and miss one.

use super::{
    DETUNE_CENTS, FINE_HIGHEST, FINE_LOWEST, FIXED_LOWEST, HIGHEST, LOWEST, PitchBands, cents_at,
    coarse_steps, fine_at, fixed_cycles_at, fixed_highest, pitch_of, position_of_cents,
    position_of_fine, position_of_fixed_cycles, position_of_step, split,
};
use crate::convert::{count_to_f64, whole_count};

/// The tolerance table for the pitch bands.
///
/// Every measured number this module guarantees anything about lives here and nowhere else.
mod tolerances {
    /// How closely a frequency ratio must survive being split into bands and rebuilt.
    ///
    /// Not bit-for-bit: splitting divides by the coarse ratio and rebuilding multiplies by it, and
    /// for a ratio such as 1/3 neither operation is exact in binary. Measured on 2026-08-12:
    /// the worst relative error over 4,000 ratios across the whole range was 2.3e-16, one rounding
    /// step.
    pub const A_ROUND_TRIP_KEEPS_A_PITCH_WITHIN: f64 = 1e-14;
}

/// The frequency ratio played is the coarse ratio, the fine multiplier and the detune multiplied
/// together.
#[test]
fn the_three_bands_multiply_to_the_pitch() {
    let steps = coarse_steps();
    let three = steps
        .iter()
        .position(|v| (*v - 3.0).abs() < f64::EPSILON)
        .expect("three is a coarse step");
    let played = pitch_of(PitchBands {
        step: three,
        fine: 1.25,
        cents: -20.0,
    });
    let expected = 3.0 * 1.25 * 2.0_f64.powf(-20.0 / 1200.0);
    println!("x3 coarse, x1.250 fine, -20 cents plays {played}");
    assert!(
        (played - expected).abs() < 1e-15,
        "the three bands gave {played}, not {expected}"
    );

    // A detune of 1200 cents is outside the detune range, so it plays as the limit: this checks
    // the range is held.
    let octave_up = pitch_of(PitchBands {
        step: three,
        fine: FINE_LOWEST,
        cents: 1200.0,
    });
    let at_the_limit = pitch_of(PitchBands {
        step: three,
        fine: FINE_LOWEST,
        cents: DETUNE_CENTS,
    });
    assert!((octave_up - at_the_limit).abs() < 1e-15);
}

/// Splitting a frequency ratio into bands and rebuilding it gives the same ratio.
///
/// This is what lets a saved patch keep one ratio per operator rather than three band values.
#[test]
fn splitting_a_pitch_and_rebuilding_it_returns_it() {
    let mut worst = 0.0_f64;
    let mut worst_at = 0.0_f64;
    // Spaced logarithmically across the whole range, in equal intervals, because that is how the
    // range is used.
    for i in 0..=4_000 {
        let ratio = LOWEST * (HIGHEST / LOWEST).powf(f64::from(i) / 4_000.0);
        let back = pitch_of(split(ratio));
        let error = ((back - ratio) / ratio).abs();
        if error > worst {
            worst = error;
            worst_at = ratio;
        }
    }
    println!("worst round trip {worst} at x{worst_at}");
    assert!(
        worst < tolerances::A_ROUND_TRIP_KEEPS_A_PITCH_WITHIN,
        "a pitch changed by {worst} on being split and rebuilt, at x{worst_at}"
    );
}

/// A ratio of exactly 1, the note's own pitch, is reachable bit for bit.
///
/// The specification guarantees this exactly rather than to a tolerance, under the project's rule
/// that where a document says two things are identical the test asserts bit-for-bit equality. An
/// operator at ratio 1 is the ordinary case, and 1.0000000004 is not it.
#[test]
fn the_notes_own_pitch_is_exact() {
    let played = pitch_of(PitchBands::default());
    println!("the pitch control opens on x{played}");
    assert!(
        played.to_bits() == 1.0_f64.to_bits(),
        "the opening pitch is {played}, which is not exactly one"
    );

    // It is reachable from a position on the bands, not only as the default: every coarse step,
    // drawn where `position_of_step` puts it, is read back as itself by the page's rule.
    for step in 0..coarse_steps().len() {
        assert_eq!(
            step_at(position_of_step(step)),
            step,
            "coarse step {step} is drawn at a position the page reads as another step"
        );
    }
    let step = step_at(position_of_step(PitchBands::default().step));
    assert_eq!(step, PitchBands::default().step);
    assert_eq!(
        pitch_of(PitchBands {
            step,
            fine: fine_at(0.0),
            cents: cents_at(0.5),
        })
        .to_bits(),
        1.0_f64.to_bits()
    );
}

/// Every ratio between two coarse steps is reachable, because the fine band spans the gap.
///
/// If two neighbouring steps were further apart than the fine band's highest multiplier, the fine
/// band could not bridge them and a range of ratios would be unreachable. The test prints the
/// widest gap it found, so the margin is visible.
#[test]
fn every_pitch_between_two_steps_is_reachable() {
    let steps = coarse_steps();
    let mut widest = 1.0_f64;
    let mut widest_between = (0.0, 0.0);
    for pair in steps.windows(2) {
        let gap = pair[1] / pair[0];
        if gap > widest {
            widest = gap;
            widest_between = (pair[0], pair[1]);
        }
    }
    println!(
        "widest gap between neighbouring steps is x{widest}, between x{} and x{}; the fine band \
         covers up to x{FINE_HIGHEST}",
        widest_between.0, widest_between.1
    );
    assert!(
        widest <= FINE_HIGHEST,
        "the gap from x{} to x{} is x{widest}, which the fine band cannot bridge",
        widest_between.0,
        widest_between.1
    );

    // Then directly: a ratio at the geometric middle of every gap is reached within the round-trip
    // tolerance.
    for pair in steps.windows(2) {
        let between = (pair[0] * pair[1]).sqrt();
        let back = pitch_of(split(between));
        assert!(
            ((back - between) / between).abs() < tolerances::A_ROUND_TRIP_KEEPS_A_PITCH_WITHIN,
            "x{between}, between x{} and x{}, came back as x{back}",
            pair[0],
            pair[1]
        );
    }
}

/// The fine, detune and fixed-frequency bands read back what was set, their ends are their limits,
/// and nothing leaves its range.
#[test]
fn each_band_reads_back_what_was_set() {
    for position in [0.0_f64, 0.25, 0.5, 0.75, 1.0] {
        assert!((position_of_fine(fine_at(position)) - position).abs() < 1e-12);
        assert!((position_of_cents(cents_at(position)) - position).abs() < 1e-12);
        assert!((position_of_fixed_cycles(fixed_cycles_at(position)) - position).abs() < 1e-12);
    }
    // A fixed frequency at or below the band's bottom, zero and negative included, sits at the
    // bottom; one at or above its top sits at the top; NaN sits at the bottom.
    for (cycles, at) in [
        (-5.0, 0.0),
        (0.0, 0.0),
        (0.5, 0.0),
        (FIXED_LOWEST, 0.0),
        (fixed_highest(), 1.0),
        (50_000.0, 1.0),
        (f64::NAN, 0.0),
    ] {
        assert!(
            (position_of_fixed_cycles(cycles) - at).abs() < 1e-12,
            "a fixed frequency of {cycles} Hz sits at {}, not {at}",
            position_of_fixed_cycles(cycles)
        );
    }
    assert!((fine_at(0.0) - FINE_LOWEST).abs() < f64::EPSILON);
    assert!((fine_at(1.0) - FINE_HIGHEST).abs() < f64::EPSILON);
    assert!((cents_at(0.5)).abs() < f64::EPSILON);
    assert!((cents_at(1.0) - DETUNE_CENTS).abs() < f64::EPSILON);
    assert!((cents_at(0.0) + DETUNE_CENTS).abs() < f64::EPSILON);

    // NaN and values far out of range are held rather than propagated.
    assert!(pitch_of(split(f64::NAN)).is_finite());
    assert!(pitch_of(split(1e9)).is_finite());
    assert!(pitch_of(split(-1e9)) >= LOWEST);
    assert!(
        pitch_of(PitchBands {
            step: 9_999,
            fine: f64::NAN,
            cents: f64::NAN,
        })
        .is_finite()
    );
}

/// Which coarse step a position along the band means, by the page's rule.
///
/// The program does not do this arithmetic: the page's coarse dial turns a position into a step
/// with `Math.round(at * (stepsIn() - 1))`, for a drag, a wheel notch and a typed position alike.
/// This is that rule, so that the trip from a step to the position its dial is drawn at and back
/// can be checked here. `Math.round` and `f64::round` agree on every non-negative number.
fn step_at(position: f64) -> usize {
    let last = count_to_f64(coarse_steps().len() - 1);
    whole_count((position.clamp(0.0, 1.0) * last).round())
}
