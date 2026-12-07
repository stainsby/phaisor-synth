//! What the instrument was left set to, written when its window closes and taken up when it
//! opens again. `CAP.UI.REMEMBER`.

use tauri::State;

use super::library::Saved;
use super::opening::opening_patch;
use super::said::Refusal;
use super::splits::with_rooms_settled;
use super::{BySide, Held, Setting, Side};
use crate::patches;
use crate::settings::{self, RememberedSplit};

#[cfg(test)]
mod tests;

/// Why the settings file found as the instrument opened could not be used, or nothing when the
/// file was used or there was none.
///
/// The page asks once, as it opens, and says it in the settings menu's own line, never in the
/// status bar: `ST.PLAY.19` criterion 7, that the instrument opens at its default state and says
/// that it could not use what it found. The first line is why, the second the file.
///
/// implements: CAP.UI.REMEMBER
///
/// # Errors
///
/// Where the setting cannot be reached, as every command that reads it does.
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its `State` by value"
)]
pub(super) fn settings_not_used(held: State<'_, Held>) -> Result<Option<String>, Refusal> {
    Ok(held.setting()?.settings_not_used.clone())
}

impl Setting {
    /// The instrument's current settings, for remembering between sessions.
    ///
    /// The positions of the pitch bend and mod wheels are deliberately not in it: they are not
    /// settings, and an instrument that restored them would open with the pitch bent or under
    /// modulation (`ST.PLAY.19`).
    pub(super) fn remembered(&self) -> settings::Remembered {
        settings::Remembered {
            volume: self.volume,
            reverb: self.reverb,
            chorus: self.chorus,
            spread: self.spread,
            quality: self.quality,
            performance: self.performance,
            polyphony: self.polyphony,
            glide: self.glide,
            split_point: self.split_point,
            cutoff: self.cutoff,
            scale: self.scale,
            output: self.output.clone(),
            keyboard: self.keyboard.clone(),
            computer_keys: self.computer_keys,
            // Each split's patch is written whole, not only as the name of the file it came from,
            // so that an unsaved edit on either split survives the instrument closing; its dials
            // go with it, whichever split the panels show.
            splits: BySide::from_fn(|side| {
                let split = &self.splits[side];
                RememberedSplit {
                    named: split.loaded.as_ref().map(Saved::to_string),
                    bank: Some(split.bank.clone()),
                    patch: Some(split.patch),
                    handles: Some(split.handle_rows().to_vec()),
                }
            }),
            editing: self.editing,
        }
    }

    /// Take up what the instrument was left set to.
    ///
    /// Each split's patch and name land on that split: `ST.PATCH.07` criterion 5, asserted by
    /// `both_sides_come_back_named_and_not_only_the_upper_one`.
    pub(super) fn take_up(&mut self, was: settings::Remembered) {
        self.take_up_the_instruments_own(&was);
        let BySide { mut lower, upper } = was.splits;
        // The lower split always has a patch of its own. Where it could not be read, the split
        // opens as new rather than as the file it was named after.
        if lower.patch.is_none() {
            lower.named = None;
        }
        let lower_came_back = self.take_up_split(Side::Lower, lower);
        let upper_came_back = self.take_up_split(Side::Upper, upper);
        // An upper split with nothing of its own to come back to plays the lower split's patch,
        // unedited, with its dials and ratio bands, or they would stay as a fresh instrument opens
        // them, over a waveform they do not describe.
        if lower_came_back && !upper_came_back {
            let lower = &self.splits.lower;
            let (patch, panels, pitch_bands) = (lower.patch, lower.panels, lower.pitch_bands);
            let upper = &mut self.splits.upper;
            upper.patch = patch;
            upper.as_saved = patch;
            upper.panels = panels;
            upper.pitch_bands = pitch_bands;
        }
        // The panels open on the split that is playing: the upper patch if enabled, otherwise the
        // lower. Which split the panels showed at closing is remembered too, so a player finds
        // them where they were left; where that split can no longer be edited, the one that can
        // wins.
        self.editing = if self.side_sounds_any_key(was.editing) {
            was.editing
        } else if self.side_sounds_any_key(Side::Upper) {
            Side::Upper
        } else {
            Side::Lower
        };
    }

    /// Take up the settings of the instrument rather than of a patch.
    fn take_up_the_instruments_own(&mut self, was: &settings::Remembered) {
        self.volume = was.volume;
        self.reverb = was.reverb;
        self.chorus = was.chorus;
        self.spread = was.spread;
        self.quality = was.quality;
        self.performance = was.performance;
        self.polyphony = was.polyphony;
        self.glide = was.glide;
        self.split_point = was.split_point;
        self.cutoff = was.cutoff;
        self.scale = was.scale;
        self.output.clone_from(&was.output);
        self.keyboard.clone_from(&was.keyboard);
        self.computer_keys = was.computer_keys;
    }

    /// Take up one split as it was left: the bank its list showed, the saved patch it was named
    /// after, and its own patch with its dials. Whether a patch of its own came back, by its name
    /// or its own file.
    ///
    /// Its list comes back on the bank it showed (`ST.PATCH.11` criterion 5), and on HOME where
    /// that bank has gone or nothing was remembered. The patch it was named after is loaded through
    /// the same path as the player's own choice, so a patch that has since been deleted leaves the
    /// split as it opens rather than half set. Its own patch then replaces that one, because it
    /// differs as soon as it is edited without saving, and is repaired on the way in as a loaded
    /// patch is: each operator's keyboard level scaling headroom is worked out rather than carried
    /// in a file, and an unrepaired patch would read as edited.
    fn take_up_split(&mut self, side: Side, was: RememberedSplit) -> bool {
        self.splits[side].bank = was
            .bank
            .filter(|bank| phaisor_patch::banks::bank_directory(&self.home, bank).is_ok())
            .unwrap_or_else(|| patches::HOME.to_owned());
        let named = was.named.as_deref().and_then(Saved::read);
        let had_a_name = named.is_some();
        // A refusal leaves the split as it was, which is what this wants.
        let file_was_read = named.is_some_and(|named| self.load_onto(side, &named).is_ok());
        let Some(patch) = was.patch else {
            return file_was_read;
        };
        let split = &mut self.splits[side];
        // Loading the file put what it holds in `as_saved`, which `settle_into` is about to
        // overwrite.
        let against = split.as_saved;
        // Its dials come back where they were left on it, which the file it was named after need
        // not hold: they may have moved since it was saved.
        split.settle_into(patch, was.handles.as_deref());
        // The reference for `edited`, in its three possible cases. It is read back from the saved
        // patch, not assumed to be the patch being edited: assuming it would declare whatever was
        // left being edited to be exactly what was saved, so a player who edited a patch and closed
        // the instrument would reopen to the patch's name, no warning on choosing another, and the
        // edit lost.
        split.as_saved = if file_was_read {
            // Named after a file that was read: compared against the file, so an unsaved edit
            // still shows as an edit.
            against
        } else if had_a_name {
            // Named after a file that has gone, so nothing on disk matches it and it counts as
            // unsaved; otherwise choosing another patch from the list would discard it without a
            // question, and it exists nowhere else. The patch is kept and only its name lost,
            // rather than warning at start-up: the existing warning fires at the moment something
            // would be lost. `as_saved` means the patch as it was when last loaded or saved, and
            // here there is none; the opening patch says that in the only terms this comparison
            // has. The one case it gets wrong is a patch that is bit for bit the opening patch,
            // whose player is warned about losing nothing: the harmless direction.
            with_rooms_settled(opening_patch())
        } else {
            // Never saved anywhere. The instrument opens holding it and that is the reference.
            split.patch
        };
        true
    }
}
