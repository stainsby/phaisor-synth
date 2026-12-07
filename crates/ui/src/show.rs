//! Draw one operator's waveform.
//!
//! Capability `CAP.UI.OPERATOR.SHOW`.
//!
//! The drawing comes from the engine and from nowhere else (criterion 3 of `ST.WAVEFORM.04`): the
//! picture is made by evaluating the same waveform the audio is rendered from, because an
//! approximation of the shape would look right and be wrong.
//!
//! SVG, because a drawing written as text is byte-identical across runs, which lets a test compare
//! two drawings exactly.

use crate::convert::count_to_f64;
use std::fmt::Write as _;

use phaisor_engine::wave::{Controls, Orientation, Phase, prepare_oriented};

use crate::controls::Panel;

#[cfg(test)]
mod tests;

/// How many points are computed along the cycle.
///
/// Enough that the line is smooth at any size it is viewed at, and few enough that redrawing while
/// a control is dragged stays cheap: the interface must not take processor time from the audio.
pub(crate) const POINTS: usize = 600;

/// How far the drawing keeps clear of its own boundary, in pixels.
///
/// In a picture of the screen, a line that reaches the edge of its box cannot be told from one that
/// ran off it, so ink touching an outer row or column reads as clipping. Kept clear, the drawing
/// never does.
pub(crate) const MARGIN: f64 = 4.0;

/// A drawing of one operator's waveform, as SVG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawing {
    /// The picture itself.
    pub svg: String,
    /// How wide it was drawn, in pixels.
    pub width: usize,
    /// How tall it was drawn, in pixels.
    pub height: usize,
}

/// Why a drawing could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// A width or height of zero was asked for.
    ///
    /// Refused rather than drawn, because an empty picture cannot be told from a picture of
    /// silence: a valid image containing nothing would pass as a drawing.
    NoRoom,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoRoom => write!(
                out,
                "a drawing needs a width and a height of at least one pixel; an empty picture \
                 cannot be told from a picture of silence"
            ),
        }
    }
}

impl std::error::Error for Fault {}

/// Draw the waveform a panel's handles make, one full cycle, with neither waveform switch set.
///
/// A [`Panel`] holds the handle positions, and the engine's control values are not the same
/// numbers: `Panel::as_controls` lays the handles out so that equal movements produce equal
/// changes in the waveform, which is `ST.WAVEFORM.02`. That layout is a real transformation, so it
/// is applied here once, and treating an engine control value as a handle position and converting
/// it again would draw a different waveform from the one playing. A patch loaded from a file
/// carries control values, not handle positions, so the running interface does not draw through
/// this function: it draws from the control values themselves.
///
/// implements: CAP.UI.OPERATOR.SHOW
/// uses: CAP.ENGINE.WAVE.EVALUATE
///
/// # Errors
///
/// If the width or the height is zero.
pub fn draw(panel: &Panel, width: usize, height: usize) -> Result<Drawing, Fault> {
    draw_oriented(&panel.as_controls(), Orientation::AS_IS, width, height)
}

/// Draw the waveform the engine's control values make, one full cycle, with the two waveform
/// switches: the picture is of the waveform actually sounding, inverted or reversed where the
/// switches say so.
///
/// implements: CAP.UI.OPERATOR.SHOW
/// uses: CAP.ENGINE.WAVE.ORIENT
///
/// # Errors
///
/// If the width or the height is zero.
pub(crate) fn draw_oriented(
    controls: &Controls,
    orientation: Orientation,
    width: usize,
    height: usize,
) -> Result<Drawing, Fault> {
    if width == 0 || height == 0 {
        return Err(Fault::NoRoom);
    }

    let values = samples_of_oriented(controls, orientation);
    let highest = values
        .iter()
        .map(|value| value.abs())
        .fold(0.0_f64, f64::max)
        .max(f64::MIN_POSITIVE);
    // A tenth of headroom above the tallest peak, and a margin on every side, so that nothing in
    // the drawing touches its boundary (see [`MARGIN`]).
    let scale = highest * 1.1;

    let down = count_to_f64(height);
    let middle = down / 2.0;
    let margin = MARGIN.min(count_to_f64(width) / 4.0).min(down / 4.0);
    let across = count_to_f64(width) - margin * 2.0;

    let mut path = String::with_capacity(values.len() * 14);
    for (index, value) in values.iter().enumerate() {
        let x = margin + across * count_to_f64(index) / count_to_f64(values.len() - 1);
        let y = middle - (value / scale) * (middle - margin) * 0.96;
        let _ = write!(path, "{}{x:.2} {y:.2}", if index == 0 { "M" } else { " L" });
    }

    // Nothing here names a colour: every line carries the class the page styles it by, so the
    // palette lives in one place. The background is the box the page draws the picture in.
    let mut svg = String::with_capacity(path.len() + 400);
    let _ = write!(
        svg,
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" "##,
            r##"viewBox="0 0 {w} {h}">"##,
            r##"<line class="resting" x1="{m:.2}" y1="{mid:.2}" x2="{x2:.2}" y2="{mid:.2}"/>"##,
            r##"<path class="trace" d="{path}" fill="none" stroke-linejoin="round"/>"##,
            "</svg>\n",
        ),
        w = width,
        h = height,
        m = margin,
        x2 = count_to_f64(width) - margin,
        mid = middle,
        path = path,
    );

    Ok(Drawing { svg, width, height })
}

/// The engine's own sample values for these controls, one full cycle, with the two waveform
/// switches applied.
///
/// implements: CAP.UI.OPERATOR.SHOW
/// uses: CAP.ENGINE.WAVE.ORIENT
#[must_use]
pub(crate) fn samples_of_oriented(controls: &Controls, orientation: Orientation) -> Vec<f64> {
    let shape = prepare_oriented(*controls, orientation);
    (0..POINTS)
        .map(|index| {
            let along = count_to_f64(index) / count_to_f64(POINTS);
            let at = Phase::new(along).expect("a fraction below one is a position in the cycle");
            shape.evaluate(at)
        })
        .collect()
}
