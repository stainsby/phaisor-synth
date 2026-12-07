//! The Keyboard scaling group: an operator's keyboard level scaling and its velocity
//! sensitivity, shared across a selection or across every operator. `CAP.UI.OPERATOR.KEYBOARD`.

use phaisor_engine::graph::Operator;
use phaisor_engine::op::{LevelScaling, VelocitySensitivity};
use serde::Serialize;
use tauri::State;

use super::said::Refusal;
use super::{Held, OperatorNumber, Setting, View, change};
use crate::keyboard::{self, BreakSide};
use crate::steps::whole_step;

#[cfg(test)]
mod tests;

/// One operator's keyboard level scaling.
///
/// The headroom is not here: it follows from the operator's output level rather than being a
/// choice, and showing it would invite a setting that the level contradicts.
#[derive(Serialize)]
pub(super) struct KeyboardView {
    /// The break point, as a MIDI note number.
    pub(super) break_key: u8,
    /// The break point's note name, so the screen reads it as a note rather than a number.
    pub(super) break_reads: String,
    /// The scaling depth at the far end of each side, 0 to 99.
    pub(super) left_depth: u8,
    pub(super) right_depth: u8,
    /// Which of the four curves each side follows, by its index in the engine's list.
    pub(super) left_shape: usize,
    pub(super) right_shape: usize,
    /// Whether these settings currently change nothing: both depths at 0.
    ///
    /// With `asks_to_rise_with_no_room`, what the hint beside the group's heading that
    /// `CAP.UI.OPERATOR.KEYBOARD` asks for says. The page does not show that hint at present.
    pub(super) changes_nothing: bool,
    /// Whether a side has a positive curve while the operator has no headroom to get louder.
    ///
    /// An operator at full output level cannot be raised (the reference renderer and the DX7 both
    /// hold the sum at their ceiling), so a positive curve adds nothing and the graph draws a flat
    /// line, which would otherwise look like a fault. Turning the operator's Level down gives it
    /// headroom. The other half of the hint described under `changes_nothing`.
    pub(super) asks_to_rise_with_no_room: bool,
}

/// Set an operator's keyboard level scaling break point.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[tauri::command]
pub(super) fn set_keyboard_break(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_keyboard_break(which.operator(), value);
    })
}

/// Set an operator's keyboard level scaling depth on one side of the break point.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[tauri::command]
pub(super) fn set_keyboard_depth(
    which: OperatorNumber,
    side: BreakSide,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_keyboard_depth(which.operator(), side, value);
    })
}

/// Choose which of the four curves one side of the break point follows.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[tauri::command]
pub(super) fn set_keyboard_shape(
    which: OperatorNumber,
    side: BreakSide,
    shape: usize,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_keyboard_shape(which.operator(), side, shape);
    })
}

/// Link the six operators' keyboard level scaling and Vel sens, or unlink them: the Keyboard
/// scaling group's All Ops switch.
///
/// implements: CAP.UI.OPERATOR.KEYBOARD
#[tauri::command]
pub(super) fn set_keyboard_scaling_linked(
    on: bool,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_keyboard_scaling_linked(on);
    })
}

/// Set an operator's velocity sensitivity: the Vel sens dial.
///
/// Not part of the envelope, so moving it gives every selected operator this one setting and
/// leaves their envelopes alone.
///
/// implements: CAP.UI.OPERATOR.ENVELOPE
/// uses: CAP.ENGINE.OP.STRENGTH
#[tauri::command]
pub(super) fn set_velocity(
    which: OperatorNumber,
    value: f64,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.set_velocity(which.operator(), value);
    })
}

impl Setting {
    /// Change an operator's keyboard level scaling: the work of `set_keyboard_break`,
    /// `set_keyboard_depth` and `set_keyboard_shape`.
    ///
    /// `moved` sets one of the five settings and is applied to each operator reached, so each
    /// keeps its other four: an imported patch usually gives each operator its own, and moving the
    /// break point of three operators should not discard their depths and curves. (The waveform
    /// and envelope are copied whole because each is one shape.)
    ///
    /// The headroom follows from the operator's level, so it is worked out again here; see
    /// [`super::splits::Split::room_above_follows_the_strength`].
    fn change_keyboard(
        &mut self,
        operator: Operator,
        moved: impl Fn(phaisor_engine::op::LevelScaling) -> phaisor_engine::op::LevelScaling,
    ) {
        for target in self.reached_by_keyboard(operator) {
            let place = target.index();
            self.patch_mut().operators[place].level_scaling =
                moved(self.patch().operators[place].level_scaling);
            self.in_hand_mut().room_above_follows_the_strength(target);
        }
    }

    /// The work of the `set_keyboard_break` command.
    pub(super) fn set_keyboard_break(&mut self, operator: Operator, value: f64) {
        self.change_keyboard(operator, |scaling| keyboard::set_break(scaling, value));
    }

    /// The work of the `set_keyboard_depth` command.
    pub(super) fn set_keyboard_depth(&mut self, operator: Operator, side: BreakSide, value: f64) {
        self.change_keyboard(operator, |scaling| {
            keyboard::set_depth(scaling, side, value)
        });
    }

    /// The work of the `set_keyboard_shape` command.
    pub(super) fn set_keyboard_shape(&mut self, operator: Operator, side: BreakSide, shape: usize) {
        self.change_keyboard(operator, |scaling| {
            keyboard::set_shape(scaling, side, shape)
        });
    }

    /// The operators a movement of one operator's keyboard level scaling or Vel sens reaches: every
    /// operator in the patch while the Keyboard scaling group's All Ops switch is on, and otherwise
    /// as [`Setting::reached_from`].
    fn reached_by_keyboard(&self, op: Operator) -> Vec<Operator> {
        if self.patch().keyboard_scaling_linked {
            self.present().collect()
        } else {
            self.reached_from(op)
        }
    }

    /// Give every operator in the patch the keyboard level scaling and Vel sens of the one being
    /// edited: what the Keyboard scaling group's All Ops switch does as it is turned on. Each
    /// operator's headroom is worked out again, because it follows from that operator's own Level.
    fn share_keyboard_scaling(&mut self) {
        let hand = self.selected;
        let scaling = self.patch().operators[hand.index()].level_scaling;
        let velocity = self.patch().operators[hand.index()].velocity;
        let others: Vec<Operator> = self.present().filter(|op| *op != hand).collect();
        for op in others {
            self.patch_mut().operators[op.index()].level_scaling = scaling;
            self.patch_mut().operators[op.index()].velocity = velocity;
            self.in_hand_mut().room_above_follows_the_strength(op);
        }
    }

    /// The work of the `set_keyboard_scaling_linked` command: the Keyboard scaling group's All Ops
    /// switch.
    ///
    /// On, every operator takes the selected operator's keyboard level scaling and Vel sens at
    /// once, and from then on an edit to one is made to all. Off, each keeps what it has and is
    /// edited alone.
    pub(super) fn set_keyboard_scaling_linked(&mut self, on: bool) {
        self.patch_mut().keyboard_scaling_linked = on;
        if on {
            self.share_keyboard_scaling();
        }
    }

    /// The work of the `set_velocity` command: 0 to 7 in whole steps, the DX7's range, a value
    /// from the screen rounded and held inside it rather than refused.
    ///
    /// The operator's Level stays where it is: it is the level at maximum velocity, and this
    /// setting only says how much softer playing reduces it. The keyboard level scaling headroom is
    /// worked out again, because the DX7's ceiling sits below its Level by what its Vel sens adds
    /// at maximum velocity.
    pub(super) fn set_velocity(&mut self, operator: Operator, value: f64) {
        let setting = VelocitySensitivity::new(whole_step(
            value,
            0..=VelocitySensitivity::STRONGEST.get(),
            0,
        ))
        .expect("a sensitivity held inside its own range is a sensitivity");
        for target in self.reached_by_keyboard(operator) {
            self.patch_mut().operators[target.index()].velocity = setting;
            self.in_hand_mut().room_above_follows_the_strength(target);
        }
    }
}

/// Whether a side has a positive curve while the operator has no headroom to get louder.
///
/// A side counts only if its depth is above 0: at 0 the curve does nothing whichever it is.
fn asks_to_rise_with_no_room(scaling: phaisor_engine::op::LevelScaling) -> bool {
    use phaisor_engine::op::Curve;
    let rises = |curve: Curve| matches!(curve, Curve::PositiveExponential | Curve::PositiveLinear);
    scaling.headroom == 0
        && ((scaling.left.get() > 0 && rises(scaling.left_curve))
            || (scaling.right.get() > 0 && rises(scaling.right_curve)))
}

/// One operator's keyboard level scaling, as the Keyboard scaling group shows it.
pub(super) fn keyboard_view(scaling: LevelScaling) -> KeyboardView {
    KeyboardView {
        break_key: scaling.break_point.get(),
        break_reads: keyboard::key_reads(scaling.break_point.get()),
        left_depth: scaling.left.get(),
        right_depth: scaling.right.get(),
        left_shape: usize::from(u8::from(scaling.left_curve)),
        right_shape: usize::from(u8::from(scaling.right_curve)),
        changes_nothing: scaling.is_none(),
        asks_to_rise_with_no_room: asks_to_rise_with_no_room(scaling),
    }
}
