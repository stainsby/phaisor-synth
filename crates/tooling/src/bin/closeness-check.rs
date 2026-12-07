//! Checks the closeness figure against standard measurements of the same renders.
//!
//! The closeness figure is one number per patch, and it is checked here against standard
//! measurement (spectrum, energy, noise) rather than against a listener's ranking. This renders
//! every patch in a library at one note with both engines, takes the closeness figure and three
//! standard measurements of each pair (level, spectral centroid and spectral flatness) beside the
//! envelope-shape figure, and reports the rank correlation of each with the closeness figure.
//!
//! The bar is not that they agree. Each standard measurement sees one kind of difference, and the
//! closeness figure is meant to see a different kind. What this establishes is that the
//! correlation is known and repeatable.
//!
//! It needs the reference renderer described in `sweep-corpus`.
//!
//! ```text
//! closeness-check <reference renderer> <bank file or directory> [--note=60] [--threads=8]
//!                 [--out=report.md]
//! ```
//!
//! implements: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.PATCH.IMPORT

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use phaisor_engine::op::Key;
use phaisor_tooling::command_line::{CommandLine, Count, Failure, Note, Program, ReportTo};
use phaisor_tooling::measures::{Plain, plain, rank_correlation};
use phaisor_tooling::sweep::{
    Job, RATE, Reading, Refusal, THREADS, Timing, banks_under, cell, jobs, measure_all,
    measure_and_render, render_reference, write_unmeasured,
};

/// The default note every patch is measured at: middle C.
const NOTE: Key = Key::MIDDLE_C;

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: closeness-check <reference renderer> <bank file or directory> [options]

Renders every sound in every DX7 bank given at one note with this instrument and with the reference
renderer, and reports how closely the closeness figure rises and falls with plain measurements of
the same two renders: level, brightness and noisiness.

  --note=60           the note to measure each sound at, 0 to 127
  --threads=8         how many sounds to measure at once
  --out=<report.md>   where to write the report, rather than to standard output

The reference renderer is called as
  <renderer> <bank.syx> <voice 1-32> <note> <velocity> <held> <total> <out.wav>
and must write a 32-bit floating-point WAV file at 44,100 Hz.",
    values: &["note", "threads", "out"],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

/// One patch's figures: the sweep's reading of it, and the plain measurements of the same two
/// renders.
struct Row {
    reading: Reading,
    plain: Plain,
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let renderer = line.path(0, "reference renderer")?.to_path_buf();
    let library = line.path(1, "bank file or directory")?.to_path_buf();
    line.at_most(2)?;
    let note = line.value::<Note>("note")?.map_or(NOTE, Note::get);
    let threads = line.value::<Count>("threads")?.map_or(THREADS, Count::get);
    let out = line.path_value("out");

    let (banks, unreadable) = banks_under(&library)?;
    // Opened before measuring, so that a report that cannot be written is found before the work.
    let report_to = ReportTo::open(out)?;
    let jobs = jobs(&banks, &[note]);
    let (mut rows, refused) = measure_all(
        &jobs,
        threads,
        |job, scratch| measure_one(&renderer, job, scratch),
        |_| {},
    );
    // The same order on every run, by the bank's file name, which is how the report names it.
    rows.sort_by(|a, b| {
        (&a.reading.bank, a.reading.voice).cmp(&(&b.reading.bank, b.reading.voice))
    });
    let refused: Vec<Refusal> = unreadable.into_iter().chain(refused).collect();
    report_to.write(&report(rows, &refused, banks.len(), note))?;
    Ok(())
}

/// Measures one voice at one note, timed as a sweep is, or says why it could not.
fn measure_one(renderer: &Path, job: &Job, scratch: &Path) -> Result<Row, Failure> {
    let timing = Timing::default();
    let theirs = render_reference(renderer, &job.bank, job.voice, job.note, timing, scratch)?;
    let bank = std::fs::read(&job.bank)?;
    let (reading, ours) = measure_and_render(job, &bank, &theirs, timing.held())?;
    Ok(Row {
        reading,
        plain: plain(&theirs, &ours, RATE)?,
    })
}

/// The report: each plain measurement's rank correlation with the closeness figure, how level is
/// spread, where the two disagree most, and what could not be measured.
fn report(mut rows: Vec<Row>, refused: &[Refusal], banks: usize, note: Key) -> String {
    // The two programs do not write at the same output level, so the library's median level
    // difference is taken as the offset and each patch is measured against it. What remains is how
    // far one patch's level departs from the rest of the library's.
    let mut levels: Vec<f64> = rows.iter().map(|r| r.plain.level_db).collect();
    levels.sort_by(f64::total_cmp);
    let scale_db = levels.get(levels.len() / 2).copied().unwrap_or(0.0);
    for row in &mut rows {
        row.plain.level_db -= scale_db;
    }

    let mut out = String::new();
    out.push_str("# The closeness figure against plain measurements\n\n");
    let _ = write!(
        out,
        "Produced by `closeness-check`. **{} sounds from {banks} banks, each at note {note}**, \
         rendered by both engines; {} could not be measured. The closeness figure is the \
         sweep's tone figure, each band counted by its loudness to the ear.\n\n**Level is \
         measured against the library's middle difference, {scale_db:+.1} dB**, which is the \
         difference in scale between the two programs' output and not a fault in any sound.\n\n",
        rows.len(),
        refused.len(),
        note = note.get(),
    );
    correlations(&mut out, &rows);
    level_spread(&mut out, &rows);
    disagreements(&mut out, &rows);
    write_unmeasured(&mut out, refused);
    out
}

/// How closely each measurement rises and falls with the closeness figure.
fn correlations(out: &mut String, rows: &[Row]) {
    let tone: Vec<f64> = rows.iter().map(|r| r.reading.tone_db).collect();
    let against = [
        (
            "How the note grows and fades (the shape figure)",
            rows.iter().map(|r| r.reading.shape_db).collect::<Vec<_>>(),
        ),
        (
            "Level against the library's middle, in decibels either way",
            rows.iter().map(|r| r.plain.level_db.abs()).collect(),
        ),
        (
            "Brightness, in semitones either way",
            rows.iter()
                .map(|r| r.plain.brightness_semitones.abs())
                .collect(),
        ),
        (
            "Noisiness, in decibels either way",
            rows.iter().map(|r| r.plain.noisiness_db.abs()).collect(),
        ),
    ];
    out.push_str(
        "## How closely each rises and falls with the closeness figure\n\nRank correlation, from \
         -1 to 1: 1 means a sound further off by one is always further off by the other, 0 means \
         no relation.\n\n| Measurement | Rank correlation with the closeness figure |\n|---|---|\n",
    );
    for (what, values) in &against {
        let _ = writeln!(out, "| {what} | {:.2} |", rank_correlation(&tone, values));
    }
}

/// How each sound's level sits against the library's middle.
fn level_spread(out: &mut String, rows: &[Row]) {
    // In 1 dB steps, so that "within 1 dB" can be counted; 3 dB steps could not resolve it.
    let within = |bound: f64| {
        rows.iter()
            .filter(|r| r.plain.level_db.abs() <= bound)
            .count()
    };
    let _ = write!(
        out,
        "\n## How level is spread across the library\n\n**{} of {} sounds are within 1 dB of the \
         library's middle, and {} within 1.5 dB.** Each sound's level against the library's \
         middle, rounded to the nearest decibel.\n\n| Level | Sounds |\n|---|---|\n",
        within(1.0),
        rows.len(),
        within(1.5)
    );
    let mut spread: BTreeMap<i64, usize> = BTreeMap::new();
    for row in rows {
        *spread
            .entry(whole_decibels(row.plain.level_db))
            .or_default() += 1;
    }
    for (level, count) in &spread {
        let _ = writeln!(out, "| {level:+} dB | {count} |");
    }
    let mut apart: Vec<&Row> = rows
        .iter()
        .filter(|r| r.plain.level_db.abs() > 1.0)
        .collect();
    apart.sort_by(|a, b| a.plain.level_db.total_cmp(&b.plain.level_db));
    let _ = write!(
        out,
        "\n### Every sound more than 1 dB from the middle: {}\n\n| Sound | Bank | Level |\n\
         |---|---|---|\n",
        apart.len()
    );
    for r in &apart {
        let _ = writeln!(
            out,
            "| `{}` ({}) | {} | {:+.1} dB |",
            cell(&r.reading.name),
            r.reading.voice,
            cell(&r.reading.bank),
            r.plain.level_db
        );
    }
}

/// A level difference rounded to the nearest whole decibel.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a level difference between two renders is a few tens of decibels, far inside i64"
)]
fn whole_decibels(level_db: f64) -> i64 {
    level_db.round() as i64
}

/// One plain measurement of a row: the difference it finds between the two renders.
type Plainly = fn(&Row) -> f64;

/// The sounds the closeness figure calls close that a plain measurement calls far apart.
fn disagreements(out: &mut String, rows: &[Row]) {
    out.push_str(
        "\n## Where they disagree most\n\nSounds the closeness figure calls close — within 1 dB — \
         that a plain measurement calls far apart, worst first by each measurement.\n\n",
    );
    let measures: [(&str, f64, Plainly); 3] = [
        ("level (dB)", 1.0, |r| r.plain.level_db),
        ("brightness (semitones)", 1.0, |r| {
            r.plain.brightness_semitones
        }),
        ("noisiness (dB)", 3.0, |r| r.plain.noisiness_db),
    ];
    for (label, pick, value) in measures {
        let mut close: Vec<&Row> = rows
            .iter()
            .filter(|r| r.reading.tone_db <= 1.0 && value(r).abs() > pick)
            .collect();
        close.sort_by(|a, b| value(b).abs().total_cmp(&value(a).abs()));
        let _ = write!(
            out,
            "**By {label}: {} sounds within 1 dB of closeness differ by more than {pick}.**\n\n",
            close.len()
        );
        if !close.is_empty() {
            out.push_str("| Sound | Bank | Closeness | This measurement |\n|---|---|---|---|\n");
            for r in close.iter().take(5) {
                let _ = writeln!(
                    out,
                    "| `{}` ({}) | {} | {:.1} dB | {:+.1} |",
                    cell(&r.reading.name),
                    r.reading.voice,
                    cell(&r.reading.bank),
                    r.reading.tone_db,
                    value(r)
                );
            }
            out.push('\n');
        }
    }
}
