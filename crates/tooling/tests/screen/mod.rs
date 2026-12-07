//! The built instrument run on a virtual display and asked what it drew, for the tests that read
//! the running screen.
//!
//! The instrument is started by `capture::instrument_command`, the one place its environment is
//! written. A measuring run starts it with `--measure <file>`: it carries out the presses it is
//! given with `--pressing`, writes every panel, group, tile, button and dial on the screen to the
//! file with where it ended up, and exits.

#![allow(
    dead_code,
    reason = "each test file that includes this module uses part of it"
)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

/// How long a run is given to open, draw, carry out its presses and write what it drew.
///
/// Generous, and chosen rather than measured. The interface takes about twelve seconds to open and
/// draw under software rendering on a virtual display; impatience costs a test that fails for no
/// reason, and waiting costs seconds in a test nobody runs in a loop. Running out of time fails the
/// test.
///
/// The page's own wait fits inside it: a step whose answers have not come within ten seconds stops
/// the run, so the page spends those ten seconds at most once, however many steps a run has
/// (`CAP.UI.RUN`).
pub const PATIENCE: Duration = Duration::from_mins(1);

/// How often a run is looked at while it is measuring.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// The release build of the interface, which these tests run but do not build.
///
/// Under the build directory these tests were compiled into, so that `CARGO_TARGET_DIR` and a
/// configured build directory are followed: Cargo gives integration tests that directory's `tmp`
/// as `CARGO_TARGET_TMPDIR`.
pub fn the_interface() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("release")
        .join("phaisor-ui")
}

/// The release build of the interface, or what to do where it is not built.
///
/// # Errors
///
/// Where it is not built, saying how to build it.
pub fn the_built_interface() -> Result<PathBuf, String> {
    let program = the_interface();
    if program.is_file() {
        Ok(program)
    } else {
        Err(format!(
            "{} is not built — run `cargo build --release -p phaisor-ui --bin phaisor-ui` first",
            program.display()
        ))
    }
}

/// [`Kind`], with the word the page writes for each kind, from one list so that the two cannot
/// disagree.
macro_rules! kinds {
    ($($kind:ident = $word:literal,)+) => {
        /// What kind of thing a row is: an element the page laid out, such as a panel, a tile or a
        /// dial, or a statement about the screen, such as a role, a question or a setting.
        ///
        /// What each kind's row holds is said where the page writes it, in
        /// `crates/ui/ui/js/driver/measure.js`, and for the rows the steps write, `wheeled`,
        /// `stepped`, `window`, `unanswered` and `failed`, in `crates/ui/ui/js/driver/steps.js`.
        /// Read once, when a row is read, so a test names a kind as a variant: a misspelt kind does
        /// not compile, and a row of a kind not listed here is refused as not a measurement.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Kind {
            $(
                #[doc = concat!("`", $word, "`.")]
                $kind,
            )+
        }

        impl Kind {
            /// The kind the page means by `word`, or `None` where it is no kind it writes.
            fn named(word: &str) -> Option<Self> {
                match word {
                    $($word => Some(Self::$kind),)+
                    _ => None,
                }
            }

            /// The word the page writes for this kind.
            pub fn word(self) -> &'static str {
                match self {
                    $(Self::$kind => $word,)+
                }
            }
        }
    };
}

kinds! {
    Asked = "asked",
    Button = "button",
    Chosen = "chosen",
    Colour = "colour",
    Dial = "dial",
    DropDown = "drop-down",
    Faded = "faded",
    Failed = "failed",
    Greyed = "greyed",
    Group = "group",
    Hover = "hover",
    Keys = "keys",
    Lands = "lands",
    List = "list",
    Lit = "lit",
    Named = "named",
    Panel = "panel",
    Patch = "patch",
    Reaches = "reaches",
    Reading = "reading",
    Revealed = "revealed",
    RightClick = "right-click",
    Role = "role",
    Said = "said",
    Selected = "selected",
    Setting = "setting",
    Slider = "slider",
    Stepped = "stepped",
    Theme = "theme",
    Tile = "tile",
    Typed = "typed",
    Unanswered = "unanswered",
    Wheeled = "wheeled",
    Window = "window",
    Wire = "wire",
    Wiring = "wiring",
}

impl std::fmt::Display for Kind {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.word())
    }
}

/// One element of the screen as the instrument reported it: one row of what `--measure` writes.
///
/// What each field holds depends on the kind of row; the module writing them says, in
/// `crates/ui/ui/js/driver/measure.js`, and the `wheeled` and `stepped` rows are written by the
/// steps that move the dials, in `crates/ui/ui/js/driver/steps.js`.
#[derive(Debug, Clone)]
pub struct Measured {
    /// What kind of thing this is.
    pub kind: Kind,
    /// Its name, unique within its kind.
    pub name: String,
    /// Its label, or what it says.
    pub label: String,
    /// What it is inside.
    pub within: String,
    /// Its left edge on the screen, in pixels.
    pub x: f64,
    /// Its top edge on the screen, in pixels.
    pub y: f64,
    /// Its width on the screen, in pixels.
    pub wide: f64,
    /// Its height on the screen, in pixels.
    pub high: f64,
    /// The width its text needs.
    pub text_wide: f64,
    /// The height its text needs.
    pub text_high: f64,
    /// The width its text was given, or the width of what can be seen of it.
    pub fits_wide: f64,
    /// The height its text was given, or the height of what can be seen of it.
    pub fits_high: f64,
}

impl Measured {
    /// Whether it was drawn at all. Everything inside the settings popup is reported with no size
    /// while the popup is closed; something not on screen is not on the grid either.
    pub fn drawn(&self) -> bool {
        self.wide > 0.0 || self.high > 0.0
    }
}

/// Runs the instrument once with `--measure <into>`, waits for it to write what it drew and exit,
/// and reads that back.
///
/// `starting` is the instrument's command, from `capture::instrument_command`, with whatever else
/// the run is given, such as `--scale` and `--pressing`.
///
/// # Errors
///
/// Where the instrument would not start, had not finished within `patience`, or wrote nothing
/// readable, or where its page stopped waiting for the instrument's answers or could not take a
/// step.
pub fn measure(
    mut starting: Command,
    into: &Path,
    patience: Duration,
) -> Result<Vec<Measured>, String> {
    let mut running = starting
        .arg("--measure")
        .arg(into)
        .spawn()
        .map_err(|why| format!("the instrument would not start: {why}"))?;

    // The instrument exits as soon as it has written, so waiting for it to exit is waiting for the
    // measurement.
    let gave_up = Instant::now() + patience;
    let ended = loop {
        match running.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(why) => return Err(format!("the instrument could not be watched: {why}")),
        }
        if Instant::now() > gave_up {
            let _ = running.kill();
            let _ = running.wait();
            return Err(format!(
                "the instrument had not written what it drew after {patience:?}"
            ));
        }
        std::thread::sleep(LOOK_EVERY);
    };
    read(into).map_err(|why| format!("{why}; the instrument ended with {ended}"))
}

/// Reads a measuring run's file back, or says what is wrong with it.
///
/// A run whose steps stopped short is not a reading: what it measured is not the state the steps
/// were meant to reach. The file records the step in an `unanswered` row where the page stopped
/// waiting for the instrument's answers, and in a `failed` row where the page could not take it: a
/// step no step is called, a control not on the screen, or a bank the instrument would not show.
///
/// Public for its test, `a_run_that_stopped_short_is_not_read`, which is in
/// `what_the_running_screen_shows/readings.rs` rather than here: four test programs include this
/// module, and a test here would run once in each.
pub fn read(from: &Path) -> Result<Vec<Measured>, String> {
    let text = std::fs::read_to_string(from)
        .map_err(|why| format!("nothing was written to {}: {why}", from.display()))?;
    let mut rows = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let unreadable = || {
            format!(
                "{} holds a line that is not a measurement: {line:?}",
                from.display()
            )
        };
        let field: Vec<&str> = line.split('\t').collect();
        let [kind, name, label, within, numbers @ ..] = field.as_slice() else {
            return Err(unreadable());
        };
        if numbers.len() != 8 {
            return Err(unreadable());
        }
        let Some(kind) = Kind::named(kind) else {
            return Err(format!(
                "{} holds a row of a kind no test knows, {kind:?}: {line:?}",
                from.display()
            ));
        };
        if kind == Kind::Unanswered {
            return Err(format!(
                "the page stopped waiting for the instrument's answers at {name}"
            ));
        }
        if kind == Kind::Failed {
            return Err(format!("the page could not take {name}"));
        }
        let number = |at: usize| numbers[at].parse::<f64>().map_err(|_| unreadable());
        rows.push(Measured {
            kind,
            name: (*name).to_owned(),
            label: (*label).to_owned(),
            within: (*within).to_owned(),
            x: number(0)?,
            y: number(1)?,
            wide: number(2)?,
            high: number(3)?,
            text_wide: number(4)?,
            text_high: number(5)?,
            fits_wide: number(6)?,
            fits_high: number(7)?,
        });
    }
    if rows.is_empty() {
        return Err(format!("{} holds no measurements", from.display()));
    }
    Ok(rows)
}
