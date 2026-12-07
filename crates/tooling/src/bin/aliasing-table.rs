//! Prints the aliasing table: unrelated energy at every oversampling setting, for a fixed set of
//! test notes.
//!
//! Run with `cargo run --release --bin aliasing-table`. It writes the table to standard output
//! and nothing else. It is a separate command rather than a test because the higher oversampling
//! settings take a long time, and the verification command has to stay quick.
//!
//! It carries no `implements:` marker: it is an entry point that runs
//! `CAP.TOOLING.ANALYSIS.ALIASING`, which is marked where it is implemented, in
//! `crates/tooling/src/aliasing.rs`.

use std::process::ExitCode;

use phaisor_tooling::aliasing::{GUARD, RATE, WINDOW, table, table_as_text};
use phaisor_tooling::command_line::{CommandLine, Failure, Program};

const PROGRAM: Program = Program {
    usage: "\
usage: aliasing-table

Prints the aliasing table as Markdown: the unrelated energy, in total and in the loudest unwanted
tone, at every oversampling setting, for a fixed set of test notes and modulation indices. The set
is fixed so that two tables compare line by line. Run it in a release build.",
    values: &[],
    switches: &[],
};

fn main() -> ExitCode {
    PROGRAM.run(run)
}

fn run(line: &CommandLine) -> Result<(), Failure> {
    line.at_most(0)?;
    print!("{}", table_as_text(&table()));
    println!();
    println!(
        "Window {WINDOW} samples at {RATE} samples per second; guard width {GUARD} measured \
         frequency either side of each of the note's multiples."
    );
    Ok(())
}
