//! The four controls that shape an operator's waveform.
//!
//! Capability `CAP.UI.OPERATOR.CONTROLS`.
//!
//! This holds the values behind the four controls and the rules for moving them. In the engine's
//! order they are the Knot, Departure, Bearing and Tilt, labelled δ, α, β and γ on screen. It draws
//! nothing and knows nothing about a pointer, a window or a screen, so criteria 2, 4 and 6 of
//! `ST.WAVEFORM.04` can be checked without a person and without a display.

use phaisor_engine::wave::{
    Controls, DEPARTURE_REACH, FromSine, Orientation, Travel, Unit, controls_from_sine,
    fold_oriented, sine_of,
};

#[cfg(test)]
mod tests;

/// How many controls there are.
///
/// Four, because the waveform layer takes four: one for where the interior point sits within the
/// cycle, and three that choose the shape.
pub const HOW_MANY: usize = 4;

/// How many whole units each control's reading divides its travel into, in the engine's order.
///
/// The three that are angles read in degrees: the engine turns Departure and Tilt through half a
/// turn and Bearing through a whole one (`phaisor_engine::wave::FromSine`), so their
/// travels are 180, 360 and 180 degrees. The Knot has no unit, since it is a place along a travel
/// laid out by ear rather than a quantity, and reads in hundredths of that travel.
///
/// A control is held on one of these steps whenever the screen moves it or works it out, so that
/// the number the player reads and types back is exactly the setting (`ST.SCREEN.04` criterion 2).
pub(crate) const READING_STEPS: [f64; HOW_MANY] = [100.0, 180.0, 360.0, 180.0];

/// Where each control's travel ends, in the engine's order: the Knot's handle and the two direction
/// rings run their whole travel, and Departure stops a quarter turn from the sine.
///
/// These are the narrowed dials (`CAP.ENGINE.WAVE.FOLD`). The Knot's handle covers the first half
/// of the cycle over its whole sweep, which [`Travel::along_the_narrowed_knot`] lays out, so its
/// handle runs from 0 to 1. Departure's value is a fraction of a half turn, read in degrees, so its
/// travel ends at half, which is 90 degrees.
pub(crate) const TOPS: [f64; HOW_MANY] = [1.0, DEPARTURE_REACH, 1.0, 1.0];

/// A control value held on the nearest step its reading can show. NaN is left alone, for
/// [`Panel::set`] to refuse.
#[must_use]
pub(crate) fn on_a_step(which: usize, value: f64) -> f64 {
    let steps = READING_STEPS[which.min(HOW_MANY - 1)];
    (value * steps).round() / steps
}

/// The four control values, each from 0 to 1.
///
/// Held as plain numbers rather than as the engine's own `Unit` so that a movement can be worked
/// out and then clamped once, rather than being refused part way through. [`Self::as_controls`]
/// is the conversion, and it cannot fail.
///
/// The first is the Knot. The other three are Departure, Bearing and Tilt: how far the waveform is
/// from a sine, and in which direction it departs. They are not raw values of the waveform layer's
/// own controls, nor handle positions in the sense the Knot is: they are the engine's second set of
/// coordinates, and the engine converts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panel {
    values: [f64; HOW_MANY],
}

impl Default for Panel {
    /// The waveform the instrument opens with: the most sine-like shape the waveform layer can
    /// make, which is also the engine's default. A default with little energy at the fundamental is
    /// heard mostly an octave up rather than at the key played.
    fn default() -> Self {
        // Written out rather than taken from the engine's constant, whose shape values have no
        // reading in these coordinates: measured from the sine, the most sine-like waveform is a
        // Departure of zero. At a Departure of zero there is no direction, so the two direction
        // controls sit at the middle of their travel.
        Self {
            // The Knot's handle at the top of its travel, which is the middle of the cycle and the
            // constant's own Knot exactly: the narrowed Knot ends there.
            values: [1.0, 0.0, 0.5, 0.5],
        }
    }
}

impl Panel {
    /// A panel at stated values, each clamped into range.
    #[must_use]
    pub fn at(values: [f64; HOW_MANY]) -> Self {
        let mut panel = Self { values };
        for (which, value) in panel.values.iter_mut().enumerate() {
            *value = clamp(which, *value);
        }
        panel
    }

    /// What the controls currently read.
    #[must_use]
    pub const fn values(&self) -> [f64; HOW_MANY] {
        self.values
    }

    /// One control's value.
    ///
    /// An index beyond the four gives back the last, rather than failing: asking about a control
    /// that does not exist is a fault in the interface, and refusing to draw is a worse answer than
    /// drawing the wrong one.
    #[must_use]
    pub fn value(&self, which: usize) -> f64 {
        self.values[which.min(HOW_MANY - 1)]
    }

    /// Put one control at a value directly: the position a gesture on its dial produced, which is
    /// how the interface's `set_control` command moves it.
    ///
    /// A value never leaves the range: one past either end of the control's travel gives the value
    /// at that end, and one that is not finite leaves the control where it was rather than making
    /// the drawing and the audio meaningless.
    ///
    /// implements: CAP.UI.OPERATOR.CONTROLS
    pub fn set(&mut self, which: usize, value: f64) -> f64 {
        let which = which.min(HOW_MANY - 1);
        if !value.is_finite() {
            return self.values[which];
        }
        self.values[which] = clamp(which, value);
        self.values[which]
    }

    /// The engine's own form of these values.
    ///
    /// The Knot's handle position is laid out evenly before it reaches the engine. Across its raw
    /// travel the interior point does not change the waveform at a constant rate: measured, it
    /// changed it 2.9 times as much at the top as in the middle, so most of the change would be
    /// crowded into part of the travel and the rest would do almost nothing. Departure, Bearing and
    /// Tilt are even by construction (see the comment in the body).
    ///
    /// `Travel` measures where the waveform actually changes and lays the handle out to match, so
    /// a small movement changes the waveform by about the same amount wherever the handle is, and
    /// the ends are worth as much as the middle.
    ///
    /// The layout is worked out from where the other controls currently sit, because it depends on
    /// them. That costs a few hundred measurements each time the panel is read, which happens when
    /// the player moves something, never on the audio thread.
    ///
    /// implements: CAP.UI.OPERATOR.CONTROLS
    /// uses: CAP.ENGINE.WAVE.TRAVEL
    #[must_use]
    pub fn as_controls(&self) -> Controls {
        // Only the Knot is laid out. Departure, Bearing and Tilt are even by construction: each is
        // a walk along a circle on a sphere on which every point has the same energy, so equal
        // steps cover equal distances. Measured spread 1.0000 across twelve Knots. Not laying them
        // out saves 512 distance measurements on each of the three every time one moves.
        //
        // The Knot is not even and is laid out. Its layout depends on where the other three sit, so
        // they are worked out first.
        let from = FromSine {
            departure: unit_held(self.values[1]),
            bearing: unit_held(self.values[2]),
            tilt: unit_held(self.values[3]),
        };
        // The Knot's layout is measured along the path that dragging the Knot dial takes, which
        // depends on the three controls above and not on the Knot itself. A layout that included
        // the Knot's own raw handle position would depend on the answer it is used to find, and the
        // reverse conversion, which has only the finished controls, would build a different map:
        // the two would not be inverses and a saved patch would come back with the dial moved.
        // `Travel::along_the_narrowed_knot` carries the full account.
        //
        // Over the narrowed travel, the first half of the cycle.
        let knot = unit_held(Travel::along_the_narrowed_knot(from).value_at(self.values[0]));
        controls_from_sine(knot, from)
    }

    /// Where the four handles have to sit for the controls to read these values: the reverse of
    /// [`Self::as_controls`].
    ///
    /// This is the one place the conversion goes backwards. It is used when a waveform arrives
    /// already described by the engine's own values rather than by the player moving a handle: the
    /// waveform the instrument opens with, and every patch loaded from a file.
    ///
    /// `held` is where the handles already sit. At either end of Departure there is no direction
    /// to read, so a waveform that opens on, or is saved at, a pure sine says nothing about Bearing
    /// and Tilt. Handing back where they already were stops those two rings jumping elsewhere as
    /// Departure passes through an end. Recomputing them on every redraw would make them jump, as
    /// it would the detune ring of the Pitch control.
    ///
    /// It lives beside the forward conversion so that tests can drive the pair together and the two
    /// directions cannot come to disagree unnoticed.
    ///
    /// implements: CAP.UI.OPERATOR.CONTROLS
    /// uses: CAP.ENGINE.WAVE.TRAVEL
    #[must_use]
    pub fn showing(controls: &Controls, held: Self) -> Self {
        let was = FromSine {
            departure: unit_held(held.value(1)),
            bearing: unit_held(held.value(2)),
            tilt: unit_held(held.value(3)),
        };
        let from = sine_of(*controls, was);
        Self::at([
            Travel::along_the_narrowed_knot(from).along_for(controls.interior.get()),
            from.departure.get(),
            from.bearing.get(),
            from.tilt.get(),
        ])
    }
}

impl Panel {
    /// Where the handles have to sit, and which switches have to be on, for the dials to play these
    /// controls with these switches.
    ///
    /// Any waveform the four controls reach over their whole travel has one place on the narrowed
    /// dials, with the switches that turn it back into what it was (`CAP.ENGINE.WAVE.FOLD`). That
    /// is how a patch whose controls lie beyond the narrowed travel, such as a HOME patch, comes
    /// onto the screen: the controls are folded, and the dials and the switches show the result.
    /// The patch itself is not touched until a dial or a switch is.
    ///
    /// implements: CAP.UI.OPERATOR.CONTROLS
    /// uses: CAP.ENGINE.WAVE.FOLD
    #[must_use]
    pub(crate) fn showing_with_switches(
        controls: &Controls,
        orientation: Orientation,
        held: Self,
    ) -> (Self, Orientation) {
        let (folded, switches) = fold_oriented(*controls, orientation);
        (Self::showing(&folded, held), switches)
    }
}

/// A value from 0 to 1 as the waveform layer takes it, held inside that range, NaN at the middle as
/// [`clamp`] holds it.
pub(crate) fn unit_held(value: f64) -> Unit {
    let held = if value.is_nan() {
        0.5
    } else {
        value.clamp(0.0, 1.0)
    };
    Unit::new(held).expect("a value held inside 0 to 1 is a unit")
}

/// Hold a value inside the range a control has.
///
/// NaN becomes the middle rather than propagating: a control whose value is NaN would make both
/// the drawing and the audio meaningless, and the middle is the least surprising place to land.
fn clamp(which: usize, value: f64) -> f64 {
    let top = TOPS[which.min(HOW_MANY - 1)];
    if value.is_nan() {
        return top / 2.0;
    }
    value.clamp(0.0, top)
}
