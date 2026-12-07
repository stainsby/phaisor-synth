//! The two splits: what each holds, which the panels show, loading a saved patch onto one, and
//! putting one back as saved. `CAP.UI.LIBRARY.PATCHES` and the split point of
//! `CAP.UI.PERFORMANCE.SETTINGS`.
//!
//! The keyboard is split into a lower and an upper split, each playing a patch of its own, and
//! either can be edited. Everything held about one split's patch is one [`Split`], and the
//! instrument holds one for each side (`BySide`); which the panels show is a `Side`, so changing
//! it moves nothing.

use phaisor_engine::graph::{OPERATORS, Operator};
use phaisor_patch::{HANDLES_PER_OPERATOR, OperatorSetting, Patch};
use tauri::State;

use super::library::Saved;
use super::opening::{handles_for, opening_panels, opening_patch};
use super::said::Refusal;
use super::tuning::bands_ratio;
use super::{Held, Setting, Side, View, change};
use crate::controls::Panel;
use crate::patches::Saving;
use crate::{instrument, patches, pitch};

#[cfg(test)]
mod tests;

/// Everything held about one split's patch.
///
/// One value per split, so that the patch, the copy it was saved as, its dial positions, its name
/// and its list's bank cannot be separated: changing which split the panels show changes which of
/// the two is read, and moves nothing.
#[derive(Debug, Clone)]
pub(super) struct Split {
    /// The split's patch: six operators and their routing. This is what is played and what is
    /// drawn, and it is exactly what a saved patch holds.
    pub(super) patch: Patch,
    /// The patch exactly as it was when it was last loaded or saved.
    ///
    /// Held so that whether the patch has been edited is answered by comparison rather than by a
    /// flag every command must remember to set. A flag would be one line in each of the forty-odd
    /// places that change a patch, and forgetting it in one place makes the screen misreport work
    /// the player is about to lose.
    ///
    /// `ST.PATCH.05`'s sixth criterion follows from this without a rule of its own: settings of the
    /// instrument rather than of the patch (volume, reverb, tuning) are not part of a patch and so
    /// cannot make one read as edited.
    pub(super) as_saved: Patch,
    /// Each operator's four waveform handle positions.
    ///
    /// These are not the control values in [`Split::patch`], and the difference matters.
    /// `Panel::as_controls` lays the handles out so that equal movements produce equal changes in
    /// the waveform, as `ST.WAVEFORM.02` requires. That layout is a real transformation: treating a
    /// control value as a handle position and laying it out again gives a different waveform. So
    /// the handles are kept here and the control values in the patch, and moving a handle converts
    /// one into the other, never the reverse.
    ///
    /// After a load, the handles are the positions the file saved, where it carries them. Otherwise
    /// they are worked out from the control values by [`handles_for`], a numerical inversion of the
    /// layout (one handle's layout depends on the other three), held on the nearest step of each
    /// reading. That is close but not exact. The patch is exactly the patch that was saved and the
    /// drawing is exactly the patch; only the handle positions are approximate, until the player
    /// moves one and all four are laid out again from where they are.
    ///
    /// They are saved with the patch, because working them out from the controls cannot recover
    /// them at a pure sine, where there is no direction of departure.
    pub(super) panels: [Panel; OPERATORS],
    /// Each operator's three ratio bands: coarse step, fine multiplier, detune.
    ///
    /// Held, not derived again from the ratio. A ratio can be split into these three bands many
    /// ways, and `pitch::split` picks the plainest: the largest coarse step at or below it, the
    /// remainder on the fine band, and no detune. That is right when a saved patch is loaded and the
    /// only record is one number. It is wrong while the player works the control: re-deriving the
    /// bands on every redraw folds detune into the fine band, springs the detune ring back to the
    /// middle, and makes the coarse ring jump whenever the fine band crosses a step.
    ///
    /// The saved patch holds one number per operator. This is where the player's own split is kept
    /// while editing, and it is rebuilt from that number whenever a patch is loaded.
    pub(super) pitch_bands: [pitch::PitchBands; OPERATORS],
    /// The saved patch last loaded or saved on this split, so that its list can mark it wherever
    /// that list is looking, or `None` where it has never been named.
    ///
    /// It is what was loaded, not what is being played: a player who loads a patch and then moves
    /// a control is still working on that patch. The name stays here through editing; what the
    /// screen shows once the patch differs from the saved one is decided by [`Split::edited`],
    /// which marks the name as edited. The patch is not saved automatically.
    pub(super) loaded: Option<Saved>,
    /// The bank this split's list shows. Each split shows a bank of its own, chosen with the
    /// selector above its list, and it travels with the split for the same reason the name does
    /// (`ST.PATCH.11`).
    ///
    /// Not the bank the patch came from: the player can load a patch from HOME and then browse
    /// another bank. Where the patch came from is part of [`Split::loaded`].
    pub(super) bank: String,
}

impl Split {
    /// A split holding the patch the instrument opens with, never saved, its list on HOME.
    pub(super) fn opening() -> Self {
        // The headroom is settled before the copy is taken, as everywhere a patch arrives: settling
        // it changes a patch, so a copy taken first would make an untouched patch read as edited.
        // A new instrument would then warn that choosing a saved patch loses changes that do not
        // exist, the false warning `ST.PATCH.06` criterion 5 says players learn to ignore. The
        // instrument opens on a patch that has never been saved, so the two are equal: the screen
        // shows "(unnamed)" because there is no name, not because anything has changed.
        let patch = with_rooms_settled(opening_patch());
        Self {
            patch,
            as_saved: patch,
            panels: opening_panels(),
            pitch_bands: pitch_bands_of(&patch),
            loaded: None,
            bank: patches::HOME.to_owned(),
        }
    }

    /// Whether this split's patch has been changed since it was loaded or saved, by comparison
    /// with [`Split::as_saved`].
    pub(super) fn edited(&self) -> bool {
        self.patch != self.as_saved
    }

    /// Put a patch that has just been read into this split, with its dials where the file left
    /// them and its ratio bands worked out, and declare it to be exactly what was saved.
    ///
    /// One body for both lists, so that loading into the upper and lower splits cannot come to
    /// differ in what they settle.
    #[expect(
        clippy::large_types_passed_by_value,
        reason = "the split keeps the patch it is given, so a reference would only move the copy inside"
    )]
    pub(super) fn settle_into(
        &mut self,
        patch: Patch,
        saved_handles: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
    ) {
        self.take_up_handles(&patch, saved_handles);
        self.pitch_bands = pitch_bands_of(&patch);
        // After each operator's headroom is settled, as in `Split::opening` and for the same
        // reason: settling it changes the patch.
        self.patch = with_rooms_settled(patch);
        self.as_saved = self.patch;
    }

    /// Put the waveform dials where a file says they were left, or work them out.
    ///
    /// Working them out is right for most files. A patch from a cartridge was never on a screen,
    /// and an older saved patch carries no dial positions, so the controls are all there is to go
    /// on.
    ///
    /// Where the file does carry them, they are taken as they stand, because the conversion cannot
    /// always recover them: at a pure sine there is no direction of departure, so it returns
    /// wherever the dials happened to open.
    ///
    /// A file carrying fewer rows than there are operators fills the rest by working them out,
    /// rather than refusing or leaving a dial at an arbitrary position.
    pub(super) fn take_up_handles(
        &mut self,
        patch: &Patch,
        saved: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
    ) {
        self.panels = std::array::from_fn(|which| {
            saved.and_then(|rows| rows.get(which)).map_or_else(
                || handles_for(&patch.operators[which]),
                |row| Panel::at(*row),
            )
        });
    }

    /// This split's four waveform dial positions, for every operator in turn, as plain numbers.
    ///
    /// The file format knows nothing about handles and takes four numbers per operator in the
    /// order given here; their meaning stays in this component. All six are written whether
    /// present or not, so that an operator added back finds its dials where they were.
    pub(super) fn handle_rows(&self) -> [[f64; HANDLES_PER_OPERATOR]; OPERATORS] {
        std::array::from_fn(|which| std::array::from_fn(|slot| self.panels[which].value(slot)))
    }

    /// Put one operator's handles, ratio bands and level scaling headroom where its settings say
    /// they belong.
    ///
    /// Called wherever an operator's settings are replaced wholesale: added, reset, cloned or
    /// removed. The handles and bands are held beside the settings rather than worked out from
    /// them on every redraw, so a settings change that does not reach them leaves the dials showing
    /// the operator that was there before.
    pub(super) fn settle(&mut self, op: Operator) {
        let place = op.index();
        self.panels[place] = handles_for(&self.patch.operators[place]);
        self.pitch_bands[place] = pitch::split(bands_ratio(self.patch.operators[place].tuning));
        self.room_above_follows_the_strength(op);
    }

    /// Work out an operator's keyboard level scaling headroom again, from its level.
    ///
    /// How much louder an operator can be made before it reaches full scale follows entirely from
    /// its level, but it is carried as data, so it must be worked out wherever the level changes. A
    /// stale 0, meaning already at full scale, makes both positive curves do nothing at any depth.
    ///
    /// The rule itself lives in one place, `phaisor_patch::dx7::headroom_for`, which the import
    /// calls too; a test walks all hundred of the DX7's output levels and asserts the two routes
    /// agree exactly.
    ///
    /// An operator at full output level still gets 0, and that is correct: the reference renderer
    /// and the DX7 both give an operator already at full output nothing from a positive curve. The
    /// panel says so in words when it applies, rather than drawing an unexplained flat line.
    pub(super) fn room_above_follows_the_strength(&mut self, op: Operator) {
        let operator = &mut self.patch.operators[op.index()];
        operator.level_scaling.headroom = room_above(operator);
    }
}

/// Each operator's three ratio bands, worked out from a patch's ratios: what a split holds for a
/// patch it has just been given.
pub(super) fn pitch_bands_of(patch: &Patch) -> [pitch::PitchBands; OPERATORS] {
    std::array::from_fn(|which| pitch::split(bands_ratio(patch.operators[which].tuning)))
}

/// An operator's keyboard level scaling headroom, which follows from its level and, since its
/// Level holds what its Vel sens adds at maximum velocity, from its Vel sens.
///
/// One copy of the rule, because it is applied in two places that must agree: to the patch being
/// edited, and to a saved patch read back to find whether the patch being edited still matches it.
/// If those two disagreed, every patch would read as edited the moment the instrument reopened.
pub(super) fn room_above(operator: &OperatorSetting) -> u8 {
    phaisor_patch::dx7::headroom_for(operator.level.get(), operator.velocity)
}

/// A whole patch with every operator's keyboard level scaling headroom settled.
///
/// For every patch that arrives already specified: the opening patch, and every saved patch
/// loaded from a file. An operator's headroom follows from its level, so a value that disagrees
/// with the level is stale rather than authoritative, and is repaired as the patch loads. Patches
/// imported from DX7 files are left unchanged by it, which the round-trip test
/// `the_headroom_rule_is_the_imports_own_rule` establishes.
///
/// A plain function of a patch, so that a saved patch can be read back and repaired without a
/// split to hold it.
pub(super) fn with_rooms_settled(mut patch: Patch) -> Patch {
    for operator in &mut patch.operators {
        operator.level_scaling.headroom = room_above(operator);
    }
    patch
}

/// What the patch selector shows while the patch being edited is not a saved one.
const UNNAMED: &str = "(unnamed)";

/// What is added to a name while the patch has been changed since it was loaded or saved.
///
/// It is added to the name rather than replacing it, in both places that show one, so that a
/// player editing two patches can tell from the screen which is which.
///
/// In the sidebar it is a control as well as a reading: pressing it brings the panels back to that
/// split, which is how a player returns to work left on the other split.
const EDITED: &str = "(edited)";

/// A name with the edited marker, or the name alone.
///
/// A patch with no name gets no marker. `(unnamed)` already says nothing is saved, and
/// `(unnamed) (edited)` says it twice.
pub(super) fn marked(name: Option<String>, edited: bool) -> String {
    match name {
        Some(name) if edited => format!("{name} {EDITED}"),
        Some(name) => name,
        None => UNNAMED.to_owned(),
    }
}

/// Start a new patch from the opening patch: the New button.
///
/// It asks nothing. Whether the player is about to lose work is decided on the screen, where the
/// question can be put without stopping the instrument (`ST.PATCH.06`), and this is what happens
/// once the player has said to go ahead.
///
/// implements: CAP.UI.LIBRARY.PATCHES
#[tauri::command]
pub(super) fn start_a_new_patch(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::start_afresh)
}

/// Discard every unsaved change on both splits, before the window closes.
///
/// It asks nothing, for the reason [`start_a_new_patch`] gives: the screen has already asked.
///
/// implements: CAP.UI.LIBRARY.PATCHES
#[tauri::command]
pub(super) fn discard_changes(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::discard_changes)
}

/// Bring the panels back to one split without loading anything into it.
///
/// What clicking the patch name in a list's heading does, so the player can edit the patch on the
/// other split and then return to this one. Nothing is loaded and nothing is lost: the split's
/// patch is already held, and this only says which of the two the controls reach.
///
/// implements: CAP.UI.LIBRARY.PATCHES
#[tauri::command]
pub(super) fn show_side(side: Side, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.show_side(side))
}

/// Set the split point to one of the offered keys, or remove the split.
///
/// implements: CAP.UI.PERFORMANCE.SETTINGS
#[tauri::command]
pub(super) fn set_split_point(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_split_point(which))
}

/// Load a saved patch onto one split, from the bank that split's list shows.
///
/// A refusal leaves the instrument exactly as it was and says so, which is why the patch is read
/// before anything is changed.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.LOAD
#[tauri::command]
pub(super) fn load_patch(side: Side, name: &str, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.load_saved(side, name))
}

/// Save the patch being edited under a name.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.SAVE
///
/// Into `bank`, which the save box always sends, or into the bank the edited split's list shows
/// where none is given. A patch already there under that name is replaced only where `saving` is
/// [`Saving::Replacing`], which the page sends as `"replacing"` once the player has chosen Replace,
/// and `"new"` before.
#[tauri::command]
pub(super) fn save_patch(
    name: &str,
    bank: Option<&str>,
    saving: Saving,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.save_into(name, bank, saving))
}

impl Setting {
    /// Point the panels at a split. Nothing moves: each split keeps its own patch, dials, name and
    /// list, and the panels read whichever is named.
    pub(super) fn edit_side(&mut self, side: Side) {
        self.editing = side;
    }

    /// The work of the `show_side` command.
    ///
    /// A split that plays no key has nothing to show, so clicking its name does nothing rather
    /// than pointing the panels at a patch nobody can play.
    pub(super) fn show_side(&mut self, side: Side) {
        if self.side_sounds_any_key(side) {
            self.edit_side(side);
        }
    }

    /// The work of the `set_split_point` command.
    pub(super) fn set_split_point(&mut self, which: usize) {
        self.split_point = instrument::set_split_point(self.split_point, which);
        self.drop_what_no_side_can_reach();
        // After the edits are discarded, not before. Discarding asks whether a silent split holds
        // a change, and this can move the panels onto the other split, which changes the answer.
        self.settle_which_side_is_live();
    }

    /// Replace the patch being edited with the opening patch: the New button (`ST.PATCH.04`).
    ///
    /// No setting of the instrument is touched: volume, reverb, tuning, polyphony, glide, split
    /// point. Those are the player's arrangement of the instrument rather than part of the patch,
    /// and the same rule leaves them alone when another patch is loaded. `ST.PATCH.04`'s fifth
    /// criterion. The bank the split's list shows is the player's too, and stays.
    ///
    /// Nothing saved is touched either, `ST.PATCH.04`'s third criterion: a button that starts
    /// something new must not be able to lose something old. This writes no file.
    pub(super) fn start_afresh(&mut self) {
        let split = self.in_hand_mut();
        *split = Split {
            bank: std::mem::take(&mut split.bank),
            ..Split::opening()
        };
        self.selected = Operator::ALL[0];
        self.also = [false; OPERATORS];
    }

    /// Load the patch in one row of a split's list onto that split, named by its file rather than
    /// by the name it shows.
    ///
    /// It must take the file. A patch carries its own name inside it, padding included, while its
    /// file is named by the rule that makes a name safe, which collapses runs of spaces, so
    /// `PIANO   1` is in `PIANO 1.phaisor` and no file of the shown name exists. And shown names
    /// repeat: all eight ROM banks in one home give 256 patches, of which 62 names appear more than
    /// once, so even a name that did address a file could not say which. Addressed by the shown
    /// name, a click loads nothing and the list scrolls back to the selected patch.
    ///
    /// The patch being edited is remembered by its file too, which is what makes the highlight
    /// land on the row that was clicked. It is loaded from the bank the split's list shows, and
    /// remembered with it.
    ///
    /// The file name is used as it stands. Passing it back through the rule that makes a typed
    /// name safe would stop names such as `E.PIANO 1` loading.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.LOAD
    pub(super) fn load_saved(&mut self, side: Side, file: &str) -> Result<(), Refusal> {
        self.load_onto(side, &Saved::new(self.bank_of(side), file))
    }

    /// Load a saved patch onto one split, whichever bank its list shows.
    ///
    /// The panels move to that split: choosing in a list shows what was chosen. The other split's
    /// patch and its edits are untouched. Nothing is said when it works: the list already shows the
    /// patch chosen in it.
    ///
    /// A refusal leaves the instrument exactly as it was and says so, which is why the patch is
    /// read whole, with its dial positions, before anything is changed.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.LOAD
    pub(super) fn load_onto(&mut self, side: Side, loaded: &Saved) -> Result<(), Refusal> {
        // A name that could reach outside the patch directory names no file there, which
        // `CMP.PATCH` reports as a file it could not find.
        let Some(file) = self.patch_path(loaded) else {
            return Err(Refusal::NotLoaded(phaisor_patch::Error::Unreadable {
                file: loaded.to_string().into(),
                because: std::io::ErrorKind::NotFound.into(),
            }));
        };
        match phaisor_patch::load_whole(&file) {
            Ok(whole) => {
                self.editing = side;
                let split = &mut self.splits[side];
                split.settle_into(whole.patch, whole.handles.as_deref());
                split.loaded = Some(loaded.clone());
                Ok(())
            }
            Err(fault) => Err(Refusal::NotLoaded(fault)),
        }
    }

    /// Put both splits back to their patches as saved, discarding every unsaved change.
    ///
    /// What Discard does when the instrument is closed with unsaved changes: the changes must not
    /// be remembered on the way out and come back on reopening.
    pub(super) fn discard_changes(&mut self) {
        for side in Side::BOTH {
            if self.side_edited(side) {
                self.put_back_as_saved(side);
            }
        }
    }

    /// Put one split back to its patch as saved, with its dials and ratio bands.
    ///
    /// The one body for every revert, Discard and the split point alike, so that no revert can put
    /// back the patch and leave its dials where the discarded edit put them. A split with a file is
    /// read from it again, so its dials come back as saved; a split never saved goes back to what it
    /// was started from, with its dials worked out from that.
    fn put_back_as_saved(&mut self, side: Side) {
        let from_file = self.splits[side].loaded.as_ref().and_then(|saved| {
            let file = self.patch_path(saved)?;
            let whole = phaisor_patch::load_whole(&file).ok()?;
            Some((whole.patch, whole.handles))
        });
        let split = &mut self.splits[side];
        match from_file {
            Some((patch, handles)) => split.settle_into(patch, handles.as_deref()),
            None => split.settle_into(split.as_saved, None),
        }
    }

    /// Revert any split the split point has just switched off, if it had been changed.
    ///
    /// Disabling a patch selector whose patch has unsaved changes warns that the edit will be
    /// discarded. The page asks; this is what happens once the player agrees, the same division of
    /// labour every other question on this screen keeps.
    ///
    /// No key reaches a split that is switched off, so an edit left in it would be work the player
    /// could neither hear nor return to.
    fn drop_what_no_side_can_reach(&mut self) {
        for side in Side::BOTH {
            if self.side_sounds_any_key(side) || !self.side_edited(side) {
                continue;
            }
            // Reverted as Discard reverts it, dials included: the patch alone would leave the dials
            // over a waveform they no longer describe, to be saved with the patch on closing.
            self.put_back_as_saved(side);
            // The panels leave the split, which no key reaches.
            self.editing = side.across();
        }
    }

    /// Keep three answers to one question the same: which split plays, which split the panels show,
    /// and which split the screen enables.
    ///
    /// With the split slider all the way left, the upper selector is enabled and the lower greyed
    /// out; the upper patch must then play every key and the panels must show it, not the lower
    /// patch.
    ///
    /// The panels follow the split that plays: the upper patch if enabled, otherwise the lower.
    /// They move whether or not the silent split holds an unsaved change, so a split playing no key
    /// never keeps the panels.
    ///
    /// Every split holds a patch of its own, so the left end plays the upper split's own patch,
    /// which is what Upper only says it does.
    fn settle_which_side_is_live(&mut self) {
        let side = self.editing;
        if !self.side_sounds_any_key(side) && self.side_sounds_any_key(side.across()) {
            self.editing = side.across();
        }
    }

    /// Whether a split plays any key.
    ///
    /// The two ends of the split slider switch a split off: all the way left every key is upper,
    /// all the way right the keyboard is not split and every key is lower. That is also the rule
    /// for which list the screen greys out: both patch selectors are always visible, and the slider
    /// at either end disables one of them.
    pub(super) fn side_sounds_any_key(&self, side: Side) -> bool {
        match side {
            // The lower split plays nothing once the split point is at or below the lowest key.
            Side::Lower => self.split_point.is_none_or(|key| key.get() > 0),
            // The upper split plays nothing while the keyboard is not split.
            Side::Upper => self.split_point.is_some(),
        }
    }

    /// Whether one split's patch has been changed since it was loaded or saved.
    pub(super) fn side_edited(&self, side: Side) -> bool {
        self.splits[side].edited()
    }

    /// What one split's list shows as chosen: its name, or that it has none.
    ///
    /// `ST.PATCH.05`. The name, followed by `(edited)` if that split's patch has been changed. A
    /// patch never loaded from anywhere has no name and reads as unnamed, changed or not.
    ///
    /// The file, without its bank: the list's own selector shows the bank.
    pub(super) fn name_shown(&self, side: Side) -> String {
        let split = &self.splits[side];
        marked(
            split.loaded.as_ref().map(|saved| saved.file.clone()),
            split.edited(),
        )
    }

    /// Which row of the saved list one split is playing, where it is one of them and unchanged.
    ///
    /// Only where the patch came from the bank that list shows: a patch loaded from HOME is not
    /// highlighted in a list showing another bank that holds a file of the same name.
    pub(super) fn row_of(&self, side: Side, rows: &patches::Rows) -> Option<usize> {
        if self.side_edited(side) {
            return None;
        }
        self.row_listed(side, rows)
    }

    /// Which row of the saved list one split's patch came from, edited or not, where it came from
    /// the bank that list shows.
    pub(super) fn row_listed(&self, side: Side, rows: &patches::Rows) -> Option<usize> {
        let split = &self.splits[side];
        let saved = split.loaded.as_ref()?;
        if saved.bank != split.bank {
            return None;
        }
        rows.row_of(&saved.file)
    }
}
