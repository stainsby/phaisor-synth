//! Decibels and the gains they stand for.
//!
//! Every level the screen reads or takes in decibels is converted here, so that a reading and the
//! value typed back from it go through the same arithmetic.

/// The gain a level in decibels stands for: 10^(dB / 20).
#[must_use]
pub(crate) fn gain_of(decibels: f64) -> f64 {
    10.0_f64.powf(decibels / 20.0)
}

/// The level in decibels of a gain: 20 log10(gain). A gain of zero is negative infinity.
#[must_use]
pub(crate) fn decibels_of(gain: f64) -> f64 {
    20.0 * gain.log10()
}
