//! Conversions between counts and `f64`, and from a count to the player's stream position, each
//! named for the kind of value it carries.
//!
//! Measurement code converts in five recurring ways: a count of samples, bins, windows or
//! readings to `f64`; a span of time at a sample rate to a whole number of samples; a count of
//! samples at a sample rate back to a span of time; a non-negative `f64`, already rounded where
//! rounding is meant, back to a count; and a count of samples to the stream position the player
//! counts in. Each is an `as` cast or a division whose behaviour at the ends of its range is the
//! one wanted, written here once with that behaviour stated rather than at every use.

use phaisor_engine::op::Span;
use phaisor_engine::render::SampleRate;

#[cfg(test)]
mod tests;

/// A count or an index, such as the samples in a window or the readings in a sweep, as `f64`.
///
/// Exact for every value below 2^53. The counts this crate converts are block, window and
/// recording lengths and the places within them, which are below 2^32.
#[expect(
    clippy::cast_precision_loss,
    reason = "exact below 2^53, and every count converted here is a length or a place within one"
)]
#[inline]
#[must_use]
pub const fn count_to_f64(count: usize) -> f64 {
    count as f64
}

/// The whole samples in `seconds` at `rate`, truncated towards zero.
///
/// Saturates at both ends: a negative or not-a-number span gives none, and one longer than
/// `usize::MAX` samples gives `usize::MAX`.
#[inline]
#[must_use]
pub fn samples_in(seconds: f64, rate: f64) -> usize {
    to_count(seconds * rate)
}

/// How long `samples` samples last at `rate`: the length of a render, so that another can be made
/// as long.
///
/// # Panics
///
/// Where the length is too long to be a finite number, which takes a rate below about 10^-289 Hz,
/// 2^64 over the largest `f64`: no sample rate is near it.
#[must_use]
pub fn length_of(samples: usize, rate: SampleRate) -> Span {
    Span::new(count_to_f64(samples) / rate.get())
        .expect("a count of samples over a sample rate is a length of time")
}

/// A non-negative value as a count, truncating towards zero.
///
/// Callers round or take the ceiling first where that is what they mean. Saturates at both ends: a
/// negative value or not-a-number gives 0, and a value beyond `usize::MAX` gives `usize::MAX`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "truncation towards zero, saturating at both ends, is the conversion wanted"
)]
#[inline]
#[must_use]
pub const fn to_count(value: f64) -> usize {
    value as usize
}

/// A count of samples as a stream position, which the player counts as `u64`: the place in the
/// stream a block starts or a message is applied.
///
/// Lossless: `usize` is no wider than 64 bits on any target Rust supports.
#[inline]
#[must_use]
pub const fn stream_position(samples: usize) -> u64 {
    samples as u64
}
