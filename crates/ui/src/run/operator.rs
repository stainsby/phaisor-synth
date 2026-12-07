//! One operator's panels: its waveform, Level, Modulation, Feedback, LFO depth and envelope,
//! shared across the operators selected. `CAP.UI.OPERATOR.CONTROLS`, `CAP.UI.OPERATOR.SHOW` and
//! `CAP.UI.OPERATOR.ENVELOPE`.

use crate::convert::whole_count;
use phaisor_engine::graph::Operator;
use phaisor_engine::lfo::AmpModSensitivity;
use phaisor_engine::op::{FrequencyRatio, ModulationIndex, RateScaling, Tuning};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Orientation, fold_oriented};
use serde::{Deserialize, Serialize};
use tauri::State;

use super::level_scaling::{KeyboardView, keyboard_view};
use super::said::Refusal;
use super::tuning::{PitchBandsView, pitch_bands_view, shift_of};
use super::{
    GRAPH_HEIGHT, GRAPH_WIDTH, Held, OperatorNumber, Setting, View, change, clamped, on_the_reading,
};
use crate::controls::HOW_MANY;
use crate::decibels::gain_of;
use crate::envelope::{Part, Stage};
use crate::show::draw_oriented;
use crate::steps::whole_step;
use crate::{envelope, keyboard, pitch};

#[cfg(test)]
mod tests;

/// The operator panels, as the screen shows them: every operator's settings and the selected
/// operator's three graphs. The ranges and steps the page works the dials by never change, and are
/// in the [`Constants`](super::constants::Constants).
#[derive(Serialize)]
pub(super) struct PanelsView {
    pub(super) operators: Vec<OperatorView>,
    /// The selected operator's waveform, as an SVG drawing.
    pub(super) waveform: String,
    /// The selected operator's envelope, as an SVG drawing.
    pub(super) envelope: String,
    /// The selected operator's keyboard level scaling, as a curve in a box.
    pub(super) keyboard_drawing: String,
    /// Whether the six operators' envelopes are linked: the Envelope group's All Ops switch.
    pub(super) envelopes_linked: bool,
    /// Whether the six operators' keyboard scaling and Vel sens are linked: the Keyboard scaling
    /// group's All Ops switch.
    pub(super) keyboard_scaling_linked: bool,
}

/// A dial over a range of amounts from 0: Modulation or Feedback.
#[derive(Serialize)]
pub(super) struct AmountRange {
    /// The top of its travel.
    pub(super) most: f64,
    /// Where it opens and a double-click returns it.
    pub(super) opens_at: f64,
    /// How many decimal places its reading shows: the step the setting is held on, so the reading
    /// is the setting exactly.
    pub(super) places: u8,
}

/// One operator, as the screen shows it.
#[derive(Serialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is an independent fact the page reads by name, not a state machine"
)]
pub(super) struct OperatorView {
    pub(super) which: u8,
    pub(super) carrier: bool,
    /// Whether it modulates another operator present in the patch: a connection the routing
    /// drawing shows. Modulation does nothing where it does not.
    pub(super) modulates: bool,
    /// The Level dial's position, 0 to 1 along its travel.
    pub(super) level: f64,
    /// What the Level dial reads: dB below full to one decimal place, or `off`.
    pub(super) level_reads: String,
    pub(super) amount: f64,
    /// Feedback: how much of its own output modulates its own phase.
    pub(super) feedback: f64,
    /// Amplitude modulation sensitivity, 0 to 3: the LFO depth dial. A setting of the operator,
    /// not of the instrument, so it sits beside the operator's other amounts.
    pub(super) amp_mod_sensitivity: u8,
    pub(super) controls: [f64; HOW_MANY],
    /// Whether the Invert switch is on: the waveform inverted.
    pub(super) inverted: bool,
    /// Whether the Reverse switch is on: the waveform reversed in time.
    pub(super) reversed: bool,
    /// The envelope's four rates and then its four levels, in the order the controls are shown,
    /// each as a control value from 0 to 1: a level as its position along the fader.
    pub(super) envelope: [f64; 8],
    /// What the envelope's four level dials read: dB below full to one decimal place, or `off`.
    pub(super) envelope_level_reads: [String; 4],
    /// Its frequency ratio to the note, or `None` for a fixed-frequency operator.
    pub(super) ratio: Option<f64>,
    /// Its fixed frequency in hertz, or `None` for a ratio operator.
    ///
    /// Exactly one of this and `ratio` carries a value, which tells the screen which of the two
    /// frequency controls to show. A fixed-frequency operator has no coarse or fine ratio, so
    /// neither is drawn: greyed out, they would say the settings exist. Detune exists for both
    /// kinds of frequency and is drawn for both.
    pub(super) fixed_cycles: Option<f64>,
    /// The fixed frequency's position along its band, from 0 to 1, or `None` for a ratio
    /// operator. Computed here, like the band positions, so the decade-step arithmetic has one
    /// home: [`crate::pitch::position_of_fixed_cycles`].
    pub(super) fixed_at: Option<f64>,
    /// Rate scaling, 0 to 7: how strongly the envelope's four rates increase towards the top of
    /// the keyboard. One setting for the whole envelope, as on the DX7.
    pub(super) rate_scaling: u8,
    /// The DX7 detune of this operator, −7 to +7.
    ///
    /// Carried for both ratio and fixed frequency, as the DX7 packs it for both (byte 12, bits 3
    /// to 6). The reference renderer shifts a fixed-frequency operator too, as measured, so the
    /// engine does; [`Self::detune_does_nothing`] says where it has no effect.
    ///
    /// It is not the cents band of the ratio control and cannot share a control with it: the
    /// cents band shifts an operator by a constant amount at every key, this one shrinks as the key
    /// rises, and for a fixed-frequency operator it is a plain ratio.
    pub(super) detune: i8,
    /// Whether the detune currently does nothing, so the screen can grey it out and say why.
    ///
    /// True only for a fixed-frequency operator with detune at or below 0. The reference
    /// renderer's fixed-frequency branch adds nothing to the frequency there and 0.9625 cents a
    /// step above it, so eight of the fifteen settings sound identical on such an operator;
    /// measured, not only read.
    ///
    /// The control still offers all fifteen: a patch imported with a fixed-frequency operator at
    /// −3 must read −3 when it comes back (`ST.PATCH.03` criterion 11), and a narrower range would
    /// rewrite it on loading. The screen greys the setting out instead, as it does Level,
    /// Modulation and Feedback.
    pub(super) detune_does_nothing: bool,
    /// This operator's keyboard level scaling: the break point, and a depth and a curve on each
    /// side. Five settings that only mean something together, so they travel as one value and are
    /// drawn as one graph. 27.9% of the DX7's factory operators use them.
    pub(super) keyboard: KeyboardView,
    /// Velocity sensitivity, 0 to 7: the Vel sens dial. Just over half the operators in the
    /// DX7's factory banks set something other than 0.
    pub(super) velocity: u8,
    /// The three ratio bands that produce `ratio`, recovered from it rather than stored, so a
    /// saved patch keeps one number per operator.
    pub(super) pitch_bands: PitchBandsView,
}

/// How many decimal places the Modulation and Feedback readings show. Both settings are held on
/// that step, so the number read off the dial is the setting (`ST.SCREEN.04` criterion 2).
const AMOUNT_PLACES: u8 = 4;

/// The step the Modulation and Feedback settings are held on, as steps per unit.
const AMOUNT_STEPS: f64 = 10_000.0;

/// The top of the Modulation dial: a modulation index of 8.
const MODULATION_MOST: f64 = 8.0;

/// Where the Modulation dial opens and a double-click returns it: the modulation index a new
/// operator opens with.
pub(super) const MODULATION_OPENS_AT: f64 = 1.0;

/// The top of the Feedback dial. An imported DX7 patch reaches 1.2976: the DX7's top feedback step
/// times the modulation amount of an operator at full output level, 0.7075, raised by what Vel sens
/// 7 adds at maximum velocity, where this instrument stores it. A lower top clamps imported
/// operators above it as soon as the dial moves: at 0.5, 101 operators in the DX7 bank collection.
const FEEDBACK_MOST: f64 = 1.3;

/// The Modulation dial's range, opening value and reading, for the constants.
pub(super) fn modulation_range() -> AmountRange {
    AmountRange {
        most: MODULATION_MOST,
        opens_at: MODULATION_OPENS_AT,
        places: AMOUNT_PLACES,
    }
}

/// The Feedback dial's range, opening value and reading, for the constants.
pub(super) fn feedback_range() -> AmountRange {
    AmountRange {
        most: FEEDBACK_MOST,
        opens_at: ModulationIndex::NONE.get(),
        places: AMOUNT_PLACES,
    }
}

/// Move one of an operator's four waveform controls.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
/// uses: CAP.ENGINE.WAVE.EVALUATE
#[tauri::command]
pub(super) fn set_control(
    which: OperatorNumber,
    control: usize,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.move_control(which.operator(), control, value);
    })
}

/// One of an operator's two waveform switches, which the page names `"invert"` or `"reverse"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Switch {
    /// Invert: the waveform turned upside down.
    Invert,
    /// Reverse: the waveform played backwards in time.
    Reverse,
}

/// Set one of an operator's two waveform switches, Invert or Reverse.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
/// uses: CAP.ENGINE.WAVE.FOLD
#[tauri::command]
pub(super) fn set_switch(
    which: OperatorNumber,
    switch: Switch,
    on: bool,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.throw_switch(which.operator(), switch, on);
    })
}

/// Set an operator's output level, from a position along the Level dial's travel.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
#[tauri::command]
pub(super) fn set_level(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_level(which.operator(), value);
    })
}

/// Set an operator's output level, from dB typed into the Level dial's reading.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
#[tauri::command]
pub(super) fn set_level_decibels(
    which: OperatorNumber,
    decibels: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_level_decibels(which.operator(), decibels);
    })
}

/// Set an operator's Modulation: how much of it reaches the operators it modulates.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
#[tauri::command]
pub(super) fn set_amount(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_modulation(which.operator(), value);
    })
}

/// Set an operator's Feedback: how much of its own output modulates its own phase.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
/// uses: CAP.ENGINE.OP.FEEDBACK
#[tauri::command]
pub(super) fn set_feedback(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_feedback_amount(which.operator(), value);
    })
}

/// Set an operator's amplitude modulation sensitivity: the LFO depth dial.
///
/// implements: CAP.UI.OPERATOR.CONTROLS
#[tauri::command]
pub(super) fn set_amp_mod_sensitivity(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_operator_amp_mod_sensitivity(which.operator(), value);
    })
}

/// Set an operator's rate scaling: how much its envelope speeds up towards the top of the keyboard.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.ENGINE.OP.STRENGTH
#[tauri::command]
pub(super) fn set_rate_scaling(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_rate_scaling(which.operator(), value);
    })
}

/// Move one of an operator's eight envelope controls.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.ENGINE.OP.STRENGTH
#[tauri::command]
pub(super) fn set_envelope(
    which: OperatorNumber,
    part: usize,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.move_envelope(which.operator(), part, value);
    })
}

/// Set one of an operator's four envelope levels from dB typed into its reading.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[tauri::command]
pub(super) fn set_envelope_level_decibels(
    which: OperatorNumber,
    part: usize,
    decibels: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_envelope_level_decibels(which.operator(), part, decibels);
    })
}

/// Move one of an operator's four envelope levels by so many wheel notches, one level each.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[tauri::command]
pub(super) fn step_envelope_level(
    which: OperatorNumber,
    part: usize,
    steps: isize,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.step_envelope_level(which.operator(), part, steps);
    })
}

/// Link the six operators' envelopes, or unlink them: the Envelope group's All Ops switch.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
#[tauri::command]
pub(super) fn set_envelopes_linked(on: bool, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_envelopes_linked(on);
    })
}

impl Setting {
    /// The operator panels, drawn from this setting.
    pub(super) fn panels_view(&self) -> PanelsView {
        let showing = self.patch().operators[self.selected.index()];
        PanelsView {
            operators: Operator::ALL
                .into_iter()
                .map(|op| self.operator_view(op))
                .collect(),
            // The waveform as it sounds, Invert and Reverse included.
            waveform: draw_oriented(
                &showing.controls,
                showing.orientation,
                whole_count(GRAPH_WIDTH),
                whole_count(GRAPH_HEIGHT),
            )
            .map_or_else(|fault| fault.to_string(), |drawing| drawing.svg),
            envelope: self.envelope_graph(),
            // The keyboard level scaling graph for the operator being edited, the same size as the
            // other graphs.
            keyboard_drawing: keyboard::drawing(showing.level_scaling, GRAPH_WIDTH, GRAPH_HEIGHT),
            envelopes_linked: self.patch().envelopes_linked,
            keyboard_scaling_linked: self.patch().keyboard_scaling_linked,
        }
    }

    /// One operator, as the screen shows it.
    fn operator_view(&self, op: Operator) -> OperatorView {
        let which = op.index();
        let setting = self.patch().operators[which];
        let shift = shift_of(&setting.tuning);
        OperatorView {
            which: op.get(),
            carrier: self.algorithm().is_carrier(op),
            modulates: self.patch().present[which]
                && self.present().any(|to| self.algorithm().modulates(op, to)),
            ratio: setting.tuning.ratio().map(FrequencyRatio::get),
            fixed_cycles: match setting.tuning {
                Tuning::Fixed { at, .. } => Some(at.get()),
                Tuning::Ratio { .. } => None,
            },
            fixed_at: match setting.tuning {
                Tuning::Fixed { at, .. } => Some(pitch::position_of_fixed_cycles(at.get())),
                Tuning::Ratio { .. } => None,
            },
            rate_scaling: setting.envelope.scaling.get(),
            keyboard: keyboard_view(setting.level_scaling),
            detune: shift.get(),
            detune_does_nothing: matches!(setting.tuning, Tuning::Fixed { .. })
                && shift.cents_when_fixed() == 0.0,
            velocity: setting.velocity.get(),
            // The position along the Level dial's travel: the cube root of the level as a fraction
            // of the maximum; see `Setting::set_level`.
            level: level_travel(setting.level.get()),
            level_reads: level_reads(setting.level.get()),
            amount: setting.amount.get(),
            feedback: setting.feedback.get(),
            amp_mod_sensitivity: setting.amp_mod_sensitivity.get(),
            controls: self.in_hand().panels[which].values(),
            inverted: self.switches_shown(op).inverted,
            reversed: self.switches_shown(op).reversed,
            envelope: Part::ALL.map(|part| envelope::at(&setting.envelope, part)),
            envelope_level_reads: Stage::ALL
                .map(|stage| envelope::level_reads(&setting.envelope, Part::Level(stage))),
            pitch_bands: pitch_bands_view(self.in_hand().pitch_bands[which]),
        }
    }

    /// The work of the `set_control` command.
    pub(super) fn move_control(&mut self, operator: Operator, control: usize, value: f64) {
        let place = operator.index();
        // The switches shown are read before the controls change, because a patch from beyond
        // the narrowed dials has them only by being folded onto the dials.
        let switches = self.switches_shown(operator);
        // On the nearest step the reading shows (`ST.SCREEN.04` criterion 2).
        self.in_hand_mut().panels[place].set(control, crate::controls::on_a_step(control, value));
        // The handles are what the player moves; the control values follow from them, laid out
        // so that the whole of every handle's travel does something. Never the other way.
        self.patch_mut().operators[place].controls = self.in_hand().panels[place].as_controls();
        self.patch_mut().operators[place].orientation = switches;
        self.share_waveform();
    }

    /// Which of the two waveform switches the screen shows on for an operator.
    ///
    /// Worked out from the patch, not held beside it. An operator edited on these dials carries its
    /// switches as they are; one from beyond the narrowed dials (a HOME patch, for one) is folded
    /// onto them, and its switches are the ones folding needs (`CAP.ENGINE.WAVE.FOLD`). Either way
    /// the dials and switches play the waveform heard.
    fn switches_shown(&self, op: Operator) -> Orientation {
        let setting = self.patch().operators[op.index()];
        fold_oriented(setting.controls, setting.orientation).1
    }

    /// The work of the `set_switch` command.
    ///
    /// The operator takes the waveform the dials show, folded exactly rather than read back off
    /// the dials' steps, so a switch inverts or reverses the waveform and changes nothing else.
    /// Every other selected operator takes the whole waveform, switches included.
    fn throw_switch(&mut self, operator: Operator, switch: Switch, on: bool) {
        let place = operator.index();
        let setting = self.patch().operators[place];
        let (folded, mut switches) = fold_oriented(setting.controls, setting.orientation);
        match switch {
            Switch::Invert => switches.inverted = on,
            Switch::Reverse => switches.reversed = on,
        }
        self.patch_mut().operators[place].controls = folded;
        self.patch_mut().operators[place].orientation = switches;
        self.share_waveform();
    }

    /// Give every other selected operator the waveform of the one being edited.
    ///
    /// The whole waveform, not the one control that moved: a control-by-control copy would leave
    /// two operators sharing one value and differing in three others, which is not the same
    /// waveform. The handle positions are copied too, as they are held beside the controls.
    fn share_waveform(&mut self) {
        let hand = self.selected.index();
        let controls = self.patch().operators[hand].controls;
        let orientation = self.patch().operators[hand].orientation;
        let panel = self.in_hand().panels[hand];
        for op in self.picking() {
            if op == self.selected {
                continue;
            }
            let place = op.index();
            self.patch_mut().operators[place].controls = controls;
            self.patch_mut().operators[place].orientation = orientation;
            self.in_hand_mut().panels[place] = panel;
        }
    }

    /// The work of the `set_level` command.
    ///
    /// An operator's level decides its keyboard level scaling headroom, so the headroom is worked
    /// out again here ([`super::splits::Split::room_above_follows_the_strength`]).
    ///
    /// The control's value is a position along a fader's travel, 0 to 1, and the operator's level
    /// is that position cubed times the operator maximum, held on the step the dial reads
    /// ([`phaisor_patch::reading::level_on_the_reading`]). Half the travel is about −18 dB, a
    /// quarter about −36 dB, and the last tenth fades to silence. A travel spread evenly over the
    /// DX7's hundred output levels, 6 dB per eight steps, would put half the travel 37 dB down and
    /// make the lower half nearly silent. The top is the operator maximum: the DX7's full output
    /// level raised by what the highest Vel sens adds at maximum velocity.
    ///
    /// A movement too small to reach the next 0.1 dB step still moves by one step, in its
    /// direction. A wheel notch on the fine ring is a thousandth of the travel, under 0.1 dB near
    /// the top, and would otherwise snap back and leave the ring doing nothing.
    pub(super) fn set_level(&mut self, operator: Operator, value: f64) {
        let place = operator.index();
        let travel = clamped(value, 0.0, 1.0);
        let was = self.patch().operators[place].level.get();
        let mut strength =
            phaisor_patch::reading::level_on_the_reading(Level::LOUDEST.get() * travel.powi(3));
        let moved = travel - level_travel(was);
        #[expect(
            clippy::float_cmp,
            reason = "whether the level is exactly unchanged; any difference at all is a movement"
        )]
        let unchanged = strength == was;
        if unchanged && moved.abs() > 1e-9 {
            strength = one_tenth_along(was, moved > 0.0);
        }
        self.patch_mut().operators[place].level = Level::nearest(strength);
        self.in_hand_mut().room_above_follows_the_strength(operator);
    }

    /// The work of the `set_level_decibels` command: a Level typed in dB below the operator
    /// maximum. A value above the top is held at the top, and one below the dial's floor is off.
    pub(super) fn set_level_decibels(&mut self, operator: Operator, decibels: f64) {
        if decibels.is_nan() {
            return;
        }
        let strength = phaisor_patch::reading::level_on_the_reading(
            Level::LOUDEST.get() * gain_of(decibels.min(0.0)),
        );
        self.patch_mut().operators[operator.index()].level = Level::nearest(strength);
        self.in_hand_mut().room_above_follows_the_strength(operator);
    }

    /// The work of the `set_amount` command.
    ///
    /// Held on the reading's own step, 0.0001, so the number read off the dial is the setting
    /// (`ST.SCREEN.04` criterion 2). Every imported amount is already on that step: the import's
    /// table of measured amounts is written to four decimal places.
    pub(super) fn set_modulation(&mut self, operator: Operator, value: f64) {
        self.patch_mut().operators[operator.index()].amount =
            amount_on_the_reading(value, MODULATION_MOST);
    }

    /// The work of the `set_feedback` command.
    ///
    /// The dial's range is 0 to `FEEDBACK_MOST`, 1.3, so every imported DX7 feedback is within
    /// reach. Past about 0.5 a feedback loop stops settling on one tone for every waveform the
    /// engine's sweeps try, as the DX7's own feedback does at its top. Held on the reading's own
    /// step, 0.0001, as the import holds an imported feedback.
    pub(super) fn set_feedback_amount(&mut self, operator: Operator, value: f64) {
        self.patch_mut().operators[operator.index()].feedback =
            amount_on_the_reading(value, FEEDBACK_MOST);
    }

    /// The work of the `set_amp_mod_sensitivity` command: 0 to 3, the DX7's range, a value from
    /// the screen rounded and held inside it rather than refused.
    pub(super) fn set_operator_amp_mod_sensitivity(&mut self, operator: Operator, value: f64) {
        let setting =
            AmpModSensitivity::new(whole_step(value, 0..=AmpModSensitivity::STRONGEST.get(), 0))
                .expect("a sensitivity held inside its own range is a sensitivity");
        for target in self.reached_from(operator) {
            self.patch_mut().operators[target.index()].amp_mod_sensitivity = setting;
        }
    }

    /// The operators a movement of one operator's setting reaches: the whole selection when the
    /// operator moved is the one being edited, and otherwise that operator alone.
    ///
    /// For a setting shared one parameter at a time (Vel sens, LFO depth and each of the five
    /// keyboard level scaling settings), each operator reached takes the new value of that
    /// parameter and keeps its others.
    pub(super) fn reached_from(&self, op: Operator) -> Vec<Operator> {
        if op == self.selected {
            self.picking()
        } else {
            vec![op]
        }
    }

    /// The work of the `set_rate_scaling` command: 0 to 7 in whole steps, the DX7's range, a value
    /// from the screen rounded and held inside it rather than refused. At 0 the envelope runs at
    /// its own rates across the keyboard.
    ///
    /// Rate scaling is part of the envelope, so it is shared as the envelope is.
    pub(super) fn set_rate_scaling(&mut self, operator: Operator, value: f64) {
        let setting = whole_step(value, 0..=RateScaling::STRONGEST.get(), 0);
        self.patch_mut().operators[operator.index()]
            .envelope
            .scaling = RateScaling::new(setting)
            .expect("a rate scaling held inside its own range is a rate scaling");
        self.share_envelope();
    }

    /// The work of the `set_envelope` command.
    pub(super) fn move_envelope(&mut self, operator: Operator, part: usize, value: f64) {
        self.change_envelope(operator, part, |envelope, part| {
            envelope::set(envelope, part, value)
        });
    }

    /// The work of the `set_envelope_level_decibels` command.
    pub(super) fn set_envelope_level_decibels(
        &mut self,
        operator: Operator,
        part: usize,
        decibels: f64,
    ) {
        self.change_envelope(operator, part, |envelope, part| {
            envelope::set_decibels(envelope, part, decibels)
        });
    }

    /// The work of the `step_envelope_level` command.
    pub(super) fn step_envelope_level(&mut self, operator: Operator, part: usize, steps: isize) {
        self.change_envelope(operator, part, |envelope, part| {
            envelope::stepped(envelope, part, steps)
        });
    }

    /// Change one of an operator's eight envelope settings, numbered as the controls are shown
    /// ([`Part::ALL`]), and give the whole envelope to every other selected operator, waveforms
    /// untouched. A number past the eight names no setting and changes nothing.
    fn change_envelope(
        &mut self,
        operator: Operator,
        part: usize,
        how: impl Fn(&phaisor_engine::op::Envelope, Part) -> phaisor_engine::op::Envelope,
    ) {
        if let Some(part) = Part::ALL.get(part) {
            let place = operator.index();
            self.patch_mut().operators[place].envelope =
                how(&self.patch().operators[place].envelope, *part);
            self.share_envelope();
        }
    }

    /// Give every other selected operator the envelope of the one being edited.
    ///
    /// The whole envelope, rate scaling included. The waveform is untouched, so sharing a waveform
    /// and then an envelope does not undo the first. While the envelopes are linked (the Envelope
    /// group's All Ops switch), every operator present takes it, not only the selected ones.
    fn share_envelope(&mut self) {
        let envelope = self.patch().operators[self.selected.index()].envelope;
        let targets: Vec<Operator> = if self.patch().envelopes_linked {
            self.present().collect()
        } else {
            self.picking()
        };
        for op in targets {
            if op != self.selected {
                self.patch_mut().operators[op.index()].envelope = envelope;
            }
        }
    }

    /// The work of the `set_envelopes_linked` command: the Envelope group's All Ops switch.
    ///
    /// On, every operator takes the selected operator's envelope at once, and from then on an edit
    /// to one is made to all. Off, each keeps the envelope it has and is edited alone.
    pub(super) fn set_envelopes_linked(&mut self, on: bool) {
        self.patch_mut().envelopes_linked = on;
        if on {
            self.share_envelope();
        }
    }

    /// The envelope graph for the operator being edited: the envelope as set, unscaled.
    ///
    /// Playing never moves it: the graphs stay still during play. With rate scaling at 0 every key
    /// plays exactly this curve; with it set, keys above the bottom of the keyboard run it faster
    /// than drawn. It changes only when a control does, so it is sent with the rest of the screen.
    ///
    /// implements: CAP.UI.OPERATOR.ENVELOPE
    fn envelope_graph(&self) -> String {
        let written = self.patch().operators[self.selected.index()].envelope;
        envelope::draw(&written, GRAPH_WIDTH, GRAPH_HEIGHT)
    }
}

/// A Modulation or Feedback amount from a dial running from 0 to `most`, held on the reading's own
/// step, so the number read off the dial is the setting (`ST.SCREEN.04` criterion 2).
fn amount_on_the_reading(value: f64, most: f64) -> ModulationIndex {
    ModulationIndex::new(on_the_reading(clamped(value, 0.0, most), AMOUNT_STEPS))
        .expect("a finite amount held at or above nought is an amount")
}

/// An operator's Level as a position along its dial's travel: the cube root of the level as a
/// fraction of the operator maximum. The inverse of [`Setting::set_level`]'s taper.
fn level_travel(strength: f64) -> f64 {
    (strength.max(0.0) / Level::LOUDEST.get()).cbrt()
}

/// The level 0.1 dB above or below `strength`, on the Level dial's steps: from off, louder is the
/// quietest reading; below the quietest, quieter is off; the maximum is not exceeded.
fn one_tenth_along(strength: f64, louder: bool) -> f64 {
    use phaisor_patch::reading::{LEVEL_FLOOR_DECIBELS, level_on_the_reading, level_reading};
    let decibels = match (level_reading(strength), louder) {
        (None, true) => {
            return level_on_the_reading(gain_of(LEVEL_FLOOR_DECIBELS));
        }
        (None, false) => return 0.0,
        (Some(at), true) => (at + 0.1).min(0.0),
        (Some(at), false) => at - 0.1,
    };
    level_on_the_reading(Level::LOUDEST.get() * gain_of(decibels))
}

/// What an operator's Level dial reads: dB below the operator maximum, to one decimal place, or
/// `off`. The reading names the step the level is held on, so typed back it gives exactly that
/// level.
pub(super) fn level_reads(strength: f64) -> String {
    phaisor_patch::reading::level_reading(strength)
        .map_or_else(|| "off".to_owned(), |decibels| format!("{decibels:.1} dB"))
}
