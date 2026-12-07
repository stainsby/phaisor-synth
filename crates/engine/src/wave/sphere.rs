//! Points on the unit sphere in four dimensions: the three shape controls' map onto it and back,
//! and the vector arithmetic on its points.
//!
//! Every point on the sphere is a waveform of RMS level one, and the whitening in preparation
//! makes the sphere's own distance the RMS difference between waveforms at one interior point.

use std::f64::consts::TAU;

use super::{Controls, Unit};

/// The point on the unit sphere that the three shape controls choose.
///
/// Shoemake's map, which spreads three numbers from 0 to 1 evenly over the sphere. Combined with
/// the whitening, equal movement on a control gives equal change in the waveform.
pub(super) fn sphere_point(controls: Controls) -> [f64; 4] {
    let [u1, u2, u3] = controls.shape.map(Unit::get);
    let (near, far) = ((1.0 - u1).sqrt(), u1.sqrt());
    let (angle_a, angle_b) = (TAU * u2, TAU * u3);
    [
        near * angle_a.sin(),
        near * angle_a.cos(),
        far * angle_b.sin(),
        far * angle_b.cos(),
    ]
}

/// The reverse of [`sphere_point`]: the three shape controls that choose a given point.
pub(super) fn controls_for(point: [f64; 4]) -> [Unit; 3] {
    let u1 = (point[2] * point[2] + point[3] * point[3]).clamp(0.0, 1.0);
    let turn = |sine: f64, cosine: f64| (sine.atan2(cosine) / TAU).rem_euclid(1.0).clamp(0.0, 1.0);
    [
        Unit(u1),
        Unit(turn(point[0], point[1])),
        Unit(turn(point[2], point[3])),
    ]
}

/// The dot product of two points, summed in order.
pub(super) fn dot(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// A vector scaled to unit length, or `None` if it has no length to scale.
pub(super) fn normalised(vector: [f64; 4]) -> Option<[f64; 4]> {
    let length = dot(&vector, &vector).sqrt();
    (length > 0.0).then(|| vector.map(|value| value / length))
}
