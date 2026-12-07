//! The waveform: the shape of one cycle of an operator's output.
//!
//! Component `CMP.ENGINE.WAVE`, specified in `docs/specifications/CMP.ENGINE.WAVE.md`.
//!
//! # How the shape is described
//!
//! The cycle is divided into two pieces by a single movable point, the interior point. Across each
//! piece the waveform is a quintic Hermite segment, fixed by the value, slope and curvature at each
//! end, and the pieces are joined so that all three match at the join and at the wrap: the waveform
//! is C² continuous.
//!
//! Six numbers describe the two pieces: the value, slope and curvature at the start of the cycle
//! and at the interior point. The value at the start is pinned at zero, so that a note starts at a
//! zero crossing. Of the remaining five, one is used to make the mean zero (no DC offset) and one
//! to fix the RMS level at one, leaving three. Those three are the shape controls; the position of
//! the interior point is the fourth control.
//!
//! The guarantees are therefore not features that have to be maintained: a shape that violates
//! them cannot be expressed at all.

mod basis;
mod distance;
#[cfg(test)]
mod morph;
mod orientation;
mod sine;
mod sphere;
#[cfg(test)]
mod tests;
mod travel;

pub use basis::prepare;
pub(crate) use distance::distance_between;
#[cfg(test)]
pub(crate) use distance::{distance, distance_oriented};
#[cfg(test)]
pub(crate) use morph::{morph, morph_oriented};
pub(crate) use orientation::KNOT_REACH;
pub use orientation::{DEPARTURE_REACH, Orientation, fold, fold_oriented, prepare_oriented};
#[cfg(test)]
pub(crate) use orientation::{is_on_the_narrowed_dials, unfold};
pub use sine::{FromSine, controls_from_sine, sine_of};
#[cfg(test)]
pub(crate) use sine::{point_from_sine, sine_from_point};
#[cfg(test)]
pub(crate) use tests::CREST_BOUND;
#[cfg(test)]
pub(crate) use travel::Control;
pub use travel::Travel;

/// The four control values that produce the most sine-like waveform this layer can make.
///
/// In order: where the interior point sits, then the three shape controls. At these settings
/// 99.9983% of the waveform's energy is at the fundamental, as close to a sine as a two-piece
/// quintic can come.
///
/// One constant, read by the engine and the interface alike, so that their default tones cannot
/// diverge. A default with little energy at the fundamental is heard mostly an octave up rather
/// than at the key played.
///
/// Found by maximising the waveform's overlap with a sine at the fundamental over the whole
/// four-control range. For a fixed interior point the waveform is linear in the free coordinates
/// and the RMS level constraint is a quadratic form, so the best shape at each interior point is
/// an eigenvector problem with an exact answer; only the interior point itself needs searching.
/// Three of the four numbers come out exactly round, a half, a quarter and three quarters; the
/// first shape control's is irrational as far as the search can tell.
/// `the_default_shape_is_the_most_sine_like_one` re-derives it on every run and fails if anything
/// beats it.
pub const MOST_LIKE_A_SINE: [f64; 4] = [0.5, 0.180_288_525_753, 0.25, 0.75];

crate::bounded! {
    /// A number from 0 to 1 inclusive.
    ///
    /// The specification says the layer's preconditions are enforced by the type of the input,
    /// "which cannot hold a number outside 0 to 1, so there is no runtime failure to handle".
    /// This is that type. A bad value is rejected once, here, at the boundary.
    pub struct Unit(f64) where |value| (0.0..=1.0).contains(&value);
}

impl Unit {
    /// Zero.
    pub const ZERO: Self = Self(0.0);
    /// One half.
    pub const HALF: Self = Self(0.5);
    /// One.
    pub const ONE: Self = Self(1.0);
}

crate::bounded! {
    /// A phase within one cycle: from 0 up to but not including 1.
    ///
    /// Wrapping a phase that has run past the end of the cycle is the caller's job. The
    /// specification gives the reason: the caller is a phase-modulated oscillator, and has a
    /// cheaper way to wrap than this layer could offer.
    pub struct Phase(f64) where |value| (0.0..1.0).contains(&value);
}

impl Phase {
    /// The start of the cycle, where every prepared waveform is exactly zero.
    pub const ZERO: Self = Self(0.0);
}

/// The four controls that choose a waveform.
///
/// The first sets where the single interior point sits within the cycle, in effect a skew or
/// duty-cycle control. The other three choose the shape. All four run from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Controls {
    /// Where the interior point sits within the cycle.
    pub interior: Unit,
    /// The three that choose the shape.
    pub shape: [Unit; 3],
}

/// A prepared waveform: everything needed to produce samples, and nothing else.
///
/// Produced by [`prepare`], which does the expensive work once when the controls move, so that
/// [`Waveform::evaluate`] stays cheap enough to call for every sample of every voice.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waveform {
    /// Where the interior point sits, after the guard that keeps it off the ends of the cycle.
    interior: f64,
    /// The five amplitudes the two pieces are built from, in the order (slope at 0, curvature at
    /// 0, value at the interior point, slope there, curvature there). The value at 0 is zero by
    /// construction, and the cycle repeats, so the value, slope and curvature at 1 are those at 0.
    amplitudes: [f64; 5],
    /// Each piece as a plain quintic in the phase within it, lowest power first.
    ///
    /// Each of the six basis functions is a fixed quintic, so a weighted sum of six is one quintic.
    /// Collecting the terms when the shape is prepared turns six polynomial evaluations and a dot
    /// product per sample into five fused multiply-adds.
    ///
    /// The mathematics is that of the six basis functions and the rounding is not, so the two
    /// differ in the last bits. `the_folded_curve_agrees_with_the_basis_route` bounds the
    /// difference.
    powers: [[f64; 6]; 2],
}

/// The two quantities the layer's guarantees are stated in.
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Measurement {
    /// The waveform's mean over one cycle: zero to within the bound
    /// `the_average_over_a_cycle_is_zero` asserts.
    pub(crate) mean: f64,
    /// The waveform's mean square over one cycle: one to within the bound `the_loudness_is_one`
    /// asserts.
    pub(crate) mean_square: f64,
}
