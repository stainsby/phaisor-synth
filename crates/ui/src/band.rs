//! How any one control is worked: `CAP.UI.BAND`.
//!
//! One behaviour behind all eleven controls, so that no two of them can come to feel different. A
//! band is worked by vertical mouse drag, by the scroll wheel, by double-clicking, or by typing a
//! number into its box.
//!
//! Vertical drag rather than circular drag around the ring: circular drag ties a control's
//! resolution to the size it is drawn, so a small ring is a coarse control. A full vertical sweep
//! is [`SWEEP`] pixels whatever size the band is drawn.
//!
//! A band works in positions, not values. A position runs from 0 to 1 along the band; what it
//! means is the control's own business: a frequency ratio, a number of cents, a level. Keeping the
//! two apart lets one piece of arithmetic serve a stepped band of 48 ratios and a continuous band
//! of ±25 cents without knowing anything about either.
//!
//! The program uses a band's shape ([`Band::home`], [`Band::wraps`], [`Band::stops`]) and its
//! range ([`Band::hold`]) to tell the page how each control behaves. The gestures themselves
//! ([`Band::dragged`], [`Band::rolled`], [`Band::typed`]) are worked in the page, by `dials.js`,
//! because a round trip to this side for every pointer movement would lag the hand. The Rust
//! versions of the gestures are the reference model that script is tested against:
//! `tests/page_arithmetic.rs` runs `dials.js` under Node and requires it to give exactly what
//! these give. The running program never calls them, and they are public only for that test.

use crate::convert::count_to_f64;

#[cfg(test)]
mod tests;

/// How far the mouse moves to take a band from one end to the other, in pixels.
///
/// Chosen, not measured. What is promised is that it is the same however large the band is drawn,
/// which `a_band_sweeps_in_the_same_distance_however_large_it_is_drawn` asserts.
pub const SWEEP: f64 = 250.0;

/// How much finer every gesture becomes while Shift is held.
///
/// Ten, the usual factor in instruments that offer this. It lets the detune band reach hundredths
/// of a cent, far below audibility.
pub const FINER_WITH_SHIFT: f64 = 10.0;

/// How much of a band one wheel notch covers, where the band does not step.
///
/// A hundredth of the sweep: two and a half pixels of drag, a deliberate, noticeable nudge rather
/// than a slip. On a stepped band a notch is one step instead, which no amount of careful dragging
/// can guarantee.
pub const WHEEL_FRACTION: f64 = 0.01;

/// One band of one control: its shape, not its meaning.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Band {
    /// How many stops the band has, or `None` where it moves continuously.
    ///
    /// A stepped band can only rest on a stop, so it cannot land near a wanted value and miss it.
    /// Continuous bands show the values worth finding with marks instead (see [`crate::marks`]).
    stops: Option<usize>,
    /// Whether the two ends of the band are the same place.
    ///
    /// True for an angle the engine takes as a full turn, such as the waveform's Bearing (β on
    /// screen), so position 0 and position 1 are the same waveform. Moving past either end
    /// continues from the other rather than stopping.
    wraps: bool,
    /// The position the band opens on, and the one double-clicking returns it to.
    opens_at: f64,
}

impl Band {
    /// A band that moves continuously.
    #[must_use]
    pub fn continuous(opens_at: f64) -> Self {
        Self {
            stops: None,
            wraps: false,
            opens_at: opens_at.clamp(0.0, 1.0),
        }
    }

    /// A band that can only rest on one of `stops` evenly spaced places.
    ///
    /// Evenly spaced along the band, not evenly spaced in value: the coarse frequency band's 48
    /// ratios run from 0.125 to 32, and equal spacing makes each one equally easy to reach.
    /// The opening position is snapped to a stop when the band is made. A stepped band that opened
    /// between two stops could never return to where it started, because double-clicking returns
    /// it to its opening position and that would not be a place the band can rest. Asserted by
    /// `double_click_goes_home`.
    #[must_use]
    pub fn stepped(stops: usize, opens_at: f64) -> Self {
        let band = Self {
            stops: Some(stops.max(2)),
            wraps: false,
            opens_at: opens_at.clamp(0.0, 1.0),
        };
        Self {
            opens_at: band.snap(band.opens_at),
            ..band
        }
    }

    /// A band whose two ends are the same place.
    #[must_use]
    pub fn wrapping(opens_at: f64) -> Self {
        Self {
            stops: None,
            wraps: true,
            opens_at: opens_at.clamp(0.0, 1.0),
        }
    }

    /// Where this band sits when the instrument opens, and where double-clicking returns it.
    ///
    /// implements: CAP.UI.BAND
    #[must_use]
    pub const fn home(&self) -> f64 {
        self.opens_at
    }

    /// Whether this band's two ends are the same place.
    #[must_use]
    pub const fn wraps(&self) -> bool {
        self.wraps
    }

    /// How many stops this band has, where it has any.
    #[must_use]
    pub const fn stops(&self) -> Option<usize> {
        self.stops
    }

    /// Hold a position inside the band, wrapping it round where the band has no ends.
    ///
    /// A NaN position becomes the opening position, so that one bad gesture cannot reach the
    /// drawing or the audio.
    ///
    /// implements: CAP.UI.BAND
    #[must_use]
    pub fn hold(&self, at: f64) -> f64 {
        if at.is_nan() {
            return self.opens_at;
        }
        let held = if self.wraps {
            // `rem_euclid` gives a result in [0, 1) for every finite input, and 1.0 itself is the
            // same place as 0.0, so nothing is lost by landing on the lower end.
            if at.is_infinite() {
                self.opens_at
            } else {
                at.rem_euclid(1.0)
            }
        } else {
            at.clamp(0.0, 1.0)
        };
        self.snap(held)
    }

    /// The nearest stop, on a band that steps; the position unchanged on one that does not.
    fn snap(&self, at: f64) -> f64 {
        match self.stops {
            None => at,
            Some(stops) => {
                let last = count_to_f64(stops - 1);
                (at * last).round() / last
            }
        }
    }
}

/// The gestures, as the reference model `dials.js` is tested against (see the module's
/// documentation). Nothing in the running program calls these.
impl Band {
    /// Where the band ends up after the mouse is moved `pixels` up from where it was pressed.
    ///
    /// Up is positive, the convention of every instrument that works this way. The distance moved
    /// matters, not where the pointer is, so the band can be drawn any size.
    ///
    /// implements: CAP.UI.BAND
    #[must_use]
    pub fn dragged(&self, from: f64, pixels: f64, shift: bool) -> f64 {
        if !pixels.is_finite() {
            return self.hold(from);
        }
        let finer = if shift { FINER_WITH_SHIFT } else { 1.0 };
        self.hold(from + pixels / (SWEEP * finer))
    }

    /// Where the band ends up after `notches` of the scroll wheel, positive away from the player.
    ///
    /// One notch is one stop on a stepped band (the wheel is the only gesture that can guarantee
    /// that), and a hundredth of the sweep on a continuous one.
    ///
    /// implements: CAP.UI.BAND
    #[must_use]
    pub fn rolled(&self, from: f64, notches: f64, shift: bool) -> f64 {
        if !notches.is_finite() {
            return self.hold(from);
        }
        let step = match self.stops {
            Some(stops) => 1.0 / count_to_f64(stops - 1),
            None => WHEEL_FRACTION / if shift { FINER_WITH_SHIFT } else { 1.0 },
        };
        self.hold(from + notches * step)
    }

    /// Where the band ends up when a number is typed into its box.
    ///
    /// A typed position is taken exactly, subject only to the band's range and its stops: the
    /// reason to type a number is to be exact.
    ///
    /// implements: CAP.UI.BAND
    #[must_use]
    pub fn typed(&self, position: f64) -> f64 {
        self.hold(position)
    }
}
