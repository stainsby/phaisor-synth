//! Tests of the level arithmetic on signals whose levels are known exactly.

use super::{amplitude_db, amplitude_ratio, energy, peak, power_db, power_ratio, rms};

/// The peak is the largest magnitude, of either sign; nothing has none.
#[test]
#[expect(clippy::float_cmp, reason = "a peak is one of the samples, exactly")]
fn the_peak_is_the_largest_magnitude() {
    assert_eq!(peak(&[0.25, -0.75, 0.5]), 0.75);
    assert_eq!(peak(&[]), 0.0);
}

/// A full-scale square wave has an energy of one per sample and an RMS of one; nothing has an RMS
/// of nought rather than not-a-number.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "squares and sums of ±1 and the square root of 1 are exact"
)]
fn a_full_scale_square_has_unit_rms() {
    let square = [1.0, -1.0, 1.0, -1.0];
    assert_eq!(energy(&square), 4.0);
    assert_eq!(rms(&square), 1.0);
    assert_eq!(rms(&[]), 0.0);
}

/// Twice the power is 3.01 dB, twice the amplitude 6.02 dB, and each conversion undoes the other.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the logarithm of a power of ten is exact in IEEE arithmetic"
)]
fn decibels_convert_both_ways() {
    assert!((power_db(2.0) - 3.010_3).abs() < 1e-4);
    assert!((amplitude_db(2.0) - 6.020_6).abs() < 1e-4);
    assert_eq!(power_db(100.0), 20.0);
    assert_eq!(amplitude_db(100.0), 40.0);
    for decibels in [-80.0, -6.0, 0.0, 12.5] {
        assert!((power_db(power_ratio(decibels)) - decibels).abs() < 1e-12);
        assert!((amplitude_db(amplitude_ratio(decibels)) - decibels).abs() < 1e-12);
    }
}
