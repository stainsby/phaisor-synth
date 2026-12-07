//! The three shape controls measured from a sine: Departure, Bearing and Tilt.

use std::f64::consts::{PI, TAU};

use crate::convert::count_to_f64;

use super::basis::Whitening;
use super::distance::add_across;
use super::sphere::{controls_for, dot, normalised, sphere_point};
use super::{Controls, Unit, Waveform};

/// How finely each piece of the cycle is cut when the sine is projected onto the coordinates.
///
/// The six-point rule integrates a polynomial of degree eleven exactly, and the thing being
/// integrated here is a quintic times a sine, which is not a polynomial at all. Cutting each piece
/// into this many panels first is what makes the answer exact to the arithmetic rather than to the
/// rule.
const PROJECTION_PANELS: usize = 8;

/// How close to either end of Departure a point may be and still have its direction read as the
/// one the player already had, as an angle in radians.
///
/// Close to an end the direction is the difference between two nearly equal points divided by a
/// nearly zero number, so the result is rounding rather than direction. A guard of 1e-9 lets the
/// default tone, which is the sine to within the accuracy of the projection, report a direction
/// that is pure noise. This bound is where the arithmetic still has three good digits.
const AT_A_POLE: f64 = 1e-4;

/// The point on the sphere whose waveform is the most like a sine, at a given Knot.
///
/// The four coordinates are orthonormal in the mean-square sense (that is what the whitening in
/// preparation does), so the closest unit point to a sine is the sine projected onto them and
/// scaled back to length one. A search at the middle Knot, posed as an eigenvector problem, finds
/// the same point to nine decimal places, because a rank-one eigenvector problem is a projection.
///
/// It moves as the Knot moves: measured on 2026-08-12, by 49.082 degrees across the Knot's range,
/// symmetrically about the middle, as `where_the_sine_sits_on_the_sphere` prints. The controls
/// follow it deliberately rather than being measured from one fixed point, because a control named
/// for something it does not measure at the ends of its range is worse than one that is harder to
/// explain.
///
/// implements: CAP.ENGINE.WAVE.SINE
#[must_use]
pub(crate) fn sine_pole(interior_control: Unit) -> [f64; 4] {
    // The four axes share one interior point, so they share one factorisation.
    let whitening = Whitening::at(interior_control);
    let found = std::array::from_fn(|axis| {
        let mut point = [0.0; 4];
        point[axis] = 1.0;
        overlap_with_sine(&whitening.waveform(point))
    });
    // A zero vector is unreachable with the waveforms this layer makes, since every coordinate has
    // some overlap with a sine; dividing by it would be a fault waiting for one that could.
    normalised(found).unwrap_or([1.0, 0.0, 0.0, 0.0])
}

/// How much a shape overlaps a sine at the fundamental, per unit of RMS level.
fn overlap_with_sine(shape: &Waveform) -> f64 {
    let panels = count_to_f64(PROJECTION_PANELS);
    let mut total = 0.0;
    for (lo, hi) in [(0.0, shape.interior), (shape.interior, 1.0)] {
        let step = (hi - lo) / panels;
        for panel in 0..PROJECTION_PANELS {
            let (from, to) = (
                lo + step * count_to_f64(panel),
                lo + step * count_to_f64(panel + 1),
            );
            add_across(&mut total, from, to, |weight, at| {
                weight * shape.evaluate_raw(at) * (TAU * at).sin()
            });
        }
    }
    total * 2.0
}

/// Three directions orthogonal to the sine and to each other.
///
/// It must be smooth as the Knot moves: a frame that jumped would make the controls jump with it.
/// It is Gram–Schmidt on three of the four coordinate axes, which is well conditioned everywhere
/// because the sine's first coordinate never falls below 0.889 across the Knot's whole range, so
/// the sine and those three axes are never close to linearly dependent.
fn frame_about(pole: [f64; 4]) -> [[f64; 4]; 3] {
    let mut frame = [[0.0; 4]; 3];
    for (index, axis) in (1..4).enumerate() {
        let mut next = [0.0; 4];
        next[axis] = 1.0;
        for base in std::iter::once(&pole).chain(&frame[..index]) {
            let along = dot(&next, base);
            for (value, component) in next.iter_mut().zip(base) {
                *value -= along * component;
            }
        }
        frame[index] = normalised(next).unwrap_or(next);
    }
    frame
}

/// The three shape controls, measured from the sine.
///
/// `departure` is how far the tone is from a sine: none at 0, no energy at the fundamental at a
/// half, and the sine again, inverted, at 1. `bearing` and `tilt` are the direction of the
/// departure: a direction in this space needs two angles, as a direction on the earth needs a
/// bearing and an elevation. `bearing` runs a whole turn and wraps; `tilt` runs a half turn and
/// does not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FromSine {
    /// How far from a sine, from 0 to 1.
    pub departure: Unit,
    /// Which way it departed: an angle that wraps.
    pub bearing: Unit,
    /// The other angle of that direction.
    pub tilt: Unit,
}

/// The point on the sphere these three controls choose, at a given Knot.
///
/// implements: CAP.ENGINE.WAVE.SINE
#[must_use]
pub(crate) fn point_from_sine(interior_control: Unit, from: FromSine) -> [f64; 4] {
    let pole = sine_pole(interior_control);
    let frame = frame_about(pole);
    let away = PI * from.departure.get();
    let tilt = PI * from.tilt.get();
    let bearing = TAU * from.bearing.get();
    let direction = [
        tilt.sin() * bearing.cos(),
        tilt.sin() * bearing.sin(),
        tilt.cos(),
    ];
    std::array::from_fn(|index| {
        away.cos() * pole[index]
            + away.sin()
                * (direction[0] * frame[0][index]
                    + direction[1] * frame[1][index]
                    + direction[2] * frame[2][index])
    })
}

/// The three controls that choose a given point, at a given Knot.
///
/// `held` is what the two direction controls fall back on, and it is part of the contract, not an
/// implementation detail. At either end of the departure there is no direction to choose, for the
/// reason a compass is useless at a pole, so a reading taken there has to come from somewhere.
/// Returning the values the player already had stops the two rings jumping elsewhere when the
/// departure passes through an end.
///
/// implements: CAP.ENGINE.WAVE.SINE
#[must_use]
pub(crate) fn sine_from_point(interior_control: Unit, point: [f64; 4], held: FromSine) -> FromSine {
    let pole = sine_pole(interior_control);
    let frame = frame_about(pole);

    let along = dot(&point, &pole).clamp(-1.0, 1.0);
    let away = along.acos();
    let departure = Unit((away / PI).clamp(0.0, 1.0));

    if !(AT_A_POLE..=PI - AT_A_POLE).contains(&away) {
        return FromSine {
            departure,
            bearing: held.bearing,
            tilt: held.tilt,
        };
    }
    let direction: [f64; 3] = std::array::from_fn(|index| {
        let piece = point
            .iter()
            .zip(&pole)
            .zip(&frame[index])
            .fold(0.0, |piece, ((p, q), f)| piece + (p - along * q) * f);
        piece / away.sin()
    });
    let tilt = Unit((direction[2].clamp(-1.0, 1.0).acos() / PI).clamp(0.0, 1.0));
    let bearing = Unit(
        (direction[1].atan2(direction[0]) / TAU)
            .rem_euclid(1.0)
            .clamp(0.0, 1.0),
    );
    FromSine {
        departure,
        bearing,
        tilt,
    }
}

/// The three shape controls a point on the sphere corresponds to, measured from the sine.
///
/// The whole conversion, so that nothing outside this layer has to know the sphere exists.
///
/// implements: CAP.ENGINE.WAVE.SINE
#[must_use]
pub fn sine_of(controls: Controls, held: FromSine) -> FromSine {
    sine_from_point(controls.interior, sphere_point(controls), held)
}

/// The four controls that these three, and a Knot, choose.
///
/// implements: CAP.ENGINE.WAVE.SINE
#[must_use]
pub fn controls_from_sine(interior: Unit, from: FromSine) -> Controls {
    Controls {
        interior,
        shape: controls_for(point_from_sine(interior, from)),
    }
}
