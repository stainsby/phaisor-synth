//! The distance between two waveforms, as the RMS of their difference, and the Gauss–Legendre
//! rule the waveform's integrals are taken with.

use super::Waveform;
#[cfg(test)]
use super::{Controls, Orientation, prepare, prepare_oriented};

/// Six-point Gauss–Legendre nodes and weights, which integrate a polynomial of degree eleven or
/// less exactly.
const QUADRATURE: [(f64, f64); 6] = [
    (-0.932_469_514_203_152, 0.171_324_492_379_170_4),
    (-0.661_209_386_466_264_5, 0.360_761_573_048_138_6),
    (-0.238_619_186_083_196_9, 0.467_913_934_572_691),
    (0.238_619_186_083_196_9, 0.467_913_934_572_691),
    (0.661_209_386_466_264_5, 0.360_761_573_048_138_6),
    (0.932_469_514_203_152, 0.171_324_492_379_170_4),
];

/// Adds the rule's terms across one panel of the cycle, from `lo` to `hi`, to a running total.
///
/// `term` is given each node's weight scaled by the panel's half-width, and the node's position,
/// and returns that node's contribution. Each term is added to `total` as it is made, in order, so
/// a sum over several panels is the same sum, to the bit, as one written out in a single loop.
/// `lo` and `hi` are phases, from 0 to 1.
pub(super) fn add_across(total: &mut f64, lo: f64, hi: f64, term: impl Fn(f64, f64) -> f64) {
    let (half, middle) = ((hi - lo) / 2.0, lo.midpoint(hi));
    for (position, weight) in QUADRATURE {
        *total += term(weight * half, middle + half * position);
    }
}

/// How far apart two settings are, as the root-mean-square difference between the two
/// waveforms.
///
/// This is a metric: zero exactly when the two settings are identical, the same in either order,
/// and never more than the sum of the distances through a third setting.
///
/// Where the first control is the same in both, this equals the Euclidean distance between the
/// two sets of shape controls' points on the sphere, to within the bound
/// `distance_matches_control_movement_at_a_fixed_interior_point` asserts. Where the first control
/// differs, no such equality is claimed: the correspondence is exact only at a fixed setting of
/// that control.
///
/// implements: CAP.ENGINE.WAVE.DISTANCE
/// uses: CAP.ENGINE.WAVE.PREPARE
#[cfg(test)]
#[must_use]
pub(crate) fn distance(a: Controls, b: Controls) -> f64 {
    distance_between(&prepare(a), &prepare(b))
}

/// How far apart two settings that carry the two switches are, as the root-mean-square difference
/// between the two waveforms actually played.
///
/// The switches are part of the setting here, so a waveform and the same waveform inverted are
/// twice the RMS level of either apart, not zero.
///
/// implements: CAP.ENGINE.WAVE.DISTANCE
/// uses: CAP.ENGINE.WAVE.ORIENT
#[cfg(test)]
#[must_use]
pub(crate) fn distance_oriented(a: (Controls, Orientation), b: (Controls, Orientation)) -> f64 {
    distance_between(&prepare_oriented(a.0, a.1), &prepare_oriented(b.0, b.1))
}

/// How far apart two prepared shapes are, as the root-mean-square difference between them.
///
/// implements: CAP.ENGINE.WAVE.DISTANCE
#[must_use]
pub(crate) fn distance_between(one: &Waveform, other: &Waveform) -> f64 {
    // The difference of two waveforms is a polynomial within any stretch that lies inside a
    // single piece of both, so the cycle is cut at every point where either changes piece.
    // Squared, the difference has degree ten, and the rule above is exact to degree eleven, so
    // this integral is exact, not approximate. The interior points lie strictly inside the cycle,
    // so neither is a negative zero or not a number, and `total_cmp` orders them as `<` would.
    let mut breaks = [0.0, one.interior, other.interior, 1.0];
    breaks.sort_by(f64::total_cmp);

    let mut total = 0.0;
    for window in breaks.windows(2) {
        let (lo, hi) = (window[0], window[1]);
        if hi - lo <= 0.0 {
            continue;
        }
        add_across(&mut total, lo, hi, |weight, at| {
            let difference = one.evaluate_raw(at) - other.evaluate_raw(at);
            weight * difference * difference
        });
    }
    total.max(0.0).sqrt()
}
