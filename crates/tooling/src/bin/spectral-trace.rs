//! Where and when two renders of a patch diverge: the whole trace, not one figure for it.
//!
//! The comparison is computed window by window across the whole note, and the summaries reduce it
//! to one number: `sweep-corpus` to sort 1,312 patches into a distribution, `compare-spectra` to
//! print a summary. The windows are what show a note stepping partway through, and the summaries
//! discard them. Such differences are found by spectral measurement, not by listening for them.
//!
//! So this prints the trace. One row per window: the distance between the two spectra there, the
//! frequency that disagrees most, and how much that disagreement moved since the previous window,
//! which no summary carries. A patch that steps shows a large move in one row. A patch that is
//! steadily wrong shows a large difference and no moves.
//!
//! This carries no `implements:` marker for the same reason the other support programs do not: it
//! measures the instrument and is not part of it.
//!
//! It needs the reference renderer described in `sweep-corpus`.
//!
//! ```text
//! spectral-trace <reference renderer> <bank.syx> <voice 1-32> <note 0-127>
//!     [--held=1.4] [--total=2.2] [--window=8192] [--overlap=16]
//! ```

use std::fmt::Write as _;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;

use phaisor_tooling::bank::{BankVoice, Voice};
use phaisor_tooling::character::{Character, WINDOW, character};
use phaisor_tooling::command_line::{self, CommandLine, Failure, Note, Program};
use phaisor_tooling::convert::count_to_f64;
use phaisor_tooling::level::{amplitude_db, rms};
use phaisor_tooling::sweep::{How, RATE, Timing, render_ours_how, render_reference};

/// The number of third-octave bands that must clear the floor before a window's figure is
/// trusted.
///
/// A third of the roughly thirty bands in the audible range. Below that the window is in the
/// note's near-silence, where a few bands barely clear the floor and the figure swings on
/// arithmetic rather than on the signal.
const ENOUGH_BANDS: usize = 10;

/// The single-window move above which a change is treated as an event for pattern detection.
///
/// 3 dB, where a change stops being drift and becomes a step. It is the figure used to separate
/// patches that step from patches that are steadily wrong in a scan of 256 patches, and it is
/// fixed here rather than left to the reader of the table. Nothing below it is examined for a
/// pattern; everything is still printed.
const A_STEP_DB: f64 = 3.0;

/// The tolerance within which two events count as the same recurrence, as a share of the spacing
/// being tested.
///
/// 2%, with the reading interval as a floor. A trace cannot place an event more finely than the
/// interval between its own readings, so no tighter tolerance means anything; above that, a fixed
/// share keeps a long spacing from fitting anything.
const CLOSE_ENOUGH: f64 = 0.02;

/// The number of events a recurrence must explain before it is reported.
///
/// Four, so that a rate is never fitted to a coincidence. Any two events define a spacing and any
/// three nearly do; four evenly spaced events are a pattern.
const ENOUGH_EVENTS: usize = 4;

/// The floor below the note's peak above which a window counts towards a finding, in dB.
///
/// 40 dB covers the note, not its tail. A window lower than this relative to the note's peak is
/// the tail, where the reference is fading to nothing and any timbre figure reflects arithmetic
/// rather than anything a listener could hear. Everything is still printed, with its level in the
/// last column; this bound decides only what may be called the largest move.
const AUDIBLE_FLOOR_DB: f64 = -40.0;

/// The default gate time and render length, in seconds.
const HELD: f64 = 1.4;
const TOTAL: f64 = 2.2;

/// The default window length, in samples: the character measure's own.
const BAND_WINDOW: NonZeroUsize =
    NonZeroUsize::new(WINDOW).expect("the measure's window is not empty");

/// The default number of readings per window length.
///
/// Fine in frequency and in time, by overlapping heavily rather than hopping coarsely. The long
/// window's bin spacing is 5.4 Hz, which separates the harmonics of even the lowest note here; a
/// hop of a sixteenth of it gives a reading about every 12 ms, where a quarter-window hop gives one
/// every 46 ms. Both are settable because neither suits every question.
const OVERLAP: NonZeroUsize = NonZeroUsize::new(16).expect("sixteen is not zero");

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: spectral-trace <reference renderer> <bank.syx> <voice 1-32> <note 0-127> [options]

Renders one voice of a DX7 bank at one note with this instrument and with the reference renderer,
and prints the character comparison window by window along the note: where the two diverge, by how
much, and whether the steps recur at a steady rate.

  --held=1.4       when the note is released, in seconds from its start
  --total=2.2      the length of each render, in seconds
  --window=8192    the window length, in samples
  --overlap=16     the readings per window length",
    values: &["held", "total", "window", "overlap"],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

/// What a trace was asked for.
struct Asked {
    renderer: PathBuf,
    bank: PathBuf,
    voice: Voice,
    note: Note,
    timing: Timing,
    window: usize,
    hop: usize,
}

impl Asked {
    /// Reads the command line, refusing anything it cannot trace.
    fn read(line: &CommandLine) -> Result<Self, command_line::Error> {
        let renderer = line.path(0, "reference renderer")?.to_path_buf();
        let bank = line.path(1, "bank")?.to_path_buf();
        let voice = line.positional_as::<Voice>(2, "voice")?;
        let note = line.positional_as::<Note>(3, "note")?;
        line.at_most(4)?;
        let timing = Timing::read(line, HELD, TOTAL)?;
        let window: NonZeroUsize = line.value_or("window", BAND_WINDOW)?;
        let overlap: NonZeroUsize = line.value_or("overlap", OVERLAP)?;
        let (window, overlap) = (window.get(), overlap.get());
        Ok(Self {
            renderer,
            bank,
            voice,
            note,
            timing,
            window,
            hop: (window / overlap).max(1),
        })
    }
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let asked = Asked::read(line)?;
    let BankVoice { name, patch, .. } = BankVoice::read(&asked.bank, asked.voice)?;

    let timing = asked.timing;
    let ours = render_ours_how(
        &patch,
        asked.note.get(),
        How::compared(timing.total(), timing.held()),
    );
    let scratch = std::env::temp_dir().join(format!(
        "phaisor-trace-{}-{}-{}.wav",
        std::process::id(),
        asked.voice,
        asked.note
    ));
    let theirs = render_reference(
        &asked.renderer,
        &asked.bank,
        asked.voice,
        asked.note.get(),
        timing,
        &scratch,
    );
    let _ = std::fs::remove_file(&scratch);
    let theirs = theirs?;

    let length = ours.len().min(theirs.len());
    let mut out = String::new();
    let steps = trace(&mut out, &asked, &name, &theirs[..length], &ours[..length])?;
    report_recurrence(&mut out, &events(&steps), count_to_f64(asked.hop) / RATE);
    print!("{out}");
    Ok(())
}

/// Prints what was traced and how, the figures over the whole note, and the table's heading.
fn heading(out: &mut String, asked: &Asked, name: &str, whole: &Character) {
    let (window, hop) = (asked.window, asked.hop);
    let _ = write!(
        out,
        "# {name}, sound {} of {}, note {}\n\n",
        asked.voice,
        asked.bank.display(),
        asked.note
    );
    let _ = write!(
        out,
        "Third-octave bands, weighted by how loud the reference is in each to the ear — the sweep's \
         own measure. Window {window} samples, stepped every {hop} samples, so a reading every \
         {:.1} milliseconds, each overlapping the last by {:.0}%.\n\n",
        count_to_f64(hop) / RATE * 1000.0,
        100.0 * (1.0 - count_to_f64(hop) / count_to_f64(window))
    );
    let _ = write!(
        out,
        "**Over the whole note: {:.1} dB in tone, {:.1} dB in how it grows and fades, {} bands \
         compared.** Those two figures are what every other command reports. The rows below are \
         the first of them taken along the note rather than once over it.\n\n",
        whole.tone_db, whole.shape_db, whole.compared_bands
    );
    out.push_str(
        "| seconds | tone apart, dB | moved since last, dB | bands compared | dB below the note's \
         peak | counted |\n",
    );
    out.push_str("|---|---|---|---|---|---|\n");
}

/// Prints the trace, row by row, and the largest single move; and gives every counted row whose
/// move is a step, as (seconds, move), for the pattern in them to be sought.
///
/// A window in which nothing can be compared, such as one where the reference has fallen silent,
/// is printed with the reason in place of its figures, and the next window's move is not measured
/// from it.
fn trace(
    out: &mut String,
    asked: &Asked,
    name: &str,
    theirs: &[f64],
    ours: &[f64],
) -> Result<Vec<(f64, f64)>, Failure> {
    let (window, hop) = (asked.window, asked.hop);
    // The same measure the sweep reports, taken along the note instead of once over it.
    // `character` groups energy into third-octave bands and weights each by the reference's
    // A-weighted energy there, which makes its figure answer whether this is the same kind of
    // sound rather than whether two arrays of bins agree. Sliding it adds no new arithmetic, and a
    // row here and a sweep figure are the same measure at two resolutions.
    //
    // An unweighted per-bin comparison is not used: averaged over 4,096 bins, most of them in
    // near-silent high frequencies where a tiny absolute difference is an enormous ratio, it gives
    // 8.0 dB for four unrelated patches, a property of the measure and not of the patches.
    heading(out, asked, name, &character(theirs, ours, RATE)?);

    // The reference's level in each window, relative to its own peak window. This decides whether
    // a window may report a move, and it is measured before anything is printed because it needs
    // the peak across the whole note.
    let windows = theirs
        .len()
        .checked_sub(window)
        .map_or(0, |room| room / hop + 1);
    let loudness: Vec<f64> = (0..windows)
        .map(|k| rms(&theirs[k * hop..k * hop + window]))
        .collect();
    let loudest = loudness.iter().fold(0.0_f64, |m, v| m.max(*v));

    let mut previous: Option<f64> = None;
    let mut previous_bands = 0usize;
    let mut biggest_move = (0.0_f64, 0.0_f64);
    let mut steps: Vec<(f64, f64)> = Vec::new();
    for (k, level) in loudness.iter().enumerate() {
        let at = k * hop;
        let seconds = count_to_f64(at) / RATE;
        let below_peak = if loudest > 0.0 {
            amplitude_db(level / loudest)
        } else {
            -f64::INFINITY
        };
        let here = match character(&theirs[at..at + window], &ours[at..at + window], RATE) {
            Ok(here) => here,
            Err(why) => {
                let _ = writeln!(
                    out,
                    "| {seconds:.3} | — | — | 0 | {below_peak:.0} | no: {why} |"
                );
                previous = None;
                previous_bands = 0;
                continue;
            }
        };
        let moved = previous.map_or(0.0, |p: f64| here.tone_db - p);
        // A move is a finding only where a listener could hear the note at all. The band count
        // guards the arithmetic, not audibility, and alone it lets the tail win: `PIANO-BRS` would
        // report its largest move at 2.090 s, in the tail of a note whose real fault is at
        // 0.888 s. The floor that matters is how far this window is below the note's own peak,
        // which is what a listener hears.
        let audible = below_peak >= AUDIBLE_FLOOR_DB;
        let solid =
            audible && here.compared_bands >= ENOUGH_BANDS && previous_bands >= ENOUGH_BANDS;
        if solid && moved.abs() > biggest_move.1.abs() {
            biggest_move = (seconds, moved);
        }
        if solid && moved.abs() >= A_STEP_DB {
            steps.push((seconds, moved));
        }
        // A row too quiet or too thinly compared to count is marked as such, so that a reader
        // scanning the table can tell a figure in a note's tail from a finding.
        let _ = writeln!(
            out,
            "| {:.3} | {:.1} | {:+.1} | {} | {:.0} | {} |",
            seconds,
            here.tone_db,
            moved,
            here.compared_bands,
            below_peak,
            if solid { "yes" } else { "no" }
        );
        previous = Some(here.tone_db);
        previous_bands = here.compared_bands;
    }

    let _ = writeln!(
        out,
        "\n**The largest single move is {:+.1} dB at {:.3} seconds.** A sound that steps shows it \
         here; a sound that is steadily wrong shows a large figure over the whole note and small \
         moves.",
        biggest_move.1, biggest_move.0
    );
    Ok(steps)
}

/// The times of the steps, with a run of neighbouring rows counted once.
///
/// A step is several rows wide because the windows overlap heavily, so the same discontinuity
/// appears in every window that contains it.
///
/// The time kept is the first row of the run, not its largest. The largest looks like the better
/// landmark and is not: within one run the largest row is sometimes the onset and sometimes the
/// recovery, so the time it gives jumps by several milliseconds from one occurrence to the next,
/// enough to break a regular spacing and hide the recurrence the search is for. The first row is
/// the same feature every time. Measured on `VIBE 2`: the largest row finds seven of its twelve
/// occurrences and the first row finds ten.
fn events(steps: &[(f64, f64)]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::new();
    let mut last: Option<f64> = None;
    for &(seconds, _) in steps {
        if last.is_none_or(|previous| seconds - previous > 0.02) {
            out.push(seconds);
        }
        last = Some(seconds);
    }
    out
}

/// Reports whether the steps recur, and at what rate.
///
/// A single largest move describes one fault; fifteen evenly spaced moves are a different fault
/// entirely. On `VIBE 2` the difference between the two readings is the difference between a
/// click and the two engines beating at different rates.
///
/// Every spacing between two events is tried as a candidate; the one explaining the most events is
/// reported, then those events are set aside and the search repeats, because a note can carry more
/// than one recurrence at once: `VIBE 2` carries this instrument's beat and the reference's.
fn report_recurrence(out: &mut String, events: &[f64], reading_interval: f64) {
    if events.len() < ENOUGH_EVENTS {
        let _ = writeln!(
            out,
            "\n**{} step{} of at least {A_STEP_DB} dB, which is too few to look for a pattern in.** \
             A fault that recurs shows up as a run of evenly spaced steps; this one does not.",
            events.len(),
            if events.len() == 1 { "" } else { "s" }
        );
        return;
    }

    let mut left: Vec<f64> = events.to_vec();
    let mut rates: Vec<f64> = Vec::new();
    while left.len() >= ENOUGH_EVENTS {
        let Some((spacing, members)) = best_spacing(&left, reading_interval) else {
            break;
        };
        // A second run at a rate already reported is a different run, not a second rate. One note
        // can carry two such runs (`VIBE 2` does), and printing the same rate twice without
        // distinction would read as two rates found when there is one.
        let again = rates
            .iter()
            .any(|r| (r - spacing).abs() <= (spacing * CLOSE_ENOUGH).max(reading_interval));
        rates.push(spacing);
        let _ = writeln!(
            out,
            "\n**{} of the {} steps recur every {spacing:.4} seconds — {:.2} times a second**, \
             the first at {:.3} s.{}",
            members.len(),
            events.len(),
            1.0 / spacing,
            members[0],
            if again {
                " This is a second run at the rate already reported above, starting at a \
                 different moment."
            } else {
                " Evenly spaced steps are one fault happening over and over, not several faults."
            }
        );
        left.retain(|t| !members.contains(t));
    }
    let found = rates.len();
    if found == 0 {
        let _ = writeln!(
            out,
            "\n**The {} steps do not recur at any one rate.** They were tested against every \
             spacing between two of them, and none explained {ENOUGH_EVENTS} or more.",
            events.len()
        );
    } else if left.len() >= ENOUGH_EVENTS {
        let _ = writeln!(
            out,
            "\n**{} steps are left over and fit no rate.**",
            left.len()
        );
    }
}

/// The spacing that explains the most events, and which events it explains.
fn best_spacing(events: &[f64], reading_interval: f64) -> Option<(f64, Vec<f64>)> {
    let mut best: Option<(f64, Vec<f64>)> = None;
    for (i, &first) in events.iter().enumerate() {
        for &second in &events[i + 1..] {
            let spacing = second - first;
            // A spacing shorter than a few readings cannot be told from the width of one step.
            if spacing < reading_interval * 4.0 {
                continue;
            }
            let tolerance = (spacing * CLOSE_ENOUGH).max(reading_interval);
            let members: Vec<f64> = events
                .iter()
                .copied()
                .filter(|t| {
                    let steps_away = ((t - first) / spacing).round();
                    (t - (first + steps_away * spacing)).abs() <= tolerance
                })
                .collect();
            if members.len() >= ENOUGH_EVENTS
                && best.as_ref().is_none_or(|(_, b)| members.len() > b.len())
            {
                best = Some((spacing, members));
            }
        }
    }
    best
}
