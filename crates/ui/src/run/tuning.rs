//! The Pitch control: an operator's ratio to the note as three bands, or a fixed frequency, and
//! the DX7 detune beside it. `CAP.UI.OPERATOR.PITCH`.

use phaisor_engine::graph::Operator;
use phaisor_engine::op::{Frequency, FrequencyRatio, Tuning};
use serde::Serialize;
use tauri::State;

use super::said::Refusal;
use super::{Held, OperatorNumber, Setting, View, change, on_the_reading};
use crate::pitch;
use crate::steps::whole_step;

#[cfg(test)]
mod tests;

/// One ratio, as its three bands.
#[derive(Serialize)]
pub(super) struct PitchBandsView {
    /// Which coarse step, as an index into the list.
    pub(super) step: usize,
    /// Where that step sits along the coarse band, from 0 to 1.
    pub(super) coarse_at: f64,
    /// What the fine band multiplies by.
    pub(super) fine: f64,
    /// Where that sits along the fine band.
    pub(super) fine_at: f64,
    /// How far the detune band shifts it, in cents.
    pub(super) cents: f64,
    /// Where that sits along the detune band.
    pub(super) detune_at: f64,
}

/// One band's shape, as the page needs it to draw and work the control. Every number the page
/// uses to move a control comes from here, so the rule lives in `crate::band` alone.
#[derive(Serialize)]
pub(super) struct BandView {
    /// How many detents, or zero where the band moves continuously.
    pub(super) stops: usize,
    /// Whether the two ends are the same position.
    pub(super) wraps: bool,
    /// The default position: where the band opens, and where a double-click returns it.
    pub(super) home: f64,
    /// Where this band carries marks, each as a position and a strength.
    pub(super) marks: Vec<MarkView>,
}

/// One mark on one band, for the page to draw.
#[derive(Serialize)]
pub(super) struct MarkView {
    pub(super) at: f64,
    /// `plain`, `strong` or `home`.
    pub(super) strength: &'static str,
}

/// What the ratio bands span, so the page can turn a position into a reading.
#[derive(Serialize)]
pub(super) struct PitchView {
    /// Every coarse step, in order.
    pub(super) steps: Vec<f64>,
    /// The fine band's lowest multiplier.
    pub(super) fine_lowest: f64,
    /// The fine band's span.
    pub(super) fine_span: f64,
    /// The detune band's reach either way, in cents.
    pub(super) detune_cents: f64,
    /// How many hundredths of a decade the fixed-frequency band spans. See
    /// [`crate::pitch::FIXED_HUNDREDTHS`] for why the band is in decades.
    pub(super) fixed_hundredths: f64,
    /// The lowest and highest fixed frequency, in hertz.
    pub(super) fixed_lowest: f64,
    pub(super) fixed_highest: f64,
    /// The fixed frequency an operator starts at when switched to Fixed, and where a double-click
    /// on its control returns it.
    pub(super) fixed_opens_at: f64,
}

const CENTS_STEPS: f64 = 100.0;

/// Set an operator's ratio from the three bands the interface offers.
///
/// The page sends the bands and this combines them, so the arithmetic joining coarse, fine and
/// detune lives in one tested place. The saved patch holds the single ratio this produces: the
/// bands are a way of entering a ratio, not three parameters.
///
/// implements: CAP.UI.OPERATOR.PITCH
/// uses: CAP.PATCH.IMPORT
#[tauri::command]
pub(super) fn set_pitch_bands(
    which: OperatorNumber,
    step: usize,
    fine: f64,
    cents: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_pitch_bands(which.operator(), step, fine, cents);
    })
}

/// Set an operator to a fixed frequency in hertz, whatever note is played.
///
/// A switch as well as a setting: a ratio operator becomes fixed, and its three ratio bands are
/// not kept aside but recovered from the ratio when it returns to Ratio, so a saved patch keeps
/// one number per operator.
///
/// implements: CAP.UI.OPERATOR.PITCH
/// uses: CAP.PATCH.IMPORT
#[tauri::command]
pub(super) fn set_fixed_cycles(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_fixed_cycles(which.operator(), value);
    })
}

/// Return an operator from Fixed to Ratio.
///
/// It comes back at whatever the three ratio bands on screen read, not at a remembered value the
/// player cannot see. A fixed-frequency operator's bands read a ratio of 1, so switching to Fixed
/// and straight back gives an operator at the note's own frequency.
///
/// implements: CAP.UI.OPERATOR.PITCH
#[tauri::command]
pub(super) fn set_ratio_mode(
    which: OperatorNumber,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_ratio_mode(which.operator());
    })
}

/// Set an operator's DX7 detune: the Detune dial.
///
/// A control of its own, beside the Pitch control and not inside it; the Pitch control's three
/// bands are untouched by it.
///
/// It reaches a fixed-frequency operator as well. Such an operator has no ratio to detune, but the
/// reference renderer shifts it by a plain ratio above 0, up to 6.74 cents, measured through all
/// fifteen settings at two frequencies a decade apart; 126 of the 1,312 patches in the collection
/// of 41 DX7 banks use it. The setting is packed in the same four bits for both kinds of
/// frequency, so one control serves both and the screen says where it is inactive.
///
/// There is no `uses:` line for the engine's detune: the arithmetic lives in
/// `phaisor_engine::op::Detune`, and `CMP.ENGINE.OP` declares no capability for it, the same gap
/// as for `CAP.ENGINE.WAVE.TRAVEL`, reported in `CMP.UI`'s wiring notes.
///
/// implements: CAP.UI.OPERATOR.PITCH
#[tauri::command]
pub(super) fn set_detune(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_detune(which.operator(), value);
    })
}

impl Setting {
    /// The work of the `set_pitch_bands` command: one operator's three ratio bands where the
    /// player put them.
    ///
    /// The fine and detune rings are held on their readings' steps, five decimal places and two,
    /// so the numbers read off the dial are the setting (`ST.SCREEN.04` criterion 2). The fine step
    /// is `phaisor_patch::reading`'s, which an imported patch is put on too.
    pub(super) fn set_pitch_bands(
        &mut self,
        operator: Operator,
        step: usize,
        fine: f64,
        cents: f64,
    ) {
        let place = operator.index();
        let asked = pitch::held(pitch::PitchBands {
            step,
            fine: phaisor_patch::reading::fine_on_the_reading(fine),
            cents: on_the_reading(cents, CENTS_STEPS),
        });
        let split = self.in_hand_mut();
        split.pitch_bands[place] = asked;
        split.patch.operators[place].tuning = Tuning::Ratio {
            ratio: FrequencyRatio::new(pitch::pitch_of(asked))
                .expect("the three bands give a positive ratio"),
            // Kept: the DX7 detune has its own dial, and turning one control must not move
            // another.
            detune: shift_of(&split.patch.operators[place].tuning),
        };
    }

    /// The work of the `set_fixed_cycles` command.
    ///
    /// Held inside the range the DX7's own formula reaches, 1 Hz to about 9,772 Hz, rather than
    /// refused, as `ST.PATCH.03` criterion 4 asks: a value outside what the instrument can sound
    /// settles at the nearest it can, and the screen then shows that value.
    pub(super) fn set_fixed_cycles(&mut self, operator: Operator, value: f64) {
        let place = operator.index();
        // Held on the reading's step, six significant figures (`ST.SCREEN.04` criterion 2),
        // by the rule an imported fixed frequency is held by. The top of the band is not on a
        // step and is kept reachable as itself.
        let cycles = if value.is_nan() {
            pitch::FIXED_LOWEST
        } else if value >= pitch::fixed_highest() {
            pitch::fixed_highest()
        } else {
            phaisor_patch::reading::cycles_on_the_reading(value)
                .clamp(pitch::FIXED_LOWEST, pitch::fixed_highest())
        };
        if let Some(fixed) = Frequency::new(cycles) {
            // The DX7 detune is kept, whether the operator had a ratio or a fixed frequency.
            let shift = shift_of(&self.patch().operators[place].tuning);
            self.patch_mut().operators[place].tuning = Tuning::Fixed {
                at: fixed,
                detune: shift,
            };
        }
    }

    /// The work of the `set_ratio_mode` command.
    pub(super) fn set_ratio_mode(&mut self, operator: Operator) {
        let place = operator.index();
        self.patch_mut().operators[place].tuning = Tuning::Ratio {
            ratio: FrequencyRatio::new(pitch::pitch_of(self.in_hand().pitch_bands[place]))
                .expect("the three bands give a positive ratio"),
            detune: shift_of(&self.patch().operators[place].tuning),
        };
    }

    /// The work of the `set_detune` command: −7 to +7 in whole steps, the DX7's range, a value from
    /// the screen rounded and held inside it rather than refused.
    pub(super) fn set_detune(&mut self, operator: Operator, value: f64) {
        let place = operator.index();
        let furthest = phaisor_engine::op::Detune::FURTHEST;
        let steps = whole_step(value, -furthest..=furthest, 0);
        let shift = phaisor_engine::op::Detune::new(steps)
            .expect("a whole step held inside the detune's own range is a detune");
        // Only the detune changes; the ratio or fixed frequency stays.
        self.patch_mut().operators[place].tuning = match self.patch().operators[place].tuning {
            Tuning::Ratio { ratio, .. } => Tuning::Ratio {
                ratio,
                detune: shift,
            },
            Tuning::Fixed { at, .. } => Tuning::Fixed { at, detune: shift },
        };
    }
}

fn marks_view(marks: &[crate::marks::Mark]) -> Vec<MarkView> {
    marks
        .iter()
        .map(|mark| MarkView {
            at: mark.at,
            strength: match mark.strength {
                crate::marks::Strength::Plain => "plain",
                crate::marks::Strength::Strong => "strong",
                crate::marks::Strength::Home => "home",
            },
        })
        .collect()
}

fn band_view(band: &crate::band::Band, marks: Vec<MarkView>) -> BandView {
    BandView {
        stops: band.stops().unwrap_or(0),
        wraps: band.wraps(),
        home: band.home(),
        marks,
    }
}

/// The ratio the ratio rings should show for an operator.
///
/// A fixed-frequency operator has no ratio, and the rings show the plainest setting, 1, rather than
/// a number invented from its frequency.
pub(super) fn bands_ratio(tuning: Tuning) -> f64 {
    tuning.ratio().map_or(1.0, FrequencyRatio::get)
}

/// The DX7 detune a tuning carries, whether it is a ratio or a fixed frequency.
///
/// One answer for both, because the DX7 stores one setting for both. The engine keeps
/// [`Tuning::detune`] and [`Tuning::fixed_detune`] apart, since the two obey different rules;
/// the screen has one control and shows what the operator carries however its frequency is set.
///
/// A frequency control changes the frequency and nothing else, and four fifths of the patches in
/// the collection of 41 DX7 banks use detune, so every frequency change keeps it through this
/// function, including a switch between Ratio and Fixed in either direction.
pub(super) fn shift_of(tuning: &Tuning) -> phaisor_engine::op::Detune {
    match *tuning {
        Tuning::Ratio { detune, .. } | Tuning::Fixed { detune, .. } => detune,
    }
}

/// One operator's ratio bands, as the Pitch control shows them.
pub(super) fn pitch_bands_view(split: pitch::PitchBands) -> PitchBandsView {
    PitchBandsView {
        step: split.step,
        coarse_at: pitch::position_of_step(split.step),
        fine: split.fine,
        fine_at: pitch::position_of_fine(split.fine),
        cents: split.cents,
        detune_at: pitch::position_of_cents(split.cents),
    }
}

/// The shapes of the Pitch control's bands, in the order coarse, fine, detune, fixed.
pub(super) fn bands_view() -> Vec<BandView> {
    vec![
        band_view(
            &pitch::coarse_band(),
            marks_view(&crate::marks::coarse_pitch()),
        ),
        band_view(&pitch::fine_band(), marks_view(&crate::marks::fine_pitch())),
        band_view(&pitch::detune_band(), marks_view(&crate::marks::detune())),
        // The fixed frequency, shown in place of the three above. It carries no marks: which
        // fixed frequency is useful depends on what the patch is imitating.
        band_view(&pitch::fixed_band(), Vec::new()),
    ]
}

/// What the Pitch control's bands span.
pub(super) fn pitch_view() -> PitchView {
    PitchView {
        steps: pitch::coarse_steps().to_vec(),
        fine_lowest: pitch::FINE_LOWEST,
        fine_span: pitch::FINE_HIGHEST - pitch::FINE_LOWEST,
        detune_cents: pitch::DETUNE_CENTS,
        fixed_hundredths: pitch::FIXED_HUNDREDTHS,
        fixed_lowest: pitch::FIXED_LOWEST,
        fixed_highest: pitch::fixed_highest(),
        fixed_opens_at: pitch::FIXED_OPENS_AT,
    }
}
