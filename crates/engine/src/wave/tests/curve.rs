//! The curve itself: C² continuity at the join and the wrap (test 10), the two quintic Hermite
//! pieces the parameters describe (test 14), and the folded form against the basis route.

use super::{Seeded, phase};
use crate::wave::basis::basis;
use crate::wave::prepare;

/// The slope of each of the six basis functions, written out independently of the code under
/// test rather than differentiated numerically. Restating them here is deliberate: a test that
/// reuses what it tests cannot catch a mistake in it.
fn basis_slope(u: f64) -> [f64; 6] {
    let (u2, u3, u4) = (u * u, u * u * u, u * u * u * u);
    [
        -30.0 * u2 + 60.0 * u3 - 30.0 * u4,
        1.0 - 18.0 * u2 + 32.0 * u3 - 15.0 * u4,
        u - 4.5 * u2 + 6.0 * u3 - 2.5 * u4,
        30.0 * u2 - 60.0 * u3 + 30.0 * u4,
        -12.0 * u2 + 28.0 * u3 - 15.0 * u4,
        1.5 * u2 - 4.0 * u3 + 2.5 * u4,
    ]
}

/// The curvature of each of the six basis functions, likewise written out independently.
fn basis_curvature(u: f64) -> [f64; 6] {
    let (u2, u3) = (u * u, u * u * u);
    [
        -60.0 * u + 180.0 * u2 - 120.0 * u3,
        -36.0 * u + 96.0 * u2 - 60.0 * u3,
        1.0 - 9.0 * u + 18.0 * u2 - 10.0 * u3,
        60.0 * u - 180.0 * u2 + 120.0 * u3,
        -24.0 * u + 84.0 * u2 - 60.0 * u3,
        3.0 * u - 12.0 * u2 + 10.0 * u3,
    ]
}

/// Test 10: the waveform is smooth where the two pieces of the cycle join and where the end of
/// the cycle wraps to its start.
///
/// Smooth means the value, slope and curvature are all continuous, what the specification calls
/// C² continuity. The join and the wrap are the two places that could fail, so those are the two
/// places checked, for 500 shapes.
///
/// This compares the two pieces directly at the point where they meet, rather than sampling the
/// waveform either side of it. Sampling cannot settle the question: estimating a curvature from a
/// handful of values carries an error of a few per cent wherever the pieces are narrow, which
/// swamps the quantity measured. Comparing the pieces can, exactly, and the tolerance below is a
/// few rounding steps rather than a few per cent.
#[test]
fn the_waveform_is_smooth_at_the_join_and_at_the_wrap() {
    let mut rng = Seeded::new(13_579_246);
    for _ in 0..500 {
        let shape = prepare(rng.controls());
        let (first_width, second_width) = (shape.interior(), 1.0 - shape.interior());
        let [first, second] = shape.pieces();

        // The value, slope and curvature of one piece at one of its ends, in the time of the
        // whole cycle rather than of the piece.
        let state = |piece: &[f64; 6], width: f64, u: f64| {
            let dot = |weights: [f64; 6]| (0..6).map(|i| piece[i] * weights[i]).sum::<f64>();
            [
                dot(basis(u).into()),
                dot(basis_slope(u)) / width,
                dot(basis_curvature(u)) / (width * width),
            ]
        };

        let places = [
            (
                "the join",
                state(&first, first_width, 1.0),
                state(&second, second_width, 0.0),
            ),
            (
                "the wrap",
                state(&second, second_width, 1.0),
                state(&first, first_width, 0.0),
            ),
        ];
        for (place, before, after) in places {
            for (which, (left, right)) in ["value", "slope", "curvature"]
                .iter()
                .zip(before.iter().zip(after.iter()))
            {
                let scale = 1.0 + left.abs().max(right.abs());
                assert!(
                    (left - right).abs() <= 1e-9 * scale,
                    "the {which} does not match across {place}: {left} against {right}"
                );
            }
        }
    }
}

/// Test 14: the waveform is exactly the two quintic Hermite pieces its parameters describe.
///
/// The four controls map back to the six quintic Hermite parameters of each piece: this rebuilds
/// the waveform from those six numbers per piece, the value, slope and curvature at each end, and
/// compares it with the layer's route through the basis functions, to the bit.
///
/// It also pins the one number that is not free. The value at the start of the cycle is zero and
/// cannot be anything else. Six numbers describe the pieces; one is pinned to zero and two are used
/// by the guarantees, leaving three shape numbers and the position of the join. The pin matters: it
/// makes a note begin at a zero crossing and so start without a click, which `CMP.IO` relies on,
/// and it costs 8.5 parts per million of reachable sine-likeness.
///
/// It compares with the basis route, not with `Waveform::evaluate`, the function that produces the
/// output. `Waveform::evaluate` evaluates the same curve as one quintic in the power basis instead
/// of six basis functions: the same mathematics, not the same bits, so an exact comparison with it
/// is not possible. The output path therefore has no exact test against its Hermite description;
/// `the_folded_curve_agrees_with_the_basis_route` bounds the difference instead, which is weaker
/// and is the price of the power-basis form.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the pinned value is exactly zero, and the rebuilt curve is the same arithmetic"
)]
fn the_waveform_is_the_two_quintic_pieces_its_parameters_describe() {
    let mut rng = Seeded::new(31_415_926);
    for _ in 0..200 {
        let shape = prepare(rng.controls());
        let [first, second] = shape.pieces();

        assert_eq!(
            first[0], 0.0,
            "the value at the start of the cycle must be zero, so a note starts silently"
        );
        assert_eq!(second[3], 0.0, "and the cycle must come back to it");

        for step in 0..64 {
            let at = (f64::from(step) + 0.5) / 64.0;
            let (piece, within) = if at < shape.interior() {
                (&first, at / shape.interior())
            } else {
                (&second, (at - shape.interior()) / (1.0 - shape.interior()))
            };
            let rebuilt: f64 = (0..6)
                .map(|which| piece[which] * basis(within)[which])
                .sum();
            assert_eq!(
                rebuilt,
                shape.evaluate_through_the_basis(phase(at)),
                "the waveform is not what its own six Hermite numbers describe at {at}"
            );
        }
    }
}

/// `Waveform::evaluate`, one quintic per piece in the power basis, agrees with the route through
/// the six basis functions to within 1e-11, over 2,000 shapes at 512 phases each.
///
/// `Waveform::evaluate` evaluates the same curve with the fixed matrix folded into the
/// coefficients at preparation: the same mathematics, not the same bits. This states how far apart
/// the two may be and fails if that grows.
///
/// The bound is absolute, and in effect relative to the waveform's size, which is near one because
/// the layer guarantees a mean square of one. For scale, the least significant bit of a 24-bit
/// recording is about 6e-8, so the bound is several orders of magnitude below anything audible or
/// recordable.
#[test]
fn the_folded_curve_agrees_with_the_basis_route() {
    /// Measured 1.28e-13 over the sweep below. Set with room above the measurement so that an
    /// ordinary change to the layer does not trip it, and far below anything audible.
    const AGREEMENT: f64 = 1e-11;

    let mut rng = Seeded::new(31_415_926);
    let mut worst = 0.0f64;
    let mut worst_where = String::new();
    for _ in 0..2_000 {
        let shape = prepare(rng.controls());
        for step in 0..512 {
            let at = phase(f64::from(step) / 512.0);
            let folded = shape.evaluate(at);
            let through = shape.evaluate_through_the_basis(at);
            let apart = (folded - through).abs();
            if apart > worst {
                worst = apart;
                worst_where = format!("{shape:?} at {at:?}: {folded} against {through}");
            }
        }
    }
    println!("the two routes were never further apart than {worst}, at {worst_where}");
    assert!(
        worst <= AGREEMENT,
        "the folded curve and the basis route disagree by {worst}, above the {AGREEMENT} this \
         layer allows. The two are the same mathematics, so this means one of them has changed."
    );
}
