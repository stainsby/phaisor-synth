//! Renders one patch through this instrument and through the reference renderer, and measures how
//! far apart they are.
//!
//! This instrument's engine is not a copy of the DX7 and does not try to be: its waveforms are
//! shapes with four controls rather than sine waves. What matters is knowing how far apart the two
//! are, in figures, rather than believing they are close.
//!
//! It needs a DX7 voice bank, and a render of the same voice by the reference renderer: a separate
//! program, called as `<renderer> <bank.syx> <voice> <note> <velocity> <held> <total> <out.wav>`,
//! which writes a 32-bit floating-point WAV file at 44,100 Hz. That renderer is deliberately not
//! part of this project's build, because it is third-party code kept outside this tree. Render the
//! note at velocity 99 and hold it throughout, as this command renders its own side.
//!
//! ```text
//! compare-with-reference <bank.syx> <voice 1-32> <reference.wav> <note 0-127> [--out=<report.md>]
//! ```
//!
//! implements: CAP.TOOLING.REFERENCE.COMPARE
//! uses: CAP.PATCH.IMPORT
//! uses: CAP.IO.PLAY
//! uses: CAP.ENGINE.RENDER.SETTINGS
//! uses: CAP.TOOLING.ANALYSIS.SPECTRUM

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use phaisor_engine::op::{Key, Span};
use phaisor_engine::render::Quality;
use phaisor_patch::dx7;
use phaisor_tooling::bank::{BankVoice, Voice};
use phaisor_tooling::command_line::{self, CommandLine, Failure, Note, Program, in_full};
use phaisor_tooling::convert::length_of;
use phaisor_tooling::level;
use phaisor_tooling::measures::{BODY_FROM, BODY_LENGTH, body};
use phaisor_tooling::sweep::{How, RATE, VELOCITY, read_reference, render_ours_how, sample_rate};

/// This program's command line.
const PROGRAM: Program = Program {
    usage: "\
usage: compare-with-reference <bank.syx> <voice 1-32> <reference.wav> <note 0-127>
                              [--out=<report.md>]

Renders one voice of a DX7 bank through this instrument, held at velocity 99, and compares its
spectral centroid, partials and crest factor with the reference renderer's render of the same
note, a 32-bit floating-point WAV file at 44,100 Hz. The report is printed, and written to the
file --out names as well where it is given.",
    values: &["out"],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

/// What a comparison was asked to do.
struct Asked {
    bank: PathBuf,
    voice: Voice,
    reference: PathBuf,
    note: Note,
    out: Option<PathBuf>,
}

impl Asked {
    /// Reads the command line, refusing a voice or note it cannot use.
    fn read(line: &CommandLine) -> Result<Self, command_line::Error> {
        let asked = Self {
            bank: line.path(0, "bank")?.to_path_buf(),
            voice: line.positional_as(1, "voice")?,
            reference: line.path(2, "reference render")?.to_path_buf(),
            note: line.positional_as(3, "note")?,
            out: line.path_value("out").map(Path::to_path_buf),
        };
        line.at_most(4)?;
        Ok(asked)
    }
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    let asked = Asked::read(line)?;
    let voice = BankVoice::read(&asked.bank, asked.voice)?;

    let theirs = read_render(&asked.reference)?;
    let ours = render_held(
        &voice.patch,
        asked.note.get(),
        length_of(theirs.len(), sample_rate()),
    );

    let theirs_measured =
        measure(&theirs, RATE).map_err(|why| format!("the reference rendering: {why}"))?;
    let ours_measured = measure(&ours, RATE).map_err(|why| format!("our rendering: {why}"))?;

    let report = report(
        &asked,
        &voice.name,
        &voice.unpacked,
        &theirs_measured,
        &ours_measured,
    );
    print!("{report}");
    if let Some(out) = &asked.out {
        std::fs::write(out, &report).map_err(|why| format!("{}: {why}", out.display()))?;
        eprintln!("written to {}", out.display());
    }
    Ok(())
}

/// Reads the reference render, naming the file if it cannot.
fn read_render(path: &Path) -> Result<Vec<f64>, String> {
    read_reference(path).map_err(|why| format!("{}: {}", path.display(), in_full(&why)))
}

/// The measurements of one render.
struct Measured {
    peak: f64,
    centroid: f64,
    partials: usize,
    crest: f64,
}

/// Measures the body of a render: its spectral centroid, the number of partials with significant
/// energy, and its crest factor, all after normalising it to its peak (see [`body`]).
fn measure(samples: &[f64], rate: f64) -> Result<Measured, String> {
    let body = body(samples, rate).map_err(|why| why.to_string())?;

    let rms = level::rms(&body.samples);
    let window_peak = level::peak(&body.samples);
    let crest = if rms > 0.0 { window_peak / rms } else { 0.0 };

    let energies = body.spectrum.energies();
    let loudest = energies.iter().fold(0.0_f64, |most, e| most.max(*e));
    let partials = energies.iter().filter(|e| **e > 0.01 * loudest).count();

    Ok(Measured {
        peak: body.peak,
        centroid: body.centroid(),
        partials,
        crest,
    })
}

/// Renders an imported patch through this instrument's own engine, held throughout.
///
/// The note is never released here, because this command measures a held note. Its velocity is
/// [`VELOCITY`], the velocity of the reference renders this command is given; a mismatch would
/// measure the playing rather than the instrument.
fn render_held(patch: &phaisor_patch::Patch, note: Key, length: Span) -> Vec<f64> {
    render_ours_how(
        patch,
        note,
        How {
            length,
            held: None,
            velocity: VELOCITY,
            rate: sample_rate(),
            quality: Quality::Fine,
        },
    )
}

/// The report: the two renders' measurements side by side, and what they cannot say.
fn report(
    asked: &Asked,
    name: &str,
    sound: &dx7::Unpacked,
    theirs: &Measured,
    ours: &Measured,
) -> String {
    // Brightness is compared as the ratio of centroids in octaves, because a centroid twice as
    // high is one octave brighter whatever the level of either render.
    let octaves = if theirs.centroid > 0.0 && ours.centroid > 0.0 {
        (ours.centroid / theirs.centroid).log2()
    } else {
        f64::NAN
    };
    // Each count is at most the 4,097 bins of a window, far inside an `isize`.
    let partials_moved = ours.partials.cast_signed() - theirs.partials.cast_signed();

    let mut report = String::new();
    let _ = write!(
        report,
        "# {name}: this instrument against the reference\n\n\
         Sound {} of `{}`, note {}, measured over {BODY_LENGTH} samples from sample \
         {BODY_FROM}.\n\n\
         Algorithm {} of the thirty-two; feedback step {} of 7.\n\n",
        asked.voice,
        asked.bank.display(),
        asked.note,
        sound.algorithm,
        sound.feedback
    );
    report.push_str("| Measure | The reference | This instrument | Difference |\n");
    report.push_str("|---|---|---|---|\n");
    let _ = writeln!(
        report,
        "| Spectral centroid | {:.1} Hz | {:.1} Hz | {octaves:+.2} octaves |",
        theirs.centroid, ours.centroid
    );
    let _ = writeln!(
        report,
        "| Partials above 1% | {} | {} | {partials_moved:+} |",
        theirs.partials, ours.partials
    );
    let _ = writeln!(
        report,
        "| Crest factor | {:.2} | {:.2} | {:+.2} |",
        theirs.crest,
        ours.crest,
        ours.crest - theirs.crest
    );
    let _ = write!(
        report,
        "| Peak, before normalising | {:.3} | {:.3} | not comparable |\n\n",
        theirs.peak, ours.peak
    );
    report.push_str(
        "**Peak is not compared.** The two engines have no shared idea of loudness, so every \
         measure above is taken after normalising each rendering to its own peak. What is being \
         compared is shape.\n\n\
         **What this comparison cannot say.** Whether the difference matters is a question for \
         the ear, not for this table.\n",
    );
    report
}

#[cfg(test)]
mod tests {
    //! Tests of `CAP.TOOLING.REFERENCE.COMPARE` as this command implements it.
    //!
    //! What is tested here is what this tool owns: that its measurement is repeatable, that it
    //! compares spectral shape and never level, and that it refuses what it cannot read rather
    //! than producing a figure from it. Refusing a file that is not a bank, and a voice number
    //! outside 1 to 32, belongs to `CMP.PATCH` and is tested there; this tool reaches those
    //! refusals through the same call and adds nothing to them.

    use super::{BODY_FROM, BODY_LENGTH, measure, read_render};
    use phaisor_test_support::Scratch;
    use phaisor_tooling::convert::count_to_f64;
    use phaisor_tooling::soundfile;

    /// A tone with a few harmonics, long enough for the measurement window.
    fn a_note(hz: f64, rate: f64, gain: f64) -> Vec<f64> {
        let samples = BODY_FROM + BODY_LENGTH + 1000;
        (0..samples)
            .map(|n| {
                let t = count_to_f64(n) / rate;
                let turn = std::f64::consts::TAU * hz * t;
                gain * (turn.sin() + 0.5 * (2.0 * turn).sin() + 0.25 * (3.0 * turn).sin())
            })
            .collect()
    }

    /// The same two renders always give the same figures.
    ///
    /// The guarantee the contract states. Bit for bit, not approximately: a difference between two
    /// runs is what this tool exists to make meaningful, and a measurement that varies cannot.
    #[test]
    fn the_same_rendering_always_measures_the_same() {
        let samples = a_note(220.0, 44_100.0, 0.6);
        let once = measure(&samples, 44_100.0).expect("a long enough note measures");
        let twice = measure(&samples, 44_100.0).expect("a long enough note measures");
        assert_eq!(once.peak.to_bits(), twice.peak.to_bits());
        assert_eq!(once.centroid.to_bits(), twice.centroid.to_bits());
        assert_eq!(once.crest.to_bits(), twice.crest.to_bits());
        assert_eq!(once.partials, twice.partials);
    }

    /// Level is never compared: the same signal at twice the amplitude measures the same.
    ///
    /// This guarantee gives every figure the tool prints its meaning. The two engines have no
    /// common output level (the reference's output exceeds full scale and this instrument's does
    /// not), so a measure that moved with the gain would be comparing gain staging. Only the peak,
    /// which the report states is not compared, may differ.
    #[test]
    fn twice_as_loud_is_the_same_shape() {
        let rate = 44_100.0;
        let quiet = measure(&a_note(220.0, rate, 0.3), rate).expect("measures");
        let loud = measure(&a_note(220.0, rate, 0.6), rate).expect("measures");
        assert!(
            (quiet.centroid - loud.centroid).abs() < 1e-9,
            "brightness moved with the gain: {} against {}",
            quiet.centroid,
            loud.centroid
        );
        assert!(
            (quiet.crest - loud.crest).abs() < 1e-9,
            "how peaky it is moved with the gain: {} against {}",
            quiet.crest,
            loud.crest
        );
        assert_eq!(quiet.partials, loud.partials);
        // The peak is the one figure that does change, and the report states it is not compared.
        assert!((loud.peak - 2.0 * quiet.peak).abs() < 1e-9);
    }

    /// A render too short to measure is refused in plain words, not measured anyway.
    #[test]
    fn a_rendering_too_short_to_measure_is_refused() {
        let rate = 44_100.0;
        let stub = vec![0.1; BODY_FROM];
        match measure(&stub, rate) {
            Err(said) => {
                println!("a person would be told: {said}");
                assert!(
                    said.contains(&BODY_FROM.saturating_add(BODY_LENGTH).to_string()),
                    "the refusal should say how many samples are needed: {said}"
                );
            }
            Ok(_) => panic!("a rendering shorter than the window must not produce a figure"),
        }
    }

    /// A file that is not a render is refused, and the refusal names the file.
    #[test]
    fn a_file_that_is_not_a_rendering_is_refused() {
        let folder = Scratch::new("compare-with-reference-tests");
        let path = folder.join("not-a-wav.bin");
        std::fs::write(&path, b"this is not a sound file").expect("a scratch file can be written");
        match read_render(&path) {
            Err(said) => {
                println!("a person would be told: {said}");
                assert!(
                    said.contains("not-a-wav"),
                    "the refusal should name the file: {said}"
                );
            }
            Ok(_) => panic!("a file with no sample data must not be read as a rendering"),
        }

        // And one whose header claims more samples than it holds: the damaged-file case. A render
        // written whole and then cut short, so that what is refused is the data and not the header.
        let short = folder.join("truncated.wav");
        soundfile::write(&vec![0.25; 1000], 44_100.0, &short).expect("a render can be written");
        let whole = std::fs::read(&short).expect("the render can be read back");
        std::fs::write(&short, &whole[..whole.len() / 2]).expect("the render can be cut short");
        match read_render(&short) {
            Err(said) => {
                println!("a person would be told: {said}");
                assert!(said.contains("stops before its samples do"), "{said}");
            }
            Ok(_) => panic!("a file that stops before its samples do must be refused"),
        }
    }
}
