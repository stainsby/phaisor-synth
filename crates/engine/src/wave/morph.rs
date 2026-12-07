//! Morphing from one setting to another at constant RMS level.
//!
//! Specified and tested, and called by nothing in the instrument, so it is compiled for the tests
//! alone and the library carries no code its callers never reach.

use super::sphere::{controls_for, dot, normalised, sphere_point};
use super::{Controls, Orientation, Unit, fold, unfold};

/// The controls partway along the morph from one setting to another.
///
/// The path is the one on which the layer's guarantees keep holding: the RMS level does not sag
/// anywhere along the morph. At a blend of 0 the result is `from` exactly; at 1 it is `to`
/// exactly.
///
/// This does not guarantee that a fast morph is free of clicks. That is a property of the sample
/// stream over time, which belongs to the renderer; the specification records the gap.
///
/// implements: CAP.ENGINE.WAVE.MORPH
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "the ends are returned untouched, so that they are the settings given to the bit"
)]
pub(crate) fn morph(from: Controls, to: Controls, blend: Unit) -> Controls {
    if blend.get() == 0.0 {
        return from;
    }
    if blend.get() == 1.0 {
        return to;
    }

    let s = blend.get();
    let interior = Unit(from.interior.get() + s * (to.interior.get() - from.interior.get()));
    let shape = controls_for(slerp(sphere_point(from), sphere_point(to), s));
    Controls { interior, shape }
}

/// The setting partway along the morph from one setting with switches to another.
///
/// The path is the one [`morph`] takes between the two waveforms actually played: each end is
/// unfolded to the controls over their whole range that play it, the morph is made there, and the
/// point reached is folded back onto the narrowed dials. So the RMS level holds all along it, as
/// for [`morph`], and the switches change partway wherever the path leaves the narrowed region. At
/// a blend of 0 the result is `from` exactly, and at 1 `to` exactly.
///
/// implements: CAP.ENGINE.WAVE.MORPH
/// uses: CAP.ENGINE.WAVE.FOLD
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "the ends are returned untouched, so that they are the settings given to the bit"
)]
pub(crate) fn morph_oriented(
    from: (Controls, Orientation),
    to: (Controls, Orientation),
    blend: Unit,
) -> (Controls, Orientation) {
    if blend.get() == 0.0 {
        return from;
    }
    if blend.get() == 1.0 {
        return to;
    }
    fold(morph(unfold(from.0, from.1), unfold(to.0, to.1), blend))
}

/// The path along the sphere between two points (spherical linear interpolation), at a fraction
/// of the way along.
///
/// Moving along the sphere rather than straight through it is what keeps the RMS level constant:
/// every point on the sphere is a shape of RMS level one, and a straight line between two of them
/// would dip inside, where the RMS level is lower.
///
/// The arc runs all the way to `to`, however far apart the two are. Each point is one waveform and
/// its antipode is that waveform inverted, a different sound, so the quaternion practice of
/// heading for whichever of `to` and `-to` is nearer would end the path at the wrong waveform.
fn slerp(from: [f64; 4], to: [f64; 4], fraction: f64) -> [f64; 4] {
    /// How near the two ends' dot product may come to ±1 before the arc formula is replaced: its
    /// divisor is the sine of the angle between them, and here that is about 1.4e-6.
    const NEARLY: f64 = 1e-12;
    let along = dot(&from, &to).clamp(-1.0, 1.0);

    let blended: [f64; 4] = if along > 1.0 - NEARLY {
        // The two are all but identical; the arc and the straight line agree to well within the
        // arithmetic, and the straight line has no small divisor in it.
        std::array::from_fn(|i| from[i] + fraction * (to[i] - from[i]))
    } else if along < NEARLY - 1.0 {
        // Opposite points, a waveform and its inversion: every great circle through both is a
        // shortest path, and none is preferred. The one through `quarter_turn(from)` is taken, so
        // the same two ends always give the same path, and it ends within the arithmetic of `to`.
        let side = quarter_turn(from);
        let angle = std::f64::consts::PI * fraction;
        std::array::from_fn(|i| angle.cos() * from[i] + angle.sin() * side[i])
    } else {
        let angle = along.acos();
        let (leading, trailing) = (
            ((1.0 - fraction) * angle).sin() / angle.sin(),
            (fraction * angle).sin() / angle.sin(),
        );
        std::array::from_fn(|i| leading * from[i] + trailing * to[i])
    };
    // Each branch gives a unit vector to within rounding, which this removes; none can give a
    // vector of no length.
    normalised(blended).unwrap_or(blended)
}

/// A point a quarter turn from `point` on the sphere, at right angles to it.
///
/// Each pair of coordinates is turned a quarter turn in its own plane, which keeps the length and
/// makes the dot product with `point` exactly zero.
fn quarter_turn(point: [f64; 4]) -> [f64; 4] {
    [-point[1], point[0], -point[3], point[2]]
}
