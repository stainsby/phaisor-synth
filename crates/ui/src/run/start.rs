//! Starting the instrument: the command line, what is read before the window is shown, and what
//! is written as it closes.

use std::ffi::{OsStr, OsString};
use std::fmt::{self, Display};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use tauri::Manager as _;

use super::{Held, Setting};
use crate::{scaling, settings};

#[cfg(test)]
mod tests;

/// What `--help` prints: how the program is started, and the one option a player uses.
///
/// `--measure`, `--pressing` and `--drawn` are not in it. They are how a test drives the screen,
/// and a player has no use for them. The range is the one [`scaling`] accepts, so the two cannot
/// differ.
pub(super) fn usage() -> String {
    format!(
        "Usage: phaisor-synth [--scale <factor>]\n  --scale <factor>  Sets the window size, from {} \
         to {}. The factor is saved when the window closes and kept for later starts.\n",
        scaling::SMALLEST,
        scaling::LARGEST
    )
}

/// What the command line asks of the program.
#[derive(Debug)]
pub(super) enum Asked {
    /// The usage, and nothing opened: `--help` or `-h` was among the words.
    Help,
    /// The instrument, started as the options say.
    Play(CommandLine),
}

/// What the instrument was started with, read from its command line once, as it starts.
#[derive(Debug, Default)]
pub(super) struct CommandLine {
    /// The scaling factor given with `--scale`, or `None` where none was. A factor given and
    /// refused is the resting factor here, and the reason is in `refused`, so that the instrument
    /// opens at the size it says it opened at rather than at the one it remembered.
    pub(super) scale: Option<scaling::Scale>,
    /// Why a factor given was refused, where one was.
    pub(super) refused: Option<scaling::Refused>,
    /// Where to write what the screen drew, one row per thing measured, before closing:
    /// `--measure`.
    pub(super) measure: Option<PathBuf>,
    /// Where to report that the screen has been drawn: `--drawn`.
    ///
    /// It is how a program taking screenshots of the instrument knows when there is something to
    /// capture, rather than waiting a guessed time: a guess that suits a quiet machine captures an
    /// undrawn screen on a busy one.
    pub(super) drawn: Option<PathBuf>,
    /// What to press before measuring, as a comma-separated list of steps: `--pressing`.
    ///
    /// Most of what the screen promises is true as it opens, and `--measure` on its own reads that.
    /// Some of it is true only after an action, such as the question put before unsaved work is
    /// discarded, which nothing else checks. A run that can press reaches all of these, where a
    /// second option would measure one particular thing.
    ///
    /// Every step but one is something a player does: pressing a control by name, turning the
    /// wheel over a dial, scrolling or choosing in a list, connecting two operators, typing a value.
    /// So the states it reaches are the states a player reaches the same way; a hook that could do
    /// more would be a second way of driving the instrument. The exception is `narrow:<group>`,
    /// which takes a column away from a group for the one layout promise no state of the screen
    /// reaches; the page says why where it does it. The whole list is in `CAP.UI.RUN`.
    pub(super) pressing: Option<String>,
}

/// An option the program takes. Each takes one value, as the next word or after `=`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OptionName {
    /// `--scale <factor>`.
    Scale,
    /// `--measure <path>`.
    Measure,
    /// `--drawn <path>`.
    Drawn,
    /// `--pressing <steps>`.
    Pressing,
}

impl OptionName {
    /// Every option.
    const EVERY: [Self; 4] = [Self::Scale, Self::Measure, Self::Drawn, Self::Pressing];

    /// The option as it is typed.
    const fn typed(self) -> &'static str {
        match self {
            Self::Scale => "--scale",
            Self::Measure => "--measure",
            Self::Drawn => "--drawn",
            Self::Pressing => "--pressing",
        }
    }

    /// What it takes as its value, for a message about that value.
    const fn takes(self) -> &'static str {
        match self {
            Self::Scale => "a factor",
            Self::Measure | Self::Drawn => "a path",
            Self::Pressing => "a list of steps",
        }
    }

    /// The option a word names, with the value it carries after `=`, or `None` where the word is
    /// not one of these options.
    ///
    /// The word is compared as bytes, so a path after `=` that is not valid UTF-8 comes through
    /// intact.
    fn in_word(word: &OsStr) -> Option<(Self, Option<OsString>)> {
        Self::EVERY.into_iter().find_map(|option| {
            match word.as_bytes().strip_prefix(option.typed().as_bytes())? {
                [] => Some((option, None)),
                [b'=', value @ ..] => Some((option, Some(OsStr::from_bytes(value).to_owned()))),
                _ => None,
            }
        })
    }
}

/// Why a command line was refused before anything was opened.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Wrong {
    /// A word that looks like an option and is not one of this program's.
    Unknown(String),
    /// A word that is neither an option nor an option's value.
    Stray(String),
    /// A measuring option with nothing after it, or with another option where its value belongs.
    NoValue(OptionName),
    /// An option given twice, which leaves which of the two was meant to a guess.
    Repeated(OptionName),
    /// A value the page reads as text, the steps after `--pressing`, is not valid UTF-8.
    NotText(OptionName),
}

impl Wrong {
    /// What is wrong with a word that names no option.
    fn about(word: &OsStr) -> Self {
        let shown = word.to_string_lossy().into_owned();
        // A lone `-` is a word, not an option: by convention it names standard input.
        if word.len() > 1 && word.as_bytes().starts_with(b"-") {
            Self::Unknown(shown)
        } else {
            Self::Stray(shown)
        }
    }
}

impl Display for Wrong {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(word) => write!(out, "{word} is not an option of phaisor-synth."),
            Self::Stray(word) => {
                write!(
                    out,
                    "phaisor-synth takes options only, and \"{word}\" is not one."
                )
            }
            Self::NoValue(option) => {
                write!(out, "{} needs {} after it.", option.typed(), option.takes())
            }
            Self::Repeated(option) => write!(out, "{} is given more than once.", option.typed()),
            Self::NotText(option) => write!(
                out,
                "{} was given {} that is not valid UTF-8.",
                option.typed(),
                option.takes()
            ),
        }
    }
}

impl std::error::Error for Wrong {}

/// Whether a word asks for help.
fn is_help(word: &OsStr) -> bool {
    word == "--help" || word == "-h"
}

/// Whether a word is an option rather than a value.
///
/// A word after an option is taken as its value unless it is one of these. So `--measure --scale 2`
/// is refused rather than writing the measurements to a file called `--scale`, and `--scale -h`
/// still asks for help; but `--scale -1` is a negative factor, refused as one.
fn is_an_option(word: &OsStr) -> bool {
    word.as_bytes().starts_with(b"--") || is_help(word)
}

impl CommandLine {
    /// Read the command line's words, the program's name first, in one pass.
    ///
    /// implements: CAP.UI.RUN
    ///
    /// `--help` or `-h` anywhere wins over everything else, a refused word included: whoever asks
    /// for help after a mistake wants the help.
    ///
    /// # Errors
    ///
    /// The first [`Wrong`] word. A factor `--scale` will not open at is not one of them: the
    /// instrument opens at the resting factor and says why, in `refused`.
    pub(super) fn read(words: impl IntoIterator<Item = OsString>) -> Result<Asked, Wrong> {
        let mut line = Self::default();
        let mut wrong = None;
        let mut words = words.into_iter().skip(1).peekable();
        while let Some(word) = words.next() {
            if is_help(&word) {
                return Ok(Asked::Help);
            }
            let Some((option, attached)) = OptionName::in_word(&word) else {
                wrong.get_or_insert_with(|| Wrong::about(&word));
                continue;
            };
            let value = attached.or_else(|| words.next_if(|next| !is_an_option(next)));
            if let Err(why) = line.take(option, value) {
                wrong.get_or_insert(why);
            }
        }
        wrong.map_or(Ok(Asked::Play(line)), Err)
    }

    /// Take one option and the value it was given, if any.
    fn take(&mut self, option: OptionName, value: Option<OsString>) -> Result<(), Wrong> {
        let given = match option {
            OptionName::Scale => self.scale.is_some(),
            OptionName::Measure => self.measure.is_some(),
            OptionName::Drawn => self.drawn.is_some(),
            OptionName::Pressing => self.pressing.is_some(),
        };
        if given {
            return Err(Wrong::Repeated(option));
        }
        match option {
            OptionName::Scale => {
                // Refused as not a number where nothing follows, rather than ignored: a player who
                // typed the option meant to set something. A refused factor is said in the
                // settings menu and the instrument opens anyway, at the resting factor.
                let typed = value
                    .as_deref()
                    .map(OsStr::to_string_lossy)
                    .unwrap_or_default();
                match scaling::Scale::read(&typed) {
                    Ok(scale) => self.scale = Some(scale),
                    Err(why) => {
                        self.scale = Some(scaling::Scale::RESTING);
                        self.refused = Some(why);
                    }
                }
            }
            OptionName::Measure => self.measure = Some(measuring(option, value)?.into()),
            OptionName::Drawn => self.drawn = Some(measuring(option, value)?.into()),
            OptionName::Pressing => {
                let steps = measuring(option, value)?.into_string();
                self.pressing = Some(steps.map_err(|_| Wrong::NotText(option))?);
            }
        }
        Ok(())
    }

    /// What to tell the player about a factor `--scale` was given and refused, where one was: why,
    /// in the words of the option typed, and the factor the instrument opens at instead, since a
    /// message that says only what was wrong leaves the player unsure what they are looking at.
    pub(super) fn refusal(&self) -> Option<String> {
        use scaling::{LARGEST, RESTING, Refused, SMALLEST};
        self.refused.as_ref().map(|why| match why {
            Refused::NotANumber(given) => {
                format!("Invalid --scale value \"{given}\"; using {RESTING}.")
            }
            Refused::OutOfRange(_) => {
                format!("--scale must be {SMALLEST} to {LARGEST}; using {RESTING}.")
            }
        })
    }
}

/// The value a measuring option was given.
///
/// The measuring options are written by programs, not people, so a mistake in one is a fault in
/// the program that wrote it, and is refused before anything is opened rather than found later in
/// a file of the wrong name.
fn measuring(option: OptionName, value: Option<OsString>) -> Result<OsString, Wrong> {
    value
        .filter(|given| !given.as_bytes().starts_with(b"--"))
        .ok_or(Wrong::NoValue(option))
}

/// Title and size the window, and take up what the instrument was left set to: what happens once
/// the window exists and before it is shown.
///
/// The remembered settings are taken up here, not in the state's opening value. The opening value
/// is what every test starts from, and one that read the player's files would make every test
/// depend on their contents. This is the one place that is the running program and not a test.
pub(super) fn open(app: &tauri::App) {
    let line = app.state::<CommandLine>();
    // Reported on standard error, where the factor was typed: the status bar holds three readings
    // and nothing else.
    if let Some(why) = line.refusal() {
        eprintln!("{why}");
    }
    let window = app.get_webview_window("main");
    if let Some(window) = &window {
        // Titled so that the automated test can find the window it is meant to capture rather
        // than guessing at whatever is on the display.
        said_if_refused("titled", window.set_title("phaisor-synth"));
        said_if_refused("fixed in size", window.set_resizable(false));
    }
    let held = app.state::<Held>();
    if let Ok(mut state) = held.0.lock() {
        take_up_what_was_left(&mut state, &settings::default_folders());
        // A factor given on the command line overrides the remembered one, so it is applied after
        // the remembered settings are read: `take_up` writes every remembered setting, this one
        // included.
        if let Some(scale) = line.scale {
            state.scale = scale;
        }
    }
    // The window is a fixed size and only the scaling factor changes it: a resizable window around
    // fixed content only gains empty space.
    //
    // Sized last, from what the code above settled. Sized from the command line before the
    // remembered settings are read, an instrument left at half size would open in a full-size
    // window with a half-size screen inside it.
    if let Some(window) = &window
        && let Ok(state) = held.0.lock()
    {
        said_if_refused(
            "sized",
            window.set_size(tauri::LogicalSize::new(
                state.scale.window_width(),
                state.scale.window_height(),
            )),
        );
    }
}

/// Report on standard error a change the window refused as it opened. None of them is a reason not
/// to open: a window left untitled or at its default size still plays.
fn said_if_refused(change: &str, done: tauri::Result<()>) {
    if let Err(why) = done {
        eprintln!("The window could not be {change}: {why}");
    }
}

/// Make the patch directory ready and take up the settings the instrument was left with, from the
/// settings and patch files in `folders`.
///
/// A fault in either does not stop the instrument opening; it is reported on standard error. A
/// settings file that cannot be used is also kept in `settings_not_used`, for the settings menu to
/// say: the first line why, the next the file.
fn take_up_what_was_left(state: &mut Setting, folders: &settings::Folders) {
    // The patch directory is made ready before anything remembered is read: HOME written as
    // shipped, and loose patches moved into MY SOUNDS, which is where a patch remembered from
    // before banks is then looked for (`CAP.PATCH.HOME`, `CAP.PATCH.BANKS`).
    if let Err(why) = phaisor_patch::banks::prepare(&state.home) {
        eprintln!("{why}");
    }
    let (was, outcome) = settings::load_from(folders, &state.remembered());
    match outcome {
        settings::Outcome::NoFile => {}
        // Nothing of it is taken up, so the instrument opens as new.
        settings::Outcome::Unusable(why) => {
            let said = format!(
                "The settings file could not be used, because {why}.\n{}",
                settings::settings_file(&folders.settings).display()
            );
            eprintln!("{said}");
            state.settings_not_used = Some(said);
        }
        settings::Outcome::Read { lost } => {
            state.take_up(was);
            match lost {
                0 => {}
                1 => eprintln!("1 saved setting could not be read and was reset."),
                _ => eprintln!("{lost} saved settings could not be read and were reset."),
            }
        }
    }
}

/// Remember what the instrument was set to as its window closes.
///
/// Nothing here may stop the window closing: a failure is reported on standard error and the
/// instrument closes anyway.
pub(super) fn remember_on_closing(window: &tauri::Window, event: &tauri::WindowEvent) {
    if matches!(event, tauri::WindowEvent::CloseRequested { .. })
        && let Err(why) = remember(&window.state::<Held>(), &settings::default_folders())
    {
        eprintln!("what this instrument was set to could not be remembered: {why}");
    }
}

/// Write what the instrument is set to into the settings and patch files in `folders`.
///
/// It takes the setting rather than the window, so that the tests drive each way it can fail
/// without one.
///
/// # Errors
///
/// [`NotRemembered`], where the setting cannot be reached or the files cannot be written.
fn remember(held: &Held, folders: &settings::Folders) -> Result<(), NotRemembered> {
    // Only a command that panicked while holding the setting leaves it out of reach.
    let state = held.0.lock().map_err(|_| NotRemembered::Unreached)?;
    settings::save_in(&state.remembered(), folders).map_err(NotRemembered::NotSaved)
}

/// Why what the instrument was set to could not be remembered as its window closed.
#[derive(Debug)]
enum NotRemembered {
    /// The setting could not be reached: a command panicked while holding it.
    Unreached,
    /// The settings or a split's patch could not be written.
    NotSaved(settings::NotSaved),
}

impl Display for NotRemembered {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreached => out.write_str("it could not be reached after an internal error"),
            Self::NotSaved(why) => why.fmt(out),
        }
    }
}

/// The cause is in the words, so it is not given again as the source.
impl std::error::Error for NotRemembered {}
