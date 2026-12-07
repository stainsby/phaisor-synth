//! Tests of the command-line reader: what it takes, and that it refuses rather than defaults.

use std::path::Path;

use super::{CommandLine, Count, Error, Note, Program};
use crate::bank::Voice;

const PROGRAM: Program = Program {
    usage: "measure <bank> [--notes=36,60,84] [--held=1.0] [--quick]",
    values: &["notes", "held"],
    switches: &["quick"],
};

fn read(arguments: &[&str]) -> Result<CommandLine, Error> {
    PROGRAM.parse(arguments.iter().copied())
}

/// Positionals, options and switches are told apart, in any order.
#[test]
fn positionals_options_and_switches_are_told_apart() {
    let line = read(&["bank.syx", "--held=0.5", "--quick", "second"]).expect("it fits");
    assert_eq!(line.positionals(), ["bank.syx", "second"]);
    assert_eq!(line.positional(0, "bank"), Ok("bank.syx"));
    assert_eq!(line.path(0, "bank"), Ok(Path::new("bank.syx")));
    assert_eq!(line.value::<f64>("held"), Ok(Some(0.5)));
    assert_eq!(line.value::<f64>("notes"), Ok(None));
    assert_eq!(line.value_or("notes", 7_u8), Ok(7));
    assert!(line.switch("quick"));
    assert_eq!(line.at_most(1), Err(Error::Extra("second".to_owned())));
    assert_eq!(line.at_most(2), Ok(()));
}

/// A mistyped value is refused, naming the option and the value, never taken as the default.
#[test]
fn a_mistyped_value_is_refused_not_defaulted() {
    let line = read(&["--held=abc"]).expect("the option is known");
    match line.value_or("held", 1.0_f64) {
        Err(Error::Invalid { option, value, .. }) => {
            assert_eq!((option.as_str(), value.as_str()), ("held", "abc"));
        }
        other => panic!("--held=abc must be refused, and gave {other:?}"),
    }
}

/// One bad item in a list refuses the whole list, naming the item.
#[test]
fn one_bad_item_refuses_the_list() {
    let line = read(&["--notes=36,6O,84"]).expect("the option is known");
    match line.list::<u8>("notes") {
        Err(Error::Invalid { option, value, why }) => {
            assert_eq!((option.as_str(), value.as_str()), ("notes", "36,6O,84"));
            assert!(why.contains("6O"), "the reason names the item: {why}");
        }
        other => panic!("a note of 6O must be refused, and gave {other:?}"),
    }
    let empty = read(&["--notes=36,,84"]).expect("the option is known");
    assert!(matches!(
        empty.list::<u8>("notes"),
        Err(Error::Invalid { .. })
    ));
    let good = read(&["--notes=36,60,84"]).expect("the option is known");
    assert_eq!(good.list::<u8>("notes"), Ok(Some(vec![36, 60, 84])));
}

/// An option the program does not take is refused, as are a value without its option's `=`, a
/// switch given a value, and an option given twice.
#[test]
fn what_the_program_does_not_take_is_refused() {
    assert_eq!(
        read(&["--thread=4"]).err(),
        Some(Error::Unknown("thread".to_owned()))
    );
    assert_eq!(
        read(&["--held"]).err(),
        Some(Error::NoValue("held".to_owned()))
    );
    assert_eq!(
        read(&["--quick=yes"]).err(),
        Some(Error::SwitchWithValue("quick".to_owned()))
    );
    assert_eq!(
        read(&["--held=1", "--held=2"]).err(),
        Some(Error::Repeated("held".to_owned()))
    );
    let line = read(&[]).expect("nothing is a command line");
    assert_eq!(line.positional(0, "bank"), Err(Error::Missing("bank")));
}

/// A positional argument refused is named as the usage names it, not written as an option.
#[test]
fn a_bad_positional_is_named_as_an_argument() {
    let refused = Error::bad_argument("voice", "40", "a voice is 1 to 32".to_owned());
    assert_eq!(refused.to_string(), "the voice \"40\": a voice is 1 to 32");
    let option = Error::invalid("held", "abc", "invalid float literal".to_owned());
    assert_eq!(option.to_string(), "--held=abc: invalid float literal");
}

/// An error given in full carries each of its causes once, in order.
#[test]
fn an_error_in_full_carries_each_cause_once() {
    #[derive(Debug)]
    struct Outer(std::io::Error);
    impl std::fmt::Display for Outer {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(out, "bank.syx cannot be read")
        }
    }
    impl std::error::Error for Outer {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            Some(&self.0)
        }
    }
    let error = Outer(std::io::Error::other("permission denied"));
    assert_eq!(
        super::in_full(&error),
        "bank.syx cannot be read: permission denied"
    );
    assert_eq!(
        super::in_full(&Error::Missing("bank")),
        "the bank is missing"
    );
}

/// `--help` and `-h` ask for the usage; after a bare `--`, everything is positional.
#[test]
fn help_is_asked_for_and_a_double_dash_ends_the_options() {
    assert_eq!(read(&["bank", "--help"]).err(), Some(Error::Help));
    assert_eq!(read(&["-h"]).err(), Some(Error::Help));
    let line = read(&["--", "--help", "--held=x"]).expect("after -- nothing is an option");
    assert_eq!(line.positionals(), ["--help", "--held=x"]);
}

/// A note and a voice number are read only in range, and a positional read as one is refused
/// naming the argument, its value and the range.
#[test]
fn a_note_and_a_voice_are_read_only_in_range() {
    let number = |note: Note| note.get().get();
    assert_eq!("0".parse::<Note>().map(number), Ok(0));
    assert_eq!("127".parse::<Note>().map(number), Ok(127));
    assert!("128".parse::<Note>().is_err());
    assert!("-1".parse::<Note>().is_err());
    assert!("C4".parse::<Note>().is_err());
    assert_eq!("1".parse::<Voice>().map(Voice::get), Ok(1));
    assert_eq!("32".parse::<Voice>().map(Voice::get), Ok(32));
    assert!("0".parse::<Voice>().is_err());
    assert!("33".parse::<Voice>().is_err());

    let line = read(&["bank.syx", "33", "60"]).expect("it fits");
    assert_eq!(line.positional_as::<Note>(2, "note").map(number), Ok(60));
    assert_eq!(
        line.positional_as::<Voice>(1, "voice")
            .expect_err("voice 33 is refused")
            .to_string(),
        "the voice \"33\": a voice is a whole number, 1 to 32"
    );
    assert_eq!(
        line.positional_as::<Note>(3, "note"),
        Err(Error::Missing("note"))
    );
}

/// A count is read only as a whole number of 1 or more, and none is refused in words that say so
/// rather than in the standard library's.
#[test]
fn a_count_is_read_only_as_one_or_more() {
    assert_eq!("1".parse::<Count>().map(|count| count.get().get()), Ok(1));
    assert_eq!("8".parse::<Count>().map(|count| count.get().get()), Ok(8));
    assert!("-1".parse::<Count>().is_err());
    assert!("two".parse::<Count>().is_err());
    assert_eq!(
        "0".parse::<Count>()
            .expect_err("none is refused")
            .to_string(),
        "a count is a whole number, 1 or more"
    );
}

/// A file path that is not valid Unicode is still a path, and is refused, not panicked on, only
/// where text is wanted.
#[cfg(unix)]
#[test]
fn a_path_that_is_not_unicode_is_still_a_path() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let not_text = OsString::from_vec(b"bank-\xff.syx".to_vec());
    let line = PROGRAM
        .parse([not_text.clone(), OsString::from("60")])
        .expect("a positional may be any path");
    assert_eq!(line.path(0, "bank"), Ok(Path::new(&not_text)));
    assert!(matches!(
        line.positional(0, "bank"),
        Err(Error::BadArgument { name: "bank", .. })
    ));
    assert_eq!(
        line.positional_as::<Note>(1, "note")
            .map(|note| note.get().get()),
        Ok(60)
    );

    let option = OsString::from_vec(b"--held=\xff".to_vec());
    assert!(matches!(PROGRAM.parse([option]), Err(Error::NotText(_))));
}

/// A report whose file cannot be written goes to standard output instead, and the refusal says
/// so, naming the file; the file keeps what it held.
#[test]
fn a_report_that_cannot_be_written_to_its_file_is_not_lost() {
    let folder = phaisor_test_support::Scratch::new("report-to-unwritable");
    let path = folder.join("report.md");
    std::fs::write(&path, "an earlier report").expect("the file can be written");
    // Open for reading only, so that the report cannot be written through it.
    let file = std::fs::File::open(&path).expect("the file can be opened");
    let to = super::ReportTo::File {
        path: path.clone(),
        file,
    };

    let mut instead = Vec::new();
    let refused = to
        .write_else_to("the report", &mut instead)
        .expect_err("a file open for reading cannot take the report");
    assert_eq!(instead, b"the report", "the report goes to standard output");
    assert_eq!(
        refused.to_string(),
        format!(
            "the report cannot be written to {}, so it is on standard output instead",
            path.display()
        )
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("the file can be read"),
        "an earlier report",
        "the file keeps what it held"
    );
}

/// A report for standard output is written there; where standard output will not take it, as when
/// it is piped into a program that has stopped reading, the refusal says so and why, as it does for
/// a file, rather than the program ending in a panic with the report lost.
///
/// Standard output is line-buffered, so the last line of a report that does not end in a newline
/// is accepted into the buffer and fails only when the buffer is flushed: the failure is reported
/// there too, not lost when the program exits.
#[test]
fn a_report_standard_output_will_not_take_is_refused_with_why() {
    /// Standard output whose reader has gone.
    struct Closed;
    impl std::io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// Standard output that buffers what it is given, and whose reader has gone by the time the
    /// buffer is flushed.
    struct ClosedWhenFlushed;
    impl std::io::Write for ClosedWhenFlushed {
        fn write(&mut self, given: &[u8]) -> std::io::Result<usize> {
            Ok(given.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Err(std::io::ErrorKind::BrokenPipe.into())
        }
    }

    let mut taken = Vec::new();
    super::ReportTo::Standard
        .write_else_to("the report", &mut taken)
        .expect("standard output takes the report");
    assert_eq!(taken, b"the report", "the report goes to standard output");

    let closed: [(&mut dyn std::io::Write, &str); 2] = [
        (&mut Closed, "when written to"),
        (&mut ClosedWhenFlushed, "when flushed"),
    ];
    for (mut standard, when) in closed {
        let Err(refused) = super::ReportTo::Standard.write_else_to("the report", &mut standard)
        else {
            panic!("standard output closed {when} took the report");
        };
        assert_eq!(refused.why.kind(), std::io::ErrorKind::BrokenPipe, "{when}");
        assert_eq!(
            refused.to_string(),
            "the report cannot be written to standard output",
            "{when}"
        );
    }
}
