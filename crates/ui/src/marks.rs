//! Where the values worth finding are: `CAP.UI.MARKS`.
//!
//! Marks rather than snapping: a mark shows where a value is without taking the control away from
//! the player as the pointer passes it. Nothing here changes a value: this module gives back
//! positions along a band and their strength, and the page draws them.

use crate::convert::count_to_f64;
use crate::pitch;

#[cfg(test)]
mod tests;

/// How strongly a mark is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Strength {
    /// One of many: a coarse step that is not an integer ratio, or a quarter of the detune range.
    Plain,
    /// Worth distinguishing from its neighbours: an integer frequency ratio.
    Strong,
    /// The place the band opens on, and the place double-clicking returns it to.
    Home,
}

/// One mark on one band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mark {
    /// Where it sits along the band, from 0 to 1.
    pub(crate) at: f64,
    /// How strongly it is drawn.
    pub(crate) strength: Strength,
}

/// The marks on the coarse ratio band: every step, with the integer ratios distinguished.
///
/// implements: CAP.UI.MARKS
#[must_use]
pub(crate) fn coarse_pitch() -> Vec<Mark> {
    let steps = pitch::coarse_steps();
    let last = count_to_f64(steps.len() - 1);
    steps
        .iter()
        .enumerate()
        .map(|(index, value)| Mark {
            at: count_to_f64(index) / last,
            strength: if (value - value.round()).abs() < 1e-9 {
                Strength::Strong
            } else {
                Strength::Plain
            },
        })
        .collect()
}

/// The marks on the fine band: the eleven equal-tempered semitones between the coarse ratio and its
/// octave.
///
/// Semitones rather than round numbers, because the fine band's job is musical. A minor third
/// above the coarse ratio is x1.189, which nobody would guess, and the mark is how the player finds
/// it.
///
/// implements: CAP.UI.MARKS
#[must_use]
pub(crate) fn fine_pitch() -> Vec<Mark> {
    (1..12)
        .map(|semitone| Mark {
            at: pitch::position_of_fine(2.0_f64.powf(f64::from(semitone) / 12.0)),
            strength: Strength::Plain,
        })
        .collect()
}

/// The marks on the detune band: zero detune, ±12.5 cents and ±25 cents.
///
/// implements: CAP.UI.MARKS
#[must_use]
pub(crate) fn detune() -> Vec<Mark> {
    vec![
        Mark {
            at: 0.0,
            strength: Strength::Plain,
        },
        Mark {
            at: 0.25,
            strength: Strength::Plain,
        },
        Mark {
            at: 0.5,
            strength: Strength::Home,
        },
        Mark {
            at: 0.75,
            strength: Strength::Plain,
        },
        Mark {
            at: 1.0,
            strength: Strength::Plain,
        },
    ]
}
