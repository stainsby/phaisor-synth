//! Keyboard spread: each note panned by its key, low keys to the left and high keys to the right.
//!
//! Part of `CMP.ENGINE.RENDER`, capability `CAP.ENGINE.RENDER.SPREAD`.
//!
//! Subtle by default, so that a bass or treble solo does not sit in one ear. The amount runs from
//! zero (every note in the centre) to full width (the keyboard's two ends hard left and right). The
//! default, [`Spread::OPENS_AT`], places the ends a third of the way from the centre to a side, so
//! a solo at either end is still heard near the middle. Wider settings are the player's choice on
//! the dial.
//!
//! The pan law preserves the mono sum. A note at position `p` gets `1 - p` of its level on the
//! left and `1 + p` on the right, so the two channels summed and halved are exactly the note: the
//! mono signal without spread. A constant-power law cannot also do that: keeping `L² + R²`
//! constant and keeping `L + R` constant agree only at the centre. The power through two
//! loudspeakers rises by `1 + p²`: 0.46 dB at the keyboard's ends at the default, 3.0 dB at full
//! width (derived from the law, and measured by `the_ends_of_the_keyboard_stay_near_the_middle`
//! and `at_the_full_width_the_ends_are_hard_to_each_side`).
//!
//! The caller adds every note into the mono sum as usual and, beside it, into a second sum
//! weighted by each note's pan position. [`apply`] then turns the two sums into left and right
//! channels. One weighted sum per block, rather than two channels per voice, keeps it cheap.

use crate::op::Key;
use crate::ramp::ramp;

crate::bounded! {
    /// The spread amount, from zero to full width: how far from the centre towards a side the
    /// keyboard's ends are placed, as `(R - L) / (R + L)` of the note's level. At 1 the lowest key
    /// is hard left and the highest hard right.
    ///
    /// Zero is off: the caller then produces no second channel at all, and the output is exactly
    /// the mono signal.
    #[derive(Default)]
    pub struct Spread(f64) where |amount| (0.0..=1.0).contains(&amount);
}

impl Spread {
    /// No spread: every note in the centre.
    pub const OFF: Self = Self(0.0);

    /// The default: the keyboard's ends a third of the way from the centre to a side.
    ///
    /// A chosen figure. At a third the far channel is half the level of the near one, 6 dB apart,
    /// which places a note clearly off-centre without putting it in one ear.
    pub const OPENS_AT: Self = Self(1.0 / 3.0);

    /// Full width: the keyboard's ends hard left and right.
    pub const WIDEST: Self = Self(1.0);

    /// The spread nearest a control's position: clamped between zero and full width, and off for
    /// a value that is not finite, the one answer that cannot carry a fault into the audio.
    ///
    /// The conversion for a value arriving from a dial, a settings file or another thread, where
    /// [`Spread::new`] would refuse it.
    #[must_use]
    pub fn nearest(amount: f64) -> Self {
        if amount.is_finite() {
            Self(amount.clamp(0.0, 1.0))
        } else {
            Self::OFF
        }
    }

    /// Whether this places every note in the centre.
    #[must_use]
    pub fn changes_nothing(self) -> bool {
        self.0 <= 0.0
    }
}

/// A key's pan position at full width, from -1 (hard left) to 1 (hard right).
///
/// Linear across an 88-key keyboard, [`Key::LOWEST_ON_A_PIANO`] to [`Key::HIGHEST_ON_A_PIANO`]:
/// its middle is the centre, and each key moves the note the same distance. Keys beyond either end
/// sit at that end.
#[must_use]
pub fn place_of(key: Key) -> f64 {
    let lowest = f64::from(Key::LOWEST_ON_A_PIANO.get());
    let highest = f64::from(Key::HIGHEST_ON_A_PIANO.get());
    let middle = f64::midpoint(lowest, highest);
    let half = (highest - lowest) / 2.0;
    ((f64::from(key.get()) - middle) / half).clamp(-1.0, 1.0)
}

/// Turn the mono sum and the position-weighted sum into left and right channels.
///
/// `left` arrives holding the mono sum and leaves holding the left channel; `right` is written
/// with the right channel; `weighted` is every note added in at [`place_of`] its key. The spread
/// is ramped linearly across the block from `from` to `to`, so that turning the dial does not
/// click. Buffers of unequal length are processed as far as the shortest goes.
///
/// The two channels sum to twice the mono sum: the left loses exactly what the right gains.
///
/// implements: CAP.ENGINE.RENDER.SPREAD
pub fn apply(left: &mut [f64], right: &mut [f64], weighted: &[f64], from: Spread, to: Spread) {
    let samples = left.len().min(right.len()).min(weighted.len());
    let amounts = ramp(from.get(), to.get(), samples);
    for (((left, right), weighted), amount) in left
        .iter_mut()
        .zip(right.iter_mut())
        .zip(weighted)
        .zip(amounts)
    {
        let moved = weighted * amount;
        let middle = *left;
        *left = middle - moved;
        *right = middle + moved;
    }
}

#[cfg(test)]
mod tests;
