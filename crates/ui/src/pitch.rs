//! One frequency ratio, set by the three bands of the Pitch control: `CAP.UI.OPERATOR.PITCH`.
//!
//! An operator's frequency ratio is a multiple of the note's frequency: 1 is the note itself, 2 an
//! octave above. It is set by three bands because their ranges differ by about ten thousand to one.
//!
//! - Coarse steps through the useful ratios, from 0.125 to 32. It cannot rest between two of them,
//!   so it cannot land near the note's own pitch and miss.
//! - Fine multiplies the coarse ratio by 1 to just under 2. It reaches every ratio the coarse band
//!   steps over.
//! - Detune shifts the result by up to ±25 cents, which is what makes two operators at nearly the
//!   same frequency beat slowly against each other.
//!
//! The coarse band is stepped, so it cannot miss a ratio it can only rest on; on the fine and
//! detune bands, marks show the values worth finding without taking the control away from the
//! player (see `crate::marks`).
//!
//! A saved patch holds one ratio per operator. The three bands are a way of entering it, not three
//! parameters of the patch. `split` recovers the bands from the ratio; `pitch_of` puts them
//! back together.
//!
//! The reading under each band as it moves is worked in the page, by `dials.js`, because a round
//! trip to this side for every pointer movement would lag the hand. [`fine_at`], [`cents_at`] and
//! [`fixed_cycles_at`] are the reference model that script is tested against:
//! `tests/page_arithmetic.rs` runs `dials.js` under Node and requires it to give exactly what these
//! give. The running program never calls them, and they are public only for that test.

use crate::band::Band;
use crate::convert::count_to_f64;

#[cfg(test)]
mod tests;

/// The smallest frequency ratio a control offers.
pub(crate) const LOWEST: f64 = 0.125;

/// The largest frequency ratio the coarse band reaches on its own. See [`LOWEST`].
pub(crate) const HIGHEST: f64 = 32.0;

/// The smallest the fine band multiplies by: 1, which leaves the ratio unchanged.
pub const FINE_LOWEST: f64 = 1.0;

/// The largest the fine band multiplies by, just short of 2.
///
/// Never 2 itself. At exactly 2 the fine band would reach the next octave, which every coarse step
/// already covers, and the same ratio would have two settings that look different. Stopping short
/// leaves every ratio reachable, and each one reachable one way per coarse step.
pub const FINE_HIGHEST: f64 = 1.999;

/// How far the detune band shifts the result, in cents, either way.
///
/// ±25 cents, so the whole band spans half a semitone: ten times the DX7's detune range, and far
/// more than slow beating needs.
pub const DETUNE_CENTS: f64 = 25.0;

/// The same three bands, each held inside its own range.
///
/// The bands are held as state rather than recomputed from the ratio, so nothing downstream clamps
/// them; this does it once, where they are set.
///
/// implements: CAP.UI.OPERATOR.PITCH
#[must_use]
pub(crate) fn held(split: PitchBands) -> PitchBands {
    PitchBands {
        step: split.step.min(coarse_steps().len() - 1),
        fine: hold(split.fine, FINE_LOWEST, FINE_HIGHEST, FINE_LOWEST),
        cents: hold(split.cents, -DETUNE_CENTS, DETUNE_CENTS, 0.0),
    }
}

/// How many cents make an octave.
const CENTS_IN_AN_OCTAVE: f64 = 1200.0;

/// Every ratio the coarse band steps through, in order.
///
/// Kept with the import, in `phaisor_patch::reading`, because an imported patch is put on the steps
/// this band shows, and with one list the two cannot disagree. Why these ratios and no others is
/// written there.
pub use phaisor_patch::reading::coarse_steps;

/// The three bands of a Pitch control, as the interface holds them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PitchBands {
    /// Which coarse step, as a place in [`coarse_steps`].
    pub(crate) step: usize,
    /// What the fine band multiplies by, from [`FINE_LOWEST`] to [`FINE_HIGHEST`].
    pub(crate) fine: f64,
    /// How far the detune band shifts it, in cents.
    pub(crate) cents: f64,
}

impl Default for PitchBands {
    /// The note's own pitch, exactly: a ratio of 1, no fine, no detune.
    fn default() -> Self {
        Self {
            step: coarse_steps()
                .iter()
                .position(|value| (*value - 1.0).abs() < f64::EPSILON)
                .expect("the note's own pitch is a coarse step"),
            fine: FINE_LOWEST,
            cents: 0.0,
        }
    }
}

/// The band each of the three is worked by.
///
/// implements: CAP.UI.OPERATOR.PITCH
#[must_use]
pub(crate) fn coarse_band() -> Band {
    Band::stepped(
        coarse_steps().len(),
        count_to_f64(PitchBands::default().step) / last_step(),
    )
}

/// The fine band. See [`coarse_band`].
#[must_use]
pub(crate) fn fine_band() -> Band {
    Band::continuous(0.0)
}

/// The detune band, which opens in its middle because it shifts either way. See [`coarse_band`].
#[must_use]
pub(crate) fn detune_band() -> Band {
    Band::continuous(0.5)
}

/// The band a fixed frequency is set on: continuous, opening where [`FIXED_OPENS_AT`] sits.
#[must_use]
pub(crate) fn fixed_band() -> Band {
    Band::continuous(position_of_fixed_cycles(FIXED_OPENS_AT))
}

/// The place of the last coarse step, as a number, for turning a step into a position.
fn last_step() -> f64 {
    count_to_f64(coarse_steps().len() - 1)
}

/// The frequency ratio these three bands produce.
///
/// The coarse ratio, multiplied by the fine band, shifted by the detune in cents.
///
/// implements: CAP.UI.OPERATOR.PITCH
#[must_use]
pub(crate) fn pitch_of(split: PitchBands) -> f64 {
    let steps = coarse_steps();
    let coarse = steps[split.step.min(steps.len() - 1)];
    let fine = hold(split.fine, FINE_LOWEST, FINE_HIGHEST, FINE_LOWEST);
    let cents = hold(split.cents, -DETUNE_CENTS, DETUNE_CENTS, 0.0);
    // Exactly the coarse ratio when the other two are at rest: multiplying by one and two to the
    // power zero are both exact, so `x1` is exactly `x1`.
    coarse * fine * 2.0_f64.powf(cents / CENTS_IN_AN_OCTAVE)
}

/// The three bands that produce a given frequency ratio: the reverse of [`pitch_of`].
///
/// This is what lets a saved patch keep one number per operator. The file stores the ratio, and
/// the bands are recovered from it when the patch is loaded. The split chosen is the simplest:
/// the largest coarse step at or below the ratio, the remainder on the fine band, and no detune.
/// Many splits give the same ratio and one has to be chosen, and the player reading it back
/// should see the simplest description of the setting.
///
/// implements: CAP.UI.OPERATOR.PITCH
/// uses: CAP.PATCH.IMPORT
#[must_use]
pub(crate) fn split(ratio: f64) -> PitchBands {
    let steps = coarse_steps();
    let wanted = hold(ratio, LOWEST, HIGHEST * FINE_HIGHEST, 1.0);
    // The largest step at or below the ratio. There is always one, because the lowest step is the
    // lowest ratio the control offers.
    let step = phaisor_patch::reading::coarse_step_under(wanted, steps);
    PitchBands {
        step,
        fine: (wanted / steps[step]).clamp(FINE_LOWEST, FINE_HIGHEST),
        cents: 0.0,
    }
}

/// Hold a number inside a range, with a stated answer for NaN.
fn hold(value: f64, lowest: f64, highest: f64, if_not_a_number: f64) -> f64 {
    if value.is_nan() {
        if_not_a_number
    } else {
        value.clamp(lowest, highest)
    }
}

/// Where a coarse step sits along its band, from 0 to 1.
#[must_use]
pub(crate) fn position_of_step(step: usize) -> f64 {
    count_to_f64(step.min(coarse_steps().len() - 1)) / last_step()
}

/// What the fine band reads at a position along it, and the reverse.
#[must_use]
pub fn fine_at(position: f64) -> f64 {
    FINE_LOWEST + (FINE_HIGHEST - FINE_LOWEST) * position.clamp(0.0, 1.0)
}

/// Where a fine multiplier sits along its band. See [`fine_at`].
#[must_use]
pub(crate) fn position_of_fine(fine: f64) -> f64 {
    ((fine - FINE_LOWEST) / (FINE_HIGHEST - FINE_LOWEST)).clamp(0.0, 1.0)
}

/// What the detune band reads at a position along it, in cents, and the reverse.
#[must_use]
pub fn cents_at(position: f64) -> f64 {
    (position.clamp(0.0, 1.0) - 0.5) * 2.0 * DETUNE_CENTS
}

/// Where a detune in cents sits along its band. See [`cents_at`].
#[must_use]
pub(crate) fn position_of_cents(cents: f64) -> f64 {
    (cents / (2.0 * DETUNE_CENTS) + 0.5).clamp(0.0, 1.0)
}

/// The lowest frequency a fixed-frequency operator can be set to, in Hz.
pub(crate) const FIXED_LOWEST: f64 = 1.0;

/// The frequency an operator starts at when it is switched from ratio to fixed frequency, and that
/// double-clicking its control returns it to: 440 Hz, the A above middle C.
///
/// Chosen, not measured: a ratio is relative to whatever key is played and says nothing about
/// where a fixed frequency should land, and 440 Hz is a pitch a musician recognises. The DX7
/// reinterprets its two frequency bytes as a fixed frequency instead, a consequence of how it
/// stores a patch rather than a musical choice, so that is not copied.
pub(crate) const FIXED_OPENS_AT: f64 = 440.0;

/// How many hundredths of a tenfold step the fixed band spans, at its top.
///
/// This is the DX7's own scheme rather than a range chosen here. The DX7 sets a fixed frequency as
/// a power of ten: the bottom two bits of the coarse setting choose the decade, from 1 Hz to
/// 1000 Hz, and the fine setting divides that decade into a hundred steps. So the settings run from
/// 0 to 399 hundredths, and the frequency is ten raised to that many hundredths. The import reads
/// exactly this formula out of a DX7 patch (`fixed_pitch_of` in `crates/patch/src/dx7/convert.rs`),
/// measured against the reference renderer.
///
/// The band is logarithmic rather than linear in Hz. A linear control from 1 Hz to 9,772 Hz would
/// put nine tenths of its travel above 1 kHz and leave everything below 100 Hz in its first
/// hundredth, unreachable in practice, which story `ST.WAVEFORM.02` forbids. On this band every
/// part of the travel changes the pitch by the same musical interval.
pub const FIXED_HUNDREDTHS: f64 = 399.0;

/// The highest frequency a fixed-frequency operator can be set to, in Hz: about 9,772.
///
/// Worked out from [`FIXED_HUNDREDTHS`] rather than written down, so the two can never disagree.
#[must_use]
pub fn fixed_highest() -> f64 {
    10.0_f64.powf(FIXED_HUNDREDTHS / 100.0)
}

/// What the fixed band reads at a position along it, in Hz, and the reverse.
#[must_use]
pub fn fixed_cycles_at(position: f64) -> f64 {
    if position.is_nan() {
        return FIXED_LOWEST;
    }
    10.0_f64.powf(position.clamp(0.0, 1.0) * FIXED_HUNDREDTHS / 100.0)
}

/// Where a fixed frequency sits along its band. See [`fixed_cycles_at`].
///
/// A frequency at or below the bottom of the band sits at the bottom, including one at or below
/// zero, whose logarithm is not a usable position; whatever the player types reaches this.
#[must_use]
pub fn position_of_fixed_cycles(cycles: f64) -> f64 {
    if cycles.is_nan() || cycles <= FIXED_LOWEST {
        return 0.0;
    }
    (cycles.log10() * 100.0 / FIXED_HUNDREDTHS).clamp(0.0, 1.0)
}
