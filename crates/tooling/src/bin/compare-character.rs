//! Compares the character of any two renders, given as WAV files.
//!
//! It takes two files rather than a patch and a note. `compare-spectra` renders this instrument's
//! side itself, which suits judging an imported patch. This one judges two recordings from any
//! source: two renders by the reference renderer, two settings of this instrument, or one of each.
//! That gives a figure a scale: without knowing what two clearly different patches score, a
//! difference of 5 dB has nothing to be compared with.
//!
//! ```text
//! compare-character <reference.wav> <ours.wav> [more.wav ...]
//! ```
//!
//! The first file is the reference; every file after it is compared against it.
//!
//! implements: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.TOOLING.ANALYSIS.SPECTRUM

use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;

use phaisor_tooling::character::{LIMITS, character};
use phaisor_tooling::command_line::{CommandLine, Failure, Program, in_full};
use phaisor_tooling::soundfile::{self, Recording};

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: compare-character <reference.wav> <ours.wav> [more.wav ...]

The first file is the reference. Every file after it is compared against it, so several can be
ranked in one run. Every file must be at the same sample rate.",
    values: &[],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let reference = line.path(0, "reference recording")?;
    line.path(1, "recording to compare")?;
    let theirs = read(reference)?;
    let reference = reference.display();

    let mut out = String::new();
    let _ = writeln!(out, "# Character against `{reference}`\n");
    out.push_str(
        "Energy per third-octave band, averaged over the whole note, and the loudness contour \
         measured separately. The tone figure weighs each band by how much of the reference's \
         sound is in it; the column beside it counts every band equally.\n\n",
    );
    out.push_str("| Rendering | Tone | Every band equally | Worst band | Shape over time |\n");
    out.push_str("|---|---|---|---|---|\n");

    for path in line.positionals()[1..].iter().map(Path::new) {
        let mine = read(path)?;
        let path = path.display();
        if mine.rate != theirs.rate {
            return Err(format!(
                "{path} is at {} Hz and {reference} at {} Hz: the two cannot be compared",
                mine.rate, theirs.rate
            )
            .into());
        }
        let compared = match character(
            &theirs.first_channel,
            &mine.first_channel,
            f64::from(theirs.rate),
        ) {
            Ok(compared) => compared,
            Err(why) => {
                let _ = writeln!(out, "| `{path}` | not compared: {why} | — | — | — |");
                continue;
            }
        };
        let worst = compared.worst_band.as_ref().map_or_else(
            || "—".to_owned(),
            |band| format!("{:.0} Hz, {:+.1} dB", band.centre_hz, band.difference_db),
        );
        let _ = writeln!(
            out,
            "| `{path}` | {:.1} dB | {:.1} dB | {worst} | {:.1} dB |",
            compared.tone_db, compared.every_band_db, compared.shape_db,
        );
    }

    let _ = writeln!(out, "\n{LIMITS}");
    print!("{out}");
    Ok(())
}

/// Reads a recording, naming the file if it cannot.
fn read(path: &Path) -> Result<Recording, String> {
    soundfile::read(path)
        .map_err(|why| format!("cannot read {}: {}", path.display(), in_full(&why)))
}
