//! The energy at each frequency, and which of it belongs to the note.
//!
//! Capabilities `CAP.TOOLING.ANALYSIS.SPECTRUM` and `CAP.TOOLING.ANALYSIS.UNRELATED`.

use std::cell::RefCell;

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;

use crate::convert::{count_to_f64, to_count};
use crate::level::power_db;

#[cfg(test)]
mod tests;

thread_local! {
    /// One planner per thread, so that a transform length is planned once rather than at every
    /// block. A plan from the cache computes exactly what a fresh plan of the same length computes.
    static PLANNER: RefCell<FftPlanner<f64>> = RefCell::new(FftPlanner::new());
}

/// A block of samples whose length is a power of two.
///
/// The specification says the power-of-two length is enforced by the input's type rather than
/// checked at run time. This is that type: the check happens once, here, and [`spectrum`] then has
/// no failure to report.
#[derive(Debug, Clone, Copy)]
pub struct Block<'a> {
    samples: &'a [f64],
}

impl<'a> Block<'a> {
    /// Wraps a block of samples, or returns `None` if the length is not a power of two, is zero,
    /// or any sample is not finite.
    #[must_use]
    pub fn new(samples: &'a [f64]) -> Option<Self> {
        if samples.is_empty() || !samples.len().is_power_of_two() {
            return None;
        }
        if samples.iter().any(|s| !s.is_finite()) {
            return None;
        }
        Some(Self { samples })
    }

    /// The samples.
    #[must_use]
    pub const fn samples(&self) -> &'a [f64] {
        self.samples
    }
}

/// A one-sided power spectrum: the energy in each of a set of evenly spaced bins.
///
/// The bins run from 0 Hz up to the Nyquist frequency, and their energies sum to the mean square
/// of the samples they came from. That makes conservation of energy a property anyone can check
/// rather than a claim about the arithmetic inside.
#[derive(Debug, Clone)]
pub struct Spectrum {
    energies: Vec<f64>,
    spacing: f64,
    taper: Taper,
}

impl Spectrum {
    /// The energy in each bin, lowest first.
    #[must_use]
    pub fn energies(&self) -> &[f64] {
        &self.energies
    }

    /// The bin spacing, in Hz.
    ///
    /// A caller can tell each bin's frequency from this alone, without knowing how the transform
    /// was computed.
    #[must_use]
    pub const fn spacing(&self) -> f64 {
        self.spacing
    }

    /// The window function applied before the transform.
    ///
    /// Carried in the result so that two measurements are compared only when they were taken the
    /// same way, the rule [`Split::guard`] follows for the same reason. A figure measured under one
    /// window is not comparable with one measured under another.
    #[must_use]
    pub const fn taper(&self) -> Taper {
        self.taper
    }

    /// The total energy across all bins.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.energies.iter().sum()
    }

    /// The bin a pitch falls on, or `None` if it falls between two.
    ///
    /// This keeps [`unrelated`] free of any failure to report: a pitch that does not land exactly
    /// on a bin cannot be turned into a [`Note`] at all, so it cannot be passed on.
    #[must_use]
    pub fn note_at(&self, pitch: f64) -> Option<Note> {
        if !pitch.is_finite() || pitch <= 0.0 {
            return None;
        }
        let exact = pitch / self.spacing;
        let rounded = exact.round();
        if (exact - rounded).abs() > 1e-9 {
            return None;
        }
        // The pitch is positive, so the rounded place is too; a place beyond any count saturates
        // and is refused with the rest that fall past the last bin.
        let place = to_count(rounded);
        if place == 0 || place >= self.energies.len() {
            return None;
        }
        Some(Note { place })
    }
}

/// A note's fundamental, expressed as the bin it falls on.
///
/// It can only be made by [`Spectrum::note_at`], which guarantees that the pitch lands exactly
/// on the bin rather than near it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Note {
    place: usize,
}

impl Note {
    /// The bin the fundamental sits on.
    #[must_use]
    pub const fn place(self) -> usize {
        self.place
    }
}

/// The energy in a block, split into the note's harmonics and unrelated energy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Split {
    /// The energy at the note's fundamental and its harmonics.
    pub note: f64,
    /// The energy in every other bin: unrelated energy, none of it played.
    pub unrelated: f64,
    /// The DC offset, reported separately. It is never counted as unrelated energy: it is a
    /// different fault with a different cause, and including it would obscure both.
    pub offset: f64,
    /// The number of bins either side of each harmonic counted as part of the note. Carried in
    /// the result so that two measurements are compared only when they were taken the same way.
    pub guard: usize,
    /// The energy in the strongest unrelated bin.
    ///
    /// A different question from `unrelated`, and both are needed. `unrelated` sums all unrelated
    /// energy across thousands of bins and is the true total. But aliasing spreads energy thinly
    /// and widely, so a large total can consist of a great many very low components, which a
    /// listener hears as faint noise if at all. What a listener notices as a whistle is one strong
    /// component, and that is this figure.
    pub loudest_unrelated: f64,
    /// The frequency of the strongest unrelated bin, in Hz: the centre of that bin. `None` where
    /// no bin off the note holds any energy.
    ///
    /// Where it lies tells what added it: aliasing folds a harmonic above the Nyquist frequency to
    /// a frequency that follows from the note and the sample rate, and a fault elsewhere does not.
    pub loudest_unrelated_hz: Option<f64>,
    /// The energy in the strongest bin of the note: the fundamental, or whichever harmonic is
    /// strongest.
    pub loudest_note: f64,
}

impl Split {
    /// The strongest unrelated bin relative to the strongest bin of the note, in dB.
    ///
    /// More negative is cleaner. This is the figure closest to what a listener notices: a whistle
    /// at a stated level below the note. [`Split::decibels`] answers the different and stricter
    /// question of how much unrelated energy there is in total.
    #[must_use]
    pub fn loudest_decibels(&self) -> f64 {
        if self.loudest_note <= 0.0 {
            return f64::INFINITY;
        }
        if self.loudest_unrelated <= 0.0 {
            return f64::NEG_INFINITY;
        }
        power_db(self.loudest_unrelated / self.loudest_note)
    }

    /// The unrelated energy relative to the note's, in dB.
    ///
    /// More negative is cleaner. Zero energy in either part is reported as the largest or smallest
    /// figure the type can hold rather than as an arithmetic failure, because a measurement always
    /// reports.
    #[must_use]
    pub fn decibels(&self) -> f64 {
        if self.note <= 0.0 {
            return f64::INFINITY;
        }
        if self.unrelated <= 0.0 {
            return f64::NEG_INFINITY;
        }
        power_db(self.unrelated / self.note)
    }
}

/// The window function applied to the samples before the transform.
///
/// It is named `Taper` rather than `Window` because `Window` in this crate already means one
/// analysis window of a comparison, and `WINDOW` an FFT size in samples; three meanings of one word
/// in one crate invite misreading.
///
/// A transform assumes its input repeats indefinitely. Where it does not, as with any block of
/// arbitrary real audio, the join between the end of the block and the start of the next
/// repetition is a discontinuity, and a discontinuity is broadband. That spectral leakage spreads
/// across every bin and is indistinguishable from energy the instrument actually produced, so a
/// comparison of two engines measures the leakage as a difference between them.
///
/// Every caller states which it wants, because the right choice differs by call site and a default
/// would be silently wrong at half of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taper {
    /// No taper: a rectangular window, the worst-behaved of them.
    ///
    /// Correct in exactly one case: when the block holds a whole number of cycles of every
    /// frequency in it, so that the repetition joins smoothly and there is no discontinuity to
    /// spread. This project's aliasing measurement is that case: it chooses its own test pitches,
    /// and [`Spectrum::note_at`] refuses a pitch that does not land exactly on a bin, so the
    /// property is enforced rather than assumed.
    ///
    /// Wrong everywhere else. Arbitrary patch output cut into overlapping blocks is periodic in
    /// none of them.
    Rectangular,
    /// A Hann window, the standard choice for the spectrum of real audio.
    ///
    /// It falls to zero at both ends, so the block joins its own repetition smoothly and the
    /// discontinuity is gone. The cost is resolution: a single frequency is spread over three bins
    /// rather than one. That trade suits this project, because it compares two spectra with each
    /// other rather than resolving two close frequencies, and both sides are spread identically.
    ///
    /// The periodic form, dividing by the length rather than by one less, because these blocks
    /// overlap, and the periodic form is the one whose overlapped copies sum to a constant.
    Hann,
}

impl Taper {
    /// The window's value at each sample of a block of the given length.
    #[must_use]
    pub fn shape(self, place: usize, count: usize) -> f64 {
        match self {
            Self::Rectangular => 1.0,
            Self::Hann => {
                let turn = std::f64::consts::TAU * count_to_f64(place) / count_to_f64(count);
                0.5 * (1.0 - turn.cos())
            }
        }
    }
}

/// The one-sided power spectrum of a block of samples.
///
/// The energies sum to the mean square of the samples after the window has been applied, so a
/// scaling error, the commonest fault in this arithmetic and invisible without a check, shows up
/// immediately. With [`Taper::Rectangular`] that is the mean square of the samples themselves;
/// with any other window it is a different but equally exact identity, which is what the
/// conservation test asserts.
///
/// implements: CAP.TOOLING.ANALYSIS.SPECTRUM
/// uses: X.RUSTFFT
#[must_use]
pub fn spectrum(block: Block<'_>, rate: f64, taper: Taper) -> Spectrum {
    let samples = block.samples();
    let count = samples.len();
    let mut buffer: Vec<Complex<f64>> = samples
        .iter()
        .enumerate()
        .map(|(place, &s)| Complex::new(s * taper.shape(place, count), 0.0))
        .collect();
    PLANNER
        .with(|planner| planner.borrow_mut().plan_fft_forward(count))
        .process(&mut buffer);

    // The two-sided energy in each bin is the squared magnitude divided by the length squared.
    // Summed over every bin that gives the mean square of the samples exactly, the identity the
    // conservation test checks. Adding each upper-half bin to its mirror in the lower half turns
    // that into a one-sided spectrum, so each conjugate pair is reported once.
    let scale = 1.0 / (count_to_f64(count) * count_to_f64(count));
    let half = count / 2;
    let mut energies = vec![0.0; half + 1];
    for (place, energy) in energies.iter_mut().enumerate() {
        let here = buffer[place].norm_sqr() * scale;
        *energy = if place == 0 || place == half {
            here
        } else {
            2.0 * here
        };
    }

    Spectrum {
        energies,
        spacing: rate / count_to_f64(count),
        taper,
    }
}

/// Separates the note's harmonics from unrelated energy.
///
/// A note produces energy at its fundamental and at its harmonics. Those are wanted, however
/// bright the patch. Energy anywhere else was not played: aliasing produces exactly that, when
/// frequencies above the Nyquist frequency fold back down and land between the harmonics.
///
/// The guard width is the number of bins either side of each harmonic that still count as part of
/// the note. It is supplied by the caller and recorded in the result rather than being a constant
/// hidden in here, so that two measurements taken differently can be told apart.
///
/// implements: CAP.TOOLING.ANALYSIS.UNRELATED
#[must_use]
pub fn unrelated(spectrum: &Spectrum, note: Note, guard: usize) -> Split {
    let energies = spectrum.energies();
    let mut belongs = vec![false; energies.len()];

    let mut multiple = note.place();
    while multiple < energies.len() {
        let from = multiple.saturating_sub(guard);
        let to = (multiple + guard).min(energies.len() - 1);
        for flag in &mut belongs[from..=to] {
            *flag = true;
        }
        multiple += note.place();
    }

    let mut note_energy = 0.0;
    let mut unrelated_energy = 0.0;
    let mut loudest_note = 0.0_f64;
    let mut loudest_unrelated = 0.0_f64;
    let mut loudest_unrelated_place = None;
    for (place, &energy) in energies.iter().enumerate() {
        if place == 0 {
            continue; // the DC offset, reported separately below
        }
        if belongs[place] {
            note_energy += energy;
            loudest_note = loudest_note.max(energy);
        } else {
            unrelated_energy += energy;
            if energy > loudest_unrelated {
                loudest_unrelated = energy;
                loudest_unrelated_place = Some(place);
            }
        }
    }

    Split {
        note: note_energy,
        unrelated: unrelated_energy,
        offset: energies[0],
        guard,
        loudest_unrelated,
        loudest_unrelated_hz: loudest_unrelated_place
            .map(|place| count_to_f64(place) * spectrum.spacing()),
        loudest_note,
    }
}
