//! The same imported patch, this instrument then the reference renderer, back to back.
//!
//! Story `ST.PATCH.02` asks whether an imported patch is recognisably the same sound as the DX7
//! plays. Only a listener can answer that, and a listener needs the reference audio beside this
//! instrument's. This produces the material.
//!
//! It writes one WAV file per voice. Each holds the same notes twice: this instrument first, a
//! short gap, then the reference renderer, so that a listener hears A then B without touching
//! anything. Both are normalised to the same peak first, because a difference in level is heard as
//! a difference in quality and would make the comparison about the wrong thing.
//!
//! It is a listening aid, not part of the instrument: nothing the instrument does depends on it,
//! and nothing it writes ships. It carries no `implements:` or `uses:` markers, for the reason no
//! test file does: those markers state which capability a part of the instrument provides, and this
//! provides none.
//!
//! The reference renderer, described in `sweep-corpus`, is named on the command line, never linked
//! or called by path. That keeps this project free of any dependency on a tool outside it: nothing
//! in `crates/` or `docs/` may depend on the reference renderer, and passing a command as an
//! argument is not depending on it.
//!
//! Run by hand. It writes WAV files, which is why it is a program and not a test:
//!
//! ```text
//! side-by-side <reference renderer> <bank.syx> <out directory> <voice> [voice ...]
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use phaisor_engine::op::Key;
use phaisor_tooling::bank::{BankVoice, Voice};
use phaisor_tooling::command_line::{CommandLine, Failure, Program, in_full};
use phaisor_tooling::convert::samples_in;
use phaisor_tooling::level::peak;
use phaisor_tooling::soundfile;
use phaisor_tooling::sweep::{RATE, Timing, render_ours, render_reference};

/// The notes played.
const NOTES: [Key; 3] = [
    Key::new(48).expect("48 is a MIDI key"),
    Key::MIDDLE_C,
    Key::new(72).expect("72 is a MIDI key"),
];

/// Each note's gate time, in seconds.
const HELD: f64 = 1.4;

/// The render length per note, in seconds.
const TOTAL: f64 = 2.2;

/// Each note's timing: released at [`HELD`], in a render [`TOTAL`] long.
fn timing() -> Timing {
    Timing::new(HELD, TOTAL).expect("1.4 s is within a render of 2.2 s")
}

/// The silence after each note, in seconds.
const BETWEEN_NOTES: f64 = 0.2;

/// The silence between this instrument's half and the reference's, in seconds. Long enough to be
/// clearly a boundary and short enough that the first is still in the ear when the second starts.
const GAP: f64 = 0.9;

/// The peak both halves are normalised to.
const PEAK: f64 = 0.89;

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: side-by-side <reference renderer> <bank.syx> <out directory> <voice 1-32> [voice ...]

Writes one WAV file per voice into the out directory, named for the sound. Each plays the notes
48, 60 and 72 twice: this instrument first, then the reference renderer, both brought to the same
peak, so that what differs is the sound and not the level.",
    values: &[],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let renderer = line.path(0, "reference renderer")?.to_path_buf();
    let bank = line.path(1, "bank")?.to_path_buf();
    let out = line.path(2, "out directory")?.to_path_buf();
    line.positional(3, "voice")?;
    let voices = (3..line.positionals().len())
        .map(|place| line.positional_as(place, "voice"))
        .collect::<Result<Vec<Voice>, _>>()?;

    std::fs::create_dir_all(&out).map_err(|why| format!("{}: {why}", out.display()))?;
    let bytes = std::fs::read(&bank).map_err(|why| format!("{}: {why}", bank.display()))?;

    let mut failed = 0;
    for voice in &voices {
        match one(&renderer, &bank, &bytes, *voice, &out) {
            Ok(path) => println!("  {}", path.display()),
            Err(why) => {
                eprintln!("  sound {voice}: {}", in_full(why.as_ref()));
                failed += 1;
            }
        }
    }
    println!(
        "\nEach file plays the same three notes twice: this instrument first, then the reference.\n\
         Both halves are brought to the same peak level."
    );
    if failed > 0 {
        return Err(format!("{failed} of {} sounds could not be written", voices.len()).into());
    }
    Ok(())
}

/// One voice, both renderers, written to one file.
fn one(
    renderer: &Path,
    bank: &Path,
    bytes: &[u8],
    voice: Voice,
    out: &Path,
) -> Result<PathBuf, Failure> {
    let BankVoice { name, patch, .. } = BankVoice::of(bytes, voice)?;

    let mine = play(&patch);

    // The reference renders one note per run, so its three notes are requested one at a time and
    // joined here in the same order and with the same gaps as this instrument's. Each is rendered
    // at the velocity a sweep gives the reference, so that the audio listened to and the figure
    // quoted beside it are of the same performance, and both halves are at the same velocity.
    let mut theirs = Vec::new();
    for note in NOTES {
        let scratch = out.join(format!(".reference-{voice}-{}.wav", note.get()));
        let one_note = render_reference(renderer, bank, voice, note, timing(), &scratch);
        let _ = std::fs::remove_file(&scratch);
        theirs.extend(one_note?);
        theirs.extend(std::iter::repeat_n(0.0, samples_in(BETWEEN_NOTES, RATE)));
    }

    let mut both = normalised(&mine);
    both.extend(std::iter::repeat_n(0.0, samples_in(GAP, RATE)));
    both.extend(normalised(&theirs));

    let file = out.join(format!("{}.wav", name.replace(['/', ' '], "-")));
    soundfile::write(&both, RATE, &file)?;
    Ok(file)
}

/// Normalises a render to [`PEAK`], so that the two halves are compared for timbre and not level.
fn normalised(samples: &[f64]) -> Vec<f64> {
    let peak = peak(samples);
    if peak <= 0.0 {
        return samples.to_vec();
    }
    samples.iter().map(|s| s / peak * PEAK).collect()
}

/// This instrument playing the three notes, with the same gaps as the reference's.
///
/// Rendered by the same function the measured figures come from, `sweep::render_ours`,
/// deliberately: a separate copy of that rendering can silently drop the patch's transpose or
/// keyboard level scaling, and the listener would then hear, for example, `BRIGHT BOW` an octave
/// away from where the reference plays it.
fn play(patch: &phaisor_patch::Patch) -> Vec<f64> {
    let timing = timing();
    let mut all = Vec::new();
    for note in NOTES {
        all.extend(render_ours(patch, note, timing.total(), timing.held()));
        all.extend(std::iter::repeat_n(0.0, samples_in(BETWEEN_NOTES, RATE)));
    }
    all
}
