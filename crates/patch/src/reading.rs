//! The display steps the screen reads an operator's frequency, waveform, Level, Modulation and
//! Feedback to, so that an imported patch arrives on them.
//!
//! `ST.SCREEN.04` criterion 2 asks that a number read off the screen and typed back gives exactly
//! the setting it was read from. A value between two display steps reads as the nearer one, and
//! typed back becomes that one. So an imported patch is quantised to those steps as it is
//! imported, and every reading of it types back exactly. This file is the one place the coarse
//! ratios and the fine and fixed-frequency steps are defined; the interface quantises what a person
//! types by the same functions.
//!
//! What quantising costs the patch is measured over every setting the DX7 can hold and every bank
//! in a collection of DX7 banks (`PHAISOR_DX7_COLLECTION`): the largest frequency change and the
//! largest change in a waveform control are asserted by
//! `an_imported_pitch_moves_by_no_more_than_its_bound` and
//! `an_imported_shape_moves_by_no_more_than_its_bound`, in `crates/patch/src/reading/tests.rs`,
//! which hold the bounds.
//!
//! implements: CAP.PATCH.IMPORT

use std::sync::LazyLock;

use phaisor_engine::op::ModulationIndex;
use phaisor_engine::render::Level;

use crate::OperatorSetting;

/// The number of steps per unit on the fine frequency ring: it reads to five decimal places.
///
/// Five places, not four: quantised to four places, an imported ratio moves by up to 0.086 cents;
/// to five, by at most 0.0087 cents, over all 3,200 coarse and fine settings the DX7 can hold.
/// Measured by `an_imported_pitch_moves_by_no_more_than_its_bound`.
pub const FINE_STEPS: f64 = 100_000.0;

/// The number of significant figures a fixed frequency reads to, in hertz.
///
/// Significant figures rather than decimal places, because a fixed frequency runs from 1 Hz to
/// 9,772 Hz and what is heard is the ratio, not the difference. Six figures keep every fixed
/// frequency the DX7 can hold within 0.0064 cents; two decimal places would move 1 Hz by 7.2 cents.
/// Measured over all 400 fixed settings by `an_imported_pitch_moves_by_no_more_than_its_bound`.
pub const FIXED_FIGURES: i32 = 6;

/// Every ratio the coarse frequency ring steps through, in ascending order.
///
/// Three kinds:
///
/// - Whole numbers, 1 to 32: the harmonic series. An operator at a whole-number ratio adds a
///   harmonic rather than an inharmonic partial, the usual way to brighten a tone without making it
///   clangorous.
/// - Simple fractions below 1, from 1/8 to 1/2. A modulator below the note's frequency deepens
///   the tone, and a simple fraction keeps the result periodic.
/// - Simple ratios between, such as 3/2 and 4/3, the intervals of ordinary harmony.
///
/// Irrational ratios are deliberately absent. They are the ones for bells and metallic tones, and a
/// person who wants one wants it precisely because it is not a simple number; the fine ring reaches
/// them.
///
/// Whole numbers run to 32 because a stepped ring has to cover its own range.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn coarse_steps() -> &'static [f64] {
    /// Worked out once, on first use.
    static STEPS: LazyLock<Vec<f64>> = LazyLock::new(worked_out_coarse_steps);
    &STEPS
}

/// The coarse steps [`coarse_steps`] gives, worked out from the ratios they are made of.
fn worked_out_coarse_steps() -> Vec<f64> {
    /// The smallest and largest ratio a coarse step may be.
    const LOWEST: f64 = 0.125;
    const HIGHEST: f64 = 32.0;
    let mut values: Vec<f64> = (1..=32).map(f64::from).collect();
    values.extend([2.0, 3.0, 4.0, 5.0, 6.0, 8.0].map(|under| 1.0 / under));
    values.extend(
        [
            (2.0, 3.0),
            (3.0, 4.0),
            (4.0, 3.0),
            (3.0, 2.0),
            (5.0, 4.0),
            (5.0, 3.0),
            (5.0, 2.0),
            (7.0, 4.0),
            (7.0, 2.0),
            (9.0, 2.0),
        ]
        .map(|(top, bottom)| top / bottom),
    );
    values.retain(|value| (LOWEST..=HIGHEST).contains(value));
    values.sort_by(f64::total_cmp);
    values.dedup_by(|a, b| (*a - *b).abs() < f64::EPSILON);
    values
}

/// The largest coarse step at or below a ratio, as an index into [`coarse_steps`]: the coarse step
/// the screen splits that ratio onto. The lowest step for a ratio below every step.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn coarse_step_under(ratio: f64, steps: &[f64]) -> usize {
    steps
        .iter()
        .rposition(|value| *value <= ratio * (1.0 + f64::EPSILON))
        .unwrap_or(0)
}

/// A fine multiplier quantised to the step its ring reads to. See [`FINE_STEPS`].
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn fine_on_the_reading(fine: f64) -> f64 {
    (fine * FINE_STEPS).round() / FINE_STEPS
}

/// A fixed frequency quantised to the step its reading shows. See [`FIXED_FIGURES`]. A value that
/// is not finite, or is at or below 0, is returned unchanged for the caller to handle.
///
/// This returns exactly what the typed reading parses to: the frequency is scaled by an exact power
/// of ten, rounded to a whole number and divided by the same power, one correctly rounded division
/// of two exact numbers, which is the `f64` nearest the decimal shown.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn cycles_on_the_reading(cycles: f64) -> f64 {
    if !cycles.is_finite() || cycles <= 0.0 {
        return cycles;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the logarithm of a pitch is a small whole number once floored"
    )]
    let places = FIXED_FIGURES - 1 - cycles.log10().floor() as i32;
    if places >= 0 {
        let scale = 10.0_f64.powi(places);
        (cycles * scale).round() / scale
    } else {
        let scale = 10.0_f64.powi(-places);
        (cycles / scale).round() * scale
    }
}

/// A frequency ratio quantised to the screen's three frequency rings: the coarse step the screen
/// splits it onto, times a fine multiplier quantised to the fine ring's step, with no detune.
///
/// The screen does the same, so the two agree: it splits the ratio onto the same coarse step and
/// shows the fine multiplier to [`FINE_STEPS`]; typed back, that multiplier is quantised to the
/// same step and multiplied by the same coarse ratio, which is this value.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn ratio_on_the_rings(ratio: f64) -> f64 {
    let steps = coarse_steps();
    let coarse = steps[coarse_step_under(ratio, steps)];
    coarse * fine_on_the_reading(ratio / coarse)
}

/// The waveform an imported operator plays: the most sine-like waveform, moved to the nearest one
/// the four waveform dials can describe, as the instrument's own opening operator is.
///
/// Written out rather than computed here, because computing it inverts the Knot dial's travel,
/// which belongs to the interface. `an_imported_shape_is_the_opening_shape_on_the_dials`, in the
/// interface, asserts bit for bit that these are the controls it computes. Against the raw
/// `phaisor_engine::wave::MOST_LIKE_A_SINE`, the second control moves from 0.180288525753 to
/// 0.180288461538462, 6.4e-8 of its range, and the other three by under 3e-16; bounded by
/// `an_imported_shape_moves_by_no_more_than_its_bound`. The Knot is exactly half a cycle, the far
/// end of the narrowed Knot dial.
pub const SINE_ON_THE_DIALS: [f64; 4] = [
    0.5,
    0.180_288_461_538_462_3,
    0.249_999_999_999_999_72,
    0.750_000_000_000_000_8,
];

/// The lowest level quantised to a step rather than to off, in dB relative to the DX7's full output
/// level, which is an envelope level's full and an operator's Level of 1.
pub const LEVEL_FLOOR_DECIBELS: f64 = -90.0;

/// An amplitude in dB relative to full, rounded to 0.1 dB, or `None` below the floor.
///
/// The arithmetic both readings share, written once so that an amplitude one quantised quantises to
/// the same step through the other, to the bit.
fn tenths_of_a_decibel(strength: f64) -> Option<f64> {
    if strength.is_nan() || strength <= 0.0 {
        return None;
    }
    let tenths = (20.0 * strength.log10() * 10.0).round() / 10.0;
    if tenths < LEVEL_FLOOR_DECIBELS {
        return None;
    }
    Some(tenths)
}

/// What an envelope level reads: dB below full, to 0.1 dB, or `None` where it is off.
///
/// 0.1 dB is the step the envelope level dials read and accept (`CMP.UI.DIAL`), on the operator
/// Level's fader taper. An operator's Level reads relative to the maximum an operator can have
/// instead: [`level_reading`].
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn level_decibels(strength: f64) -> Option<f64> {
    tenths_of_a_decibel(strength).map(|tenths| tenths.min(0.0))
}

/// What an operator's Level reads: dB below the maximum an operator can have, to 0.1 dB, or `None`
/// where it is off. The top of the dial, `0.0 dB`, is [`Level::LOUDEST`]: the DX7's full output
/// level raised by what Vel sens 7 adds at maximum velocity, so a Level at the DX7's full output
/// reads −5.3 dB.
///
/// It reads the step [`level_on_the_reading`] quantises the amplitude to, so an amplitude on a step
/// reads that step and typed back gives it exactly, and one between two steps, as a patch file
/// edited by hand can hold, reads as the nearer. The steps are 0.1 dB steps of the DX7's full
/// output level, and [`Level::LOUDEST`] is not a whole number of steps above it, so a reading sits
/// 0.03 dB below the step it names. That is inside the 0.05 dB any reading to 0.1 dB carries, and
/// is the cost of anchoring the steps at the DX7's full output level, for the reason
/// [`level_on_the_reading`] gives.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn level_reading(strength: f64) -> Option<f64> {
    let held = level_on_the_reading(strength);
    if held <= 0.0 {
        return None;
    }
    Some(((20.0 * (held / Level::LOUDEST.get()).log10() * 10.0).round() / 10.0).min(0.0))
}

/// An amplitude quantised to the steps the Level dial reads: 0.1 dB steps of the DX7's full output
/// level up to [`Level::LOUDEST`], which is a step of its own, and 0 below
/// [`LEVEL_FLOOR_DECIBELS`].
///
/// Every Level is quantised here: by the dial, by a level typed in dB, and by the import and
/// anything else that builds an operator through [`on_the_readings`], so that every reading of a
/// Level types back exactly (`ST.SCREEN.04` criterion 2). It moves an imported Level by at most
/// 0.05 dB, asserted by `an_imported_level_moves_by_no_more_than_a_twentieth_of_a_decibel`. An
/// amplitude at or below the DX7's full output level quantises to a whole number of 0.1 dB steps
/// below that level, so where it lands does not depend on [`Level::LOUDEST`].
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn level_on_the_reading(strength: f64) -> f64 {
    let loudest = Level::LOUDEST.get();
    if strength >= loudest {
        return loudest;
    }
    tenths_of_a_decibel(strength).map_or(0.0, |tenths| 10.0_f64.powf(tenths / 20.0).min(loudest))
}

/// The number of steps per unit of an operator's Modulation and Feedback: they read to four
/// decimal places.
pub const AMOUNT_STEPS: f64 = 10_000.0;

/// A Modulation or Feedback amount quantised to the 0.0001 step it reads to, so that its reading
/// types back exactly. It moves an imported or raised amount by at most half a step, bounded by
/// `an_imported_operator_plays_as_the_dx7_played_it_at_every_velocity`.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn amount_on_the_reading(amount: f64) -> f64 {
    (amount * AMOUNT_STEPS).round() / AMOUNT_STEPS
}

/// An operator with its Level, Modulation and Feedback each quantised to the step its reading
/// shows.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn on_the_readings(setting: OperatorSetting) -> OperatorSetting {
    OperatorSetting {
        level: Level::nearest(level_on_the_reading(setting.level.get())),
        amount: ModulationIndex::new(amount_on_the_reading(setting.amount.get()))
            .unwrap_or(ModulationIndex::NONE),
        feedback: ModulationIndex::new(amount_on_the_reading(setting.feedback.get()))
            .unwrap_or(ModulationIndex::NONE),
        ..setting
    }
}

#[cfg(test)]
mod tests;
