//! The command lines of this crate's programs.
//!
//! Every program takes positional arguments and `--name=value` options, answers `--help` from its
//! one usage text, and refuses an option it does not take and a value that does not parse, naming
//! the option and the value. A mistyped value is never taken as the default. These programs are
//! measuring instruments, and one that measures note 60 when asked for a note it could not read
//! gives a wrong reading with nothing to show it.
//!
//! A positional argument is kept as the operating system gave it, so that a file path that is not
//! valid Unicode is still a path; it is read as text only where text is wanted, and refused, not
//! panicked on, where it is not. An option's value is text. A note and a voice number are read as
//! [`Note`] and [`crate::bank::Voice`], which hold only a value in range.
//!
//! A program's `main` is [`Program::run`], which turns the outcome into the exit status: 0 for
//! success and for `--help`, 1 when the work failed, 2 when the command line was wrong.
//!
//! Hand-written rather than adopted: what the programs need is this module, and an argument
//! library is an external component.

use std::error::Error as StdError;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::fs::{File, OpenOptions};
use std::io::{self, Write as _};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::str::FromStr;

use phaisor_engine::op::Key;

#[cfg(test)]
mod tests;

/// What a program accepts: its usage text, the options that take a value, and the switches,
/// which take none.
#[derive(Debug, Clone, Copy)]
pub struct Program {
    /// The usage text, printed for `--help` and after a command-line error.
    pub usage: &'static str,
    /// The options written `--name=value`, by name without the dashes.
    pub values: &'static [&'static str],
    /// The options written `--name` alone.
    pub switches: &'static [&'static str],
}

/// A failure of the work a program was asked to do, carrying its cause.
pub type Failure = Box<dyn StdError>;

impl Program {
    /// Reads the command line this process was started with, without the program's name.
    ///
    /// # Errors
    ///
    /// [`Error`] where the command line does not fit this program, or [`Error::Help`] where it
    /// asks for the usage.
    pub fn parse_env(&self) -> Result<CommandLine, Error> {
        self.parse(std::env::args_os().skip(1))
    }

    /// Reads a command line, without the program's name.
    ///
    /// Everything after a bare `--` is positional. `--help` or `-h` before it asks for the usage.
    ///
    /// # Errors
    ///
    /// [`Error`] where the command line does not fit this program, or [`Error::Help`] where it
    /// asks for the usage.
    pub fn parse<A: Into<OsString>>(
        &self,
        arguments: impl IntoIterator<Item = A>,
    ) -> Result<CommandLine, Error> {
        let mut line = CommandLine::default();
        let mut arguments = arguments.into_iter().map(Into::into);
        while let Some(argument) = arguments.next() {
            if argument == "--" {
                line.positionals.extend(arguments.by_ref());
                break;
            }
            if argument == "--help" || argument == "-h" {
                return Err(Error::Help);
            }
            let is_option = argument.as_encoded_bytes().starts_with(b"--");
            if !is_option {
                line.positionals.push(argument);
                continue;
            }
            let Some(option) = argument.to_str().and_then(|text| text.strip_prefix("--")) else {
                return Err(Error::NotText(argument.to_string_lossy().into_owned()));
            };
            let (name, value) = match option.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (option, None),
            };
            match (
                self.values.contains(&name),
                self.switches.contains(&name),
                value,
            ) {
                (true, _, None) => return Err(Error::NoValue(name.to_owned())),
                (_, true, Some(_)) => return Err(Error::SwitchWithValue(name.to_owned())),
                (false, false, _) => return Err(Error::Unknown(name.to_owned())),
                _ => {}
            }
            if line.options.iter().any(|(given, _)| given == name) {
                return Err(Error::Repeated(name.to_owned()));
            }
            line.options
                .push((name.to_owned(), value.map(str::to_owned)));
        }
        Ok(line)
    }

    /// Runs a program: reads its command line, does its work, and gives the exit status.
    ///
    /// `--help` prints the usage to standard output and succeeds. A command-line error, whether
    /// found in reading the line or returned by the work as an [`Error`], prints the error and the
    /// usage to standard error and gives status 2. Any other failure of the work prints it, with
    /// its chain of causes, to standard error and gives status 1.
    pub fn run(&self, work: impl FnOnce(&CommandLine) -> Result<(), Failure>) -> ExitCode {
        let outcome = self
            .parse_env()
            .map_err(Failure::from)
            .and_then(|line| work(&line));
        let Err(failure) = outcome else {
            return ExitCode::SUCCESS;
        };
        let name = program_name();
        match failure.downcast_ref::<Error>() {
            Some(Error::Help) => {
                println!("{}", self.usage);
                ExitCode::SUCCESS
            }
            Some(wrong) => {
                eprintln!("{name}: {wrong}\n\n{}", self.usage);
                ExitCode::from(2)
            }
            None => {
                eprintln!("{name}: {}", in_full(failure.as_ref()));
                ExitCode::FAILURE
            }
        }
    }
}

/// An error and each of its causes, in one line: `message: cause: cause of that`.
///
/// For a program that words an error into its own message, or a report, rather than returning it,
/// so that the causes behind it are not lost.
#[must_use]
pub fn in_full(error: &(dyn StdError + 'static)) -> String {
    let mut said = error.to_string();
    let mut cause = error.source();
    while let Some(why) = cause {
        said.push_str(": ");
        said.push_str(&why.to_string());
        cause = why.source();
    }
    said
}

/// Where a program's report goes: the file its `--out` option names, or standard output.
///
/// The file is opened, and made where it does not exist, before the work starts, so that a path
/// that cannot be written is refused before hours of measuring rather than after them. What it
/// holds is not changed until the report is written.
#[derive(Debug)]
pub enum ReportTo {
    /// Standard output.
    Standard,
    /// A file.
    File {
        /// The path it was named by.
        path: PathBuf,
        /// The file, open for writing.
        file: File,
    },
}

impl ReportTo {
    /// The file at `path`, open for writing, or standard output where there is none.
    ///
    /// # Errors
    ///
    /// [`Unwritable`], naming the path, where the file cannot be opened for writing.
    pub fn open(path: Option<&Path>) -> Result<Self, Unwritable> {
        let Some(path) = path else {
            return Ok(Self::Standard);
        };
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map(|file| Self::File {
                path: path.to_path_buf(),
                file,
            })
            .map_err(|why| Unwritable {
                path: Some(path.to_path_buf()),
                why,
                printed: false,
            })
    }

    /// Writes `report` to standard output, or in place of whatever the file held, saying on
    /// standard error where it went.
    ///
    /// # Errors
    ///
    /// [`Unwritable`], naming where, where the report cannot be written there: a file the disk
    /// refuses, or standard output closed, as when it is piped into a program that stops reading.
    /// A report the file cannot take is written to standard output instead, so that the work behind
    /// it is not lost.
    pub fn write(self, report: &str) -> Result<(), Unwritable> {
        self.write_else_to(report, &mut io::stdout())
    }

    /// [`ReportTo::write`], with `standard` as standard output.
    fn write_else_to(self, report: &str, standard: &mut impl io::Write) -> Result<(), Unwritable> {
        // Flushed, so that a failure is reported here rather than lost when the program exits.
        let mut to_standard = || {
            standard
                .write_all(report.as_bytes())
                .and_then(|()| standard.flush())
        };
        match self {
            Self::Standard => to_standard().map_err(|why| Unwritable {
                path: None,
                why,
                printed: false,
            }),
            Self::File { path, mut file } => {
                match file
                    .set_len(0)
                    .and_then(|()| file.write_all(report.as_bytes()))
                {
                    Ok(()) => {
                        eprintln!("written to {}", path.display());
                        Ok(())
                    }
                    Err(why) => Err(Unwritable {
                        path: Some(path),
                        why,
                        printed: to_standard().is_ok(),
                    }),
                }
            }
        }
    }
}

/// A report that cannot be written where it was asked to go.
#[derive(Debug)]
pub struct Unwritable {
    /// Where it was asked to go: a file, or `None` for standard output.
    pub path: Option<PathBuf>,
    /// Why it cannot be written there. It is this error's source.
    pub why: io::Error,
    /// Whether the report was written to standard output instead.
    pub printed: bool,
}

impl fmt::Display for Unwritable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.path {
            Some(path) => write!(out, "the report cannot be written to {}", path.display())?,
            None => out.write_str("the report cannot be written to standard output")?,
        }
        if self.printed {
            out.write_str(", so it is on standard output instead")?;
        }
        Ok(())
    }
}

impl StdError for Unwritable {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        Some(&self.why)
    }
}

/// The name this program was started under, for its messages.
fn program_name() -> String {
    std::env::args_os()
        .next()
        .as_deref()
        .map(std::path::Path::new)
        .and_then(std::path::Path::file_name)
        .map_or_else(
            || "this program".to_owned(),
            |name| name.to_string_lossy().into_owned(),
        )
}

/// A command line, read: its positional arguments in order, and the options given.
#[derive(Debug, Default, Clone)]
pub struct CommandLine {
    positionals: Vec<OsString>,
    options: Vec<(String, Option<String>)>,
}

impl CommandLine {
    /// The positional arguments, in the order given, as the operating system gave them.
    #[must_use]
    pub fn positionals(&self) -> &[OsString] {
        &self.positionals
    }

    /// The positional argument at `place`, counted from 0, which the usage calls `name`, as text.
    ///
    /// # Errors
    ///
    /// [`Error::Missing`] where fewer were given, and [`Error::BadArgument`] where it is not text.
    pub fn positional(&self, place: usize, name: &'static str) -> Result<&str, Error> {
        text_of(self.os_positional(place, name)?, name)
    }

    /// The positional argument at `place`, counted from 0, which the usage calls `name`, as a
    /// file path, whatever characters it holds.
    ///
    /// # Errors
    ///
    /// [`Error::Missing`] where fewer were given.
    pub fn path(&self, place: usize, name: &'static str) -> Result<&Path, Error> {
        self.os_positional(place, name).map(Path::new)
    }

    /// The positional argument at `place`, counted from 0, which the usage calls `name`, read as a
    /// `T`: a [`Note`], a [`crate::bank::Voice`], a number.
    ///
    /// # Errors
    ///
    /// [`Error::Missing`] where fewer were given, and [`Error::BadArgument`] where it does not read
    /// as a `T`, naming the argument, its value and why.
    pub fn positional_as<T>(&self, place: usize, name: &'static str) -> Result<T, Error>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        let text = self.positional(place, name)?;
        text.parse()
            .map_err(|why: T::Err| Error::bad_argument(name, text, why.to_string()))
    }

    /// The positional argument at `place`, as given.
    fn os_positional(&self, place: usize, name: &'static str) -> Result<&OsStr, Error> {
        self.positionals
            .get(place)
            .map(OsString::as_os_str)
            .ok_or(Error::Missing(name))
    }

    /// Refuses positional arguments beyond the first `count`.
    ///
    /// # Errors
    ///
    /// [`Error::Extra`], naming the first argument too many.
    pub fn at_most(&self, count: usize) -> Result<(), Error> {
        match self.positionals.get(count) {
            Some(extra) => Err(Error::Extra(extra.to_string_lossy().into_owned())),
            None => Ok(()),
        }
    }

    /// Whether the switch `--name` was given.
    #[must_use]
    pub fn switch(&self, name: &str) -> bool {
        self.options.iter().any(|(given, _)| given == name)
    }

    /// The value of `--name=value`, read as a `T`, or `None` where the option was not given.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] where the value does not read as a `T`, naming the option and the value.
    pub fn value<T>(&self, name: &str) -> Result<Option<T>, Error>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        self.text(name)
            .map(|text| {
                text.parse()
                    .map_err(|why: T::Err| Error::invalid(name, text, why.to_string()))
            })
            .transpose()
    }

    /// The value of `--name=value`, read as a `T`, or `default` where the option was not given.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] where the value does not read as a `T`, naming the option and the value.
    pub fn value_or<T>(&self, name: &str, default: T) -> Result<T, Error>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        Ok(self.value(name)?.unwrap_or(default))
    }

    /// The comma-separated values of `--name=a,b,c`, each read as a `T`, or `None` where the
    /// option was not given.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] where any item does not read as a `T`, or is empty, naming the option,
    /// the whole value and the item.
    pub fn list<T>(&self, name: &str) -> Result<Option<Vec<T>>, Error>
    where
        T: FromStr,
        T::Err: fmt::Display,
    {
        let Some(text) = self.text(name) else {
            return Ok(None);
        };
        text.split(',')
            .map(|item| {
                if item.is_empty() {
                    return Err(Error::invalid(name, text, "an item is empty".to_owned()));
                }
                item.parse()
                    .map_err(|why: T::Err| Error::invalid(name, text, format!("\"{item}\": {why}")))
            })
            .collect::<Result<Vec<T>, Error>>()
            .map(Some)
    }

    /// The value of `--name=value` as a file path, or `None` where the option was not given.
    #[must_use]
    pub fn path_value(&self, name: &str) -> Option<&Path> {
        self.text(name).map(Path::new)
    }

    /// The text of `--name=value`, where given.
    fn text(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(given, _)| given == name)
            .and_then(|(_, value)| value.as_deref())
    }
}

/// What a command line got wrong, or a request for the usage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `--help` or `-h`. Not a fault: the usage is printed and the program succeeds.
    Help,
    /// An option this program does not take, by name.
    Unknown(String),
    /// An option that takes a value, given without one.
    NoValue(String),
    /// A switch, given a value.
    SwitchWithValue(String),
    /// An option given more than once.
    Repeated(String),
    /// A positional argument the program needs, by the name its usage gives it.
    Missing(&'static str),
    /// A positional argument beyond those the program takes.
    Extra(String),
    /// An option that is not valid Unicode, as near as it can be shown. An option's name and
    /// value are text; only a positional argument may be any file path.
    NotText(String),
    /// A value that does not read as what its option needs.
    Invalid {
        /// The option, by name.
        option: String,
        /// The value as given.
        value: String,
        /// Why it was refused.
        why: String,
    },
    /// A positional argument that does not read as what it should be.
    BadArgument {
        /// The argument, by the name its usage gives it.
        name: &'static str,
        /// The argument as given.
        value: String,
        /// Why it was refused.
        why: String,
    },
}

impl Error {
    /// An option's value refused for a reason the program states, beyond whether it parses: a
    /// thread count of nought, a release after the end of the note.
    #[must_use]
    pub fn invalid(option: &str, value: &str, why: String) -> Self {
        Self::Invalid {
            option: option.to_owned(),
            value: value.to_owned(),
            why,
        }
    }

    /// A positional argument refused, such as a voice outside 1 to 32, named as its usage names
    /// it rather than as an option it is not.
    #[must_use]
    pub fn bad_argument(name: &'static str, value: &str, why: String) -> Self {
        Self::BadArgument {
            name,
            value: value.to_owned(),
            why,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Help => write!(out, "the usage was asked for"),
            Self::Unknown(name) => write!(out, "--{name} is not an option of this program"),
            Self::NoValue(name) => write!(out, "--{name} needs a value, as --{name}=<value>"),
            Self::SwitchWithValue(name) => write!(out, "--{name} takes no value"),
            Self::Repeated(name) => write!(out, "--{name} is given more than once"),
            Self::Missing(name) => write!(out, "the {name} is missing"),
            Self::Extra(argument) => write!(out, "\"{argument}\" is one argument too many"),
            Self::NotText(option) => write!(
                out,
                "\"{option}\" is not text; an option's value must be, and only a positional \
                 argument may be any file path"
            ),
            Self::Invalid { option, value, why } => write!(out, "--{option}={value}: {why}"),
            Self::BadArgument { name, value, why } => write!(out, "the {name} \"{value}\": {why}"),
        }
    }
}

impl StdError for Error {}

/// A positional argument, as text.
fn text_of<'a>(given: &'a OsStr, name: &'static str) -> Result<&'a str, Error> {
    given.to_str().ok_or_else(|| {
        Error::bad_argument(
            name,
            &given.to_string_lossy(),
            "it is not text, and this argument must be".to_owned(),
        )
    })
}

/// A MIDI note number, 0 to 127, as a program is given it: the command line's reading of a
/// [`Key`], which the measuring modules take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Note(Key);

impl Note {
    /// The key.
    #[must_use]
    pub const fn get(self) -> Key {
        self.0
    }
}

impl FromStr for Note {
    type Err = OutOfRange;

    fn from_str(text: &str) -> Result<Self, OutOfRange> {
        text.parse()
            .ok()
            .and_then(Key::new)
            .map(Self)
            .ok_or(OutOfRange("a note is a whole number, 0 to 127"))
    }
}

impl fmt::Display for Note {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.get().fmt(out)
    }
}

/// How many of something to do at once, 1 or more, as a program is given it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Count(NonZeroUsize);

impl Count {
    /// The count.
    #[must_use]
    pub const fn get(self) -> NonZeroUsize {
        self.0
    }
}

impl FromStr for Count {
    type Err = OutOfRange;

    fn from_str(text: &str) -> Result<Self, OutOfRange> {
        text.parse()
            .ok()
            .and_then(NonZeroUsize::new)
            .map(Self)
            .ok_or(OutOfRange("a count is a whole number, 1 or more"))
    }
}

/// Why a [`Note`] or [`Count`] was refused, in the words a command-line error gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfRange(&'static str);

impl fmt::Display for OutOfRange {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(self.0)
    }
}

impl StdError for OutOfRange {}
