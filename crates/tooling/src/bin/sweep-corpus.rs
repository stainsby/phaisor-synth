//! Measures every patch in a library of banks against the reference renderer.
//!
//! The aim is confidence that this instrument can produce all of the DX7's sounds and more. This
//! command answers that in figures, across a whole library rather than a handful of patches chosen
//! by hand.
//!
//! It needs a directory of bank files, and a reference DX7 renderer: a separate program, called as
//! `<renderer> <bank.syx> <voice 1-32> <note> <velocity> <held seconds> <total seconds> <out.wav>`,
//! which writes the note as a 32-bit floating-point WAV file at 44,100 Hz. It is third-party code
//! kept outside this project's tree, which is why its path is given as an argument rather than
//! depended on.
//!
//! ```text
//! sweep-corpus <reference renderer> <bank file or directory> [--notes=36,60,84] [--held=1.0]
//!              [--total=2.0] [--threads=8] [--worst=25] [--against=<report>] [--out=<report.md>]
//! ```
//!
//! implements: CAP.TOOLING.REFERENCE.SWEEP
//! uses: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.PATCH.IMPORT

use std::fmt::{self, Write as _};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use phaisor_tooling::command_line::{self, CommandLine, Count, Failure, Note, Program, ReportTo};
use phaisor_tooling::sweep::{
    BaselineError, Figures, HELD, Job, MeasuredAt, Movement, NOTES, QUANTILE_ALLOWANCE_DB, Reading,
    SHARE_ALLOWANCE_POINTS, Sweep, THREADS, TOTAL, Timing, Unmeasured, banks_under, cell, jobs,
    measure, measure_all, render_reference, sound_number, write_unmeasured,
};

/// How often a sweep says how far it has got, in measurements.
const PROGRESS_EVERY: usize = 200;

/// The default number of the furthest sounds the report lists.
const WORST: usize = 25;

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: sweep-corpus <reference renderer> <bank file or directory> [options]

Measures every sound in every DX7 bank given against the reference renderer, and reports how far
apart the two are, across the whole library and for the sounds furthest apart.

  --notes=36,60,84    the notes to measure each sound at, 0 to 127
  --held=1.0          when each note is released, in seconds from its start
  --total=2.0         the length of each render, in seconds
  --threads=8         how many sounds to measure at once
  --worst=25          how many of the sounds furthest from the reference to list
  --against=<report>  an earlier report to hold this sweep to: a sweep further from the reference
                      than that report by more than the allowance is refused, with status 1
  --out=<report.md>   where to write the report, rather than to standard output

The reference renderer is called as
  <renderer> <bank.syx> <voice 1-32> <note> <velocity> <held> <total> <out.wav>
and must write a 32-bit floating-point WAV file at 44,100 Hz.",
    values: &[
        "notes", "held", "total", "threads", "worst", "against", "out",
    ],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

/// What a sweep was asked to do.
struct Settings {
    /// The reference renderer.
    renderer: PathBuf,
    /// The bank file, or the directory of them.
    library: PathBuf,
    /// The notes each sound is measured at, when each note is released, how long its render
    /// lasts, and the velocity it is struck at.
    measured_at: MeasuredAt,
    /// How many sounds are measured at once.
    threads: NonZeroUsize,
    /// How many of the furthest sounds the report lists.
    worst: usize,
    /// An earlier report this sweep is held to.
    against: Option<PathBuf>,
    /// Where the report is written, or `None` for standard output.
    out: Option<PathBuf>,
}

impl Settings {
    /// Reads the settings from the command line, refusing any value that does not make sense
    /// rather than measuring with a default in its place.
    fn read(line: &CommandLine) -> Result<Self, command_line::Error> {
        let renderer = line.path(0, "reference renderer")?.to_path_buf();
        let library = line.path(1, "bank file or directory")?.to_path_buf();
        line.at_most(2)?;
        let notes = line.list::<Note>("notes")?.map_or_else(
            || NOTES.to_vec(),
            |notes| notes.into_iter().map(Note::get).collect(),
        );
        let threads = line.value::<Count>("threads")?.map_or(THREADS, Count::get);
        Ok(Self {
            renderer,
            library,
            measured_at: MeasuredAt::new(notes, Timing::read(line, HELD, TOTAL)?),
            threads,
            worst: line.value_or("worst", WORST)?,
            against: line.path_value("against").map(Path::to_path_buf),
            out: line.path_value("out").map(Path::to_path_buf),
        })
    }
}

/// A comparison of this sweep with an earlier report.
struct Against<'a> {
    /// The earlier report, as it was named on the command line.
    baseline: &'a Path,
    /// Every figure, worst movement first; or why the two could not be compared after all.
    moved: Result<Vec<Movement>, BaselineError>,
    /// The sounds the baseline measured that this sweep could not.
    newly_unmeasured: Vec<Unmeasured>,
    /// Whether the earlier report carries the distribution of shape.
    compares_shape: bool,
}

/// A baseline that cannot be held to.
#[derive(Debug)]
struct Unusable {
    /// The baseline, as it was named on the command line.
    baseline: PathBuf,
    /// Why: the file cannot be read, or what it holds cannot be compared with a sweep.
    why: Box<dyn std::error::Error>,
}

impl fmt::Display for Unusable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "the baseline {} cannot be held to",
            self.baseline.display()
        )
    }
}

impl std::error::Error for Unusable {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.why.as_ref())
    }
}

/// A sweep further from the reference than its baseline allows, or one that could not measure a
/// sound its baseline measured.
#[derive(Debug)]
struct Refused {
    /// The baseline, as it was named on the command line.
    baseline: PathBuf,
    /// The figures that moved beyond the allowance.
    moved: Vec<Movement>,
    /// The sounds the baseline measured that this sweep could not.
    newly_unmeasured: Vec<Unmeasured>,
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "this sweep is refused against {}:",
            self.baseline.display()
        )?;
        if !self.moved.is_empty() {
            write!(
                out,
                "\n  it is further from the reference instrument in {} figure(s):",
                self.moved.len()
            )?;
        }
        for one in &self.moved {
            write!(
                out,
                "\n    {} was {:.1}{unit} and is now {:.1}{unit}",
                one.what,
                one.was,
                one.now,
                unit = one.unit
            )?;
        }
        if !self.newly_unmeasured.is_empty() {
            write!(
                out,
                "\n  it could not measure {} sound(s) the baseline measured:",
                self.newly_unmeasured.len()
            )?;
        }
        for sound in &self.newly_unmeasured {
            write!(out, "\n    {sound}")?;
        }
        Ok(())
    }
}

impl std::error::Error for Refused {}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let settings = Settings::read(line)?;
    // Read, and checked against everything a sweep reports and the settings it is measured at,
    // before the sweep rather than after it, so that a baseline that cannot be held to is refused
    // before hours of measuring rather than after. A baseline is a file the work reads, not
    // something typed wrongly, so this is a failure of the work and not a usage error.
    let baseline = settings
        .against
        .as_deref()
        .map(|path| read_baseline(path, &settings.measured_at).map(|figures| (path, figures)))
        .transpose()?;

    let (banks, unreadable) = banks_under(&settings.library)?;
    // Opened before the sweep, so that a report that cannot be written is found before hours of
    // measuring rather than after them.
    let report_to = ReportTo::open(settings.out.as_deref())?;
    let mut sweep = sweep(&settings, &banks);
    sweep.refusals.splice(0..0, unreadable);

    // The regression guard. Where a baseline is given, this sweep is held to it and refused if it
    // has drifted further from the reference than the allowance permits, or if it could not
    // measure a sound the baseline measured: closeness to the reference is a standard to keep
    // rather than a target to chase.
    let figures = Figures::of(&sweep);
    let against = baseline.map(|(path, earlier)| Against {
        baseline: path,
        moved: figures.against(&earlier),
        newly_unmeasured: figures.newly_unmeasured(&earlier),
        compares_shape: earlier.compares_shape(),
    });

    // Written before anything is refused, so that hours of measuring are never thrown away.
    report_to.write(&report(&sweep, &figures, settings.worst, against.as_ref()))?;

    let Some(against) = against else {
        return Ok(());
    };
    let moved = against.moved.map_err(|why| Unusable {
        baseline: against.baseline.to_path_buf(),
        why: why.into(),
    })?;
    let refused: Vec<Movement> = moved.into_iter().filter(|one| one.refused).collect();
    if refused.is_empty() && against.newly_unmeasured.is_empty() {
        eprintln!(
            "nothing moved beyond the allowance, and every sound measured before was measured, \
             against {}",
            against.baseline.display()
        );
        return Ok(());
    }
    Err(Box::new(Refused {
        baseline: against.baseline.to_path_buf(),
        moved: refused,
        newly_unmeasured: against.newly_unmeasured,
    }))
}

/// The figures of an earlier report, or why it cannot be held to by a sweep measured `at` the
/// settings given.
fn read_baseline(path: &Path, at: &MeasuredAt) -> Result<Figures, Unusable> {
    let unusable = |why: Box<dyn std::error::Error>| Unusable {
        baseline: path.to_path_buf(),
        why,
    };
    let text = std::fs::read_to_string(path).map_err(|why| unusable(why.into()))?;
    Figures::read_from(&text, at).map_err(|why| unusable(why.into()))
}

/// Measures every voice of every bank at every note, `settings.threads` at a time, in a repeatable
/// order.
fn sweep(settings: &Settings, banks: &[PathBuf]) -> Sweep {
    let jobs = jobs(banks, settings.measured_at.notes());
    eprintln!(
        "{} banks, {} measurements, {} at a time",
        banks.len(),
        jobs.len(),
        settings.threads
    );
    let (mut readings, mut refusals) = measure_all(
        &jobs,
        settings.threads,
        |job, scratch| measure_one(job, settings, scratch),
        |done| {
            if done % PROGRESS_EVERY == 0 {
                eprintln!("  {done} measured");
            }
        },
    );
    // Ordered by the bank's file name, which is how a report names it.
    readings.sort_by(|a, b| (&a.bank, a.voice, a.note).cmp(&(&b.bank, b.voice, b.note)));
    refusals.sort_by(|a, b| (&a.bank, a.voice).cmp(&(&b.bank, b.voice)));
    Sweep {
        measured_at: settings.measured_at.clone(),
        banks: banks.len(),
        readings,
        refusals,
    }
}

/// Renders one patch at one note through the reference renderer, into `scratch`, and measures this
/// instrument's render against it; or says why it could not.
fn measure_one(job: &Job, settings: &Settings, scratch: &Path) -> Result<Reading, Failure> {
    let bank = std::fs::read(&job.bank)?;
    let timing = settings.measured_at.timing();
    let theirs = render_reference(
        &settings.renderer,
        &job.bank,
        job.voice,
        job.note,
        timing,
        scratch,
    )?;
    Ok(measure(job, &bank, &theirs, timing.held())?)
}

/// The whole report.
fn report(sweep: &Sweep, figures: &Figures, worst: usize, against: Option<&Against<'_>>) -> String {
    let mut out = String::new();
    out.push_str("# How close this instrument is to the reference, across every sound\n\n");
    out.push_str(
        "Produced by `sweep-corpus`. Every sound in every bank given, at each of the notes named \
         below, rendered by both engines and scored for tone and for shape.\n\n",
    );
    sweep.write_head(&mut out);
    figures.write_distributions(&mut out);
    if let Some(against) = against {
        against_section(&mut out, against);
    }
    worst_section(&mut out, sweep, worst);
    write_unmeasured(&mut out, &sweep.refusals);
    out.push_str(LIMITS);
    out
}

/// The section the comparison against a baseline adds to a report.
///
/// Every figure is listed, in both directions, rather than only those that failed. A report that
/// printed only failures would leave a reader unable to tell "nothing moved" from "the comparison
/// did not run".
fn against_section(out: &mut String, against: &Against<'_>) {
    out.push_str("## Against the baseline\n\n");
    // First, because no figure below can show it: a sound that cannot be measured leaves the
    // distributions, so one that stops being measurable can only move them towards the reference.
    if !against.newly_unmeasured.is_empty() {
        let _ = write!(
            out,
            "**{} sound(s) the baseline measured could not be measured by this sweep, and this \
             sweep is refused.** Why each could not is under \"What could not be measured\" \
             below.\n\n| Bank | Sound number |\n|---|---|\n",
            against.newly_unmeasured.len()
        );
        for sound in &against.newly_unmeasured {
            let _ = writeln!(
                out,
                "| {} | {} |",
                cell(&sound.bank),
                sound_number(sound.voice)
            );
        }
        out.push('\n');
    }
    let moved = match &against.moved {
        Ok(moved) => moved,
        Err(why) => {
            let _ = write!(
                out,
                "**This sweep cannot be compared with `{}`:** {why}.\n\n",
                against.baseline.display()
            );
            return;
        }
    };
    let _ = write!(
        out,
        "Compared with `{}`. A figure in the first table is worse when it is larger — further \
         from the reference instrument. A share is worse when it is smaller. **Worst movement \
         first.**\n\n",
        against.baseline.display()
    );
    if !against.compares_shape {
        out.push_str(
            "**Tone only. This baseline carries no distribution of shape**, so how the notes \
             grow and fade was not compared at all and nothing below says anything about it. \
             Re-take the baseline to guard both.\n\n",
        );
    }
    out.push_str("| Figure | Baseline | This sweep | Moved | Verdict |\n|---|---|---|---|---|\n");
    for one in moved {
        let direction = if one.worse_by > 0.0 {
            "worse"
        } else if one.worse_by < 0.0 {
            "better"
        } else {
            "unchanged"
        };
        let verdict = if one.refused {
            "**beyond the allowance**"
        } else {
            "within the allowance"
        };
        let _ = writeln!(
            out,
            "| {} | {:.1}{unit} | {:.1}{unit} | {:.1}{unit} {direction} | {verdict} |",
            one.what,
            one.was,
            one.now,
            one.worse_by.abs(),
            unit = one.unit
        );
    }
    out.push('\n');

    let refused = moved.iter().filter(|one| one.refused).count();
    if refused == 0 {
        out.push_str(
            "**Nothing moved beyond the allowance.** This sweep is no further from the reference \
             instrument than the baseline was.\n\n",
        );
    } else {
        let _ = write!(
            out,
            "**{refused} figure(s) moved beyond the allowance, and this sweep is refused.**\n\n"
        );
    }
    let _ = write!(
        out,
        "The allowance is {QUANTILE_ALLOWANCE_DB:.1} dB on a distance and \
         {SHARE_ALLOWANCE_POINTS:.1} of a percentage point on a share. What each is derived from \
         is written beside it in `crates/tooling/src/sweep/figures.rs`; one is measured and the \
         other is reasoned, and each says which.\n\n"
    );
}

/// The sounds furthest from the reference, each by its worst note.
fn worst_section(out: &mut String, sweep: &Sweep, worst: usize) {
    let _ = write!(out, "## The {worst} sounds furthest from the reference\n\n");
    out.push_str(
        "**A sound is as bad as its worst note.** Averaging its notes would hide the fault that \
         only appears at one end of the keyboard, which is the reason a sweep measures at more \
         than one.\n\n",
    );
    out.push_str(
        "| Sound | Bank | Sound number | Worst note | Tone | Shape |\n|---|---|---|---|---|---|\n",
    );
    for reading in sweep.worst_sounds(worst) {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {:.1} dB | {:.1} dB |",
            cell(reading.name.trim()),
            cell(&reading.bank),
            reading.voice,
            reading.note.get(),
            reading.tone_db,
            reading.shape_db
        );
    }
    out.push('\n');
}

/// What a sweep's figures cannot say, ending every report.
const LIMITS: &str = "## What this cannot say\n\n\
- **Whether any of these sounds is good.** This measures distance from the reference instrument, \
which is a different question and the only one of the two that is answerable today.\n\
- **Whether a person would call two renderings the same.** The measure behind these figures has \
never been checked against an ear. Until it is, a figure here orders sounds rather than judging \
them.\n\
- **Energy this instrument adds where the reference has little.** Each band counts in the tone \
figure by the reference's loudness in it, so a band only this instrument fills counts at the \
reference's floor, a millionth of its loudest band, and moves the figure almost only through the \
share of the whole it takes from the other bands. Measured on 2026-12-05 with \
`compare-character` on a 440 Hz sine: a 3 kHz partial 10 dB below it, added, moves the tone \
figure by 0.4 dB; the same partial missing moves it by 29.8 dB. A good tone figure does not show \
that nothing was added.\n\
- **Anything the reference leaves below its floor.** A moment of the note too quiet in the \
reference to be heard beside its loudest is not compared, nor is a band too quiet in both renders. \
The floor is set by the reference render alone, so this instrument cannot improve a figure by \
leaving part of its sound out, and a figure says nothing about how either sounds below it.\n\
- **Anything about a sound that will not import.** Those are counted and named above, not \
scored.\n";

#[cfg(test)]
mod tests {
    //! What this program adds to the sweep: holding it to a baseline, and writing its report where
    //! it was asked to. The library sweep itself is tested through this program by the integration
    //! tests in `tests/the_sweep_measures_each_patch_against_its_own_render.rs`.

    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use phaisor_engine::op::Key;
    use phaisor_test_support::Scratch;
    use phaisor_tooling::bank::Voice;
    use phaisor_tooling::command_line::{self, CommandLine, Failure, in_full};
    use phaisor_tooling::sweep::{Figures, Reading, Refusal, Sweep};

    use super::{PROGRAM, Settings, Unusable, report, run};

    /// The voice numbered `number`, 1 to 32.
    fn voice(number: usize) -> Voice {
        Voice::new(number).expect("a voice of a bank")
    }

    /// A sweep of one bank in which one sound was measured, at middle C, as `settings` measure.
    fn one_reading(settings: &Settings) -> Sweep {
        Sweep {
            measured_at: settings.measured_at.clone(),
            banks: 1,
            readings: vec![Reading {
                bank: "one.syx".to_owned(),
                voice: voice(1),
                name: "SINE".to_owned(),
                note: Key::MIDDLE_C,
                tone_db: 0.5,
                shape_db: 0.5,
            }],
            refusals: Vec::new(),
        }
    }

    /// A place for a sweep that must stop before it measures anything: a stand-in for the
    /// reference renderer that records that it was run and renders nothing, a library of one bank,
    /// and the paths of a baseline and a report, none of them written yet.
    #[cfg(unix)]
    struct Unswept {
        /// Kept so that the folder lasts as long as the test.
        _here: Scratch,
        renderer: PathBuf,
        ran: PathBuf,
        library: PathBuf,
        baseline: PathBuf,
        out: PathBuf,
    }

    #[cfg(unix)]
    impl Unswept {
        fn new(name: &str) -> Self {
            use std::os::unix::fs::PermissionsExt;

            let here = Scratch::new(name);
            let ran = here.join("ran");
            let renderer = here.join("renderer.sh");
            std::fs::write(&renderer, format!("#!/bin/sh\ntouch '{}'\n", ran.display()))
                .expect("the stand-in can be written");
            std::fs::set_permissions(&renderer, std::fs::Permissions::from_mode(0o755))
                .expect("the stand-in can be made runnable");
            // Any file: a sweep that stops before measuring never reads it.
            let library = here.join("one.syx");
            std::fs::write(&library, [0_u8; 4]).expect("the bank can be written");
            Self {
                baseline: here.join("baseline.md"),
                out: here.join("report.md"),
                _here: here,
                renderer,
                ran,
                library,
            }
        }

        /// The command line of a sweep of the library held to the baseline, with `more`.
        fn line(&self, out: &Path, more: &[&str]) -> CommandLine {
            let mut against = OsString::from("--against=");
            against.push(&self.baseline);
            let mut written_to = OsString::from("--out=");
            written_to.push(out);
            let mut arguments = vec![
                self.renderer.clone().into_os_string(),
                self.library.clone().into_os_string(),
                against,
                written_to,
            ];
            arguments.extend(more.iter().map(OsString::from));
            PROGRAM
                .parse(arguments)
                .expect("the command line fits the program")
        }

        /// Writes, as the baseline, the report a sweep at `settings` would write, changed by
        /// `change`, and checks that the report as written reads back as a baseline at them.
        fn baseline_from(&self, settings: &Settings, change: impl Fn(String) -> String) {
            let sweep = one_reading(settings);
            let written = report(&sweep, &Figures::of(&sweep), 1, None);
            assert!(
                Figures::read_from(&written, &settings.measured_at).is_ok(),
                "the premise: the report as written is a baseline"
            );
            std::fs::write(&self.baseline, change(written)).expect("the baseline can be written");
        }

        /// That `failure` is the work's, refusing what it names, and that nothing was measured.
        fn refused_before_measuring(&self, failure: &Failure, out: &Path) -> String {
            assert!(
                failure.downcast_ref::<command_line::Error>().is_none(),
                "it is the work that failed, not what was typed: {failure}"
            );
            assert!(
                !self.ran.exists(),
                "the reference renderer was run before the refusal"
            );
            assert!(
                !out.exists(),
                "a report was written for a sweep that never ran"
            );
            in_full(failure.as_ref())
        }
    }

    /// A baseline whose spectra were measured under another taper is refused before any sound is
    /// measured, as a failure of the work rather than of what was typed, and no report is written.
    ///
    /// Refused only after the sweep, the same baseline would cost every hour of the sweep's
    /// measuring before saying what could have been said at the start.
    #[cfg(unix)]
    #[test]
    fn a_baseline_from_another_taper_is_refused_before_any_sound_is_measured() {
        let place = Unswept::new("sweep-corpus-baseline-first");
        let line = place.line(&place.out, &[]);
        let settings = Settings::read(&line).expect("the settings read");
        place.baseline_from(&settings, |written| {
            let other = written.replace(
                "**Measured with a raised-cosine fade on every block.**",
                "Each spectrum was measured with no fade at all.",
            );
            assert_ne!(
                other, written,
                "the premise: a report states its taper in that line"
            );
            other
        });

        let failure = run(&line).expect_err("a baseline from another taper must be refused");
        assert!(
            failure.downcast_ref::<Unusable>().is_some(),
            "the refusal says the baseline cannot be held to: {failure}"
        );
        let said = place.refused_before_measuring(&failure, &place.out);
        assert!(
            said.contains("raised-cosine fade"),
            "and why, down to the taper: {said}"
        );
    }

    /// A baseline taken at other notes, another release time, another render length or another
    /// velocity is refused before any sound is measured, naming each setting that differs.
    ///
    /// Each of them moves every figure in the library at once. Compared, the difference they make
    /// would be reported as this instrument moving towards or away from the reference.
    #[cfg(unix)]
    #[test]
    fn a_baseline_taken_at_other_settings_is_refused_before_any_sound_is_measured() {
        let place = Unswept::new("sweep-corpus-other-settings");
        let line = place.line(&place.out, &["--notes=96", "--held=0.3", "--total=1"]);
        // The baseline at the sweep's own settings, and with its velocity changed by hand, since
        // no sweep strikes at another.
        let defaults = PROGRAM
            .parse(["renderer", "library"])
            .expect("the command line fits the program");
        let usual = Settings::read(&defaults).expect("the settings read");
        place.baseline_from(&usual, |written| {
            written.replace("; velocity 99;", "; velocity 100;")
        });

        let failure = run(&line).expect_err("a baseline at other settings must be refused");
        assert!(
            failure.downcast_ref::<Unusable>().is_some(),
            "the refusal says the baseline cannot be held to: {failure}"
        );
        let said = place.refused_before_measuring(&failure, &place.out);
        for difference in [
            "notes 36, 60, 84 in the baseline and 96 here",
            "released after 1 s in the baseline and 0.3 s here",
            "renders 2 s long in the baseline and 1 s here",
            "velocity 100 in the baseline and 99 here",
        ] {
            assert!(said.contains(difference), "it names {difference}: {said}");
        }
    }

    /// A report that cannot be written where `--out` says is refused before any sound is
    /// measured, rather than after the sweep it would have reported.
    #[cfg(unix)]
    #[test]
    fn a_report_that_cannot_be_written_is_refused_before_any_sound_is_measured() {
        let place = Unswept::new("sweep-corpus-unwritable");
        let nowhere = place
            .baseline
            .with_file_name("no such folder")
            .join("report.md");
        let line = place.line(&nowhere, &[]);
        let settings = Settings::read(&line).expect("the settings read");
        place.baseline_from(&settings, |written| written);

        let failure = run(&line).expect_err("a report with nowhere to go must be refused");
        assert!(
            failure.downcast_ref::<command_line::Unwritable>().is_some(),
            "the refusal says the report cannot be written: {failure}"
        );
        let said = place.refused_before_measuring(&failure, &nowhere);
        assert!(said.contains("no such folder"), "and where: {said}");
    }

    /// A note given twice is measured once, wherever it is given: the notes are a set.
    ///
    /// Measured twice, every reading at that note would count twice in each distribution and share,
    /// weighting the library's figures towards that note.
    #[test]
    fn a_note_given_twice_is_measured_once() {
        let line = PROGRAM
            .parse(["renderer", "library", "--notes=84,60,84,60"])
            .expect("the command line fits the program");
        let settings = Settings::read(&line).expect("the settings read");
        let key = |note| Key::new(note).expect("a MIDI key");
        assert_eq!(settings.measured_at.notes(), [key(60), key(84)]);
    }

    /// A report names every measurement it could not make, however many, so that it can be held
    /// to: read back, it gives every sound it could not measure.
    ///
    /// A report that named some and counted the rest would leave a later sweep unable to tell a
    /// sound it cannot measure from one this could not, and is refused as a baseline.
    #[test]
    fn a_report_names_every_measurement_it_could_not_make() {
        let line = PROGRAM
            .parse(["renderer", "library"])
            .expect("the command line fits the program");
        let settings = Settings::read(&line).expect("the settings read");
        let mut sweep = one_reading(&settings);
        sweep.banks = 3;
        // Fifty sounds, each refused at every note: more than a short list would hold.
        for bank in ["two.syx", "three.syx"] {
            for number in 1..=25 {
                for _ in settings.measured_at.notes() {
                    sweep.refusals.push(Refusal {
                        bank: bank.to_owned(),
                        voice: Some(voice(number)),
                        because: "the reference renderer refused it".to_owned(),
                    });
                }
            }
        }

        let written = report(&sweep, &Figures::of(&sweep), 25, None);
        let read =
            Figures::read_from(&written, &settings.measured_at).expect("a report is a baseline");
        assert_eq!(
            read.unmeasured().len(),
            50,
            "every sound this sweep could not measure is read back"
        );
        assert_eq!(read.unmeasured(), Figures::of(&sweep).unmeasured());
    }
}
