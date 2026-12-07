//! An operator's keyboard level scaling, as the player sees and sets it.
//!
//! Capability `CAP.UI.OPERATOR.KEYBOARD`.
//!
//! This holds the values behind the keyboard level scaling panel and the rules for moving them:
//! which control moves which parameter, how far each may go, what each is called, and the line the
//! graph draws. It knows nothing of a pointer or a window, so all of it is tested without a
//! display.
//!
//! The five parameters mean something only together. A depth with no curve says nothing about how
//! the level changes; a break point with no depth does nothing. So the panel is one graph with four
//! controls under it rather than five numbers, and the line is worked out here rather than on the
//! page, which would need a second copy of the engine's four curves to draw it.
//!
//! The operator's headroom, how much louder it can be made before it reaches full level, is not a
//! control. It follows entirely from the operator's output level, so a control for it could
//! contradict that level. A patch built on screen needs it as much as an imported one does: with
//! zero headroom, both curves that raise the level do nothing at any depth.
//! `Split::room_above_follows_the_strength` works it out.

use crate::convert::count_to_f64;
use crate::graph::{Anchor, Ending, Frame};

use crate::steps::whole_step;
use phaisor_engine::op::{Curve, Key, LevelScaling, ScalingDepth};
use serde::Deserialize;

#[cfg(test)]
mod tests;

/// The lowest and highest key the break point may sit on: the ends of the DX7's own break point
/// range, 0 to 99, which the import places at MIDI keys 17 to 116 (`level_scaling_of` in
/// `phaisor_patch::dx7` gives the measurement behind the offset).
///
/// The control spans every break point an imported patch can carry, so an operator whose break
/// point is key 17, as 90 operators in the DX7's first factory bank are, can be set there again.
pub(crate) const LOWEST: u8 = 17;
/// The highest key the break point may sit on. See [`LOWEST`] for why these are the ends.
pub(crate) const HIGHEST: u8 = 116;

/// What each of the four curves is called on screen, in the engine's own order.
///
/// The DX7's own curve names, `−LIN`, `−EXP`, `+EXP` and `+LIN`, written as Dexed writes them, so
/// a patch chart can be read straight onto the screen.
#[must_use]
pub(crate) fn shape_names() -> Vec<String> {
    Curve::ALL
        .iter()
        .map(|curve| {
            match curve {
                Curve::NegativeLinear => "−Lin",
                Curve::NegativeExponential => "−Exp",
                Curve::PositiveExponential => "+Exp",
                Curve::PositiveLinear => "+Lin",
            }
            .to_owned()
        })
        .collect()
}

/// A key's note name and octave number.
///
/// The break point is a key, not a number. Keys are named in scientific pitch notation: MIDI key
/// 60, middle C, is C4, as everywhere a key is named on the screen. The DX7's own charts call the
/// same key C3, so a DX7 break point reads here an octave higher in name, on the same key.
#[must_use]
pub(crate) fn key_reads(key: u8) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let octave = i16::from(key) / 12 - 1;
    let name = NAMES[usize::from(key % 12)];
    format!("{name}{octave}")
}

/// Where a key sits along the control's span, from 0 to 1.
#[must_use]
pub(crate) fn position_of_key(key: u8) -> f64 {
    let span = f64::from(HIGHEST - LOWEST);
    (f64::from(key) - f64::from(LOWEST)) / span
}

/// The scaling with its break point moved to where the player set the control.
///
/// The value is rounded and held inside the range rather than refused, as the whole-instrument
/// settings' are (see `crate::instrument`): the page arrives with any `f64`, NaN included.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[must_use]
pub(crate) fn set_break(scaling: LevelScaling, value: f64) -> LevelScaling {
    let key = whole_step(value, LOWEST..=HIGHEST, LOWEST);
    LevelScaling {
        break_point: Key::new(key).expect("a key held inside the break point's range is a key"),
        ..scaling
    }
}

/// Which side of the break point a control acts on.
///
/// The page names a side `"below"` or `"above"`, as its controls are labelled, so the page and the
/// instrument need not agree on which side is the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub(crate) enum BreakSide {
    /// Below the break point.
    #[serde(rename = "below")]
    Left,
    /// Above it.
    #[serde(rename = "above")]
    Right,
}

/// The scaling with one side's depth moved.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[must_use]
pub(crate) fn set_depth(scaling: LevelScaling, side: BreakSide, value: f64) -> LevelScaling {
    let setting = whole_step(value, 0..=ScalingDepth::STEEPEST.get(), 0);
    let depth = ScalingDepth::new(setting).expect("a depth held inside its own range is a depth");
    let mut moved = scaling;
    match side {
        BreakSide::Left => moved.left = depth,
        BreakSide::Right => moved.right = depth,
    }
    moved
}

/// The scaling with one side following one of the four curves, named by its index in the engine's
/// own list. An index beyond the four leaves the curve where it was, as the whole-instrument
/// settings do (see `crate::instrument`).
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[must_use]
pub(crate) fn set_shape(scaling: LevelScaling, side: BreakSide, which: usize) -> LevelScaling {
    let mut moved = scaling;
    if let Some(curve) = Curve::ALL.get(which) {
        match side {
            BreakSide::Left => moved.left_curve = *curve,
            BreakSide::Right => moved.right_curve = *curve,
        }
    }
    moved
}

/// How many points the drawn line is made of. Enough that a curve reads as a curve.
const POINTS: usize = 96;

/// The level this scaling gives at each key across the span, as an SVG line in a box.
///
/// Drawn from the engine's own answer at each key, `gain_at`, not from a second copy of the four
/// curves.
///
/// The line is scaled to its own extent, with a floor, so a shallow setting is still visible
/// rather than a flat line across the middle; the reading beside it gives the depth.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
/// uses: CAP.ENGINE.OP.KEYBOARD
#[must_use]
pub(crate) fn drawing(scaling: LevelScaling, width: f64, height: f64) -> String {
    /// The least the picture ever spans either way, in octaves of gain relative to the level at the
    /// break point. Without a floor, a scaling that changes nothing would be scaled up to fill the
    /// box and read as a large change.
    const LEAST_SPAN: f64 = 0.25;

    let frame = Frame::inside(width, height);

    let key_at = |step: usize| {
        let span = f64::from(HIGHEST - LOWEST);
        let key = f64::from(LOWEST) + span * (count_to_f64(step) / count_to_f64(POINTS - 1));
        whole_step(key, LOWEST..=HIGHEST, LOWEST)
    };
    // In octaves of gain (log2) either way, which makes the two directions symmetrical about the
    // break point.
    let octaves_at = |key: u8| -> f64 {
        let gain = scaling.gain_at(Key::new(key).expect("every key the line is drawn at is a key"));
        if gain > 0.0 { gain.log2() } else { 0.0 }
    };

    let reach = (0..POINTS)
        .map(|step| octaves_at(key_at(step)).abs())
        .fold(LEAST_SPAN, f64::max);
    let across = |key: u8| frame.across(position_of_key(key));

    let mut svg = frame.open("keyboard");
    // The operator's own output level, so a line above it reads as louder and below as quieter.
    frame.resting_line(&mut svg);
    // A tick and its note name at every C, so that the graph shows where on the keyboard things
    // happen: without them a break point at C3 and one at C5 would look alike. The names come from
    // `key_reads`, so the labels and the break point dial's reading cannot disagree.
    //
    // Every label is centred on its tick. Neither end of the span is a C: the first C, C1, is seven
    // keys in from the left-hand end and the last, C8, eight keys in from the right, at least 18
    // pixels at the width the screen draws this graph, so no label overhangs an end (reasoned from
    // the span and the drawing's width, not measured).
    for key in (LOWEST..=HIGHEST).filter(|key| key % 12 == 0) {
        let x = across(key);
        frame.vertical(&mut svg, "tick", x);
        frame.axis_label(&mut svg, x, Anchor::Middle, &key_reads(key));
    }
    // The break point, marked as both envelope graphs mark key up (`crate::envelope::key_up_mark`).
    frame.vertical(&mut svg, "released", across(scaling.break_point.get()));
    // The line spans the break point's whole range, from the lowest key to the highest, so it
    // already runs edge to edge.
    frame.line(
        &mut svg,
        "keyboard-line",
        (0..POINTS)
            .map(key_at)
            .map(|key| (across(key), frame.either_way(octaves_at(key) / reach))),
        Ending::Stops,
    );
    svg.push_str("</svg>");
    svg
}
