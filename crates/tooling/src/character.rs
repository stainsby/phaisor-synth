//! Whether two renders have the same character: `CAP.TOOLING.REFERENCE.CHARACTER`.
//!
//! This sits beside [`crate::compare`] rather than replacing it. The comparison in that module
//! asks, window by window and frequency by frequency, whether two renders match. That is a
//! question about a trajectory: the particular waveform a patch produced. It is the right question
//! for the rest of this engine, which is deterministic and reproducible to the bit, and the wrong
//! question for a signal that is chaotic by design.
//!
//! The reference renderer does not reproduce its own trajectory at its highest feedback settings.
//! Its feedback state starts from whatever happened to be in memory, and two builds of the same
//! source measure 5,872.6 Hz and 5,839.8 Hz for the same note. There is no single correct
//! trajectory to match. A measure that demands one scores a faithful emulation and an unfaithful
//! one almost equally badly, and has been measured ranking a dull wrong result above a bright
//! right one.
//!
//! So this asks whether the two are the same kind of sound. That is the bar for this instrument:
//! accurate at low feedback settings, and the same kind of sound at the high ones. Four choices
//! follow from it, each a deliberate departure from [`crate::compare`]:
//!
//! 1. Long-term statistics, not instants. The spectrum is averaged over every window of the note
//!    before anything is compared, so what is compared is the distribution of energy rather than
//!    which sample carried it.
//! 2. Energy per band, not per bin. Third-octave bands, which approximate how hearing groups
//!    frequencies. Two broadband signals that differ in detail but agree in distribution come out
//!    as agreeing, which is the intent.
//! 3. The amplitude envelope is compared separately from the spectrum. An envelope fault and a
//!    timbre fault are different faults, and one number would hide which is which.
//! 4. It states what it cannot distinguish, in [`LIMITS`], which the command prints. A statistical
//!    measure cannot tell apart two signals with the same distribution and different structure, and
//!    it says so rather than letting a match be read as more than it is.

use std::fmt;

use crate::compare::{HEARD_FROM_HZ, HEARD_TO_HZ, a_weighting};
use crate::convert::count_to_f64;
use crate::level::{amplitude_db, amplitude_ratio, energy, power_db, power_ratio, rms};
use crate::spectrum::{Block, Taper, spectrum};

#[cfg(test)]
mod tests;

/// The number of bands per octave the audible range, [`HEARD_FROM_HZ`] to [`HEARD_TO_HZ`], is
/// divided into.
///
/// 3, third-octave bands, because that approximates how hearing groups frequencies, and it is
/// the coarsest division that still tells a dull patch from a bright one within the same octave.
/// Octave bands would call almost anything a match.
pub const BANDS_PER_OCTAVE: usize = 3;

/// The FFT size of the long-term average spectrum, in samples.
///
/// The same 8,192 as [`crate::compare::LONG_WINDOW`], for the same reason: a bin spacing of about
/// 5.4 Hz separates the harmonics of even the lowest note compared here. Its smearing of
/// transients, a fault there, costs nothing here: this measure averages over the whole note, and
/// the amplitude envelope is measured separately below.
pub const WINDOW: usize = 8192;

/// The hop between frames of the amplitude envelope, in samples.
///
/// 512 samples is about 12 ms, which resolves an attack.
pub const FRAME_HOP: usize = 512;

/// The length of one frame of the amplitude envelope, in samples.
pub const FRAME: usize = 1024;

/// The floor below the reference's strongest band, A-weighted, at which a band is still compared,
/// in dB.
///
/// Below this a band carries nothing audible beside the strongest one, and a ratio between two
/// near-empty bands reports the arithmetic rather than the signal. A band is compared if either
/// render has energy above the floor, so a band only this instrument fills is compared rather than
/// skipped. It is weighted by the reference's level there, held up to this floor, so in
/// [`Character::tone_db`] it carries a millionth of the weight of the reference's loudest band
/// however loud this instrument is in it; [`Character::every_band_db`] counts it in full.
///
/// The floor itself is set by the reference alone. Set by the louder of the two, a render of this
/// instrument with a strong band could raise the floor and push the reference's weaker bands out
/// of the comparison: the scope of the measurement would move with the thing being measured. The
/// "either" rule above does not have that fault: it can only add a band.
pub const BAND_FLOOR_DB: f64 = -60.0;

/// How far below the reference's whole energy its loudest band, as the ear hears it, may lie and
/// still be told from the rounding of the render itself, in dB.
///
/// The reference renderer writes 32-bit floating-point samples, whose 24-bit significand rounds
/// each one to about 144 dB below its own size, and the arithmetic here rounds far lower still. So
/// a reference that puts nearly all its energy at 0 Hz, as the reference renderer does for some
/// voices, is compared on whatever sound lies beneath that, however far down:
/// `a_reference_mostly_below_the_audible_range_is_compared_on_what_is_heard`. One with nothing
/// above this has only rounding where the ear hears, and a floor taken from rounding would score
/// every band of this instrument's hundreds of decibels apart:
/// `a_reference_with_nothing_in_the_audible_bands_is_refused`.
const ROUNDING_DB: f64 = -144.0;

/// The floor below the reference's loudest frame at which a frame is still compared, in dB.
pub const FRAME_FLOOR_DB: f64 = -60.0;

/// What this measure cannot distinguish, stated so that a good score is not read as more than it
/// is.
///
/// Held here as text the command prints, rather than as a remark in a document, because a
/// limitation nobody is shown is a limitation nobody accounts for.
pub const LIMITS: &str = "\
What this measure cannot distinguish:
  - Two sounds with the same distribution of energy and different structure. A band-averaged
    comparison is blind to whether the energy in a band is one steady tone or a rustle.
  - Anything that lives inside one third-octave band. Two harmonics a semitone apart sit in the
    same band and are reported as one figure.
  - Whether the two sounds are in tune with each other. Bands are wide; a pitch error of a few
    cycles a second moves nothing.
  - Phase, entirely, and that is deliberate: it is the part the reference instrument does not
    reproduce for itself.
  - Energy this instrument adds where the reference has little. The tone figure weighs each band
    by the reference's loudness in it, so such a band moves the figure almost only through the
    share of the whole it takes from the other bands: a partial 10 dB below the fundamental moves
    it by about 0.4 dB, where the same partial missing moves it by about 30 dB. The every-band
    figure counts it in full.
A good score here means the sound is of the same kind. It does not mean it is the same sound,
and it never replaces listening to it.";

/// One third-octave band's share of the energy, in each of the two renders.
#[derive(Debug, Clone, PartialEq)]
pub struct Band {
    /// The band's centre frequency, in Hz.
    pub centre_hz: f64,
    /// Its lower edge, in Hz.
    pub low_hz: f64,
    /// Its upper edge, in Hz.
    pub high_hz: f64,
    /// The reference's share of the whole note's energy in this band, in dB.
    pub reference_db: f64,
    /// This instrument's share, in dB, on the same scale.
    pub ours_db: f64,
    /// The difference. Positive means this instrument has more energy here.
    pub difference_db: f64,
    /// Whether either render had enough energy here to be compared.
    pub measured: bool,
}

/// One frame of the note's amplitude envelope, in each of the two renders.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// The frame's start, in seconds from note-on.
    pub at: f64,
    /// The reference's RMS level here, in dB below its own loudest frame.
    pub reference_db: f64,
    /// This instrument's RMS level here, in dB below the reference's loudest frame.
    pub ours_db: f64,
    /// The difference. Positive means this instrument is louder here.
    pub difference_db: f64,
    /// Whether the reference had enough level here to be compared.
    pub measured: bool,
}

/// One of the two renders a comparison is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Render {
    /// The first, the target.
    Reference,
    /// The second, this instrument's.
    Ours,
}

impl fmt::Display for Render {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Reference => "the reference render",
            Self::Ours => "this instrument's render",
        })
    }
}

/// Why two renders cannot be compared.
///
/// Each is a case in which any figure would be arithmetic rather than measurement: a figure of 0 dB
/// would read as the two being identical, and one of thousands of decibels as a fault in the
/// sound, when the truth is that nothing was compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterError {
    /// A render holds a sample that is not a finite number: a fault in whatever produced it, which
    /// a figure over the rest of the render would hide.
    NotFinite(Render),
    /// The reference is silent where the two overlap, so there is no distribution of energy, and
    /// no amplitude envelope, to compare this instrument's against.
    SilentReference,
    /// Nothing audible could be compared: the reference holds nothing but rounding in the bands
    /// the ear hears, or the renders are too short to hold one frame of the amplitude envelope,
    /// [`FRAME`] samples.
    NothingCompared,
}

impl fmt::Display for CharacterError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFinite(which) => write!(out, "{which} holds a sample that is not a number"),
            Self::SilentReference => out.write_str(
                "the reference render is silent, so there is nothing to compare this \
                 instrument's with",
            ),
            Self::NothingCompared => write!(
                out,
                "nothing audible could be compared: the reference has no band the ear hears, or \
                 the renders are shorter than one frame of the envelope, {FRAME} samples"
            ),
        }
    }
}

impl std::error::Error for CharacterError {}

/// The result of comparing the character of two renders.
#[derive(Debug, Clone, PartialEq)]
pub struct Character {
    /// Every band, lowest first.
    pub bands: Vec<Band>,
    /// The timbre difference, in dB, weighted by the reference's A-weighted energy in each band.
    /// This is the figure that answers whether it is the same kind of sound.
    ///
    /// The weighting is not a way of making the number smaller. With every band counted equally, a
    /// single operator with no feedback measured 6.6 dB against the reference, almost all of it
    /// from one band 48 dB below the fundamental: this instrument's waveform is a very close
    /// approximation to a sine rather than a sine, and its residual harmonics lie there. A band
    /// 48 dB below the fundamental is inaudible beside it, and a measure that weights it as heavily
    /// as the fundamental does not measure what a listener hears. Weighting by the reference's own
    /// energy is the simplest correction: a band carrying a hundredth of the energy counts for a
    /// hundredth. The A-weighting on top keeps a strong band the ear barely hears, such as low
    /// rumble, from carrying most of the figure:
    /// `a_difference_the_ear_barely_hears_does_not_carry_the_figure`.
    ///
    /// The weights are the reference's, so the figure is not symmetric. Energy the reference has
    /// and this instrument lacks counts by the reference's level there; energy this instrument adds
    /// where the reference has little counts at [`BAND_FLOOR_DB`]'s weight, and moves the figure
    /// almost only by taking its share of the whole from the bands the two have in common. Measured
    /// on 2026-12-05 with `compare-character` on two-second renders of a 440 Hz sine: a 3 kHz
    /// partial 10 dB below it in this instrument's render alone gives 0.4 dB, the same partial in
    /// the reference's alone gives 29.8 dB, and [`Character::every_band_db`] gives 32.3 dB for the
    /// first. `energy_added_where_the_reference_has_none_moves_the_tone_figure_only_by_its_share`
    /// holds the measure to it.
    pub tone_db: f64,
    /// The same difference with every compared band counted equally, however weak.
    ///
    /// Reported beside [`Character::tone_db`] rather than instead of it, so that the weighting is
    /// visible rather than hidden. Where the two are far apart, the disagreement is in bands where
    /// the reference carries very little, which is worth knowing and is not the same as the patch
    /// being wrong: this instrument may be quiet there too, or may have filled a band the
    /// reference leaves empty, which this figure counts in full and the tone figure barely counts.
    pub every_band_db: f64,
    /// The single band that disagrees most.
    pub worst_band: Option<Band>,
    /// Every frame of the amplitude envelope, in order.
    pub frames: Vec<Frame>,
    /// The RMS difference over every compared frame, in dB. This is the figure that answers
    /// whether the amplitude envelope is the same.
    pub shape_db: f64,
    /// The single frame that disagrees most.
    pub worst_frame: Option<Frame>,
    /// The number of bands with enough energy to compare: at least one.
    pub compared_bands: usize,
    /// The number of frames with enough level to compare: at least one.
    pub compared_frames: usize,
}

/// Where one band of [`bands`] lies, in Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BandEdges {
    /// The lower edge.
    pub low_hz: f64,
    /// The centre, on the standard series of third-octave centres around 1 kHz.
    pub centre_hz: f64,
    /// The upper edge.
    pub high_hz: f64,
}

/// The third-octave bands the audible range is divided into, lowest first.
///
/// Each band's edges are a sixth of an octave either side of its centre, so neighbouring bands
/// meet exactly and nothing between [`HEARD_FROM_HZ`] and [`HEARD_TO_HZ`] falls between two bands.
#[must_use]
pub fn bands() -> Vec<BandEdges> {
    let per_octave = count_to_f64(BANDS_PER_OCTAVE);
    let edge = 2.0_f64.powf(0.5 / per_octave);
    // Rounded outward at both ends, so that the audible range is covered completely: rounding
    // inward leaves a sliver at each end in no band at all, and energy there would be silently
    // dropped from every figure below.
    let first = ((HEARD_FROM_HZ / 1000.0).log2() * per_octave).floor();
    let last = ((HEARD_TO_HZ / 1000.0).log2() * per_octave).ceil();
    let mut out = Vec::new();
    let mut step = first;
    while step <= last {
        let centre_hz = 1000.0 * 2.0_f64.powf(step / per_octave);
        out.push(BandEdges {
            low_hz: centre_hz / edge,
            centre_hz,
            high_hz: centre_hz * edge,
        });
        step += 1.0;
    }
    out
}

/// Compares the character of two renders of the same note.
///
/// `reference` is the target; `ours` is this instrument's render. Both are at sample rate `rate`.
///
/// Each render's spectrum is normalised to its own total, so the timbre figure measures the
/// distribution of energy and nothing else, and a difference in overall level cannot show up
/// there. Level over time is measured separately, in the frames, where a single gain brings the
/// two to the same total energy across the whole note: the same convention
/// [`crate::compare::across_the_note`] uses, so figures from the two can be read side by side.
///
/// # Errors
///
/// [`CharacterError`] where nothing could be compared: a render holding a sample that is not a
/// finite number, a reference that is silent where the two overlap, and renders with no audible
/// band or no whole frame of envelope. Each is refused rather than given a figure, because the
/// figure would read as the two agreeing or as this instrument being far off.
///
/// implements: CAP.TOOLING.REFERENCE.CHARACTER
/// uses: CAP.TOOLING.ANALYSIS.SPECTRUM
pub fn character(reference: &[f64], ours: &[f64], rate: f64) -> Result<Character, CharacterError> {
    let (reference, ours) = comparable(reference, ours)?;
    let bands = compare_bands(reference, ours, rate);
    let frames = compare_frames(reference, ours, rate);

    let compared_bands = bands.iter().filter(|b| b.measured).count();
    let compared_frames = frames.iter().filter(|f| f.measured).count();
    if compared_bands == 0 || compared_frames == 0 {
        return Err(CharacterError::NothingCompared);
    }

    let every_band_db = rms(&bands
        .iter()
        .filter(|b| b.measured)
        .map(|b| b.difference_db)
        .collect::<Vec<f64>>());
    // Each band counts by the reference's energy there as the ear weights it, on the A-weighting
    // curve, so that the difference is weighted by its audibility. By unweighted energy, a strong
    // rumble the ear barely hears could carry most of the figure:
    // `a_difference_the_ear_barely_hears_does_not_carry_the_figure`.
    let tone_db = weighted_root_mean_square(bands.iter().filter(|b| b.measured).map(|b| {
        (
            power_ratio(b.reference_db) * a_weighting(b.centre_hz.max(HEARD_FROM_HZ)),
            b.difference_db,
        )
    }));
    let worst_band = bands
        .iter()
        .filter(|b| b.measured)
        .max_by(|a, b| a.difference_db.abs().total_cmp(&b.difference_db.abs()))
        .cloned();

    let shape_db = rms(&frames
        .iter()
        .filter(|f| f.measured)
        .map(|f| f.difference_db)
        .collect::<Vec<f64>>());
    let worst_frame = frames
        .iter()
        .filter(|f| f.measured)
        .max_by(|a, b| a.difference_db.abs().total_cmp(&b.difference_db.abs()))
        .cloned();

    Ok(Character {
        bands,
        tone_db,
        every_band_db,
        worst_band,
        frames,
        shape_db,
        worst_frame,
        compared_bands,
        compared_frames,
    })
}

/// The two renders over the length they share, or why nothing can be measured of them: a sample
/// that is not a finite number in either render, no length in common, or a reference silent over
/// that length.
///
/// What every measure of a pair of renders here requires before it measures, so that [`character`]
/// and [`crate::measures::plain`] refuse the same pairs. A figure taken past any of these would be
/// arithmetic: a NaN measured round, or this instrument scaled against a reference of nothing.
///
/// # Errors
///
/// [`CharacterError::NotFinite`], naming the render, [`CharacterError::NothingCompared`] where
/// either render is empty, and [`CharacterError::SilentReference`].
pub(crate) fn comparable<'a>(
    reference: &'a [f64],
    ours: &'a [f64],
) -> Result<(&'a [f64], &'a [f64]), CharacterError> {
    for (which, samples) in [(Render::Reference, reference), (Render::Ours, ours)] {
        if !samples.iter().all(|sample| sample.is_finite()) {
            return Err(CharacterError::NotFinite(which));
        }
    }
    let length = reference.len().min(ours.len());
    let (reference, ours) = (&reference[..length], &ours[..length]);
    if length == 0 {
        return Err(CharacterError::NothingCompared);
    }
    if energy(reference) == 0.0 {
        return Err(CharacterError::SilentReference);
    }
    Ok((reference, ours))
}

/// The long-term average spectrum across the whole note.
///
/// Every window of the note is transformed and the results averaged, so the result is the average
/// distribution of energy rather than the distribution at one moment. Each window is first
/// multiplied by [`Taper::Hann`], which stops a partial that does not complete a whole number of
/// cycles in the window from leaking its energy across every band.
///
/// The window is [`Taper::Hann`]'s periodic form, not the symmetric form (dividing by one less
/// than the length): these windows overlap by three quarters, and the periodic form is the one
/// whose overlapped copies sum to a constant.
pub(crate) fn average_spectrum(samples: &[f64], rate: f64) -> Vec<f64> {
    let hop = WINDOW / 4;

    let mut total: Vec<f64> = Vec::new();
    let mut windows = 0usize;
    let mut at = 0usize;
    while at + WINDOW <= samples.len() {
        // A window holding a sample that is not finite is one the spectrum cannot take, and is left
        // out of the average. Its two callers, [`character`] and [`crate::measures::plain`], each
        // refuse such a render through [`comparable`] before it reaches here.
        if let Some(block) = Block::new(&samples[at..at + WINDOW]) {
            let here = spectrum(block, rate, Taper::Hann);
            if total.is_empty() {
                total = vec![0.0; here.energies().len()];
            }
            for (sum, energy) in total.iter_mut().zip(here.energies()) {
                *sum += energy;
            }
            windows += 1;
        }
        at += hop;
    }

    // A note shorter than one window still has a character, so it is measured as a single
    // window rather than reported as empty. Its resolution is whatever its length allows. The
    // window is the next power of two at or above its length, padded with silence, so that the
    // whole note is in it.
    if windows == 0 {
        if samples.is_empty() {
            return Vec::new();
        }
        let count = samples.len().next_power_of_two();
        let mut padded = vec![0.0; count];
        padded[..samples.len()].copy_from_slice(samples);
        if let Some(block) = Block::new(&padded) {
            return spectrum(block, rate, Taper::Hann).energies().to_vec();
        }
        return Vec::new();
    }

    for sum in &mut total {
        *sum /= count_to_f64(windows);
    }
    total
}

/// Sums each long-term average spectrum into third-octave bands and compares the two; no bands
/// where either render is empty, or where the reference holds nothing but rounding in the bands the
/// ear hears ([`ROUNDING_DB`]).
fn compare_bands(reference: &[f64], ours: &[f64], rate: f64) -> Vec<Band> {
    let theirs = average_spectrum(reference, rate);
    let mine = average_spectrum(ours, rate);
    let edges = bands();
    if theirs.is_empty() || mine.is_empty() {
        return Vec::new();
    }

    // Each spectrum is normalised to its own total, so what is compared is the distribution of
    // energy and not the render's level.
    let gather = |energies: &[f64]| -> Vec<f64> {
        let spacing = rate / count_to_f64((energies.len() - 1) * 2);
        let total: f64 = energies.iter().sum::<f64>().max(f64::MIN_POSITIVE);
        edges
            .iter()
            .map(|band| {
                let mut held = 0.0;
                for (place, energy) in energies.iter().enumerate() {
                    let hz = count_to_f64(place) * spacing;
                    if (band.low_hz..band.high_hz).contains(&hz) {
                        held += energy;
                    }
                }
                held / total
            })
            .collect()
    };

    let theirs = gather(&theirs);
    let mine = gather(&mine);
    // The reference alone sets the scale and the floor, so what is compared does not move with
    // what this instrument happens to do. See BAND_FLOOR_DB.
    let loudest = theirs.iter().fold(0.0_f64, |most, share| most.max(*share));
    // Audibility is judged on the A-weighting curve.
    // A band the ear is 40 dB less sensitive to is not heard at the level a meter reads, so the
    // floor is set by the strongest band after A-weighting, and each band is held to it after
    // A-weighting. The difference in a band is a ratio of the two renders, in which the weighting
    // cancels, so only which bands are compared changes:
    // `a_band_the_ear_cannot_hear_is_not_compared`.
    let heard = |centre: f64| a_weighting(centre.max(HEARD_FROM_HZ));
    let loudest_heard = edges
        .iter()
        .zip(theirs.iter())
        .map(|(band, share)| share * heard(band.centre_hz))
        .fold(0.0_f64, f64::max);
    // The reference must carry something the ear hears above rounding. One whose energy lies all
    // at 0 Hz or below the audible range would otherwise take its floor from the transform's
    // rounding residue, and every band of this instrument's would be scored hundreds of decibels
    // apart against that. So nothing is compared, and `character` says so. See ROUNDING_DB.
    if loudest_heard <= power_ratio(ROUNDING_DB) {
        return Vec::new();
    }
    let floor_heard = loudest_heard * power_ratio(BAND_FLOOR_DB);

    edges
        .iter()
        .zip(theirs.iter().zip(mine.iter()))
        .map(|(band, (a, b))| {
            let weight = heard(band.centre_hz);
            let measured = a * weight > floor_heard || b * weight > floor_heard;
            // The same floor, taken back to this band's own unweighted share.
            let floor = floor_heard / weight;
            let reference_db = power_db(a.max(floor) / loudest);
            let ours_db = power_db(b.max(floor) / loudest);
            Band {
                centre_hz: band.centre_hz,
                low_hz: band.low_hz,
                high_hz: band.high_hz,
                reference_db,
                ours_db,
                difference_db: if measured {
                    ours_db - reference_db
                } else {
                    0.0
                },
                measured,
            }
        })
        .collect()
}

/// Compares the two renders' amplitude envelopes, frame by frame.
fn compare_frames(reference: &[f64], ours: &[f64], rate: f64) -> Vec<Frame> {
    // One gain for the whole note, so that the amplitude envelope survives rather than being
    // flattened frame by frame: the same convention `across_the_note` uses.
    let whole = |s: &[f64]| energy(s).max(f64::MIN_POSITIVE);
    let gain = (whole(reference) / whole(ours)).sqrt();

    let mut levels = Vec::new();
    let mut at = 0usize;
    while at + FRAME <= reference.len() {
        let frame = at..at + FRAME;
        levels.push((at, rms(&reference[frame.clone()]), rms(&ours[frame]) * gain));
        at += FRAME_HOP;
    }

    let loudest = levels
        .iter()
        .fold(0.0_f64, |most, (_, theirs, _)| most.max(*theirs))
        .max(f64::MIN_POSITIVE);
    let floor = loudest * amplitude_ratio(FRAME_FLOOR_DB);

    levels
        .into_iter()
        .map(|(at, theirs, mine)| {
            let measured = theirs > floor;
            let reference_db = amplitude_db(theirs.max(floor) / loudest);
            let ours_db = amplitude_db(mine.max(floor) / loudest);
            Frame {
                at: count_to_f64(at) / rate,
                reference_db,
                ours_db,
                difference_db: if measured {
                    ours_db - reference_db
                } else {
                    0.0
                },
                measured,
            }
        })
        .collect()
}

/// The weighted RMS of a run of `(weight, difference)` pairs.
///
/// The caller passes each band's A-weighted energy share as its weight, so a band carrying a
/// hundredth of the weighted energy moves the result by a hundredth of what the strongest band
/// does.
fn weighted_root_mean_square(values: impl Iterator<Item = (f64, f64)>) -> f64 {
    let mut total = 0.0;
    let mut weight = 0.0;
    for (share, value) in values {
        total += share * value * value;
        weight += share;
    }
    if weight <= 0.0 {
        return 0.0;
    }
    (total / weight).sqrt()
}
