//! Standard measurements of two renders, set beside the closeness figure to check it.
//!
//! The closeness figure is one number per patch, formed from the distribution of energy across
//! bands. It is checked here against standard measurement (spectrum, energy, noise) rather than
//! against a listener's ranking. Each figure here answers one question an audio
//! engineer would ask of two recordings, and none is computed from the closeness figure or shares
//! its weighting, so where they disagree the disagreement is informative.
//!
//! - Level: the difference in overall level, in dB.
//! - Brightness: the distance between the two spectral centroids, in semitones.
//! - Noisiness: the ratio of the two spectral flatnesses, in dB. Flatness is near 0 for a signal
//!   of a few clear partials and near 1 for noise.
//!
//! The amplitude envelope over time is already the shape figure beside the closeness figure, so it
//! is not measured again here.
//!
//! The same module holds the one-window measurement of a note's body, [`body`], from which the
//! programs that compare a single held note with the reference take its spectral centroid. Both
//! centroids are one weighted mean; they differ only in the bins they weigh, and say why.
//!
//! implements: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.TOOLING.ANALYSIS.SPECTRUM

use std::fmt;

use crate::character::{CharacterError, average_spectrum, comparable};
use crate::compare::{HEARD_FROM_HZ, HEARD_TO_HZ};
use crate::convert::count_to_f64;
use crate::level::{energy, peak, power_db, power_ratio};
use crate::spectrum::{Block, Spectrum, Taper, spectrum};

#[cfg(test)]
mod tests;

/// The standard measurements of one pair of renders.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plain {
    /// How much louder this instrument's render is, in dB. Negative is quieter.
    pub level_db: f64,
    /// How much brighter this instrument's render is, as the distance between the spectral
    /// centroids in semitones. Negative is duller.
    pub brightness_semitones: f64,
    /// How much noisier this instrument's render is, as the ratio of spectral flatnesses in dB.
    /// Negative is purer.
    pub noisiness_db: f64,
}

/// Measures one pair: the reference render, then this instrument's, of the same note, over the
/// length they share.
///
/// # Errors
///
/// The pairs [`character`](crate::character::character) refuses before it measures, for the same
/// reasons: a sample that is not a finite number in either render, no length in common, and a
/// silent reference. Measured, the first would be left out of the spectrum without a word, and the
/// last would read thousands of decibels of level and a flatness of 1.
pub fn plain(reference: &[f64], ours: &[f64], rate: f64) -> Result<Plain, CharacterError> {
    let (reference, ours) = comparable(reference, ours)?;
    let theirs = average_spectrum(reference, rate);
    let mine = average_spectrum(ours, rate);
    Ok(Plain {
        level_db: power_db(energy(ours).max(f64::MIN_POSITIVE) / energy(reference)),
        brightness_semitones: 12.0 * (centroid(&mine, rate) / centroid(&theirs, rate)).log2(),
        noisiness_db: power_db(flatness(&mine, rate) / flatness(&theirs, rate)),
    })
}

/// The bins of an average spectrum within the audible range, as (frequency, energy).
fn heard(energies: &[f64], rate: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
    let spacing = rate / count_to_f64(energies.len().saturating_sub(1).max(1) * 2);
    energies
        .iter()
        .enumerate()
        .map(move |(place, energy)| (count_to_f64(place) * spacing, *energy))
        .filter(|(hz, _)| (HEARD_FROM_HZ..=HEARD_TO_HZ).contains(hz))
}

/// The spectral centroid: the energy-weighted mean frequency, in Hz, of the bins within the
/// audible range, and no lower than its bottom.
///
/// Over the audible range because it is set beside a figure of what is heard; a spectrum with no
/// energy there reads as the bottom of the range.
#[must_use]
pub fn centroid(energies: &[f64], rate: f64) -> f64 {
    weighted_mean(heard(energies, rate)).map_or(HEARD_FROM_HZ, |hz| hz.max(HEARD_FROM_HZ))
}

/// The energy-weighted mean of some bins' frequencies, given as (frequency, energy), or `None`
/// where they hold no energy.
fn weighted_mean(bins: impl Iterator<Item = (f64, f64)>) -> Option<f64> {
    let (weighted, total) = bins.fold((0.0, 0.0), |(w, t), (hz, e)| (w + hz * e, t + e));
    (total > 0.0).then(|| weighted / total)
}

/// Where the one-window measurements take a note's body, in samples from note-on: past the attack
/// of any patch these programs compare.
pub const BODY_FROM: usize = 20_000;

/// The length of the one-window measurements' window, in samples: a power of two, as the spectrum
/// needs, and long enough to resolve the lowest partial of middle C.
pub const BODY_LENGTH: usize = 8192;

/// One window from the body of a note: [`BODY_LENGTH`] samples from sample [`BODY_FROM`],
/// divided by the render's peak, and their spectrum.
///
/// Normalised because the two engines compared have no common output level (the reference's
/// output exceeds full scale and this instrument's does not), so a measure taken before normalising
/// would compare gain staging rather than timbre. Everything measured from a body is relative.
#[derive(Debug, Clone)]
pub struct Body {
    /// The render's peak, before normalising: the one figure that is not relative.
    pub peak: f64,
    /// The window's samples, divided by [`Body::peak`] where it is above zero.
    pub samples: Vec<f64>,
    /// Their spectrum, Hann-tapered: a patch played at any pitch lands on no bin and is periodic
    /// in no block.
    pub spectrum: Spectrum,
}

impl Body {
    /// The spectral centroid of the body, in Hz: the energy-weighted mean frequency over every bin
    /// from 0 Hz to half the sample rate, or 0 for a silent body.
    ///
    /// Over the whole band, not the audible range, because the reference renderer's output and this
    /// instrument's are both compared over it, and the calibration it serves matches one centroid
    /// to the other rather than describing what is heard.
    #[must_use]
    pub fn centroid(&self) -> f64 {
        let spacing = self.spectrum.spacing();
        let bins = self
            .spectrum
            .energies()
            .iter()
            .enumerate()
            .map(|(place, energy)| (count_to_f64(place) * spacing, *energy));
        weighted_mean(bins).unwrap_or(0.0)
    }
}

/// Why a render's body cannot be measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyError {
    /// The render ends before the window does.
    TooShort {
        /// The render's length, in samples.
        samples: usize,
    },
    /// A sample in the window is not a finite number.
    NotFinite,
}

impl fmt::Display for BodyError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooShort { samples } => write!(
                out,
                "only {samples} samples, and the measurement window needs {}",
                BODY_FROM + BODY_LENGTH
            ),
            Self::NotFinite => write!(
                out,
                "the measurement window holds a sample that is not a finite number"
            ),
        }
    }
}

impl std::error::Error for BodyError {}

/// The body of a render at `rate`, normalised to its peak, with its spectrum.
///
/// implements: CAP.TOOLING.REFERENCE.COMPARE
///
/// # Errors
///
/// [`BodyError`] where the render ends before the window does, or the window holds a sample that
/// is not a finite number. Neither is measured: a figure from part of a window, or from one
/// holding a NaN, would look like any other.
pub fn body(samples: &[f64], rate: f64) -> Result<Body, BodyError> {
    let window = samples
        .get(BODY_FROM..BODY_FROM + BODY_LENGTH)
        .ok_or(BodyError::TooShort {
            samples: samples.len(),
        })?;
    let peak = peak(samples);
    let samples: Vec<f64> = window
        .iter()
        .map(|s| if peak > 0.0 { s / peak } else { *s })
        .collect();
    let block = Block::new(&samples).ok_or(BodyError::NotFinite)?;
    let spectrum = spectrum(block, rate, Taper::Hann);
    Ok(Body {
        peak,
        samples,
        spectrum,
    })
}

/// The floor below a spectrum's strongest bin, in dB, at which a bin's energy is held when its
/// flatness is computed.
///
/// Without it, flatness measures the arithmetic rather than the signal. A render that is exactly
/// silent between its partials has bins at zero, and the geometric mean of a spectrum containing
/// zero is zero; without the floor, `closeness-check` reads differences of 74 dB from that alone.
/// -80 dB is the floor the comparison uses, [`crate::compare::QUIET_FLOOR_DB`].
pub const FLATNESS_FLOOR_DB: f64 = -80.0;

/// Spectral flatness: the geometric mean of the energies over their arithmetic mean, near 0 for a
/// few clear partials and 1 for white noise. Bins more than [`FLATNESS_FLOOR_DB`] below the
/// strongest are held at that floor.
#[must_use]
pub fn flatness(energies: &[f64], rate: f64) -> f64 {
    let loudest = heard(energies, rate).fold(0.0_f64, |most, (_, e)| most.max(e));
    let floor = (loudest * power_ratio(FLATNESS_FLOOR_DB)).max(1e-300);
    let (logs, sum, count) = heard(energies, rate).fold((0.0, 0.0, 0usize), |(l, s, c), (_, e)| {
        let e = e.max(floor);
        (l + e.ln(), s + e, c + 1)
    });
    if count == 0 {
        return 1.0;
    }
    let n = count_to_f64(count);
    ((logs / n).exp() / (sum / n)).max(1e-300)
}

/// Spearman's rank correlation coefficient of two lists, from -1 to 1.
///
/// By rank rather than by value, because the closeness figure and the standard measurements are in
/// different units and neither is expected to be linear in the other; the question is only whether
/// a patch further off by one is further off by the other.
#[must_use]
pub fn rank_correlation(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 0.0;
    }
    let (ra, rb) = (ranks(&a[..n]), ranks(&b[..n]));
    // The ranks are 1 to n, so their mean is halfway between the two.
    let mean = f64::midpoint(count_to_f64(n), 1.0);
    let (mut top, mut va, mut vb) = (0.0, 0.0, 0.0);
    for (x, y) in ra.iter().zip(&rb) {
        top += (x - mean) * (y - mean);
        va += (x - mean) * (x - mean);
        vb += (y - mean) * (y - mean);
    }
    if va == 0.0 || vb == 0.0 {
        return 0.0;
    }
    top / (va * vb).sqrt()
}

/// Each value's rank, counting from 1, with ties sharing the mean of their ranks.
#[expect(
    clippy::float_cmp,
    reason = "a tie is two values exactly equal; values within a margin are different values"
)]
fn ranks(values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|&i, &j| values[i].total_cmp(&values[j]));
    let mut out = vec![0.0; values.len()];
    let mut start = 0;
    while start < order.len() {
        let mut end = start;
        while end + 1 < order.len() && values[order[end + 1]] == values[order[start]] {
            end += 1;
        }
        let shared = count_to_f64(start + end) / 2.0 + 1.0;
        for &place in &order[start..=end] {
            out[place] = shared;
        }
        start = end + 1;
    }
    out
}
