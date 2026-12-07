//! Imports DX7 voice banks as patches this instrument can play.
//!
//! ```text
//! import-bank <source>... [--into <directory>] [--voice <1-32>] [--replace]
//! import-bank --help
//! ```
//!
//! A source is a bank file, or a directory, searched to its full depth for banks. Any number of
//! sources may be given, so a shell expanding `*.syx` imports every bank it names. With no
//! `--into`, patches are written into the bank MY SOUNDS in the instrument's patch directory; HOME
//! is refused as a destination. A slot holding only a placeholder name is skipped and counted. With
//! no `--voice`, all thirty-two voices of each bank are imported. An existing patch is never
//! overwritten without `--replace`.
//!
//! This is the argument parsing and the report, and nothing else. Importing is `CAP.PATCH.ADOPT`
//! in `crate::importing`, and finding which files the sources refer to is `CAP.PATCH.GATHER` in
//! `crate::gathering`; both live there so that they can be tested without running a program.
//!
//! implements: CAP.PATCH.ADOPT

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use phaisor_patch::banks::MY_SOUNDS;
use phaisor_patch::dx7::VOICES;
use phaisor_patch::importing::{
    Counts, Existing, FromBank, Import, Outcome, Refusal, affected_in_words, banks, shared_across,
    shared_across_banks,
};
use phaisor_patch::{default_patch_directory, in_a_list};

fn main() -> ExitCode {
    // Parsed left to right in one pass, so that a value belongs to the flag before it. An unknown
    // flag is refused rather than ignored: a misspelled --replace that silently did nothing would
    // be found only by losing work.
    let mut existing = Existing::Kept;
    let mut into: Option<PathBuf> = None;
    let mut only: Option<usize> = None;
    let mut sources: Vec<PathBuf> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" | "-h" => {
                println!("{}", usage());
                return ExitCode::SUCCESS;
            }
            "--replace" => existing = Existing::Replaced,
            "--into" => {
                let Some(where_to) = args.next() else {
                    eprintln!("--into needs a directory after it");
                    return ExitCode::from(2);
                };
                into = Some(PathBuf::from(where_to));
            }
            "--voice" => {
                let Some(voice) = args
                    .next()
                    .and_then(|text| text.parse().ok())
                    .filter(|voice| (1..=VOICES).contains(voice))
                else {
                    eprintln!("--voice needs a whole number from 1 to {VOICES} after it");
                    return ExitCode::from(2);
                };
                only = Some(voice);
            }
            unknown if unknown.starts_with("--") => {
                eprintln!("unknown option: {unknown}");
                return ExitCode::from(2);
            }
            _ => sources.push(PathBuf::from(arg)),
        }
    }
    let into = into.unwrap_or_else(|| default_patch_directory().join(MY_SOUNDS));

    if sources.is_empty() {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    }

    // Every named file is checked before anything is written, so that a mistyped fourth name
    // cannot leave the first three imported.
    let import = match banks(&sources, &into, only, existing) {
        Ok(import) => import,
        Err(nothing) => {
            for (file, why) in &nothing.refused {
                eprintln!("{}: {why}", file.display());
            }
            eprintln!(
                "\nNothing was written. The destination, and every file named on the command \
                 line, is checked before any patch is written; a named file is taken as a bank, \
                 so one that is not stops the whole import."
            );
            return ExitCode::FAILURE;
        }
    };

    match import.banks.as_slice() {
        [] => {
            // On standard error, as every run that writes nothing reports.
            eprintln!("No bank was found, so nothing was written.");
            eprint!("{}", passed_over(&import));
            return ExitCode::FAILURE;
        }
        [bank] => one_bank(bank, &into, &import),
        _ => many_banks(&import, &into),
    }

    if import.counts().written > 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// What the program does and how it is called, for `--help` and for a call with no sources.
fn usage() -> String {
    format!(
        "Usage: import-bank <source>... [--into <directory>] [--voice <1-32>] [--replace]\n\
         \n\
         Imports DX7 32-voice banks (.syx) into a phaisor-synth bank.\n\
         \n\
         A source is a bank file, or a directory. A directory is searched all the way down\n\
         for files ending in .syx, so a whole collection can be given at once. Any number of\n\
         sources may be named together.\n\
         \n\
         --into      the bank directory to write them into. Without it, {}\n\
         --voice     import only voice N (1 to 32) of each bank\n\
         --replace   overwrite a patch of the same name (default: keep both)\n\
         --help      show this and stop",
        default_patch_directory().join(MY_SOUNDS).display()
    )
}

/// Reports what happened to one bank, voice by voice.
///
/// Every voice is named, with how many of its parameters were approximated.
fn one_bank(bank: &FromBank, into: &Path, import: &Import) {
    let outcomes = &bank.outcomes;
    // Taken from the library rather than counted here, so that the number the report prints and
    // the number the tests check are one expression.
    let Counts {
        written,
        skipped,
        repeated,
        refused,
    } = Counts::of(outcomes);

    println!(
        "{written} of {} patches from {}",
        outcomes.len(),
        bank.source.display()
    );
    println!("written to {}", into.display());
    if skipped > 0 {
        println!("{skipped} empty slots skipped: their names were empty or only hyphens");
    }
    if repeated > 0 {
        println!("{repeated} duplicates skipped");
    }
    println!();
    println!("| Voice | Name in the instrument | Approximated |");
    println!("|---|---|---|");
    for (voice, outcome) in outcomes {
        if let Outcome::Written { stem, lost, .. } = outcome {
            println!("| {voice} | {stem} | {} |", lost.len());
        }
    }

    // Named, not only counted, and grouped rather than repeated. `ST.PATCH.02` asks the instrument
    // to name every parameter of a voice it could not honour and to say plainly which they are.
    //
    // Grouped by item rather than listed per voice, because the same few items recur across a
    // whole bank, and a list per voice is thirty-two copies of the same sentences. Each item is
    // written once, in full, with every voice it affects beside it, so a person can look up either
    // the item or their own patch.
    let by_item = shared_across(outcomes);
    if by_item.is_empty() {
        println!();
        println!(
            "**Nothing was lost.** Every parameter every patch in this bank uses is reproduced."
        );
    } else {
        println!();
        println!("## What could not be honoured, and which patches it affects\n");
        for item in &by_item {
            let which = affected_in_words(&item.sounds, written);
            println!("- **Approximated** — {}. Affects {which}.", item.what);
        }
    }

    if refused > 0 {
        println!();
        println!("## {refused} not imported\n");
        for (voice, outcome) in outcomes {
            if let Outcome::Refused(why) = outcome {
                println!("- **Voice {voice}:** {why}");
            }
        }
    }

    print!("{}", passed_over(import));
    closing_notes();
}

/// Reports what happened across an import of many banks.
///
/// The detail is per bank rather than per patch, which narrows what the person is told. A tree of
/// several hundred banks holds tens of thousands of voices, and a table with a row for each is not
/// readable. Every item that could not be honoured still appears, once, with how many patches carry
/// it and which banks they are in; the voice-by-voice answer for one bank is had by importing that
/// bank on its own, which the closing note says.
fn many_banks(import: &Import, into: &Path) {
    let written = import.counts().written;
    let asked: usize = import.banks.iter().map(|bank| bank.outcomes.len()).sum();

    println!(
        "{written} of {asked} patches from {} banks",
        import.banks.len()
    );
    println!("written to {}", into.display());
    println!();
    println!("| Bank | Written | Empty slots skipped | Repeats skipped | Not imported |");
    println!("|---|---|---|---|---|");
    for bank in &import.banks {
        let Counts {
            written,
            skipped,
            repeated,
            refused,
        } = Counts::of(&bank.outcomes);
        println!(
            "| {} | {written} | {skipped} | {repeated} | {refused} |",
            bank.source.display(),
        );
    }

    let by_item = shared_across_banks(import);
    if by_item.is_empty() {
        println!();
        println!("**Nothing was lost.** Every parameter every imported patch uses is reproduced.");
    } else {
        println!();
        println!("## What could not be honoured, and where\n");
        for item in &by_item {
            println!(
                "- **Approximated** — {}. Affects {} patch{} in {}.",
                item.what,
                item.sounds,
                if item.sounds == 1 { "" } else { "es" },
                in_words(&item.banks),
            );
        }
    }

    let refusals: Vec<(&FromBank, usize, &Refusal)> = import
        .banks
        .iter()
        .flat_map(|bank| {
            bank.outcomes
                .iter()
                .filter_map(move |(voice, outcome)| match outcome {
                    Outcome::Refused(why) => Some((bank, *voice, why)),
                    Outcome::Written { .. } | Outcome::Skipped | Outcome::Repeated { .. } => None,
                })
        })
        .collect();
    if !refusals.is_empty() {
        println!();
        println!("## {} not imported\n", refusals.len());
        for (bank, voice, why) in refusals {
            println!("- **{} voice {voice}:** {why}", bank.name());
        }
    }

    print!("{}", passed_over(import));

    println!();
    println!(
        "**To see which patches in one bank lost what, import that bank on its own**, which \
         reports every voice by name. It is not printed here because a report naming every voice \
         of {} banks is too long to read.",
        import.banks.len()
    );
    closing_notes();
}

/// Everything the import passed over, so that an absence can be told from an oversight; empty where
/// nothing was. Returned rather than printed, so that a run that wrote nothing can put it on
/// standard error.
fn passed_over(import: &Import) -> String {
    if import.passed_over.is_empty() {
        return String::new();
    }
    let mut said = format!("\n## {} passed over\n\n", import.passed_over.len());
    said.extend(
        import
            .passed_over
            .iter()
            .map(|(path, why)| format!("- **{}** — {why}\n", path.display())),
    );
    said
}

/// The two notes that close every report, whether it covered one bank or many.
fn closing_notes() {
    println!();
    println!(
        "**Approximated** means a parameter is reproduced but not exactly; it does not stop a \
         patch playing. Every DX7 parameter is reproduced, so none is ignored. The catalogue of \
         every DX7 parameter and how this instrument handles it is \
         `docs/reference/dx7-parameter-coverage.md`."
    );
    println!();
    println!(
        "**These are copies.** Improving the importer later does not change them. Importing the \
         same bank again writes no patch that is already there; --replace overwrites them."
    );
}

/// A list of names as a person would write it: "one, two and three", or a count once it is long.
///
/// The cut-off is where a list stops being readable. Six bank names read as a list; four hundred
/// read as noise, and the count is what a person wants from that many. The first three are still
/// named, so the answer is never only a number.
fn in_words(names: &[String]) -> String {
    match names.len() {
        0 => "no banks".to_owned(),
        1..=6 => in_a_list(names),
        _ => format!(
            "{} banks, among them {}",
            names.len(),
            in_a_list(&names[..3])
        ),
    }
}
