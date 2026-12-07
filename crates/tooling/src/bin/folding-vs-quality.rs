//! Separates aliasing from harmonic error in the instrument's output.
//!
//! Run with `cargo run --release -p phaisor-tooling --bin folding-vs-quality`.
//!
//! The two look alike in a spectrum and have different remedies. Energy at frequencies the
//! designed waveform cannot produce is aliasing, and oversampling reduces it. A harmonic at the
//! wrong level means the waveform itself is wrong, and oversampling does not affect it. This prints
//! both at every oversampling setting, with the loudest frequency off the harmonics, so the two
//! can be told apart by measurement.
//!
//! It carries no `implements:` marker: it is an entry point that runs
//! `CAP.TOOLING.ANALYSIS.REPRODUCE`, which is marked where it is implemented, in
//! `crates/tooling/src/reproduce.rs`.

use std::process::ExitCode;

use phaisor_engine::render::Quality;
use phaisor_tooling::command_line::{CommandLine, Failure, Program};
use phaisor_tooling::reproduce::{Asked, SampleFormat, compare, designs};

const PROGRAM: Program = Program {
    usage: "\
usage: folding-vs-quality

Prints, for each designed waveform at every oversampling setting, the energy off the harmonics,
which is aliasing and falls as the setting gets finer, the loudest frequency there, and the worst
harmonic's departure from its designed level, which is an error in the waveform and does not. Each
waveform is modulated at ratio 2, so that there is aliasing to measure, into a device taking
16-bit integers.",
    values: &[],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    line.at_most(0)?;
    println!(
        "{:>32} {:>10} {:>16} {:>16} {:>18}",
        "design", "setting", "off harmonics", "loudest there", "worst harmonic"
    );
    for design in designs() {
        for quality in Quality::ALL {
            let result = compare(
                &design,
                Asked {
                    modulated: true,
                    format: SampleFormat::I16,
                    quality,
                    ..Asked::default()
                },
            );
            let loudest = result.loudest_unrelated.map_or_else(
                || "none".to_owned(),
                |off| format!("{:.1} Hz", off.frequency),
            );
            println!(
                "{:>32} {:>10} {:>13.1} dB {:>16} {:>15.1} dB",
                design.name,
                format!("{quality:?}"),
                result.unrelated_decibels,
                loudest,
                result.worst_difference()
            );
        }
    }
    Ok(())
}
