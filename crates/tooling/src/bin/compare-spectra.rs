//! Compares this instrument with the reference across the whole spectrum and the whole note.
//!
//! It needs a DX7 voice bank, and one render of each note by the reference renderer, described in
//! `sweep-corpus`. It renders this instrument's side itself.
//!
//! Spectral comparison across the full audible range, to capture the harmonics, and across the full
//! duration of the note in windows, to capture transients, is required before any comparison is
//! accepted as evidence of accuracy. A single window at one time and one pitch, reduced to one
//! number, does not meet that.
//!
//! ```text
//! compare-spectra <bank.syx> <voice 1-32> [--held=<seconds>] [--velocity=99]
//!     <note>=<reference.wav> [more...]
//! ```
//!
//! `--held` matters. The reference renderer is given the note's gate time and releases the note
//! then. Without the same value, this command renders its own side with the note never released,
//! so every figure covering the tail compares a sounding note against a released one, which reads
//! as a 50 dB disagreement from the moment of release: a fault of the command, not the engine. The
//! character measure's envelope-shape figure detects it.
//!
//! implements: CAP.TOOLING.REFERENCE.COMPARE
//! implements: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.PATCH.IMPORT
//! uses: CAP.IO.PLAY
//! uses: CAP.ENGINE.RENDER.SETTINGS

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use phaisor_engine::op::{Key, Moment, Velocity};
use phaisor_engine::render::Quality;
use phaisor_patch::Patch;
use phaisor_tooling::bank::{BankVoice, Voice};
use phaisor_tooling::character::{LIMITS, character};
use phaisor_tooling::command_line::{self, CommandLine, Failure, Note, Program, in_full};
use phaisor_tooling::compare::{LONG_WINDOW, SHORT_WINDOW, across_the_note};
use phaisor_tooling::convert::length_of;
use phaisor_tooling::sweep::{How, RATE, VELOCITY, read_reference, render_ours_how, sample_rate};

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: compare-spectra <bank.syx> <voice 1-32> [options] <note>=<reference.wav> [more...]

Each pair is a MIDI note and a rendering of that note made by the reference renderer, a 32-bit
floating-point WAV file at 44,100 Hz. Give several, spread across the range, so that anything
varying with the note played is visible.

  --held=<seconds>   how long the key was held when the reference rendering was made. Without it
                     this side is rendered with the key never released, and every figure covering
                     the tail compares a sounding note against a silent one.
  --velocity=99      the velocity the reference rendering was made at, 1 to 127; 99 when not given,
                     the velocity the sweeps give the reference renderer. Operator output level
                     follows velocity, so two renderings at different velocities compare the
                     playing and not the instrument.",
    values: &["held", "velocity"],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

/// One note, rendered by both.
struct Row {
    note: Note,
    theirs: Vec<f64>,
    ours: Vec<f64>,
}

/// How this side is rendered, to match the reference renderings.
#[derive(Clone, Copy)]
struct Playing {
    /// The key's held time, or `None` for never released.
    held: Option<Moment>,
    /// The velocity.
    velocity: Velocity,
}

impl Playing {
    /// Reads the options, refusing a held time or velocity that is not one.
    fn read(line: &CommandLine) -> Result<Self, command_line::Error> {
        let held = line
            .value::<f64>("held")?
            .map(|seconds| {
                Moment::new(seconds).ok_or_else(|| {
                    command_line::Error::invalid(
                        "held",
                        &seconds.to_string(),
                        "a held time is a length of time".to_owned(),
                    )
                })
            })
            .transpose()?;
        let velocity: u8 = line.value_or("velocity", VELOCITY.get())?;
        let velocity = Velocity::new(velocity).ok_or_else(|| {
            command_line::Error::invalid(
                "velocity",
                &velocity.to_string(),
                "a velocity is 1 to 127".to_owned(),
            )
        })?;
        Ok(Self { held, velocity })
    }

    /// Renders one note of an imported patch through this instrument, as long as `theirs`, the
    /// reference's render of it.
    fn render(self, patch: &Patch, note: Key, theirs: &[f64], quality: Quality) -> Vec<f64> {
        render_ours_how(
            patch,
            note,
            How {
                length: length_of(theirs.len(), sample_rate()),
                held: self.held,
                velocity: self.velocity,
                rate: sample_rate(),
                quality,
            },
        )
    }
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let playing = Playing::read(line)?;
    let bank_path = line.path(0, "bank")?;
    let voice: Voice = line.positional_as(1, "voice")?;
    line.positional(2, "<note>=<reference.wav>")?;
    let pairs = (2..line.positionals().len())
        .map(|place| {
            line.positional(place, "<note>=<reference.wav>")
                .and_then(note_and_file)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let BankVoice { name, patch, .. } = BankVoice::read(bank_path, voice)?;

    let mut rows = Vec::new();
    for (note, path) in pairs {
        let theirs = read_reference(Path::new(path))
            .map_err(|why| format!("cannot read {path}: {}", in_full(&why)))?;
        let ours = playing.render(&patch, note.get(), &theirs, Quality::Fine);
        rows.push(Row { note, theirs, ours });
    }

    let mut out = String::new();
    heading(&mut out, &name, voice, bank_path, playing.held);
    difference_table(&mut out, &rows);
    through_the_note(&mut out, &rows);
    same_kind(&mut out, &rows);
    quality_settings(&mut out, &rows, &patch, playing);
    let _ = write!(out, "\n{LIMITS}\n\n");
    out.push_str(CANNOT_SAY);
    print!("{out}");
    Ok(())
}

/// One `<note>=<reference.wav>` pair, read.
fn note_and_file(pair: &str) -> Result<(Note, &str), command_line::Error> {
    let (note_text, path) = pair.split_once('=').ok_or_else(|| {
        command_line::Error::bad_argument(
            "<note>=<reference.wav>",
            pair,
            "expected a note and a file joined by =".to_owned(),
        )
    })?;
    let note = note_text.parse().map_err(|why| {
        command_line::Error::bad_argument("<note>=<reference.wav>", pair, format!("{why}"))
    })?;
    Ok((note, path))
}

/// The report's title and what both renders share.
fn heading(out: &mut String, name: &str, voice: Voice, bank: &Path, held: Option<Moment>) {
    let _ = write!(
        out,
        "# {} against the reference, across the spectrum and the note\n\n\
         Sound {voice} of `{}`. Every figure below compares every frequency in every window \
         across the whole note, at each pitch given.\n\n",
        name,
        bank.display()
    );
    match held {
        Some(held) => {
            let seconds = held.get();
            let _ = write!(
                out,
                "The key is held for {seconds} seconds and then released, on both sides.\n\n"
            );
        }
        None => out.push_str(
            "**No held time was given, so this side was rendered with the key never released.** \
             If the reference rendering releases its note, every figure covering the tail is \
             comparing a sounding note against a silent one. Pass `--held=<seconds>`.\n\n",
        ),
    }
    out.push_str(
        "**The two renderings are brought to the same total energy once, for the whole note.** \
         They are never matched window by window: that would declare two sounds identical whose \
         loudness contours differ completely, which is the fault this measurement exists to \
         find.\n\n",
    );
}

/// How far apart the two are over the whole note, by each window length.
fn difference_table(out: &mut String, rows: &[Row]) {
    out.push_str("## How far apart they are\n\n");
    out.push_str(
        "| Note | Window | Difference over the whole note | Worst window | Worst frequency there | Measured | Sounding alone |\n",
    );
    out.push_str("|---|---|---|---|---|---|---|\n");
    for row in rows {
        let note = row.note;
        for window in [SHORT_WINDOW, LONG_WINDOW] {
            let Some(compared) = across_the_note(&row.theirs, &row.ours, RATE, window) else {
                let _ = writeln!(
                    out,
                    "| {note} | {window} | no comparison: a render holds a sample that is not a number | | | | |"
                );
                continue;
            };
            let kind = if window == SHORT_WINDOW {
                "short (time)"
            } else {
                "long (frequency)"
            };
            let worst = compared.worst_window.as_ref();
            let when = worst.map_or_else(
                || "—".to_owned(),
                |w| format!("{:.2} s, {:.1} dB", w.at, w.difference_db),
            );
            let what = worst.map_or_else(
                || "—".to_owned(),
                |w| format!("{:.0} Hz, {:+.1} dB", w.worst_at_hz, w.worst_db),
            );
            let _ = writeln!(
                out,
                "| {note} | {kind} | {:.1} dB | {when} | {what} | {:.0}% | {} |",
                compared.overall_db,
                compared.measured_fraction * 100.0,
                compared.sounding_alone_windows
            );
        }
    }
}

/// How the short window's difference moves through each note.
fn through_the_note(out: &mut String, rows: &[Row]) {
    out.push_str("\n## How the difference moves through the note\n\n");
    out.push_str(
        "The short window, which is the one that sees transients. A figure that changes through \
         the note is a fault in the shape of the sound over time; one that stays flat is a fault \
         in its tone.\n\n",
    );
    for row in rows {
        let note = row.note;
        let Some(compared) = across_the_note(&row.theirs, &row.ours, RATE, SHORT_WINDOW) else {
            let _ = write!(
                out,
                "**Note {note}:** no comparison: a render holds a sample that is not a number.\n\n"
            );
            continue;
        };
        let _ = write!(out, "**Note {note}:**\n\n");
        out.push_str("| Seconds in | Difference | Worst frequency |\n");
        out.push_str("|---|---|---|\n");
        // Every tenth measured window, so that a long note does not print hundreds of rows.
        for (shown, w) in compared.windows.iter().filter(|w| w.measured).enumerate() {
            if shown % 10 == 0 {
                let _ = writeln!(
                    out,
                    "| {:.2} s | {:.1} dB | {:.0} Hz, {:+.1} dB |",
                    w.at, w.difference_db, w.worst_at_hz, w.worst_db
                );
            }
        }
        out.push('\n');
    }
}

/// Whether each note is the same kind of sound: the character measure.
fn same_kind(out: &mut String, rows: &[Row]) {
    out.push_str("\n## Whether it is the same kind of sound\n\n");
    out.push_str(
        "**A different question from the one above, and the only answerable one where the sound \
         is chaotic by design.** Everything above asks whether the two renderings took the same \
         path. Where a feedback loop never settles there is no single correct path — the \
         reference does not reproduce its own — so that question scores a faithful emulation and \
         an unfaithful one almost equally badly. What follows asks whether the energy sits in the \
         same places, averaged over the note, in third-octave bands; and separately whether the \
         note grows and fades the same way.\n\n",
    );
    out.push_str(
        "The tone figure weighs each band by how much of the reference's sound is in it, because \
         a band forty decibels below the note is not what anyone hears. The column beside it \
         counts every band equally, so the weighting is visible rather than hidden.\n\n",
    );
    out.push_str(
        "| Note | Tone | Every band equally | Worst band | Shape over time | Worst moment |\n",
    );
    out.push_str("|---|---|---|---|---|---|\n");
    for row in rows {
        let compared = match character(&row.theirs, &row.ours, RATE) {
            Ok(compared) => compared,
            Err(why) => {
                let _ = writeln!(
                    out,
                    "| {} | not compared: {why} | — | — | — | — |",
                    row.note
                );
                continue;
            }
        };
        let band = compared.worst_band.as_ref().map_or_else(
            || "—".to_owned(),
            |b| format!("{:.0} Hz, {:+.1} dB", b.centre_hz, b.difference_db),
        );
        let moment = compared.worst_frame.as_ref().map_or_else(
            || "—".to_owned(),
            |f| format!("{:.2} s, {:+.1} dB", f.at, f.difference_db),
        );
        let _ = writeln!(
            out,
            "| {} | {:.1} dB | {:.1} dB | {band} | {:.1} dB | {moment} |",
            row.note, compared.tone_db, compared.every_band_db, compared.shape_db,
        );
    }
}

/// Whether the quality setting changes the character, which it must not.
fn quality_settings(out: &mut String, rows: &[Row], patch: &Patch, playing: Playing) {
    out.push_str("\n## Whether the quality setting changes the character\n\n");
    out.push_str(
        "**It must not.** Oversampling is there to keep frequencies too high to carry out of the \
         sound, not to change what the sound is. A feedback loop running at whatever rate this \
         instrument happened to be asked at would move its character with the setting, which is \
         the fault the loop on the reference instrument's own grid exists to avoid. The three \
         figures below should agree closely.\n\n",
    );
    out.push_str("| Note | Setting | Tone against the reference | Shape against the reference |\n");
    out.push_str("|---|---|---|---|\n");
    for row in rows {
        for quality in [Quality::Raw, Quality::Balanced, Quality::Finest] {
            let mine = playing.render(patch, row.note.get(), &row.theirs, quality);
            let compared = match character(&row.theirs, &mine, RATE) {
                Ok(compared) => compared,
                Err(why) => {
                    let _ = writeln!(
                        out,
                        "| {} | {} | not compared: {why} | — |",
                        row.note,
                        quality.name()
                    );
                    continue;
                }
            };
            let _ = writeln!(
                out,
                "| {} | {} | {:.1} dB | {:.1} dB |",
                row.note,
                quality.name(),
                compared.tone_db,
                compared.shape_db
            );
        }
    }
}

/// What this comparison cannot say, ending the report.
const CANNOT_SAY: &str = "## What this cannot say\n\n\
- **Whether the difference matters.** A figure in decibels is not a judgement about whether a \
person would call these the same sound.\n\
- **Anything in the quiet tail.** Windows where the reference is more than 80 decibels below its \
loudest moment are not compared, because a ratio between two nearly silent numbers is arithmetic \
rather than a finding. The measured column says how much of each note that left out. **Which \
windows those are is decided by the reference alone**, so it is the same for every comparison \
against the same rendering and two runs can be put side by side; were it decided by both engines, \
a change that made this instrument's notes end sooner would also shrink what was being measured. \
**The sounding-alone column is what that would otherwise hide**: how many windows this instrument \
was still making sound in after the reference had stopped. Zero is the good answer.\n\
- **Time and frequency at once.** A short window sees a transient and blurs neighbouring \
harmonics; a long one separates harmonics and smears the transient. Both are reported because \
neither alone is the answer.\n";
