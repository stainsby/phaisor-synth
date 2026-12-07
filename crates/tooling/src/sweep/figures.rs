//! The figures a sweep reports about where the whole library sits, read back from an earlier
//! report, and the guard that holds a later sweep to them.

use std::collections::BTreeSet;
use std::fmt;
use std::num::{ParseFloatError, ParseIntError};

use crate::bank::Voice;
use crate::convert::count_to_f64;

use super::{Aspect, MeasuredAt, Sweep, at_share};

mod report;

use report::{ALL_OF_IT, HEARING_LINE, TAPER_LINE_HANN, UNMEASURED_HEADING};
pub use report::{cell, sound_number, write_unmeasured};

#[cfg(test)]
mod tests;

/// The rows of the distribution table: each label, and the quantile it stands for.
///
/// Held here rather than in the command that prints them, so that the figures a report states and
/// the figures a later sweep is held to are the same figures, read from one place. A figure
/// computed separately from what it describes drifts from it.
const QUANTILES: [(&str, f64); 6] = [
    ("best tenth", 0.10),
    ("best quarter", 0.25),
    ("half (the median)", 0.50),
    ("three quarters", 0.75),
    ("nine tenths", 0.90),
    ("all of them (the worst)", 1.00),
];

/// The bounds the second distribution table counts within, in dB.
const WITHIN_BOUNDS: [f64; 6] = [1.0, 2.0, 3.0, 5.0, 10.0, 20.0];

/// How much further from the reference a distribution figure may drift before a sweep is refused,
/// in dB.
///
/// Reasoned, not measured. It does not cover run-to-run noise: two full sweeps of the whole
/// library run back to back produce byte-identical reports, so the measurement has no scatter of
/// its own. It covers the printed precision. A report states these figures to 0.1 dB, so two runs
/// either side of a rounding boundary can differ by one printed step without anything having
/// changed. Allowing one step keeps the guard from false alarms; allowing two would let a real
/// drift through.
pub const QUANTILE_ALLOWANCE_DB: f64 = 0.1;

/// How far the share of measurements within a bound may fall before a sweep is refused, in
/// percentage points.
///
/// Measured on 2026-08-17, on a change that improved the sweep: raising the click limit to the
/// DX7's own envelope step. Comparing the sweeps either side of it, the largest fall in any share
/// was one printed step (99.8% to 99.7% at the 20 dB bound, three measurements out of 3,936),
/// while the quartile improved and every other figure held. A guard that refused that change would
/// refuse improvements, so one step is allowed and two are not.
pub const SHARE_ALLOWANCE_POINTS: f64 = 0.1;

/// The number of decimal places a report states these figures to.
///
/// The guard compares the figures as published, not as computed, and this makes that true. A
/// baseline is a report an earlier sweep wrote, so its figures are already rounded to what a
/// reader sees; comparing an unrounded fresh figure against a rounded old one spends part of the
/// allowance on the rounding. The test that reads a report back and requires it to recover the
/// figures that wrote it checks this.
const PRINTED_PLACES: i32 = 1;

/// One row of a quantile table.
#[derive(Debug, Clone, PartialEq)]
struct Quantile {
    /// Its label, one of [`QUANTILES`].
    label: &'static str,
    /// The distance, in dB, at or below which that share of measurements falls.
    decibels: f64,
}

/// One row of a table of shares within a bound.
#[derive(Debug, Clone, PartialEq)]
struct Share {
    /// The bound, in dB, one of [`WITHIN_BOUNDS`].
    bound_db: f64,
    /// The number of measurements within it.
    count: usize,
    /// Their share of all measurements, as a percentage.
    percent: f64,
}

/// Where one aspect of the whole library sits: the two tables under one of a report's distribution
/// headings.
///
/// Built only by [`Distribution::of`] and by reading a report, each of which gives the rows below
/// in the order below. Two are compared row by row, and only after [`Distribution::rows_match`]
/// has said they hold the same rows, so that a row missing cannot shift every row after it.
#[derive(Debug, Clone, PartialEq)]
struct Distribution {
    /// One row per entry of [`QUANTILES`], in that order; or none, from a sweep that measured
    /// nothing.
    quantiles: Vec<Quantile>,
    /// One row per entry of [`WITHIN_BOUNDS`], in that order.
    shares: Vec<Share>,
}

/// The figures a sweep reports about where the whole library sits.
///
/// Produced from a live sweep, and read back from a report a previous sweep wrote, so that the two
/// can be compared without either side re-deriving what the other meant. Both are measured with a
/// raised-cosine fade on every block, with each band counted by its loudness to the ear, and at the
/// settings the comparison asks for: a report that does not state all three is not read.
#[derive(Debug, Clone, PartialEq)]
pub struct Figures {
    /// The timbre distances.
    tone: Distribution,
    /// The amplitude-envelope distances.
    ///
    /// `None` where a baseline report has no envelope section. Such a report is still a usable
    /// baseline for timbre, and the comparison states that the envelope was not compared rather
    /// than passing it silently.
    shape: Option<Distribution>,
    /// Every sound the sweep could not measure, at any of its notes, each once.
    ///
    /// Carried because the distributions cannot show it: a sound that cannot be measured leaves
    /// them, so a sound that stops being measurable moves them, if at all, towards the reference.
    unmeasured: BTreeSet<Unmeasured>,
}

/// A sound a sweep could not measure, as its report names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unmeasured {
    /// The bank file, by file name; or, where a folder of the library could not be read, its path.
    pub bank: String,
    /// The sound's number in the bank, or `None` where the whole file or folder could not be read.
    pub voice: Option<Voice>,
}

impl fmt::Display for Unmeasured {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.voice {
            Some(voice) => write!(out, "{} sound {voice}", self.bank),
            None => write!(out, "{}, {ALL_OF_IT}", self.bank),
        }
    }
}

/// One figure that moved between a baseline and a fresh sweep.
#[derive(Debug, Clone, PartialEq)]
pub struct Movement {
    /// The figure that moved, in the report's own words for it.
    pub what: String,
    /// The baseline's value.
    pub was: f64,
    /// This sweep's value.
    pub now: f64,
    /// How much worse it got, in the figure's own units: dB for a quantile, percentage points for
    /// a share. Negative means it improved.
    pub worse_by: f64,
    /// The unit of the three figures above, so that a reader never has to infer it, written to
    /// read correctly straight after a number: ` dB` for a distance from the reference, `%` for a
    /// share of the measurements.
    pub unit: &'static str,
    /// Whether the movement exceeds the allowance, which refuses a sweep.
    pub refused: bool,
}

/// Why a baseline report cannot be read, or cannot be compared with a sweep.
#[derive(Debug, Clone, PartialEq)]
pub enum BaselineError {
    /// The document has no distribution of tone, so it is not a sweep report.
    NotAReport,
    /// A quantile row is missing under a heading that is present.
    NoQuantile {
        /// The row's label.
        label: &'static str,
        /// The heading it belongs under.
        heading: &'static str,
    },
    /// A share row is missing under a heading that is present.
    NoShare {
        /// The bound the row counts within, as the report writes it.
        bound: String,
        /// The heading it belongs under.
        heading: &'static str,
    },
    /// A quantile row's figure does not parse.
    Figure {
        /// The row's label.
        label: &'static str,
        /// The figure as written.
        text: String,
        /// Why it does not parse.
        source: ParseFloatError,
    },
    /// A share row's count does not parse.
    Count {
        /// The bound the row counts within, as the report writes it.
        bound: String,
        /// Why it does not parse.
        source: ParseIntError,
    },
    /// A share row's percentage does not parse.
    Percent {
        /// The bound the row counts within, as the report writes it.
        bound: String,
        /// Why it does not parse.
        source: ParseFloatError,
    },
    /// The baseline does not state that its spectra were measured with a raised-cosine fade on
    /// every block: they were measured under another taper.
    OtherTaper,
    /// The baseline does not state that its bands were counted by their loudness to the ear: they
    /// were counted as a meter reads them.
    OtherHearing,
    /// The baseline does not state the notes, release time, render length and velocity it was
    /// measured at.
    NoSettings,
    /// The line stating the baseline's settings does not read as settings: the line as written.
    Settings(String),
    /// The baseline was measured at other settings than this sweep.
    OtherSettings {
        /// The baseline's.
        baseline: MeasuredAt,
        /// This sweep's.
        sweep: MeasuredAt,
    },
    /// One of the two was a sweep that measured nothing, so it has no distribution to compare.
    NothingMeasured,
    /// The two do not hold the same rows: these figures carry no distribution of shape and the
    /// baseline's do, or a distribution of one lacks a row of the other's or holds it elsewhere.
    OtherRows,
    /// The baseline does not say how many measurements it could not make.
    NoUnmeasuredCount,
    /// A row of the table of what could not be measured does not name a sound.
    UnmeasuredRow(String),
    /// The baseline names fewer measurements it could not make than it counts, so a sound a sweep
    /// cannot measure could not be told from one the baseline could not measure either.
    UnmeasuredNotNamed {
        /// How many it names.
        named: usize,
        /// How many it counts.
        counted: usize,
    },
}

impl fmt::Display for BaselineError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAReport => out.write_str(
                "this does not look like a sweep report: it has no distribution of tone",
            ),
            Self::NoQuantile { label, heading } => write!(
                out,
                "the baseline has no row for `{label}` under `{heading}`"
            ),
            Self::NoShare { bound, heading } => write!(
                out,
                "the baseline has no row counting within {bound} under `{heading}`"
            ),
            Self::Figure { label, text, .. } => write!(
                out,
                "the baseline's figure for `{label}` is not a number: `{text}`"
            ),
            Self::Count { bound, .. } => {
                write!(out, "the baseline's count within {bound} is not a number")
            }
            Self::Percent { bound, .. } => {
                write!(out, "the baseline's share within {bound} is not a number")
            }
            Self::OtherTaper => out.write_str(
                "the baseline does not say it was measured with a raised-cosine fade on every \
                 block, as this sweep is, so the two cannot be compared: changing the taper moves \
                 every figure in the library at once. Retake the baseline from this sweep before \
                 guarding against it.",
            ),
            Self::OtherHearing => out.write_str(
                "the baseline does not say it counted bands by their loudness to the ear, as this \
                 sweep does, rather than by their energy as a meter reads it, so the two cannot be \
                 compared: changing how the bands are counted moves every figure in the library at \
                 once. Retake the baseline from this sweep before guarding against it.",
            ),
            Self::NoSettings => out.write_str(
                "the baseline does not say the notes, release time, render length and velocity it \
                 was measured at, so it cannot be told whether it was measured as this sweep is. \
                 Retake the baseline from this sweep before guarding against it.",
            ),
            Self::Settings(line) => write!(
                out,
                "the baseline's line `{line}` does not read as the settings it was measured at"
            ),
            Self::OtherSettings { baseline, sweep } => {
                out.write_str("the baseline was measured at other settings than this sweep: ")?;
                report::write_differences(out, baseline, sweep)?;
                out.write_str(
                    ". Each moves every figure in the library at once, so the two cannot be \
                     compared. Sweep at the baseline's settings, or retake the baseline at these, \
                     before guarding against it.",
                )
            }
            Self::NothingMeasured => out.write_str(
                "there is nothing to compare: a sweep that measured nothing has no distribution",
            ),
            Self::OtherRows => out.write_str(
                "the baseline reports different figures from this sweep, so the two cannot be \
                 compared",
            ),
            Self::NoUnmeasuredCount => {
                out.write_str("the baseline does not say how many measurements it could not make")
            }
            Self::UnmeasuredRow(row) => write!(
                out,
                "the baseline's row `{row}` under `{UNMEASURED_HEADING}` does not name a sound"
            ),
            Self::UnmeasuredNotNamed { named, counted } => write!(
                out,
                "the baseline names {named} of the {counted} measurements it could not make, so a \
                 sound this sweep cannot measure could not be told from one the baseline could \
                 not measure either. Retake the baseline from this sweep before guarding against \
                 it."
            ),
        }
    }
}

impl std::error::Error for BaselineError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Figure { source, .. } | Self::Percent { source, .. } => Some(source),
            Self::Count { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// A figure rounded to the precision a report states it to.
fn as_printed(value: f64) -> f64 {
    let scale = 10.0_f64.powi(PRINTED_PLACES);
    (value * scale).round() / scale
}

/// A bound as a report writes it, `5 dB`, and as a refusal names it.
fn bound_text(bound_db: f64) -> String {
    format!("{bound_db:.0} dB")
}

impl Distribution {
    /// One aspect of a sweep, at the precision a report states it to.
    fn of(sweep: &Sweep, aspect: Aspect) -> Self {
        let measured = sweep.readings.len();
        let sorted = sweep.distribution(aspect);
        let quantiles = QUANTILES
            .iter()
            .filter_map(|(label, share)| {
                at_share(&sorted, *share).map(|value| Quantile {
                    label,
                    decibels: as_printed(value),
                })
            })
            .collect();
        let shares = WITHIN_BOUNDS
            .iter()
            .map(|bound| {
                let count = sweep.within(aspect, *bound);
                let percent = if measured > 0 {
                    as_printed(100.0 * count_to_f64(count) / count_to_f64(measured))
                } else {
                    0.0
                };
                Share {
                    bound_db: *bound,
                    count,
                    percent,
                }
            })
            .collect();
        Self { quantiles, shares }
    }

    /// Whether `other` holds the same rows as this, in the same order: the same quantile labels
    /// and the same share bounds.
    fn rows_match(&self, other: &Self) -> bool {
        self.quantiles.len() == other.quantiles.len()
            && self.shares.len() == other.shares.len()
            && self
                .quantiles
                .iter()
                .zip(&other.quantiles)
                .all(|(mine, theirs)| mine.label == theirs.label)
            && self
                .shares
                .iter()
                .zip(&other.shares)
                .all(|(mine, theirs)| mine.bound_db.total_cmp(&theirs.bound_db).is_eq())
    }

    /// How each quantile moved from a baseline's, labelled with `what` after the row's own label.
    ///
    /// A quantile is worse when it is larger: further from the reference. Row by row, on rows
    /// [`Distribution::rows_match`] has matched.
    fn quantiles_against<'a>(
        &'a self,
        baseline: &'a Self,
        what: &'a str,
    ) -> impl Iterator<Item = Movement> + 'a {
        self.quantiles
            .iter()
            .zip(&baseline.quantiles)
            .map(move |(now, was)| {
                let worse_by = now.decibels - was.decibels;
                Movement {
                    what: format!("{}{what}", now.label),
                    was: was.decibels,
                    now: now.decibels,
                    worse_by,
                    unit: " dB",
                    refused: worse_by > QUANTILE_ALLOWANCE_DB,
                }
            })
    }

    /// How each share moved from a baseline's, labelled with `what` after the bound.
    ///
    /// A share is worse when it is smaller: fewer patches close to the reference. Row by row, on
    /// rows [`Distribution::rows_match`] has matched.
    fn shares_against<'a>(
        &'a self,
        baseline: &'a Self,
        what: &'a str,
    ) -> impl Iterator<Item = Movement> + 'a {
        self.shares
            .iter()
            .zip(&baseline.shares)
            .map(move |(now, was)| {
                let worse_by = was.percent - now.percent;
                Movement {
                    what: format!("the share within {}{what}", bound_text(now.bound_db)),
                    was: was.percent,
                    now: now.percent,
                    worse_by,
                    unit: "%",
                    refused: worse_by > SHARE_ALLOWANCE_POINTS,
                }
            })
    }
}

impl Figures {
    /// The figures a sweep's own readings give, at the precision a report states them to.
    #[must_use]
    pub fn of(sweep: &Sweep) -> Self {
        Self {
            tone: Distribution::of(sweep, Aspect::Tone),
            shape: Some(Distribution::of(sweep, Aspect::Shape)),
            unmeasured: sweep
                .refusals
                .iter()
                .map(|refusal| Unmeasured {
                    bank: refusal.bank.clone(),
                    voice: refusal.voice,
                })
                .collect(),
        }
    }

    /// Reads the figures back from a report a previous sweep wrote, for a sweep measured `at` the
    /// settings given.
    ///
    /// Only the rows under the distribution heading are read, and each is found by its label: a
    /// loose reading can take a table of patch names for something else. A baseline that does not
    /// parse is refused here rather than read as zero, because a guard that treats an unreadable
    /// baseline as nothing to beat passes everything.
    ///
    /// Everything that decides whether a baseline can be held to and depends on the baseline alone
    /// is settled here, so that a program can refuse it before measuring anything: how it was
    /// measured and at what settings, that it carries every row a sweep reports, and that it names
    /// every measurement it could not make. A sweep compared with figures read here is refused by
    /// [`Figures::against`] only for a fault of its own: having measured nothing.
    ///
    /// # Errors
    ///
    /// [`BaselineError::NotAReport`] if the tone heading is missing, [`BaselineError::OtherTaper`]
    /// or [`BaselineError::OtherHearing`] if the report does not state that it was measured as a
    /// sweep measures, [`BaselineError::NoSettings`] or [`BaselineError::Settings`] if it does not
    /// state the settings it was measured at, [`BaselineError::OtherSettings`] if they are not
    /// `at`, [`BaselineError::NoUnmeasuredCount`] or [`BaselineError::UnmeasuredNotNamed`] if it
    /// does not count and name what it could not measure, and the error naming the row if any
    /// expected row is absent or unreadable.
    pub fn read_from(report: &str, at: &MeasuredAt) -> Result<Self, BaselineError> {
        let tone =
            report::read_section(report, report::TONE_HEADING)?.ok_or(BaselineError::NotAReport)?;
        // A report with no envelope section is still a usable baseline for timbre; what must not
        // happen is the envelope passing silently, and the comparison states which figures it
        // actually compared.
        let shape = report::read_section(report, report::SHAPE_HEADING)?;
        // Refused rather than compared. Changing the taper, how the bands are counted, or any of
        // the settings moves every figure in the library at once, so a comparison across any of
        // them would report a change in the measurement as a change in the instrument.
        if !report.contains(TAPER_LINE_HANN) {
            return Err(BaselineError::OtherTaper);
        }
        if !report.contains(HEARING_LINE) {
            return Err(BaselineError::OtherHearing);
        }
        let baseline = report::read_measured_at(report)?;
        if baseline != *at {
            return Err(BaselineError::OtherSettings {
                baseline,
                sweep: at.clone(),
            });
        }
        Ok(Self {
            tone,
            shape,
            unmeasured: report::read_unmeasured(report)?,
        })
    }

    /// Every sound the sweep could not measure, at any of its notes, each once.
    #[must_use]
    pub const fn unmeasured(&self) -> &BTreeSet<Unmeasured> {
        &self.unmeasured
    }

    /// The sounds these figures' sweep could not measure that the baseline's sweep measured: a
    /// sound named here was measured in the baseline at every note and is refused now at one or
    /// more. The two are sweeps of one library, as every comparison here is.
    ///
    /// Asked separately from [`Figures::against`] because no distribution can show it: a sound
    /// that cannot be measured leaves the distributions, so one that stops being measurable can
    /// only move them towards the reference.
    #[must_use]
    pub fn newly_unmeasured(&self, baseline: &Self) -> Vec<Unmeasured> {
        self.unmeasured
            .difference(&baseline.unmeasured)
            .cloned()
            .collect()
    }

    /// How every figure moved between a baseline and these, worst movement first.
    ///
    /// A quantile is worse when it is larger: further from the reference. A share is worse when it
    /// is smaller: fewer patches close to it.
    ///
    /// # Errors
    ///
    /// [`BaselineError::NothingMeasured`] where either side comes from a sweep that measured
    /// nothing, and [`BaselineError::OtherRows`] where the two do not hold the same rows. Against
    /// a baseline [`Figures::read_from`] read, only the first can happen, and only where these
    /// figures come from a sweep that measured nothing: the reader puts every row in its place and
    /// refuses a report with one missing. The rows are checked here as well, so that the
    /// comparison does not rest on the reader alone.
    pub fn against(&self, baseline: &Self) -> Result<Vec<Movement>, BaselineError> {
        if self.tone.quantiles.is_empty() || baseline.tone.quantiles.is_empty() {
            return Err(BaselineError::NothingMeasured);
        }
        // Timbre first, then the amplitude envelope. The envelope is compared only where the
        // baseline has it: a baseline with none is still usable for timbre. The caller must not
        // read its silence as agreement, which is why [`Figures::compares_shape`] exists and the
        // report prints it.
        let aspects = [
            ("", Some(&self.tone), Some(&baseline.tone)),
            (" in shape", self.shape.as_ref(), baseline.shape.as_ref()),
        ];
        let mut by_quantile = Vec::new();
        let mut by_share = Vec::new();
        for (what, mine, theirs) in aspects {
            let Some(theirs) = theirs else {
                continue;
            };
            let mine = mine.ok_or(BaselineError::OtherRows)?;
            if !mine.rows_match(theirs) {
                return Err(BaselineError::OtherRows);
            }
            by_quantile.extend(mine.quantiles_against(theirs, what));
            by_share.extend(mine.shares_against(theirs, what));
        }

        let mut moved = by_quantile;
        moved.extend(by_share);
        moved.sort_by(|a, b| b.worse_by.total_cmp(&a.worse_by));
        Ok(moved)
    }

    /// Whether these figures include the envelope distribution.
    ///
    /// A baseline without an envelope section does not, and a comparison against one guards timbre
    /// only. The report states this explicitly rather than leaving a reader to assume both were
    /// checked.
    #[must_use]
    pub const fn compares_shape(&self) -> bool {
        self.shape.is_some()
    }
}
