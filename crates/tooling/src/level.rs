//! The level arithmetic the measurements share: peak, energy, RMS, and decibels.
//!
//! Each function is the one expression every measurement here uses for its quantity, so two figures
//! of the same quantity are computed the same way, to the bit. Energy and power ratios take
//! `10 log10`, amplitude ratios `20 log10`.

#[cfg(test)]
mod tests;

/// The largest magnitude among the samples; 0 where there are none.
#[must_use]
pub fn peak(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0_f64, |most, v| most.max(v.abs()))
}

/// The sum of the squares of the samples.
#[must_use]
pub fn energy(samples: &[f64]) -> f64 {
    samples.iter().map(|v| v * v).sum()
}

/// The root mean square of the samples; 0 where there are none.
#[must_use]
pub fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    (energy(samples) / crate::convert::count_to_f64(samples.len())).sqrt()
}

/// A ratio of energies or powers, in decibels.
#[must_use]
pub fn power_db(ratio: f64) -> f64 {
    10.0 * ratio.log10()
}

/// A ratio of amplitudes, in decibels.
#[must_use]
pub fn amplitude_db(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// Decibels as a ratio of energies or powers.
#[must_use]
pub fn power_ratio(decibels: f64) -> f64 {
    10.0_f64.powf(decibels / 10.0)
}

/// Decibels as a ratio of amplitudes.
#[must_use]
pub fn amplitude_ratio(decibels: f64) -> f64 {
    10.0_f64.powf(decibels / 20.0)
}
