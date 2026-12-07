//! Plays the instrument from a MIDI keyboard, without the interface.
//!
//! ```text
//! cargo run --release -p phaisor-io --bin phaisor-play
//! cargo run --release -p phaisor-io --bin phaisor-play -- --list
//! cargo run --release -p phaisor-io --bin phaisor-play -- --output "Scarlett" --keyboard "M32"
//! ```
//!
//! It plays the default patch, [`Sound::default`], at its settings.
//!
//! It carries no `implements:` marker: it is an entry point that runs `CAP.IO.RUN`, which is
//! marked where it is implemented, in `crates/io/src/run.rs`.

use std::io::{Read, Write};
use std::process::ExitCode;

use phaisor_io::Sound;
use phaisor_io::audio::{Output, OutputFaults, outputs};
use phaisor_io::midi::{Keyboard, keyboards};
use phaisor_io::run::start;

/// What the command line asked for.
enum Asked {
    /// Play, through this output and from this keyboard.
    Play(Output, Keyboard),
    /// List the outputs and keyboards.
    List,
    /// Print the usage.
    Help,
}

fn main() -> ExitCode {
    let asked = match read_arguments(std::env::args().skip(1)) {
        Ok(asked) => asked,
        Err(problem) => {
            eprintln!("{problem}");
            eprintln!();
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let result = match asked {
        Asked::Help => writeln!(std::io::stdout(), "{USAGE}\n\n{EXPLANATION}"),
        Asked::List => list(&mut std::io::stdout()),
        Asked::Play(output, keyboard) => return play(&output, &keyboard),
    };
    report(result)
}

/// One line of usage.
const USAGE: &str = "Usage: phaisor-play [--list] [--output <name>] [--keyboard <name>]";

/// What the options do.
const EXPLANATION: &str = "\
Play phaisor-synth from a MIDI keyboard.

  --list                 list audio outputs and MIDI inputs
  --output <name>        audio output to use (default: the system default)
  --keyboard <name>      MIDI input to use (default: the first that is not a loopback)

Names match any part of the full name, ignoring case.";

/// Reads the arguments, refusing any it does not know and any option missing its value.
fn read_arguments(mut arguments: impl Iterator<Item = String>) -> Result<Asked, String> {
    let mut output = Output::SystemDefault;
    let mut keyboard = Keyboard::First;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--list" => return Ok(Asked::List),
            "--help" | "-h" => return Ok(Asked::Help),
            "--output" => {
                let name = arguments
                    .next()
                    .ok_or("--output needs the name of an audio output.")?;
                output = Output::Named(name);
            }
            "--keyboard" => {
                let name = arguments
                    .next()
                    .ok_or("--keyboard needs the name of a MIDI input.")?;
                keyboard = Keyboard::Named(name);
            }
            unknown => return Err(format!("Unknown argument: {unknown}")),
        }
    }
    Ok(Asked::Play(output, keyboard))
}

/// Plays until Enter is pressed, then reports what happened.
fn play(output: &Output, keyboard: &Keyboard) -> ExitCode {
    let sound = Sound::default();
    let instrument = match start(output, keyboard, &sound, &sound) {
        Ok(instrument) => instrument,
        Err(error) => {
            eprintln!("Could not start: {error}");
            eprintln!();
            // The error is what matters here; a failure to print the list as well adds nothing.
            drop(list(&mut std::io::stderr()));
            return ExitCode::FAILURE;
        }
    };

    let mut out = std::io::stdout();
    let opening = writeln!(
        out,
        "Playing.\n  audio output: {}\n  MIDI input:   {}\n\n\
         Play the keyboard. Up to {} notes sound at once.\nPress Enter here to stop.",
        instrument.device(),
        instrument.port(),
        sound.polyphony.get()
    )
    .and_then(|()| out.flush());
    if opening.is_err() {
        return report(opening);
    }

    let mut anything = [0_u8; 1];
    // Any outcome of the read, a key, the end of the input or an error, means stop.
    drop(std::io::stdin().read(&mut anything));

    let report_of = Report {
        blocks: instrument.progress().blocks(),
        with_sound: instrument.progress().blocks_with_sound(),
        dropped: instrument.dropped_messages(),
        faults: instrument.output_faults().unwrap_or_default(),
    };
    instrument.stop();
    report(report_of.write(&mut out))
}

/// What happened while playing, for the summary printed on stopping.
struct Report {
    blocks: u64,
    with_sound: u64,
    dropped: u64,
    faults: OutputFaults,
}

impl Report {
    /// Writes the summary.
    fn write(&self, out: &mut impl Write) -> std::io::Result<()> {
        let Self {
            blocks,
            with_sound,
            dropped,
            faults,
        } = self;
        writeln!(out, "\nAudio blocks: {blocks}, not silent: {with_sound}.")?;
        if *blocks > 0 && *with_sound == 0 {
            writeln!(
                out,
                "No MIDI notes received. Check the MIDI input named above."
            )?;
        }
        if *dropped > 0 {
            writeln!(
                out,
                "{dropped} messages were dropped because they arrived faster than they could be \
                 played."
            )?;
        }
        if faults.underruns > 0 || faults.failures > 0 {
            writeln!(
                out,
                "The audio output reported {} underruns and {} other faults.",
                faults.underruns, faults.failures
            )?;
        }
        if faults.refused_priority > 0 {
            writeln!(
                out,
                "{} of the audio and render threads were refused real-time priority and ran at \
                 ordinary priority.",
                faults.refused_priority
            )?;
        }
        writeln!(
            out,
            "Stopped. The audio output and the MIDI input have been released."
        )
    }
}

/// Prints this machine's audio outputs and MIDI inputs, so the player can choose.
fn list(out: &mut impl Write) -> std::io::Result<()> {
    let sound = outputs();
    let keys = keyboards();

    writeln!(out, "Audio outputs on this machine:")?;
    if sound.is_empty() {
        writeln!(out, "  none. Nothing can be played until there is one.")?;
    }
    for name in &sound {
        writeln!(out, "  {name}")?;
    }
    writeln!(out, "\nMIDI inputs on this machine:")?;
    if keys.is_empty() {
        writeln!(
            out,
            "  none. Check the MIDI keyboard is connected and switched on."
        )?;
    }
    for name in &keys {
        writeln!(out, "  {name}")?;
    }
    Ok(())
}

/// The exit code for the outcome of writing to the terminal.
fn report(result: std::io::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Could not write to the terminal: {error}");
            ExitCode::FAILURE
        }
    }
}
