//! Spectral comparison of two engines across the audible range and the whole note:
//! `CAP.TOOLING.REFERENCE.COMPARE`.
//!
//! The comparison covers the full audible frequency range, to capture the harmonics, and the full
//! duration of the note in overlapping windows, to capture transients; a comparison is not taken
//! as evidence of accuracy without both. Each of these avoids a fault that a simpler measure
//! hides:
//!
//! 1. Many windows, not one: the error can change sign through a note (duller at the attack,
//!    brighter in the middle, duller again at the tail).
//! 2. A spectrum, not one number: a spectral centroid is an average over the whole spectrum; two
//!    quite different patches share one easily, and a missing harmonic barely moves it.
//! 3. A comparison at several pitches, not one, by the callers: anything that varies with the note
//!    played is otherwise invisible.
//! 4. One gain for the whole note, not normalisation of each render to its own peak, which
//!    discards the amplitude envelope, exactly where an envelope fault lives.
//!
//! The time-frequency trade-off is stated rather than hidden. A short window resolves a transient
//! but blurs neighbouring harmonics; a long window separates harmonics but smears the transient
//! across time. No single window does both, so this measures at two and reports both: a short one
//! for time and a long one for frequency. Any single figure quoted from here says which it came
//! from.

use crate::convert::{count_to_f64, to_count};
use crate::level::{amplitude_ratio, energy, peak, power_db, power_ratio, rms};
use crate::spectrum::{Block, Taper, spectrum};

#[cfg(test)]
mod tests;

/// The lowest frequency compared, in Hz: the bottom of the audible range.
///
/// The character measure ([`crate::character`]) and the standard measures ([`crate::measures`])
/// cover the same range, from these two constants.
pub const HEARD_FROM_HZ: f64 = 20.0;

/// The highest frequency compared, in Hz: the top of the audible range.
pub const HEARD_TO_HZ: f64 = 20_000.0;

/// The short window: fine in time, coarse in frequency.
///
/// 1,024 samples is about 23 ms at 44.1 kHz, which resolves an attack; its bin spacing of about
/// 43 Hz blurs the low harmonics of a bass note together.
pub const SHORT_WINDOW: usize = 1024;

/// The long window: fine in frequency, coarse in time.
///
/// 8,192 samples is about 186 ms, long enough to smear a transient completely; its bin spacing of
/// about 5.4 Hz separates the harmonics of even the lowest note this compares.
pub const LONG_WINDOW: usize = 8192;

/// The hop between windows, as a divisor of the window length.
///
/// 4 means each window overlaps the previous one by three quarters, so nothing between two
/// windows goes unmeasured. A hop equal to the window would step over the short transients the
/// windows exist to catch.
pub const HOP_FRACTION: usize = 4;

/// The lowest level worth comparing, in dB relative to the note's peak.
///
/// Below this both engines are producing what is effectively silence, and a ratio between two
/// near-zero numbers is noise rather than a finding. Stated as a floor rather than applied
/// silently, because a comparison that reports enormous differences in the tail of a note is
/// reporting its own arithmetic.
pub const QUIET_FLOOR_DB: f64 = -80.0;

/// The result for one window of one comparison.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// The window's start, in seconds from note-on.
    pub at: f64,
    /// The difference between the two spectra, as an RMS over the audible critical bands, in dB.
    /// Zero means identical.
    pub difference_db: f64,
    /// The band that disagrees most, named by the frequency of its strongest component, in Hz.
    pub worst_at_hz: f64,
    /// That band's difference, in dB. Positive means this instrument has more.
    pub worst_db: f64,
    /// Whether the reference had anything above the quiet floor in this window.
    ///
    /// Decided by the reference alone. Decided by either engine, a change to this instrument could
    /// change which windows are scored, so two runs would measure different parts of the note and
    /// their figures could not be compared. The fixed set of windows is what makes a
    /// before-and-after comparison meaningful.
    pub measured: bool,
    /// Whether this instrument was above the quiet floor in this window while the reference was
    /// not.
    ///
    /// A window in which the reference has fallen silent is not scored for difference, since there
    /// is nothing to disagree with, but this instrument still sounding there is a real fault. It is
    /// counted separately rather than included in a figure that would then mean two things.
    pub sounding_alone: bool,
}

/// The result of a whole comparison at one window size.
#[derive(Debug, Clone, PartialEq)]
pub struct Comparison {
    /// The window size, in samples.
    pub window: usize,
    /// Every window across the note, in order.
    pub windows: Vec<Window>,
    /// The RMS difference over every measured window, in dB.
    pub overall_db: f64,
    /// The worst single window, by difference.
    pub worst_window: Option<Window>,
    /// The fraction of the note's windows loud enough to measure.
    ///
    /// A property of the reference render alone, so it is the same for every comparison made
    /// against it, and two sets of figures quoted side by side cover the same part of the note.
    pub measured_fraction: f64,
    /// The number of windows in which this instrument was still sounding after the reference had
    /// fallen silent.
    ///
    /// Zero is the good answer. Anything else means this instrument goes on sounding where the
    /// reference has fallen silent, which no difference figure shows, because a window with
    /// nothing on one side is not scored.
    pub sounding_alone_windows: usize,
}

/// Compares two renders of the same note, across the whole spectrum and the whole note.
///
/// The two are brought to the same total energy once, for the whole note, never window by window.
/// Matching them per window would declare identical two patches whose amplitude envelopes were
/// completely different, which is the fault this measurement exists to find.
///
/// Returns `None` where the window is not a power of two, or where either render holds a sample
/// that is not finite within the length compared. The spectrum cannot take the first. The second
/// spoils the whole-note gain wherever it sits, even in a window too quiet to be scored, and a
/// comparison made with that gain is wrong without saying so.
///
/// implements: CAP.TOOLING.REFERENCE.COMPARE
/// uses: CAP.TOOLING.ANALYSIS.SPECTRUM
#[must_use]
pub fn across_the_note(
    reference: &[f64],
    ours: &[f64],
    rate: f64,
    window: usize,
) -> Option<Comparison> {
    if !window.is_power_of_two() {
        return None;
    }
    // A window of 1 or 2 samples would give no hop at all.
    let hop = (window / HOP_FRACTION).max(1);
    let length = reference.len().min(ours.len());
    if !reference[..length]
        .iter()
        .chain(&ours[..length])
        .all(|sample| sample.is_finite())
    {
        return None;
    }

    // One gain for the whole note, so that the amplitude envelope survives the comparison.
    let whole = |s: &[f64]| energy(s).max(f64::MIN_POSITIVE);
    let gain = (whole(&reference[..length]) / whole(&ours[..length])).sqrt();

    let loudest = peak(&reference[..length]).max(f64::MIN_POSITIVE);
    let floor = loudest * amplitude_ratio(QUIET_FLOOR_DB);

    let mut windows = Vec::new();
    let mut at = 0;
    while at + window <= length {
        let theirs = &reference[at..at + window];
        let mine: Vec<f64> = ours[at..at + window].iter().map(|v| v * gain).collect();

        // Which windows count is decided by the reference alone. Deciding it from both engines
        // would make the set of windows depend on what this instrument does, so a change here
        // would change what is measured as well as the measurement, and two runs could not be
        // compared, which is the whole use of the figure.
        let measured = peak(theirs) > floor;
        let sounding_alone = !measured && peak(&mine) > floor;

        let difference = if measured {
            compare_spectra(theirs, &mine, rate)?
        } else {
            Difference::NONE
        };

        windows.push(Window {
            at: count_to_f64(at) / rate,
            difference_db: difference.overall_db,
            worst_at_hz: difference.worst_at_hz,
            worst_db: difference.worst_db,
            measured,
            sounding_alone,
        });
        at += hop;
    }

    let measured: Vec<&Window> = windows.iter().filter(|w| w.measured).collect();
    let differences: Vec<f64> = measured.iter().map(|w| w.difference_db).collect();
    let overall_db = rms(&differences);
    let worst_window = measured
        .iter()
        .max_by(|a, b| a.difference_db.total_cmp(&b.difference_db))
        .map(|w| (*w).clone());
    let measured_fraction = if windows.is_empty() {
        0.0
    } else {
        count_to_f64(measured.len()) / count_to_f64(windows.len())
    };

    let sounding_alone_windows = windows.iter().filter(|w| w.sounding_alone).count();

    Some(Comparison {
        window,
        windows,
        overall_db,
        worst_window,
        measured_fraction,
        sounding_alone_windows,
    })
}

/// A frequency's position on the ERB-number scale, in critical bands from 0 Hz.
///
/// The equivalent-rectangular-bandwidth scale of Glasberg and Moore (1990): one unit is one ERB,
/// the bandwidth of one auditory filter. One unit is about 28 Hz wide at the bottom of the piano
/// keyboard (27.5 Hz), about 480 Hz at its top (4,186 Hz), and about 2,200 Hz at 20 kHz.
#[must_use]
pub fn critical_bands(hz: f64) -> f64 {
    21.4 * (1.0 + 0.004_37 * hz).log10()
}

/// The ear's sensitivity at a frequency relative to 1 kHz, as a gain on energy.
///
/// The standard A-weighting curve (IEC 61672), squared because it is applied to energy. It is used
/// only to decide what is inaudible; the difference between the two engines in a band is a ratio,
/// and a weighting applied to both sides of a ratio cancels.
#[must_use]
pub fn a_weighting(hz: f64) -> f64 {
    let f2 = hz * hz;
    let top = 12_194.0_f64.powi(2) * f2 * f2;
    let bottom = (f2 + 20.6_f64.powi(2))
        * ((f2 + 107.7_f64.powi(2)) * (f2 + 737.9_f64.powi(2))).sqrt()
        * (f2 + 12_194.0_f64.powi(2));
    // +2.0 dB puts 1 kHz at 0 dB, as the standard does.
    (top / bottom).powi(2) * power_ratio(2.0)
}

/// Compares one window's two spectra, one critical band at a time.
///
/// Returns the RMS difference in dB over the audible bands, and the worst band, named by the
/// frequency of its strongest component, with its difference.
///
/// By critical band rather than by bin, so that the comparison follows a perceptual frequency
/// scale. Counting every bin once would let many agreeing bins in the
/// treble drown a difference in the bass, because a long window has hundreds of bins in one treble
/// band and a handful in a bass one, and the ear hears each band as one thing. Each band counts
/// once: `agreement_in_the_treble_does_not_drown_the_bass`. A band is left out when both sides of
/// it are inaudible, more than [`QUIET_FLOOR_DB`] below the strongest band after A-weighting, so an
/// inaudible difference does not count: `an_inaudible_difference_does_not_count`.
///
/// A missing harmonic still shows: it removes most of the energy from its band, which reads as tens
/// of dB there.
///
/// `None` where either side is not a block the spectrum can take: a length that is not a power of
/// two, or a sample that is not a number.
fn compare_spectra(reference: &[f64], ours: &[f64], rate: f64) -> Option<Difference> {
    let theirs = Block::new(reference)?;
    let mine = Block::new(ours)?;
    // Hann. This is arbitrary real output from two engines, cut into overlapping blocks and
    // periodic in none of them, so without a window every block boundary leaks energy across the
    // whole spectrum and the leakage is measured as a difference between the two engines.
    let theirs = spectrum(theirs, rate, Taper::Hann);
    let mine = spectrum(mine, rate, Taper::Hann);
    let spacing = rate / count_to_f64(reference.len());

    // One band per critical band across the audible range, or up to the Nyquist frequency where
    // that is lower.
    let top_hz = HEARD_TO_HZ.min(rate / 2.0);
    let first = critical_bands(HEARD_FROM_HZ);
    let count = to_count((critical_bands(top_hz) - first).ceil().max(1.0));
    let mut their_bands = vec![0.0_f64; count];
    let mut my_bands = vec![0.0_f64; count];
    // The strongest component in each band, as (energy, frequency), to name the worst band by.
    let mut strongest = vec![(0.0_f64, 0.0_f64); count];
    for (index, (a, b)) in theirs.energies().iter().zip(mine.energies()).enumerate() {
        let hz = count_to_f64(index) * spacing;
        if !(HEARD_FROM_HZ..=top_hz).contains(&hz) {
            continue;
        }
        let band = to_count(critical_bands(hz) - first).min(count - 1);
        their_bands[band] += a;
        my_bands[band] += b;
        let louder = a.max(*b);
        if louder > strongest[band].0 {
            strongest[band] = (louder, hz);
        }
    }

    // Audibility: the strongest band after A-weighting, on either side, sets the floor.
    let heard = |band: usize, held: f64| held * a_weighting(strongest[band].1.max(HEARD_FROM_HZ));
    let loudest = (0..count)
        .map(|band| heard(band, their_bands[band]).max(heard(band, my_bands[band])))
        .fold(0.0_f64, f64::max)
        .max(f64::MIN_POSITIVE);
    let floor = loudest * power_ratio(QUIET_FLOOR_DB);

    let mut total = 0.0;
    let mut counted = 0usize;
    let mut worst_db = 0.0_f64;
    let mut worst_at = 0.0_f64;
    for band in 0..count {
        let (a, b) = (their_bands[band], my_bands[band]);
        if heard(band, a) < floor && heard(band, b) < floor {
            continue; // inaudible on both sides: nothing to disagree about
        }
        // The same floor, taken back to this band's own unweighted energy, so that a band empty
        // on one side reads as a large difference rather than an infinite one.
        let own_floor = floor / a_weighting(strongest[band].1.max(HEARD_FROM_HZ));
        // Energy is amplitude squared, so 10 dB per decade rather than 20.
        let difference = power_db(b.max(own_floor) / a.max(own_floor));
        total += difference * difference;
        counted += 1;
        if difference.abs() > worst_db.abs() {
            worst_db = difference;
            worst_at = strongest[band].1;
        }
    }

    if counted == 0 {
        return Some(Difference::NONE);
    }
    Some(Difference {
        overall_db: (total / count_to_f64(counted)).sqrt(),
        worst_at_hz: worst_at,
        worst_db,
    })
}

/// How two spectra of one window differ.
#[derive(Debug, Clone, Copy)]
struct Difference {
    /// The RMS difference over the audible critical bands, in dB.
    overall_db: f64,
    /// The frequency of the strongest component in the band that differs most, in Hz.
    worst_at_hz: f64,
    /// That band's difference, in dB; positive where this instrument has more.
    worst_db: f64,
}

impl Difference {
    /// No difference: what a window with nothing to compare records.
    const NONE: Self = Self {
        overall_db: 0.0,
        worst_at_hz: 0.0,
        worst_db: 0.0,
    };
}
