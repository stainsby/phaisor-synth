//! Conversions between integers and `f64`, each named for the one kind of value it carries.
//!
//! The player converts in three recurring ways: a count of samples in a block to `f64`, a stream
//! position or a span of samples to `f64`, and a non-negative length in samples back to a whole
//! count. Each is an `as` cast whose behaviour at the ends of its range is the one wanted, written
//! here once with that behaviour stated rather than at every use.

/// A count or an index, such as the samples in a block, as `f64`.
///
/// Exact for every value below 2^53; the counts converted here are block lengths and positions
/// within a block.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact below 2^53, and every count converted here is a block length or an index in one"
)]
#[inline]
#[must_use]
pub(crate) const fn count_to_f64(count: usize) -> f64 {
    count as f64
}

/// A stream position, or a span between two of them, in samples, as `f64`.
///
/// Exact below 2^53 samples, which at 192 kHz is about 1,500 years of one stream.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact below 2^53 samples, which no stream approaches"
)]
#[inline]
#[must_use]
pub(crate) const fn position_to_f64(position: u64) -> f64 {
    position as f64
}

/// A non-negative length in samples as a whole count, truncating towards zero.
///
/// Saturates at both ends: a negative value or not-a-number gives 0, and a value beyond
/// `u32::MAX` gives `u32::MAX`, which at any audio rate is longer than a day. Callers round first
/// where rounding is what they mean.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "truncation towards zero, saturating at both ends, is the conversion wanted"
)]
#[inline]
#[must_use]
pub(crate) const fn whole_samples(value: f64) -> u32 {
    value as u32
}

/// A non-negative length in samples as a whole count, as [`whole_samples`] gives it, for indexing
/// and sizing in the tests.
#[cfg(test)]
pub(crate) fn whole_count(value: f64) -> usize {
    usize::try_from(whole_samples(value)).expect("a u32 fits in a usize")
}
