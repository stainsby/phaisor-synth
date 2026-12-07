//! The Algorithm group: which operators are in the patch, which are selected, how they are
//! routed, and the 32 DX7 algorithms. `CAP.UI.ALGORITHM.OPERATORS` and `CAP.UI.ALGORITHM.WIRE`.

use crate::convert::count_to_f64;
use phaisor_engine::graph::{
    Algorithm, CLASSIC_ALGORITHMS, OPERATORS, Operator, classic, classic_detail,
};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::op::ModulationIndex;
use phaisor_patch::OperatorSetting;
use serde::Serialize;
use tauri::State;

use super::opening::opening_operator;
use super::said::{Notice, Refusal};
use super::{ALGORITHM_HEIGHT, ALGORITHM_WIDTH, Held, OperatorNumber, Setting, View, change};
use crate::wire;

#[cfg(test)]
mod tests;

/// The Algorithm group, as the screen shows it.
#[derive(Serialize)]
pub(super) struct AlgorithmView {
    /// Which operator the Waveform and Envelope panels show, from one.
    pub(super) selected: u8,
    /// How many operators are present.
    pub(super) how_many: usize,
    /// Whether a free operator slot exists for Add op or Clone op to use.
    pub(super) room_for_another: bool,
    /// The algorithm, as an SVG drawing.
    pub(super) algorithm: String,
    /// Which operators are selected, the one being edited included, in order. Held here rather
    /// than by the page, so a selection cannot outlive an operator removed from the patch.
    pub(super) picked: Vec<bool>,
    /// Whether Clone op is enabled, which it is not while more than one operator is selected.
    pub(super) can_clone: bool,
}

/// The width one operator takes in an algorithm's drawing, in the drawing's own coordinates.
const ICON_COLUMN: f64 = 104.0;

/// The height of an algorithm's drawing as a fraction of its width: the shape of the button that
/// holds it.
const ICON_ASPECT: f64 = 0.62;

/// The size of one algorithm's drawing, in its own coordinates.
///
/// Room for the widest and deepest algorithm, six operators across and six deep. The drawing is
/// laid out in these coordinates and then scaled into its button, and the layout places boxes at
/// a fixed width, so a size too small here makes the boxes overlap rather than shrink: at 150 by
/// 150, every one of the 32 is a row of overlapping slabs.
const ICON: (f64, f64) = (
    count_to_f64(OPERATORS) * ICON_COLUMN,
    count_to_f64(OPERATORS) * ICON_COLUMN * ICON_ASPECT,
);

/// The feedback a classic algorithm brings to its feedback operator where the patch has none.
///
/// Plainly audible on the opening waveform and inside its settled region. A chosen figure, not a
/// measurement; the player adjusts it on the dial the picker leaves shown.
const CLASSIC_FEEDBACK: f64 = 0.12;

/// Show a different operator in the Waveform and Envelope panels.
///
/// implements: CAP.UI.ALGORITHM.WIRE
#[tauri::command]
pub(super) fn select(which: OperatorNumber, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.select_alone(which.operator()))
}

/// Add an operator to the selection, or remove it, leaving the operator being edited as it is.
///
/// Multiple selection changes nothing in the patch; it decides which other operators receive the
/// next movement of a waveform or envelope control. The operator being edited cannot be
/// deselected, so clicking its box with a modifier key held does nothing.
///
/// implements: CAP.UI.ALGORITHM.OPERATORS
#[tauri::command]
pub(super) fn pick_also(which: OperatorNumber, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.pick_also(which.operator()))
}

/// Add an operator: the lowest-numbered one not already present, as a carrier at the opening
/// settings, so that pressing Add op and then a key makes a sound. Does nothing when all six are
/// present.
///
/// implements: CAP.UI.ALGORITHM.OPERATORS
#[tauri::command]
pub(super) fn add_operator(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::add_operator)
}

/// Remove every selected operator from the patch, with every connection into or out of each: the
/// operator being edited alone where nothing else is selected.
///
/// The last operator is never removed: an instrument with no operators makes no sound and needs
/// Add op pressed before anything is heard.
///
/// implements: CAP.UI.ALGORITHM.OPERATORS
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[tauri::command]
pub(super) fn remove_operator(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::remove_picking)
}

/// Put every selected operator's own settings back to the opening ones: the operator being edited
/// alone where nothing else is selected.
///
/// Its connections are left alone: they belong to the algorithm rather than to the operator, and
/// Remove op then Add op gives the other behaviour in two clicks.
///
/// implements: CAP.UI.ALGORITHM.OPERATORS
#[tauri::command]
pub(super) fn reset_operator(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::reset_picking)
}

/// Copy an operator's settings into a free one, which becomes a pure carrier: a carrier with no
/// connection in either direction. The copy is the same operator on its own, not in the same
/// position in the algorithm.
///
/// implements: CAP.UI.ALGORITHM.OPERATORS
#[tauri::command]
pub(super) fn clone_operator(
    which: OperatorNumber,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.clone_operator(which.operator()))
}

/// Make one operator modulate another.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[tauri::command]
pub(super) fn connect(
    from: OperatorNumber,
    to: OperatorNumber,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.connect_operators(from.operator(), to.operator())
    })
}

/// Stop one operator modulating another. This can never be refused.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[tauri::command]
pub(super) fn disconnect(
    from: OperatorNumber,
    to: OperatorNumber,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.disconnect_operators(from.operator(), to.operator());
    })
}

/// Make an operator a carrier or not, and select it at the same time.
///
/// The speaker mark sits inside the operator's box, so clicking it is clicking the box: it selects
/// the operator alone, or with a modifier key held (`adding`) adds it to the selection. Panels
/// still showing a different operator would say the click did not land. One command rather than
/// two, so the screen is drawn once.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[tauri::command]
pub(super) fn toggle_carrier(
    which: OperatorNumber,
    adding: bool,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| {
        state.toggle_carrier(which.operator(), adding);
    })
}

/// Apply one of the 32 DX7 algorithms.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CLASSIC
#[tauri::command]
pub(super) fn pick_classic(which: u8, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.pick_classic_algorithm(which))
}

/// A drawing of every DX7 algorithm, in the engine's order.
///
/// Drawn once and kept: they are the engine's own table and cannot change while the instrument
/// runs, so drawing them into every view would be 32 drawings per keystroke. The page asks for
/// them once; what an algorithm is belongs to the engine.
///
/// implements: CAP.UI.ALGORITHM.WIRE
/// uses: CAP.ENGINE.GRAPH.CLASSIC
#[tauri::command]
pub(super) fn classic_pictures() -> Vec<String> {
    static DRAWN: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DRAWN
        .get_or_init(|| {
            // Numbered from one, as the engine names them and the page asks for them.
            (1_u8..)
                .take(CLASSIC_ALGORITHMS)
                .map(|which| {
                    const COUNTED: &str = "the engine has every algorithm it counts";
                    let algorithm = classic(which).expect(COUNTED);
                    let detail = classic_detail(which).expect(COUNTED);
                    // Which operator has feedback is a separate fact in the engine's table, not
                    // part of the routing.
                    let loop_on = Operator::ALL.map(|operator| operator == detail.feedback());
                    wire::draw_icon(&algorithm, loop_on, ICON.0, ICON.1)
                })
                .collect()
        })
        .clone()
}

impl Setting {
    /// The Algorithm group, drawn from this setting.
    pub(super) fn algorithm_view(&self) -> AlgorithmView {
        let algorithm = self.algorithm();
        let present = self.patch().present;
        let how_many = self.present().count();
        let picking = self.picking();
        AlgorithmView {
            selected: self.selected.get(),
            how_many,
            room_for_another: how_many < OPERATORS,
            algorithm: wire::draw(
                &algorithm,
                present,
                self.operators_with_feedback(),
                ALGORITHM_WIDTH,
                wire::height_for(&algorithm, present, ALGORITHM_HEIGHT),
            ),
            picked: Operator::ALL
                .iter()
                .map(|op| picking.contains(op))
                .collect(),
            can_clone: picking.len() <= 1,
        }
    }

    /// The operators in the patch being edited, lowest-numbered first.
    pub(super) fn present(&self) -> impl Iterator<Item = Operator> {
        Operator::ALL
            .into_iter()
            .filter(|op| self.patch().present[op.index()])
    }

    /// Show one operator in the Waveform and Envelope panels and deselect every other: a click
    /// with no modifier key held.
    pub(super) fn select_alone(&mut self, op: Operator) {
        self.selected = op;
        self.also = [false; OPERATORS];
    }

    /// Add an operator to the selection, or take it out, leaving the operator being edited as it
    /// is.
    ///
    /// The operator being edited cannot be deselected, because the editing panels show it and have
    /// nothing else to show, and an operator not in the patch cannot be selected.
    pub(super) fn pick_also(&mut self, op: Operator) {
        let place = op.index();
        if place != self.selected.index() && self.patch().present[place] {
            self.also[place] = !self.also[place];
        }
    }

    /// The routing as it is played and drawn: one answer for the audio, the drawing and the
    /// readings, so no two of them can disagree about which operators are carriers.
    pub(super) fn algorithm(&self) -> Algorithm {
        self.patch().algorithm
    }

    /// The lowest-numbered operator not in use, or `None` when all six are.
    fn first_free(&self) -> Option<Operator> {
        Operator::ALL
            .into_iter()
            .find(|op| !self.patch().present[op.index()])
    }

    /// Give an operator the opening settings and make it part of the patch, whether or not it was
    /// already: one added, or joining for a classic algorithm, was not in use; one reset, or kept
    /// when the others are removed, was.
    fn bring_in(&mut self, op: Operator) {
        self.patch_mut().operators[op.index()] = opening_operator();
        self.patch_mut().present[op.index()] = true;
    }

    /// Add the lowest-numbered operator not in use, as a carrier at the opening settings.
    pub(super) fn add_operator(&mut self) {
        let Some(op) = self.first_free() else {
            return;
        };
        self.bring_in(op);
        self.join_the_links(op);
        self.in_hand_mut().settle(op);
        self.select_as_a_carrier(op);
    }

    /// Remove an operator from the patch, with every connection into or out of it.
    pub(super) fn remove_operator(&mut self, op: Operator) -> Result<(), Refusal> {
        let place = op.index();
        if !self.patch().present[place] {
            return Ok(());
        }
        if self.present().count() <= 1 {
            return Err(Refusal::LastOperator);
        }

        // Its modulators and what it modulates, before anything is removed.
        let others = Operator::ALL;
        let fed_it: Vec<Operator> = others
            .iter()
            .copied()
            .filter(|other| self.patch().algorithm.modulates(*other, op))
            .collect();
        let it_fed: Vec<Operator> = others
            .iter()
            .copied()
            .filter(|other| self.patch().algorithm.modulates(op, *other))
            .collect();

        self.patch_mut().present[place] = false;
        self.patch_mut().operators[place] = OperatorSetting::unused();
        self.in_hand_mut().settle(op);
        self.patch_mut().algorithm = self.patch().algorithm.set_carrier(op, false);
        for other in &others {
            self.patch_mut().algorithm = self
                .patch()
                .algorithm
                .disconnect(op, *other)
                .disconnect(*other, op);
        }

        // Removing an operator from the middle of a chain joins the chain back up. Otherwise
        // removing 2 from 3 modulating 2 modulating 1 would leave operator 3 present, silent and
        // modulating nothing.
        //
        // This cannot close a loop. Every modulator of the removed operator already reached
        // everything it modulated, through it, so connecting them directly adds no new path. The
        // refusal is still handled rather than assumed away, so the rule stays checked.
        for from in &fed_it {
            for to in &it_fed {
                if let Ok(joined) = self.patch().algorithm.connect(*from, *to) {
                    self.patch_mut().algorithm = joined;
                }
            }
        }

        // Removing the operator at the foot of a chain leaves its modulators modulating nothing;
        // they become carriers, so the patch stays audible.
        for from in &fed_it {
            let still_modulates = others
                .iter()
                .any(|other| self.patch().algorithm.modulates(*from, *other));
            if !still_modulates && !self.patch().algorithm.is_carrier(*from) {
                self.patch_mut().algorithm = self.patch().algorithm.set_carrier(*from, true);
            }
        }

        self.select_something_present();
        Ok(())
    }

    /// Put an operator's own settings back to the opening ones, leaving its connections alone.
    pub(super) fn reset_operator(&mut self, op: Operator) {
        if !self.patch().present[op.index()] {
            return;
        }
        self.bring_in(op);
        self.join_the_links(op);
        self.in_hand_mut().settle(op);
    }

    /// Copy an operator's settings into a free one, which becomes a pure carrier.
    ///
    /// Clone op is for one operator only. The screen does not offer it while more than one is
    /// selected, and it is refused here too, so that the rule is the instrument's and not only the
    /// screen's.
    pub(super) fn clone_operator(&mut self, op: Operator) -> Result<(), Refusal> {
        if self.picking().len() > 1 {
            return Err(Refusal::CloneOneAtATime);
        }
        let from = op.index();
        if !self.patch().present[from] {
            return Ok(());
        }
        let Some(copy) = self.first_free() else {
            return Err(Refusal::AllOperatorsInUse);
        };
        let place = copy.index();
        self.patch_mut().operators[place] = self.patch().operators[from];
        self.patch_mut().present[place] = true;
        // A copy takes its source's own pitch envelope too, where the operators have their own.
        if let Some(own) = &mut self.patch_mut().own_pitch_envelopes {
            own[place] = own[from];
        }
        self.in_hand_mut().settle(copy);
        self.select_as_a_carrier(copy);
        Ok(())
    }

    /// Every operator the next movement acts on: the one being edited first, then the others
    /// selected.
    ///
    /// Only operators present in the patch, so an operator removed while selected does not go on
    /// receiving a waveform nobody can see.
    pub(super) fn picking(&self) -> Vec<Operator> {
        let mut found = vec![self.selected];
        found.extend(
            self.present()
                .filter(|op| *op != self.selected && self.also[op.index()]),
        );
        found
    }

    /// An operator added or reset while the envelopes are linked takes the linked envelope, and
    /// where operators have their own pitch envelopes it starts with a flat one, so a new operator
    /// never breaks the link or moves in pitch on its own. The same for keyboard level scaling and
    /// Vel sens while they are linked; the caller settles the operator, which works out its
    /// headroom.
    fn join_the_links(&mut self, op: Operator) {
        let place = op.index();
        let other = self
            .present()
            .find(|other| *other != op)
            .map(Operator::index);
        if self.patch().envelopes_linked
            && let Some(other) = other
        {
            self.patch_mut().operators[place].envelope = self.patch().operators[other].envelope;
        }
        if self.patch().keyboard_scaling_linked
            && let Some(other) = other
        {
            self.patch_mut().operators[place].level_scaling =
                self.patch().operators[other].level_scaling;
            self.patch_mut().operators[place].velocity = self.patch().operators[other].velocity;
        }
        if let Some(own) = &mut self.patch_mut().own_pitch_envelopes {
            own[place] = PitchEnvelope::FLAT;
        }
    }

    /// Put every selected operator back to its opening settings.
    pub(super) fn reset_picking(&mut self) {
        for op in self.picking() {
            self.reset_operator(op);
        }
    }

    /// Remove every selected operator from the patch.
    ///
    /// Where the selection covers the whole patch, one operator remains, at its opening settings,
    /// rather than the removal being refused: an instrument with no operators makes no sound until
    /// Add op is pressed.
    fn remove_picking(&mut self) -> Option<Notice> {
        let mut order = self.picking();
        order.sort_unstable();
        let whole_patch = order.len() >= self.present().count();
        let keep = whole_patch.then(|| order[0]);

        // Highest-numbered first, so that the one being kept is untouched until the end and a
        // chain is never joined back up through an operator about to be removed anyway.
        for op in order.into_iter().rev() {
            if Some(op) == keep {
                continue;
            }
            // Never the last: where every operator is picked, one is kept, above.
            let _ = self.remove_operator(op);
        }
        self.also = [false; OPERATORS];

        if let Some(op) = keep {
            self.bring_in(op);
            self.in_hand_mut().settle(op);
            self.select_as_a_carrier(op);
            return Some(Notice::OneOperatorKept);
        }
        self.select_something_present();
        None
    }

    /// Make an operator a carrier and the one the panels show: what an operator added, cloned, or
    /// kept when every other is removed becomes.
    fn select_as_a_carrier(&mut self, op: Operator) {
        self.patch_mut().algorithm = self.patch().algorithm.set_carrier(op, true);
        self.selected = op;
    }

    /// Make sure the operator being edited is present, so the Waveform and Envelope panels never
    /// edit an operator nobody can see.
    fn select_something_present(&mut self) {
        if self.patch().present[self.selected.index()] {
            return;
        }
        let first = self.present().next();
        if let Some(op) = first {
            self.selected = op;
        }
    }

    /// The work of the `connect` command: make one operator modulate another, or say why not.
    pub(super) fn connect_operators(
        &mut self,
        from: Operator,
        to: Operator,
    ) -> Result<(), Refusal> {
        // Nothing on screen offers a connection to an absent operator, but the command can ask
        // for one, and it is the one state the drawing could not explain.
        let here = |op: Operator| self.patch().present[op.index()];
        if !here(from) || !here(to) {
            return Err(Refusal::NotInThisPatch);
        }
        // The engine's rule decides what closes a loop; `Refusal` words it for the player.
        self.patch_mut().algorithm = self
            .patch()
            .algorithm
            .connect(from, to)
            .map_err(Refusal::WouldLoop)?;
        Ok(())
    }

    /// The work of the `disconnect` command: stop one operator modulating another. This can never
    /// be refused.
    pub(super) fn disconnect_operators(&mut self, from: Operator, to: Operator) {
        self.patch_mut().algorithm = self.patch().algorithm.disconnect(from, to);
    }

    /// The work of the `toggle_carrier` command: make an operator a carrier or not, and select it
    /// alone, or add it to the selection where `adding` says so.
    pub(super) fn toggle_carrier(&mut self, op: Operator, adding: bool) {
        let carrier = self.patch().algorithm.is_carrier(op);
        self.patch_mut().algorithm = self.patch().algorithm.set_carrier(op, !carrier);
        if adding {
            self.pick_also(op);
        } else {
            self.select_alone(op);
        }
    }

    /// The work of the `pick_classic` command.
    ///
    /// The routing and the carriers come from the algorithm; feedback moves to the operator the
    /// algorithm names; every waveform, envelope, frequency and level stays as the player had it.
    /// All six operators take part, because every one of the 32 uses six; one that was absent
    /// joins at its opening settings.
    ///
    /// The largest feedback amount in the patch moves to the named operator and every other
    /// operator's goes to 0; where there is none, the named operator starts at
    /// `CLASSIC_FEEDBACK`. Ten of the 32 share a routing and differ only in which operator has
    /// feedback, so with every amount at 0 those pairs would sound identical and the picker would
    /// seem broken (`ST.VOICE.01`). On the DX7 the feedback level arrives with the patch, so an
    /// algorithm bringing a starting amount matches it. The named operator becomes the selected
    /// one, so the Feedback dial shown is the one to adjust.
    pub(super) fn pick_classic_algorithm(&mut self, which: u8) {
        let (Some(algorithm), Some(detail)) = (classic(which), classic_detail(which)) else {
            return;
        };
        for op in Operator::ALL {
            if !self.patch().present[op.index()] {
                self.bring_in(op);
                self.in_hand_mut().settle(op);
            }
        }
        self.patch_mut().algorithm = algorithm;
        let largest = self
            .patch()
            .operators
            .iter()
            .map(|own| own.feedback.get())
            .fold(0.0_f64, f64::max);
        let carried = if largest > 0.0 {
            largest
        } else {
            CLASSIC_FEEDBACK
        };
        for own in &mut self.patch_mut().operators {
            own.feedback = ModulationIndex::NONE;
        }
        self.patch_mut().operators[detail.feedback().index()].feedback =
            ModulationIndex::new(carried)
                .expect("the largest of the patch's amounts, or a positive figure, is an amount");
        self.selected = detail.feedback();
    }

    /// Which operators have feedback, one answer for each.
    ///
    /// Feedback is an amount on each operator, not a path in the routing, so this is read off the
    /// amounts: any number of operators can have feedback at once, and each is drawn with its
    /// mark. The DX7's single feedback loop is a property of its 32 algorithms, not a limit on
    /// what the player may set afterwards.
    fn operators_with_feedback(&self) -> [bool; OPERATORS] {
        std::array::from_fn(|place| {
            self.patch().present[place] && self.patch().operators[place].feedback.get() > 0.0
        })
    }
}
