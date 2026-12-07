//! Screenshots of the running instrument on a virtual display, and the one way the instrument is
//! started there.
//!
//! Capability `CAP.TOOLING.DEMO.CAPTURE`.
//!
//! A screen that only a person can confirm has not been verified, so the interface must be
//! startable, drivable and capturable with nobody present. This module does that.
//!
//! Nothing is left running. The virtual display and the program are stopped whether the capture
//! succeeded or failed: they are held in a value whose `Drop` stops them, so every exit path stops
//! them, a panic included.
//!
//! It takes seconds, which decides where it may be used. Starting a display, starting the
//! interface and waiting for it to draw takes several seconds, so the test suite takes one
//! screenshot, in the screen tests. Nothing in the test suite judges a screenshot an earlier run
//! left on disk: screenshots are not kept with the source, so a fresh clone would not have it.
//! `CAP.TOOLING.DEMO.INSPECT` is the half that judges.
//!
//! # Requirements
//!
//! Linux, with these programs on the path: `Xvfb`, the X server's virtual framebuffer; `xdotool`,
//! which finds, moves, sizes and clicks windows; `import`, from `ImageMagick`, which takes the
//! screenshot; and `kill`, which stops a display cleanly. Whether a process this module started is
//! still running is read from `/proc`. Each is reported by name, as [`Error::Tool`], where it
//! cannot be run.

use std::fmt;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// The first display number requested for a virtual display.
///
/// Every display is requested from the X server, from this number upward, and the server decides.
/// A server asked for a display already held cannot take its socket and exits at once, so two runs
/// requesting at the same moment get different displays, and a run never shares one. Fixed display
/// numbers would let two concurrent runs capture and measure each other's windows.
///
/// `Xvfb -displayfd` alone, which searches for a free number itself, is not used. That search
/// starts at display 0, disables the lock file, and takes the first number whose abstract socket is
/// free, unlinking any socket file already at that number (`os/connection.c` and `os/utils.c` in
/// the X server, `Xtranssock.c` in its transport library). Inside a container an editor has
/// started, the user's own display is commonly display 0, passed in as a socket file with no
/// abstract socket and no lock file, so that search would take it from under them. 100 is above any
/// display a user's session takes.
const FIRST_DISPLAY: u32 = 100;

/// The number of display numbers tried before giving up. A chosen figure: each refusal costs a few
/// milliseconds, and a hundred concurrent runs is more than one machine runs at once.
const DISPLAYS_TRIED: u32 = 100;

/// Where an X server keeps the socket file of each display it holds.
///
/// The X server's own fixed path, compiled into it, and not the temporary directory: a temporary
/// directory moved elsewhere by `TMPDIR` still leaves the sockets here.
const SOCKETS: &str = "/tmp/.X11-unix";

/// How long a virtual display is given to report that it is listening. A chosen bound, not a wait:
/// the server reports it itself (`-displayfd`), which takes well under a second; this is only the
/// limit for a server that never does.
const DISPLAY_STARTS: Duration = Duration::from_secs(30);

/// How long a virtual display is given to stop when asked, before it is killed.
const DISPLAY_STOPS: Duration = Duration::from_secs(5);

/// The polling interval while waiting for the window to appear.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// The polling interval while waiting for the page to report that it has finished drawing.
const READ_EVERY: Duration = Duration::from_millis(100);

/// The polling interval while waiting for a clicked window to close.
const CLOSE_EVERY: Duration = Duration::from_millis(200);

/// Where the centre of the close button is, in pixels in from the window's right-hand edge and down
/// from its top: where the title bar the page draws itself puts it, at the scale the instrument
/// starts with.
const CLOSE_BUTTON: (u32, u32) = (22, 15);

/// Every process this module has started in this process, by process ID and program.
///
/// So that whether anything is left running is asked of the operating system, process by process,
/// rather than of this module's own bookkeeping, which could agree with itself.
static STARTED: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

/// Records a newly started process in [`STARTED`].
fn remember(child: &Child, program: &str) {
    if let Ok(mut started) = STARTED.lock() {
        started.push((child.id(), program.to_owned()));
    }
}

/// Why a capture, or starting the instrument on a virtual display, failed: the step, and its cause.
#[derive(Debug)]
pub enum Error {
    /// A program this module runs could not be started; usually it is not installed.
    Tool {
        /// Which: `Xvfb`, `xdotool`, `import` or `kill`.
        tool: &'static str,
        /// What the operating system said.
        source: io::Error,
    },
    /// Every display number tried already has a socket file.
    DisplaysTaken {
        /// The first number tried.
        first: u32,
        /// The last number tried.
        last: u32,
        /// The directory the socket files were looked for in.
        sockets: PathBuf,
    },
    /// A virtual display was started and had not said it was listening within the time allowed.
    DisplaySilent {
        /// The display number asked for.
        number: u32,
        /// How long it was given.
        within: Duration,
    },
    /// Every display number tried that had no socket file was refused: each was held, or `Xvfb`
    /// refused how it was started.
    DisplaysRefused {
        /// The first number tried.
        first: u32,
        /// The last number tried.
        last: u32,
    },
    /// The program to run on the display would not start.
    Program {
        /// The program.
        program: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// The program started and no window of the wanted title appeared within the time allowed.
    NoWindow {
        /// The title looked for.
        title: String,
        /// How long it was looked for.
        within: Duration,
    },
    /// `xdotool` ran and refused a command on the window.
    Refused {
        /// The command, as `xdotool` was given it.
        command: Vec<String>,
        /// What `xdotool` wrote on its standard error.
        said: String,
    },
    /// The page had not reported that it had drawn at its window's size within the time allowed.
    NotDrawn {
        /// How long it was given, from the window being sized.
        within: Duration,
        /// The window's width and height on the display, or `None` where the display gave none.
        size: Option<(u32, u32)>,
        /// The last thing the page reported.
        said: String,
    },
    /// The window is too narrow to hold its close button where the title bar puts it.
    NoCloseButton {
        /// The window's width on the display, in pixels.
        width: u32,
    },
    /// Whether the program had exited could not be read from the operating system.
    ExitUnknown {
        /// The program.
        program: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// The page stopped waiting for the instrument's answers.
    Unanswered {
        /// The step it stopped at, as the page names it.
        at: String,
    },
    /// The page could not take a step it was given to press.
    StepFailed {
        /// The step, and what the page could not find, as the page says them.
        at: String,
    },
    /// A file or directory this needs could not be made or found.
    Unwritable {
        /// Which.
        path: PathBuf,
        /// What the operating system said.
        source: io::Error,
    },
    /// `import` failed, or left an empty file.
    NothingCaptured {
        /// Where the screenshot was to go.
        to: PathBuf,
        /// What went wrong, in `import`'s words where it said anything.
        said: String,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tool { tool, source } => write!(out, "{tool} could not be run: {source}"),
            Self::DisplaysTaken {
                first,
                last,
                sockets,
            } => write!(
                out,
                "no virtual display: every display from :{first} to :{last} already has a socket \
                 file in {}",
                sockets.display()
            ),
            Self::DisplaySilent { number, within } => write!(
                out,
                "no virtual display: the one on :{number} had not said it was listening after \
                 {within:?}"
            ),
            Self::DisplaysRefused { first, last } => write!(
                out,
                "no virtual display: Xvfb stopped without listening on every display from \
                 :{first} to :{last} that had no socket file; each was held, or Xvfb refused how \
                 it was started"
            ),
            Self::Program { program, source } => {
                write!(out, "{} would not start: {source}", program.display())
            }
            Self::NoWindow { title, within } => write!(
                out,
                "no window named {title:?} appeared on the display within {within:?}"
            ),
            Self::Refused { command, said } => write!(out, "xdotool {command:?} failed: {said}"),
            Self::NotDrawn { within, size, said } => {
                write!(
                    out,
                    "the page had not said it had drawn at its window's size"
                )?;
                if let Some((wide, high)) = size {
                    write!(out, " of {wide} by {high}")?;
                }
                write!(
                    out,
                    " within {within:?} of the window being sized; it last said {said:?}"
                )
            }
            Self::NoCloseButton { width } => write!(
                out,
                "the window is {width} pixels wide, too narrow for its close button, which is {} \
                 pixels in from its right-hand edge",
                CLOSE_BUTTON.0
            ),
            Self::ExitUnknown { program, source } => write!(
                out,
                "whether {} had exited could not be read: {source}",
                program.display()
            ),
            Self::Unanswered { at } => write!(
                out,
                "the page stopped waiting for the instrument's answers at {at}"
            ),
            Self::StepFailed { at } => write!(out, "the page could not take {at}"),
            Self::Unwritable { path, source } => write!(out, "{}: {source}", path.display()),
            Self::NothingCaptured { to, said } => write!(
                out,
                "the window could not be photographed into {}: {said}",
                to.display()
            ),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Tool { source, .. }
            | Self::Program { source, .. }
            | Self::ExitUnknown { source, .. }
            | Self::Unwritable { source, .. } => Some(source),
            Self::DisplaysTaken { .. }
            | Self::DisplaySilent { .. }
            | Self::DisplaysRefused { .. }
            | Self::NoWindow { .. }
            | Self::Refused { .. }
            | Self::NotDrawn { .. }
            | Self::NoCloseButton { .. }
            | Self::Unanswered { .. }
            | Self::StepFailed { .. }
            | Self::NothingCaptured { .. } => None,
        }
    }
}

/// A virtual display owned by this run, stopped when this is dropped.
///
/// Holding it in a value whose `Drop` stops it is the whole mechanism: it stops the display on
/// every exit path, a panic included. It is stopped with `SIGTERM`, so that the server removes its
/// own socket, and killed only if it does not exit.
///
/// implements: CAP.TOOLING.DEMO.CAPTURE
#[derive(Debug)]
pub struct VirtualDisplay {
    server: Child,
    name: String,
}

impl VirtualDisplay {
    /// Requests a display from the X server, with a screen of `screen` (`"1400x940x24"`), and
    /// waits for it to report that it is listening.
    ///
    /// # Errors
    ///
    /// Where `Xvfb` cannot be run, or every number tried was taken or refused, or a server never
    /// reported that it was listening.
    pub fn start(screen: &str) -> Result<Self, Error> {
        Self::start_beside(screen, Path::new(SOCKETS))
    }

    /// [`Self::start`], with the X server's socket files looked for in `sockets`.
    ///
    /// A number whose socket file already exists is skipped. `-displayfd` disables the lock file,
    /// so a server asked for that number would remove the file and take the number from whoever
    /// holds it; only a held abstract socket would refuse it.
    fn start_beside(screen: &str, sockets: &Path) -> Result<Self, Error> {
        let last = FIRST_DISPLAY + DISPLAYS_TRIED - 1;
        let mut passed_over = 0;
        for number in FIRST_DISPLAY..=last {
            if sockets.join(format!("X{number}")).exists() {
                passed_over += 1;
                continue;
            }
            let mut server = Command::new("Xvfb")
                .arg(format!(":{number}"))
                // The server writes the display number here once it is listening, so nothing
                // waits a guessed time for it to be ready.
                .args(["-displayfd", "1", "-screen", "0", screen])
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|source| Error::Tool {
                    tool: "Xvfb",
                    source,
                })?;
            remember(&server, "Xvfb");
            let said = server
                .stdout
                .take()
                .and_then(|out| first_line_within(out, DISPLAY_STARTS));
            match said {
                Some(line) if line.trim() == number.to_string() => {
                    return Ok(Self {
                        server,
                        name: format!(":{number}"),
                    });
                }
                // It stopped without listening, which is what a server asked for a held display
                // does. The next number is tried.
                Some(_) => stop(&mut server),
                None => {
                    stop(&mut server);
                    return Err(Error::DisplaySilent {
                        number,
                        within: DISPLAY_STARTS,
                    });
                }
            }
        }
        if passed_over == DISPLAYS_TRIED {
            return Err(Error::DisplaysTaken {
                first: FIRST_DISPLAY,
                last,
                sockets: sockets.to_owned(),
            });
        }
        Err(Error::DisplaysRefused {
            first: FIRST_DISPLAY,
            last,
        })
    }

    /// The display's name, such as `:100`: the value of `DISPLAY` for a program drawing on it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for VirtualDisplay {
    fn drop(&mut self) {
        stop(&mut self.server);
    }
}

/// The first line a process writes, or `None` if it writes none within `within`.
///
/// An empty line where the process exited without writing one.
fn first_line_within(out: ChildStdout, within: Duration) -> Option<String> {
    let (tell, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = io::BufReader::new(out).read_line(&mut line);
        let _ = tell.send(line);
    });
    heard.recv_timeout(within).ok()
}

/// Asks a virtual display to stop, and kills it if it has not stopped within [`DISPLAY_STOPS`].
///
/// Asked with `kill -TERM`, because the standard library can only send `SIGKILL`, and a server
/// killed outright leaves its socket file behind. The process is not yet reaped when it is asked,
/// so its process ID cannot have been reused.
fn stop(server: &mut Child) {
    let asked = Command::new("kill")
        .args(["-TERM", &server.id().to_string()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if asked {
        let gave_up = Instant::now() + DISPLAY_STOPS;
        while Instant::now() < gave_up {
            if let Ok(Some(_)) = server.try_wait() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let _ = server.kill();
    let _ = server.wait();
}

/// The command that starts the instrument on a virtual display, with a home directory and a
/// settings directory of the run's own.
///
/// The one place the instrument's environment is written, for every screenshot taken here and for
/// every test that runs the instrument on a display. The caller adds the instrument's arguments.
///
/// - `DISPLAY` is the virtual display, and `GDK_BACKEND` is `x11`. `WAYLAND_DISPLAY` is cleared,
///   or the window attaches to the host's own Wayland session and draws nothing on the display.
/// - `WEBKIT_DISABLE_COMPOSITING_MODE` is set: the web view's compositing does not draw on a
///   virtual framebuffer with no graphics hardware.
/// - `MESA_SHADER_CACHE_DIR` is one directory in the temporary directory, shared by every run, so
///   that a run with a home of its own does not compile every shader afresh.
/// - `HOME` is `home`, and the XDG directories are cleared so that they follow it rather than the
///   host's own variables. The instrument writes HOME's patches and moves loose patches into
///   MY SOUNDS as it opens, and reads every patch saved under the home before its window responds,
///   so a run that kept the user's home would change the user's files and measure the user's
///   library rather than the instrument.
/// - `PHAISOR_SETTINGS_HOME` is `settings`. The instrument restores its last settings when it opens
///   and writes them when it closes, so a run that kept the user's would depend on, and overwrite,
///   whatever was last left on screen.
///
/// Its output goes nowhere: what a run reports, it writes to a file it is told of.
///
/// implements: CAP.TOOLING.DEMO.CAPTURE
/// uses: CAP.UI.RUN
#[must_use]
pub fn instrument_command(program: &Path, display: &str, home: &Path, settings: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .env_remove("WAYLAND_DISPLAY")
        .env("DISPLAY", display)
        .env("GDK_BACKEND", "x11")
        .env("WEBKIT_DISABLE_COMPOSITING_MODE", "1")
        .env("MESA_SHADER_CACHE_DIR", shared_shader_cache())
        .env("HOME", home)
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_STATE_HOME")
        .env("PHAISOR_SETTINGS_HOME", settings)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// A virtual display and a program running on it, both stopped when this is dropped.
///
/// Holding them in one value is the whole mechanism: there is nothing to remember to call. The
/// program is stopped first, in `drop`, and the display after it, as a field.
#[derive(Debug)]
struct Running {
    program: Child,
    /// The file in which the page reports that it has finished drawing, removed with the run.
    report: PathBuf,
    display: VirtualDisplay,
}

impl Drop for Running {
    fn drop(&mut self) {
        // Neither does anything to a program that has exited and been waited for.
        let _ = self.program.kill();
        let _ = self.program.wait();
        let _ = std::fs::remove_file(&self.report);
    }
}

/// A window that has drawn: its window ID, as `xdotool` takes it, and the width and height the page
/// reported drawing at, which are the window's on the display.
#[derive(Debug)]
struct Drawn {
    window: String,
    size: (u32, u32),
}

/// One state of the interface to capture: how to start it, and where the screenshot goes.
///
/// A state is reached by starting the instrument, not by driving it. A recorded screen position
/// for a control becomes wrong whenever the screen layout changes, and a step that clicks the wrong
/// place still produces a screenshot: the program does not fail, it captures a screen nobody drove.
/// The instrument reaches these states itself, from its command-line arguments: a scale factor,
/// and a list of controls to press before it settles.
#[derive(Debug, Clone)]
pub struct State {
    /// The command-line arguments to start the instrument with, such as `--scale 0.75` or
    /// `--pressing cog`.
    pub arguments: Vec<String>,
    /// The window's width and height, which the scale factor decides.
    pub size: (u32, u32),
    /// Where to write the screenshot.
    pub to: PathBuf,
}

/// Takes a screenshot of the interface in each of several states, starting it afresh for each.
///
/// One start per screenshot, deliberately. Starting once and driving the window from state to state
/// would be cheaper, and would need a screen position for everything it touches, which goes wrong
/// with nothing failing whenever the layout changes. This takes about two and a half seconds per
/// screenshot and needs no position at all, because the instrument puts itself into the state.
///
/// `home` is the home directory the instrument is run with; see [`instrument_command`] for why it
/// is never the caller's own.
///
/// implements: CAP.TOOLING.DEMO.CAPTURE
/// uses: CAP.UI.RUN
///
/// # Errors
///
/// If the display, the program, the window or the screenshot fails, for any state. Anything
/// already started is stopped before this returns, on every path.
pub fn photograph_each_state(
    program: &Path,
    title: &str,
    patience: Duration,
    home: &Path,
    states: &[State],
) -> Result<(), Error> {
    for state in states {
        let (running, drawn) = start_on_a_virtual_display(
            program,
            title,
            state.size,
            patience,
            home,
            &state.arguments,
        )?;
        if let Some(parent) = state.to.parent() {
            std::fs::create_dir_all(parent).map_err(|source| Error::Unwritable {
                path: parent.to_owned(),
                source,
            })?;
        }
        photograph(running.display.name(), &drawn.window, &state.to)?;
    }
    Ok(())
}

/// Starts the program on the virtual display, clicks its close button, and waits for it to exit
/// by itself. Returns whether it did.
///
/// This is not [`photograph_each_state`] with one more step. That function kills whatever it
/// started when it returns, which is right for taking screenshots and useless here: a program that
/// never noticed the click and a program that closed cleanly both end up stopped, and the caller
/// cannot tell them apart. This waits for the program to exit of its own accord and reports whether
/// it did, so the assertion is about the instrument's behaviour rather than this function's
/// cleanup.
///
/// `CAP.UI.RUN` guarantees that closing the window releases the audio output and the MIDI
/// keyboard. The close button is worth testing on its own account: without the Tauri capabilities
/// file, every call into the window is refused silently and the button does nothing.
///
/// The window is still killed if it does not exit, so nothing is left running either way.
///
/// `home` is the home directory the program is run with. The instrument reads every patch saved
/// under it before its window responds, so a run in a home holding many patches measures that
/// home rather than the instrument: the time the window takes to respond to a click grows with the
/// number of patches saved.
///
/// # Errors
///
/// If the virtual display or the program will not start, or the window never appears or draws; if
/// the window is too narrow to hold its close button; or if whether the program has exited cannot
/// be read.
pub fn close_the_window(
    program: &Path,
    title: &str,
    size: (u32, u32),
    patience: Duration,
    home: &Path,
) -> Result<bool, Error> {
    let (mut running, drawn) =
        start_on_a_virtual_display(program, title, size, patience, home, &[])?;

    // The close button sits at the right-hand end of the title bar the page draws itself. Its
    // position comes from the layout rather than from a screenshot, as everywhere else here, and is
    // measured from the width the window drew at rather than the width asked for. It is clicked
    // once the page has reported that it has drawn, so the button is there to be clicked.
    let (in_from_right, down) = CLOSE_BUTTON;
    let (width, _) = drawn.size;
    let across = width
        .checked_sub(in_from_right)
        .ok_or(Error::NoCloseButton { width })?;
    let display = running.display.name();
    run_tool(
        display,
        &["mousemove", &across.to_string(), &down.to_string()],
    )?;
    run_tool(display, &["click", "1"])?;

    let gave_up = Instant::now() + patience;
    loop {
        let exited = running
            .program
            .try_wait()
            .map_err(|source| Error::ExitUnknown {
                program: program.to_owned(),
                source,
            })?;
        if exited.is_some() {
            return Ok(true);
        }
        if Instant::now() >= gave_up {
            return Ok(false);
        }
        std::thread::sleep(CLOSE_EVERY);
    }
}

/// Where every run of the interface started by a test or a capture keeps the shaders the software
/// renderer compiles, shared between runs and between tests.
///
/// A run given a home of its own otherwise compiles every shader afresh into that home's cache,
/// which with software rendering costs about a second and a half of each run. Only the compiled
/// shaders are kept here, through Mesa's own setting for them, so what a run draws does not depend
/// on it; the rest of the cache still follows the run's own home.
fn shared_shader_cache() -> PathBuf {
    std::env::temp_dir().join("phaisor-screen-tests-shaders")
}

/// Starts the virtual display and the program on it, waits for the window to appear, sizes it,
/// and waits for it to have drawn.
///
/// Shared so that capturing a window and closing one use exactly the same start-up.
///
/// The program is started with `--drawn <path>`: the instrument writes there the size it has drawn
/// at, once every request it made has been answered, and again after each resize. It is captured
/// when it has drawn, within `patience` of being sized, rather than after fixed waits, which under
/// full processor load expire before the page has drawn and make the screenshot test fail with
/// nothing wrong.
///
/// The instrument's settings are kept in a directory inside `home`, emptied before every run, so
/// that one run's closing does not change what the next one opens with. A screenshot that depended
/// on the previous run would be worse than none.
fn start_on_a_virtual_display(
    program: &Path,
    title: &str,
    (width, height): (u32, u32),
    patience: Duration,
    home: &Path,
    arguments: &[String],
) -> Result<(Running, Drawn), Error> {
    let screen = |length: u32| length.saturating_add(120);
    let display = VirtualDisplay::start(&format!("{}x{}x24", screen(width), screen(height)))?;
    // Named for this process and this display, so that two concurrent runs never read each
    // other's.
    let report = std::env::temp_dir().join(format!(
        "phaisor-drawn-{}-{}",
        std::process::id(),
        display.name().trim_start_matches(':')
    ));
    let _ = std::fs::remove_file(&report);

    let settings = home.join("phaisor-photograph-settings");
    let _ = std::fs::remove_dir_all(&settings);
    // Where the program will not start, the display is stopped as this returns, being dropped.
    let started = instrument_command(program, display.name(), home, &settings)
        .args(arguments)
        .arg("--drawn")
        .arg(&report)
        .spawn()
        .map_err(|source| Error::Program {
            program: program.to_owned(),
            source,
        })?;
    remember(&started, &program.to_string_lossy());
    let running = Running {
        program: started,
        report,
        display,
    };
    let display = running.display.name();

    let window = wait_for_window(display, title, patience)?;
    run_tool(display, &["windowmove", &window, "0", "0"])?;
    run_tool(
        display,
        &[
            "windowsize",
            &window,
            &width.to_string(),
            &height.to_string(),
        ],
    )?;
    let size = wait_until_drawn(display, &window, &running.report, patience)?;
    Ok((running, Drawn { window, size }))
}

/// Waits until the page reports that it has finished drawing at its window's current size, and
/// returns that size.
///
/// At the window's actual size, read from the display, not the size requested, so a window that
/// kept its own size is captured once it has drawn at that size, and one that took the new size is
/// captured once the page has redrawn at it.
fn wait_until_drawn(
    display: &str,
    window: &str,
    report: &Path,
    patience: Duration,
) -> Result<(u32, u32), Error> {
    let gave_up = Instant::now() + patience;
    loop {
        let said = std::fs::read_to_string(report).unwrap_or_default();
        let said = said.trim();
        if let Some(at) = said.strip_prefix("unanswered ") {
            return Err(Error::Unanswered { at: at.to_owned() });
        }
        if let Some(at) = said.strip_prefix("failed ") {
            return Err(Error::StepFailed { at: at.to_owned() });
        }
        if let Some(reported) = size_reported(said)
            && size_of(display, window)? == Some(reported)
        {
            return Ok(reported);
        }
        if Instant::now() > gave_up {
            return Err(Error::NotDrawn {
                within: patience,
                size: size_of(display, window)?,
                said: said.to_owned(),
            });
        }
        std::thread::sleep(READ_EVERY);
    }
}

/// The width and height in the page's report that it has drawn, `1288 828`, or `None` where the
/// report is anything else.
fn size_reported(said: &str) -> Option<(u32, u32)> {
    let (wide, high) = said.split_once(' ')?;
    Some((wide.parse().ok()?, high.parse().ok()?))
}

/// A window's width and height on the display, or `None` where `xdotool` gave no size.
///
/// # Errors
///
/// Where `xdotool` cannot be run.
fn size_of(display: &str, window: &str) -> Result<Option<(u32, u32)>, Error> {
    let found = xdotool(display, &["getwindowgeometry", "--shell", window])?;
    Ok(size_in_geometry(&String::from_utf8_lossy(&found.stdout)))
}

/// The width and height in what `xdotool getwindowgeometry --shell` writes, from its `WIDTH=` and
/// `HEIGHT=` lines, or `None` where either is missing or not a whole number.
fn size_in_geometry(shell: &str) -> Option<(u32, u32)> {
    let value = |name: &str| -> Option<u32> {
        shell
            .lines()
            .find_map(|line| line.strip_prefix(name))?
            .trim()
            .parse()
            .ok()
    };
    Some((value("WIDTH=")?, value("HEIGHT=")?))
}

/// Polls for the window until it appears or `patience` expires.
fn wait_for_window(display: &str, title: &str, patience: Duration) -> Result<String, Error> {
    let gave_up = Instant::now() + patience;
    loop {
        if let Some(window) = find_window(display, title)? {
            return Ok(window);
        }
        if Instant::now() >= gave_up {
            return Err(Error::NoWindow {
                title: title.to_owned(),
                within: patience,
            });
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

/// The window ID of the window with this name, as `xdotool` takes it, or `None` where there is no
/// such window yet.
fn find_window(display: &str, title: &str) -> Result<Option<String>, Error> {
    let found = xdotool(display, &["search", "--name", title])?;
    Ok(String::from_utf8_lossy(&found.stdout)
        .lines()
        .next_back()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(ToOwned::to_owned))
}

/// Runs one `xdotool` command against the virtual display, which must succeed.
fn run_tool(display: &str, arguments: &[&str]) -> Result<(), Error> {
    let done = xdotool(display, arguments)?;
    if done.status.success() {
        Ok(())
    } else {
        Err(Error::Refused {
            command: arguments.iter().map(|&word| word.to_owned()).collect(),
            said: String::from_utf8_lossy(&done.stderr).trim().to_owned(),
        })
    }
}

/// Runs `xdotool` against the virtual display and returns what it did, whatever its exit status.
fn xdotool(display: &str, arguments: &[&str]) -> Result<std::process::Output, Error> {
    Command::new("xdotool")
        .env("DISPLAY", display)
        .args(arguments)
        .output()
        .map_err(|source| Error::Tool {
            tool: "xdotool",
            source,
        })
}

/// Captures one window to a file.
///
/// A capture that produced no file is a failure, never an empty image, so the file's existence is
/// checked afterwards rather than the command's exit status being taken as the answer.
fn photograph(display: &str, window: &str, to: &Path) -> Result<(), Error> {
    let done = Command::new("import")
        .env("DISPLAY", display)
        .args(["-window", window])
        .arg(to)
        .output()
        .map_err(|source| Error::Tool {
            tool: "import",
            source,
        })?;
    if !done.status.success() {
        return Err(Error::NothingCaptured {
            to: to.to_owned(),
            said: String::from_utf8_lossy(&done.stderr).trim().to_owned(),
        });
    }
    match std::fs::metadata(to) {
        Ok(about) if about.len() > 0 => Ok(()),
        Ok(_) => Err(Error::NothingCaptured {
            to: to.to_owned(),
            said: "import wrote an empty file".to_owned(),
        }),
        Err(source) => Err(Error::Unwritable {
            path: to.to_owned(),
            source,
        }),
    }
}

/// Whether anything this module started in this process, a virtual display or a program on one,
/// is still running.
///
/// For the test that asserts nothing is left behind. Each process is checked by its process ID,
/// through `/proc`, and counts as running while that ID still names the program it was started
/// as.
///
/// # Errors
///
/// If the record of what was started cannot be read.
pub fn anything_still_running() -> io::Result<bool> {
    let started = STARTED
        .lock()
        .map_err(|_| io::Error::other("the record of what was started was left half written"))?;
    Ok(started.iter().any(|(id, program)| {
        std::fs::read(format!("/proc/{id}/cmdline"))
            .is_ok_and(|line| line.split(|byte| *byte == 0).next() == Some(program.as_bytes()))
    }))
}
