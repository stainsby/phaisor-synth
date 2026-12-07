//! Prints whether the instrument reproduces each designed waveform.
//!
//! Run with `cargo run -p phaisor-tooling --bin reproduce-check`.
//!
//! Prints one block per designed waveform: the peak the signal path reaches, the proportion of
//! samples the output format clips, the energy off the harmonics and the loudest frequency there,
//! and each harmonic's designed level against its produced level.
//!
//! It carries no `implements:` marker: it is an entry point that runs
//! `CAP.TOOLING.ANALYSIS.REPRODUCE`, which is marked where it is implemented, in
//! `crates/tooling/src/reproduce.rs`.

use std::process::ExitCode;

use phaisor_engine::render::Quality;
use phaisor_tooling::command_line::{CommandLine, Failure, Program};
use phaisor_tooling::reproduce::{Asked, OffHarmonic, SampleFormat, compare, designs};

const PROGRAM: Program = Program {
    usage: "\
usage: reproduce-check

Plays each designed waveform through the instrument's own signal path and prints, for each, the
peak it reaches, the share of samples the device's format clips, the energy off the harmonics and
the loudest frequency there, and the first twelve harmonics' designed levels against their produced
levels. Three cases: the carrier modulated at ratio 2, which
gives aliasing something to measure, and the carrier alone, into a device taking 16-bit integers and
into one taking floating-point numbers.",
    values: &[],
    switches: &[],
};

/// How many harmonics each design's line shows.
const HARMONICS_SHOWN: usize = 12;

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    line.at_most(0)?;
    let cases = [
        ("modulated at ratio 2", true, SampleFormat::I16),
        ("the carrier alone, as drawn", false, SampleFormat::I16),
        (
            "the carrier alone, into a device taking numbers",
            false,
            SampleFormat::F32,
        ),
    ];

    for (what, modulated, format) in cases {
        println!("\n================ {what} ================");
        for design in designs() {
            let asked = Asked {
                modulated,
                format,
                quality: Quality::DEFAULT,
                ..Asked::default()
            };
            let result = compare(&design, asked);
            println!(
                "\n--- {} {:?}\n    pitch {:.2} Hz, rate {:.1}, peak {:.3}, flattened {:.1}% of \
                 samples\n    worst harmonic disagreement {:.1} dB, energy off the harmonics \
                 {:.1} dB\n    loudest off the harmonics: {}",
                result.design.name,
                result.design.values(),
                result.pitch,
                result.rate,
                result.peak,
                result.clipped * 100.0,
                result.worst_difference(),
                result.unrelated_decibels,
                loudest(result.loudest_unrelated),
            );
            let shown = &result.harmonics[..HARMONICS_SHOWN.min(result.harmonics.len())];
            print!("    harmonic:");
            for harmonic in shown {
                print!(" {:>3}", harmonic.which);
            }
            print!("\n    designed:");
            for harmonic in shown {
                print!(" {:>3.0}", harmonic.designed);
            }
            print!("\n    produced:");
            for harmonic in shown {
                print!(" {:>3.0}", harmonic.produced);
            }
            println!();
        }
    }
    Ok(())
}

/// The loudest frequency off the harmonics, as a line of the report says it.
fn loudest(off: Option<OffHarmonic>) -> String {
    off.map_or_else(
        || "nothing arrives there".to_owned(),
        |off| {
            format!(
                "{:.1} Hz, {:.1} dB against the strongest harmonic",
                off.frequency, off.decibels
            )
        },
    )
}
