//! The parts of a sweep report a later sweep reads back, written and read here in one place: the
//! count at its head, the settings and measuring lines under it, the two distribution sections,
//! and the table of what could not be measured.
//!
//! One place, so that a report a sweep writes is a report a later sweep can read: a heading or a
//! row changed here changes the writer and the reader together, and the test that reads a written
//! report back sees both.

use std::collections::BTreeSet;
use std::fmt::{self, Write as _};

use phaisor_engine::op::{Key, Velocity};

use super::{
    BaselineError, Distribution, Figures, QUANTILES, Quantile, Share, Unmeasured, Voice,
    WITHIN_BOUNDS, bound_text,
};
use crate::sweep::{MeasuredAt, Refusal, Sweep, Timing};

/// The line a report carries to state that every block of its spectra was measured under
/// [`Taper::Hann`](crate::spectrum::Taper::Hann), the taper [`crate::character`] applies; a report
/// calls it a raised-cosine fade.
///
/// A fixed form, read back by [`Figures::read_from`], which refuses a report without it: changing
/// the taper moves every figure in the library at once, so figures measured under another cannot
/// be compared with a sweep's.
pub(super) const TAPER_LINE_HANN: &str = "**Measured with a raised-cosine fade on every block.**";

/// The line a report carries to state that its bands were judged by audibility.
///
/// A fixed form, read back by [`Figures::read_from`] and required by it, like
/// [`TAPER_LINE_HANN`].
pub(super) const HEARING_LINE: &str =
    "**Each band judged and counted by its loudness to the ear, on the A-weighting curve.**";

/// The words that follow the count of measurements a report could not make, at its head: "0 could
/// not be measured." Read back by [`Figures::read_from`], which requires them.
const UNMEASURED_COUNT: &str = " could not be measured.";

/// The heading a report names, under it, every measurement it could not make, one row each, as
/// `| bank | sound number, or "all of it" | why |`. Read back by [`Figures::read_from`].
pub(super) const UNMEASURED_HEADING: &str = "## What could not be measured";

/// What a report writes in the sound-number column where a whole bank file or folder could not be
/// read.
pub(super) const ALL_OF_IT: &str = "all of it";

/// The heading a report writes the timbre distribution under.
pub(super) const TONE_HEADING: &str = "## The distribution of tone";

/// The heading a report writes the envelope distribution under.
pub(super) const SHAPE_HEADING: &str = "## The distribution of shape";

/// The pieces of the line that states the settings a report was measured at, in order, around the
/// notes, the velocity, the release time and the render length:
/// `**Measured at notes 36, 60, 84; velocity 99; released after 1 s; renders 2 s long.**`
const AT_NOTES: &str = "**Measured at notes ";
/// See [`AT_NOTES`].
const AT_VELOCITY: &str = "; velocity ";
/// See [`AT_NOTES`].
const AT_RELEASE: &str = "; released after ";
/// See [`AT_NOTES`].
const AT_LENGTH: &str = " s; renders ";
/// See [`AT_NOTES`].
const AT_END: &str = " s long.**";

/// What a reader of a report is told under each distribution heading.
const TONE_PROSE: &str = "How far apart the two renderings are in tone, in decibels, weighted by \
     how loud the reference is in each band to the ear. Zero would be identical. **The whole point \
     of this table is that it is a distribution and not an average**: a mean over a library where \
     most sounds are close and a few are hopeless describes neither group.\n\n";

/// See [`TONE_PROSE`].
const SHAPE_PROSE: &str = "How far apart the two renderings are in **how the note grows and \
     fades**, in decibels. A sound can be perfectly right in tone and badly wrong here, and \
     without this table nothing library-wide would see it.\n\n";

/// Text as one cell of a report's table: a `|` or a backslash escaped with a backslash, as
/// Markdown escapes it, and a line break made a space.
///
/// A reason for a refusal is what the reference renderer said, or an error naming a file, and a
/// bank's name is a file name; none of them is this program's to choose. Unescaped, a `|` in one
/// would split its row, and the report would be refused as a baseline by the program that wrote
/// it. Escaped rather than replaced, so that a bank's name read back is the name written, and a
/// sound refused in both sweeps is matched.
#[must_use]
pub fn cell(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '|' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' | '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// A sound's number in its bank as a report writes it, or "all of it" where the whole bank file or
/// folder could not be read.
#[must_use]
pub fn sound_number(voice: Option<Voice>) -> String {
    voice.map_or_else(|| ALL_OF_IT.to_owned(), |voice| voice.to_string())
}

/// The table of what could not be measured, and why, under the heading "What could not be
/// measured", where anything could not: every measurement, so that a later sweep held to the
/// report can tell a sound it cannot measure from one this could not.
pub fn write_unmeasured(out: &mut String, refusals: &[Refusal]) {
    if refusals.is_empty() {
        return;
    }
    // Writing to a `String` cannot fail, here and below.
    let _ = write!(
        out,
        "{UNMEASURED_HEADING}\n\n| Bank | Sound number | Why |\n|---|---|---|\n"
    );
    for refusal in refusals {
        let _ = writeln!(
            out,
            "| {} | {} | {} |",
            cell(&refusal.bank),
            sound_number(refusal.voice),
            cell(&refusal.because)
        );
    }
    out.push('\n');
}

impl Sweep {
    /// The head of a report: how much was swept and measured, the settings it was measured at, and
    /// how its spectra were measured, each on the line a later sweep reads back.
    pub fn write_head(&self, out: &mut String) {
        let notes = self.measured_at.notes().len();
        // The count of what could not be measured is read back with the table of it, which must
        // name as many.
        let _ = write!(
            out,
            "**{} banks, {} sounds, {notes} notes each: {} measurements.** \
             {}{UNMEASURED_COUNT}\n\n",
            self.banks,
            self.sounds(),
            self.readings.len(),
            self.refusals.len()
        );
        out.push_str(&settings_line(&self.measured_at));
        out.push_str(
            " Every figure below moves when any of these does, so a baseline measured at others is \
             refused rather than compared.\n\n",
        );
        out.push_str(TAPER_LINE_HANN);
        out.push_str(
            " Every figure below moves when that changes, so a baseline measured without it is \
             refused rather than compared.\n\n",
        );
        out.push_str(HEARING_LINE);
        out.push_str(
            " A band the ear barely hears counts for little; a baseline counted otherwise is \
             refused rather than compared.\n\n",
        );
    }
}

impl Figures {
    /// The two distribution sections of a report, tone and then shape, each under its heading.
    pub fn write_distributions(&self, out: &mut String) {
        let _ = write!(out, "{TONE_HEADING}\n\n{TONE_PROSE}");
        self.tone.write_tables(out);
        let _ = write!(out, "{SHAPE_HEADING}\n\n{SHAPE_PROSE}");
        if let Some(shape) = &self.shape {
            shape.write_tables(out);
        }
    }
}

impl Distribution {
    /// The two tables of one distribution: its quantiles, and its shares within each bound.
    fn write_tables(&self, out: &mut String) {
        out.push_str("| Share of measurements | At or below |\n|---|---|\n");
        for row in &self.quantiles {
            let _ = writeln!(out, "| {} | {:.1} dB |", row.label, row.decibels);
        }
        out.push('\n');

        out.push_str("| Within | Measurements | Share |\n|---|---|---|\n");
        for row in &self.shares {
            let _ = writeln!(
                out,
                "| {} | {} | {:.1}% |",
                bound_text(row.bound_db),
                row.count,
                row.percent
            );
        }
        out.push('\n');
    }
}

/// The line stating the settings a sweep was measured at.
fn settings_line(at: &MeasuredAt) -> String {
    format!(
        "{AT_NOTES}{}{AT_VELOCITY}{}{AT_RELEASE}{}{AT_LENGTH}{}{AT_END}",
        notes_text(at.notes()),
        at.velocity().get(),
        at.timing().held().get(),
        at.timing().total().get()
    )
}

/// Notes as a report lists them: `36, 60, 84`.
fn notes_text(notes: &[Key]) -> String {
    notes
        .iter()
        .map(|note| note.get().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Each setting in which `baseline` and `sweep` differ, in a report's words, separated by
/// semicolons.
pub(super) fn write_differences(
    out: &mut impl fmt::Write,
    baseline: &MeasuredAt,
    sweep: &MeasuredAt,
) -> fmt::Result {
    let (was, now) = (baseline.timing(), sweep.timing());
    let differences = [
        (baseline.notes() != sweep.notes()).then(|| {
            format!(
                "notes {} in the baseline and {} here",
                notes_text(baseline.notes()),
                notes_text(sweep.notes())
            )
        }),
        (was.held() != now.held()).then(|| {
            format!(
                "released after {} s in the baseline and {} s here",
                was.held().get(),
                now.held().get()
            )
        }),
        (was.total() != now.total()).then(|| {
            format!(
                "renders {} s long in the baseline and {} s here",
                was.total().get(),
                now.total().get()
            )
        }),
        (baseline.velocity() != sweep.velocity()).then(|| {
            format!(
                "velocity {} in the baseline and {} here",
                baseline.velocity().get(),
                sweep.velocity().get()
            )
        }),
    ];
    out.write_str(
        &differences
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("; "),
    )
}

/// The settings a report states it was measured at.
///
/// # Errors
///
/// [`BaselineError::NoSettings`] where it states none, and [`BaselineError::Settings`] where the
/// line does not read as settings.
pub(super) fn read_measured_at(report: &str) -> Result<MeasuredAt, BaselineError> {
    let line = report
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with(AT_NOTES))
        .ok_or(BaselineError::NoSettings)?;
    let settings = line
        .strip_prefix(AT_NOTES)
        .and_then(|rest| rest.split_once(AT_END))
        .map(|(settings, _)| settings);
    settings
        .and_then(measured_at)
        .ok_or_else(|| BaselineError::Settings(line.to_owned()))
}

/// The settings in the words between [`AT_NOTES`] and [`AT_END`], or `None` where any of them does
/// not read.
fn measured_at(settings: &str) -> Option<MeasuredAt> {
    let (notes, rest) = settings.split_once(AT_VELOCITY)?;
    let (velocity, rest) = rest.split_once(AT_RELEASE)?;
    let (held, total) = rest.split_once(AT_LENGTH)?;
    let notes = notes
        .split(", ")
        .map(|note| note.parse().ok().and_then(Key::new))
        .collect::<Option<Vec<Key>>>()?;
    let timing = Timing::new(held.parse().ok()?, total.parse().ok()?)?;
    Some(MeasuredAt {
        velocity: Velocity::new(velocity.parse().ok()?)?,
        ..MeasuredAt::new(notes, timing)
    })
}

/// The two tables under one of a report's distribution headings, or `None` where the heading is
/// absent.
///
/// Only the rows between that heading and the next are read: a loose reading can take a table of
/// patch names for something else.
///
/// # Errors
///
/// The error naming the row, where the heading is present but a row it must carry is missing or
/// does not parse as a number. A partly written section is a broken baseline, not an absent one.
pub(super) fn read_section(
    report: &str,
    heading: &'static str,
) -> Result<Option<Distribution>, BaselineError> {
    let Some(rows) = rows_under(report, heading) else {
        return Ok(None);
    };

    let mut quantiles = Vec::new();
    for (label, _) in QUANTILES {
        let row = rows
            .iter()
            .find(|row| row.len() == 2 && row[0] == label)
            .ok_or(BaselineError::NoQuantile { label, heading })?;
        let decibels =
            row[1]
                .trim_end_matches(" dB")
                .parse()
                .map_err(|source| BaselineError::Figure {
                    label,
                    text: row[1].clone(),
                    source,
                })?;
        quantiles.push(Quantile { label, decibels });
    }

    let mut shares = Vec::new();
    for bound_db in WITHIN_BOUNDS {
        let bound = bound_text(bound_db);
        let Some(row) = rows.iter().find(|row| row.len() == 3 && row[0] == bound) else {
            return Err(BaselineError::NoShare { bound, heading });
        };
        let count = row[1].parse().map_err(|source| BaselineError::Count {
            bound: bound.clone(),
            source,
        })?;
        let percent =
            row[2]
                .trim_end_matches('%')
                .parse()
                .map_err(|source| BaselineError::Percent {
                    bound: bound.clone(),
                    source,
                })?;
        shares.push(Share {
            bound_db,
            count,
            percent,
        });
    }

    Ok(Some(Distribution { quantiles, shares }))
}

/// The table rows between a report's `heading` and the next heading, each split into its cells as
/// [`cell`] wrote them; or `None` where the heading is absent.
fn rows_under(report: &str, heading: &str) -> Option<Vec<Vec<String>>> {
    let section = report.split(heading).nth(1)?;
    // To the next heading, or to the end of the report where this section is the last.
    let section = section
        .split_once("\n## ")
        .map_or(section, |(section, _)| section);
    Some(
        section
            .lines()
            .map(str::trim)
            .filter_map(|line| line.strip_prefix('|'))
            .map(cells)
            .collect(),
    )
}

/// The cells of one table row after its opening `|`, each trimmed, with every `\`-escaped
/// character taken as itself: a `|` so escaped is part of a cell, not the end of one.
fn cells(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = row.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => cell.extend(chars.next()),
            '|' => cells.push(std::mem::take(&mut cell).trim().to_owned()),
            _ => cell.push(c),
        }
    }
    // A well-formed row ends with `|` and leaves nothing here. Text after the last `|` is taken as
    // one more cell, so that a row whose closing `|` was lost still reads in full.
    if !cell.trim().is_empty() {
        cells.push(cell.trim().to_owned());
    }
    cells
}

/// Every sound a report says it could not measure, checked against the count at its head.
///
/// # Errors
///
/// [`BaselineError::NoUnmeasuredCount`] where the count is missing or not a number,
/// [`BaselineError::UnmeasuredRow`] where a row does not name a sound, and
/// [`BaselineError::UnmeasuredNotNamed`] where the rows are fewer or more than the count.
pub(super) fn read_unmeasured(report: &str) -> Result<BTreeSet<Unmeasured>, BaselineError> {
    let (before, _) = report
        .split_once(UNMEASURED_COUNT)
        .ok_or(BaselineError::NoUnmeasuredCount)?;
    let counted: usize = before
        .rsplit(char::is_whitespace)
        .next()
        .and_then(|count| count.parse().ok())
        .ok_or(BaselineError::NoUnmeasuredCount)?;

    let rows = rows_under(report, UNMEASURED_HEADING).unwrap_or_default();
    let mut named = 0;
    let mut unmeasured = BTreeSet::new();
    // The table's own heading row and the line under it are not measurements.
    for row in rows.iter().skip(2) {
        let voice = match row.as_slice() {
            [_, voice, _] if voice == ALL_OF_IT => None,
            [_, voice, _] => Some(
                voice
                    .parse()
                    .map_err(|_| BaselineError::UnmeasuredRow(row.join(" | ")))?,
            ),
            _ => return Err(BaselineError::UnmeasuredRow(row.join(" | "))),
        };
        named += 1;
        unmeasured.insert(Unmeasured {
            bank: row[0].clone(),
            voice,
        });
    }
    if named != counted {
        return Err(BaselineError::UnmeasuredNotNamed { named, counted });
    }
    Ok(unmeasured)
}
