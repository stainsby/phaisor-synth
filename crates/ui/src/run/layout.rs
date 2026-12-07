//! The scaling factor the screen is drawn at, and the hooks by which a test that drives the
//! running program learns that the screen has been drawn and where every control is.
//! `CAP.UI.LAYOUT` and `CAP.UI.RUN`.
//!
//! The hooks are in the program the player runs, not in a separate build, because the screen
//! tests drive the shipped program. A player never sees them: `--help` does not list them, and
//! without their options they do nothing.

use std::fmt::Write as _;
use std::path::PathBuf;

use tauri::State;

use super::Held;
use super::said::Refusal;
use super::start::CommandLine;
use crate::scaling;

/// What the page is told about the grid it draws on.
#[derive(Debug, Clone, serde::Serialize)]
pub(super) struct ScalingView {
    /// The multiplier for every size on the screen.
    pub(super) factor: f64,
    /// One tile, in pixels, before the factor.
    pub(super) tile: f64,
    /// The padding inside a tile, in pixels, before the factor.
    pub(super) padding: f64,
    /// Whether this run was started to measure what it draws rather than to be played.
    ///
    /// The page asks once, at the start, so that a measuring run measures the screen once it has
    /// finished drawing rather than part way through.
    pub(super) measuring: bool,
    /// Whether this run was asked to report when it has finished drawing. See
    /// [`CommandLine::drawn`].
    pub(super) reporting: bool,
    /// What to press before measuring, comma-separated, or empty. See
    /// [`CommandLine::pressing`].
    pub(super) pressing: String,
    /// What to tell the player where a factor was given and refused, or `None`.
    pub(super) trouble: Option<String>,
}

/// One element, as the page found it after laying out the screen.
///
/// Pixels as the page reports them, which are the pixels the window is sized in. Nothing is
/// converted on either side.
#[derive(Debug, Clone, serde::Deserialize)]
pub(super) struct Measurement {
    /// What kind of element it is, such as a panel, group, tile, dial or button; `CAP.UI.RUN`
    /// lists every kind.
    pub(super) kind: String,
    /// Its full name: its group, its position in that group, and its own label.
    pub(super) name: String,
    /// Its own label, without its position. Empty where it has none.
    pub(super) label: String,
    /// What contains it. A tile names its group; a control names its tile; a group names its
    /// panel.
    pub(super) within: String,
    /// Its left edge, from the left of the window.
    pub(super) x: f64,
    /// Its top edge, from the top of the window.
    pub(super) y: f64,
    /// Its width.
    pub(super) wide: f64,
    /// Its height.
    pub(super) high: f64,
    /// The width of its contents.
    ///
    /// Compared against [`Measurement::fits_wide`], never against [`Measurement::wide`]. The two
    /// measure different things: the width above is what is drawn on screen, after any shrinking a
    /// button does to make its own gap, and this pair is the space the contents were laid out in
    /// before that. Comparing across the two makes every button's text appear to overflow it.
    pub(super) text_wide: f64,
    /// The height of its contents. See [`Measurement::text_wide`].
    pub(super) text_high: f64,
    /// The width available inside it for those contents.
    pub(super) fits_wide: f64,
    /// The height available inside it. See [`Measurement::fits_wide`].
    pub(super) fits_high: f64,
}

/// The scaling factor the screen is drawn at, and anything the player needs told about it.
///
/// implements: CAP.UI.LAYOUT
///
/// The page asks for this before it draws anything. Every size on the screen is this factor times
/// one of the two numbers `scaling` holds, so a page that drew first and scaled afterwards would
/// show one layout and then another.
///
/// It reads the instrument's setting, which is the command line's factor if one was given and
/// otherwise what the player last chose in the settings menu. The window's size is set from the
/// same value at start-up, so the two cannot disagree.
///
/// # Errors
///
/// Where the setting cannot be reached, as every command that reads it does. The page then draws
/// at its stylesheet's resting size rather than not at all.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its `State` by value"
)]
pub(super) fn scaling(
    held: State<'_, Held>,
    line: State<'_, CommandLine>,
) -> Result<ScalingView, Refusal> {
    let factor = held.setting()?.scale.factor();
    Ok(ScalingView {
        factor,
        tile: scaling::TILE,
        padding: scaling::PADDING,
        trouble: line.refusal(),
        measuring: line.measure.is_some(),
        reporting: line.drawn.is_some(),
        pressing: line.pressing.clone().unwrap_or_default(),
    })
}

/// Draw the screen at a different scaling factor, and remember it.
///
/// implements: CAP.UI.LAYOUT
///
/// `ST.SCREEN.02`: a scaling factor given on the command line or from the settings menu under the
/// cog at the top right.
///
/// The window is resized here and the page then redraws itself at the new factor, in that order:
/// the window must have the space before the page fills it, or the last column of the panels lands
/// outside it until the page is told.
///
/// # Errors
///
/// Where the factor is one the instrument will not open at, and nothing is clamped silently; where
/// the window will not take the new size; or where the setting cannot be reached. In each case the
/// screen stays at the factor it was at.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its window and its `State` by value"
)]
pub(super) fn set_scaling(
    factor: f64,
    window: tauri::WebviewWindow,
    held: State<'_, Held>,
) -> Result<ScalingView, Refusal> {
    let scale = scaling::Scale::new(factor).map_err(Refusal::Scale)?;
    // The factor is taken only once the window has the size it asks for, so the page is never told
    // to draw at a factor the window did not take.
    window
        .set_size(tauri::LogicalSize::new(
            scale.window_width(),
            scale.window_height(),
        ))
        .map_err(Refusal::NotResized)?;
    // Written to the settings file when the window closes, with everything else the instrument
    // remembers. Nothing is saved here, as nothing else is: one place writes that file, and a
    // second would be a second account of what the instrument was left set to.
    held.setting()?.scale = scale;
    Ok(ScalingView {
        factor: scale.factor(),
        tile: scaling::TILE,
        padding: scaling::PADDING,
        trouble: None,
        // A measuring run never presses this button, so these three are never read; they are here
        // because the page is handed the same shape whichever way it asks.
        measuring: false,
        reporting: false,
        pressing: String::new(),
    })
}

/// Why the page's steps stopped short of the end, as [`drawn`] is told it.
///
/// The page names it as `{ "unanswered": STEP }` or `{ "failed": STEP }`; anything else, both at
/// once included, is refused before the command runs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Stopped {
    /// The page stopped waiting for the instrument's answers after this step.
    Unanswered(String),
    /// The page could not take this step, with what it could not find.
    Failed(String),
}

/// Report that the page has finished drawing, and at what size, or that its steps stopped short.
///
/// implements: CAP.UI.RUN
///
/// One line, written whole: the window's inner width and height; or, where the steps `stopped`,
/// `unanswered` or `failed` and the step the page names. Written to a file beside the path and then
/// renamed onto it, so a reader never sees half a line. The page reports again after each change of
/// the window's size, so a reader that resized the window can wait for the page to have drawn at
/// the new size.
///
/// # Errors
///
/// Where the instrument was not started with `--drawn`, or the file cannot be written.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its `State` by value"
)]
pub(super) fn drawn(
    wide: f64,
    high: f64,
    stopped: Option<Stopped>,
    line: State<'_, CommandLine>,
) -> Result<(), Refusal> {
    let Some(path) = &line.drawn else {
        return Err(Refusal::NotMeasuring { option: "--drawn" });
    };
    let one_line = |said: &str| said.replace(['\n', '\r'], " ");
    let line = match stopped {
        None => format!("{} {}\n", wide.round(), high.round()),
        Some(Stopped::Unanswered(step)) => format!("unanswered {}\n", one_line(&step)),
        Some(Stopped::Failed(step)) => format!("failed {}\n", one_line(&step)),
    };
    let mut writing = path.clone().into_os_string();
    writing.push(".writing");
    let writing = PathBuf::from(writing);
    std::fs::write(&writing, line).map_err(|because| Refusal::MeasurementNotWritten {
        file: writing.clone(),
        because,
    })?;
    std::fs::rename(&writing, path).map_err(|because| Refusal::MeasurementNotWritten {
        file: path.clone(),
        because,
    })
}

/// Write the position and size of every control on the screen, and close.
///
/// implements: CAP.UI.LAYOUT
///
/// This makes the grid checkable by machine rather than by eye: an automated test can start the
/// program with nobody present and check what it displays. Layout faults show in a screenshot
/// rather than in the markup, and a screenshot shows a person a fault but a test nothing.
///
/// The page measures and this side only writes, because only the web view's layout engine knows
/// where an element ended up. Nothing here decides what is measured.
///
/// The instrument closes as soon as it has written, with status 0. It exits the event loop rather
/// than closing the window, so the window's close event never comes and a measuring run never
/// overwrites the settings the player last left.
///
/// # Errors
///
/// Where the instrument was not asked to measure anything, or the file cannot be written.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its `State` by value, and a list arrives from the page owned"
)]
pub(super) fn measured(
    rows: Vec<Measurement>,
    line: State<'_, CommandLine>,
    app: tauri::AppHandle,
) -> Result<(), Refusal> {
    let Some(path) = &line.measure else {
        return Err(Refusal::NotMeasuring {
            option: "--measure",
        });
    };
    let mut out = String::with_capacity(64 * rows.len());
    out.push_str("# What the interface drew, one control a line, written by --measure.\n");
    out.push_str(
        "# kind\tname\tlabel\twithin\tx\ty\twide\thigh\ttext wide\ttext high\tfits wide\tfits high\n",
    );
    for row in &rows {
        // Tab-separated, with tabs and newlines removed from the text fields, so a line is always
        // twelve fields whatever a button is called.
        let name = row.name.replace(['\t', '\n', '\r'], " ");
        let within = row.within.replace(['\t', '\n', '\r'], " ");
        let label = row.label.replace(['\t', '\n', '\r'], " ");
        let _ = writeln!(
            out,
            "{}\t{}\t{}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
            row.kind,
            name,
            label,
            within,
            row.x,
            row.y,
            row.wide,
            row.high,
            row.text_wide,
            row.text_high,
            row.fits_wide,
            row.fits_high
        );
    }
    std::fs::write(path, out).map_err(|because| Refusal::MeasurementNotWritten {
        file: path.clone(),
        because,
    })?;
    // Only once the file is whole, so whatever waits for the process to end can read it. The page
    // is answered and has nothing left to do, so the run ends with the measurement.
    app.exit(0);
    Ok(())
}
