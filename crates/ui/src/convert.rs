//! Conversions between integers and `f64`, each named for the one kind of value it carries.
//!
//! The interface converts in two recurring ways: a count or an index (points along a curve, steps
//! of a band, rows and columns of the algorithm drawing) to `f64` for drawing arithmetic, and a
//! non-negative size in pixels back to a whole count. Each is an `as` cast whose behaviour at the
//! ends of its range is the one wanted, written here once with that behaviour stated rather than at
//! every use.

/// A count or an index as `f64`.
///
/// Exact for every value below 2^53. The counts converted here are points along a drawn curve,
/// steps of a band, operators and the rows and columns they are drawn in, all far below that.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact below 2^53, and every count converted here is a few thousand at most"
)]
#[inline]
#[must_use]
pub(crate) const fn count_to_f64(count: usize) -> f64 {
    count as f64
}

/// The whole part of a non-negative value, as a count.
///
/// Truncates towards zero and saturates: a negative value or not-a-number gives 0, and a value
/// past `usize::MAX` gives `usize::MAX`. The values converted are sizes in pixels.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "truncation towards zero, saturating at both ends, is the conversion wanted"
)]
#[inline]
#[must_use]
pub(crate) const fn whole_count(value: f64) -> usize {
    value as usize
}
