//! The grid the whole screen is laid out on, and the one factor that sizes it.
//!
//! Capability `CAP.UI.LAYOUT`.
//!
//! This is three numbers and the arithmetic over them, and the only place a size on the screen is
//! worked out, so the grid is a fact about the instrument rather than a convention each part of
//! the page keeps for itself.
//!
//! The window is not resizable. A scaling factor sizes it, set on the command line or from the cog
//! menu, and defaults to 1.
//!
//! implements: CAP.UI.LAYOUT

use std::fmt;

#[cfg(test)]
mod tests;

/// One tile, in pixels, at a scaling factor of one.
///
/// A control occupies a whole number of tiles; a dial is one; a graph is three across and one deep.
pub(crate) const TILE: f64 = 96.0;

/// The padding inside a tile, in pixels, at a scaling factor of one.
///
/// Inside the tile, never between tiles. A run of n tiles is therefore exactly n times [`TILE`]
/// and no gutter is ever added or subtracted, while the contents of two neighbouring tiles always
/// sit twice this apart.
///
/// Set by eye, so that buttons do not sit too close to the panels' edges.
pub(crate) const PADDING: f64 = 6.0;

/// How many tiles the window is across: four for the left sidebar, eight for the Patch panel, four
/// for the right sidebar.
pub(crate) const TILES_ACROSS: f64 = 16.0;

/// The window's height in pixels at a scaling factor of one.
pub(crate) const HEIGHT: f64 = 980.0;

/// The space around the tiles that scales with the factor: the padding between and around the
/// three panels.
const SCALED_FURNITURE: f64 = 80.0;

/// The space that does not scale: one device pixel of border on each of the three panels and the
/// window.
///
/// The two must never be combined into one scaled number. A border is one device pixel at any
/// factor, and scaling it with the padding makes every panel a pixel short of its own tiles at any
/// factor below one, so the last column wraps, a fault seen only in a rendered picture.
const FIXED_FURNITURE: f64 = 8.0;

/// The smallest factor the instrument will open at.
///
/// Chosen, not measured, so the smallest thing on the screen stays usable: at this factor a
/// half-tile button is 24 pixels across, about as small as a control can be and still be hit with
/// a mouse.
pub(crate) const SMALLEST: f64 = 0.5;

/// The largest factor the instrument will open at.
///
/// Chosen as a bound that is not absurd: at this factor the window is 6,472 by 3,920 pixels.
pub(crate) const LARGEST: f64 = 4.0;

/// The factor the instrument opens at when none is given.
pub(crate) const RESTING: f64 = 1.0;

/// A scaling factor known to be usable.
///
/// It cannot hold anything else. Everything that takes a factor takes one of these, so no part of
/// the screen has to check the number it was handed.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub(crate) struct Scale(f64);

/// Why a factor offered on the command line or from the settings menu was not taken.
///
/// Its [`Display`](fmt::Display) names the factor and neither route. What the instrument does
/// instead differs by route, so the caller says it: the command line names the option typed and
/// opens at [`RESTING`], and the settings menu leaves the screen at the factor it was at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Refused {
    /// It was not a number at all.
    NotANumber(String),
    /// It was a number, and outside what the instrument will open at.
    OutOfRange(f64),
}

impl fmt::Display for Refused {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotANumber(given) => {
                write!(out, "the scaling factor \"{given}\" is not a number")
            }
            Self::OutOfRange(factor) => write!(
                out,
                "the scaling factor {factor} is outside {SMALLEST} to {LARGEST}"
            ),
        }
    }
}

impl std::error::Error for Refused {}

impl Scale {
    /// The factor the instrument opens at when none is given.
    pub(crate) const RESTING: Self = Self(RESTING);

    /// Parse a factor, or say why not.
    ///
    /// # Errors
    ///
    /// [`Refused`] where the text is not a number, or is a number [`Scale::new`] refuses.
    pub(crate) fn read(given: &str) -> Result<Self, Refused> {
        let trimmed = given.trim();
        let Ok(number) = trimmed.parse::<f64>() else {
            return Err(Refused::NotANumber(trimmed.to_owned()));
        };
        Self::new(number)
    }

    /// A factor, or why not.
    ///
    /// # Errors
    ///
    /// [`Refused::OutOfRange`] where the number is outside [`SMALLEST`] to [`LARGEST`], or is not
    /// finite. Nothing is clamped silently: a player who asks for a size the instrument will not
    /// open at is told, and gets the resting one.
    pub(crate) fn new(factor: f64) -> Result<Self, Refused> {
        // NaN fails every comparison, so it is caught explicitly rather than left to the range.
        if !factor.is_finite() || !(SMALLEST..=LARGEST).contains(&factor) {
            return Err(Refused::OutOfRange(factor));
        }
        Ok(Self(factor))
    }

    /// The factor itself, for whatever has to multiply by it.
    #[must_use]
    pub(crate) fn factor(self) -> f64 {
        self.0
    }

    /// How wide the window is, in pixels, at this factor.
    ///
    /// The tiles and the padding scale; the border does not. See [`FIXED_FURNITURE`].
    #[must_use]
    pub(crate) fn window_width(self) -> f64 {
        TILES_ACROSS * TILE * self.0 + SCALED_FURNITURE * self.0 + FIXED_FURNITURE
    }

    /// How tall the window is, in pixels, at this factor.
    #[must_use]
    pub(crate) fn window_height(self) -> f64 {
        HEIGHT * self.0
    }
}
