//! Conversions between integers and `f64`, each named for the one kind of value it carries.
//!
//! The engine converts in a few recurring ways: a count of samples, taps or table entries to `f64`;
//! a non-negative `f64` to the count or table index it has reached; and a moment measured in grid
//! steps to the step's number. Each is an `as` cast whose behaviour at the ends of its range is
//! what the engine wants, and each is written here once, with that behaviour stated, rather than at
//! every use.

/// A count or an index as `f64`.
///
/// Exact for every value below 2^53. The counts the engine converts are samples in a block, filter
/// taps, delay-line lengths and table entries, all far below that.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact below 2^53, and every count converted here is a block, delay or table length"
)]
#[inline]
#[must_use]
pub(crate) const fn count_to_f64(count: usize) -> f64 {
    count as f64
}

/// The whole part of a non-negative value, as a count or table index.
///
/// Truncates towards zero and saturates: a negative value or not-a-number gives 0, and a value
/// past `usize::MAX` gives `usize::MAX`. Callers bound the result to their own table length.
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

/// A position on a grid of steps, as the number of the step it falls in.
///
/// `value` is expected to be already rounded down. The conversion saturates: a value beyond
/// either end of `i64` gives that end, and not-a-number gives 0. Code that steps through a grid
/// bounds its work by the distance between step numbers, never by the numbers themselves, so a
/// saturated step is safe.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a saturating conversion is wanted; the value is already rounded down"
)]
#[inline]
#[must_use]
pub(crate) const fn step_number(value: f64) -> i64 {
    value as i64
}

/// A step number as `f64`, exact for every step below 2^53 in magnitude.
///
/// A step on the 49,096 Hz feedback grid reaches 2^53 after about 5,800 years of one note.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact below 2^53 in magnitude, which no step reached within a note approaches"
)]
#[inline]
#[must_use]
pub(crate) const fn step_to_f64(step: i64) -> f64 {
    step as f64
}
