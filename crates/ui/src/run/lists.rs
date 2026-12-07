//! The two lists of saved patches beside the panels: the bank each shows, the rows it holds, and
//! which row each split is playing. `CAP.UI.LIBRARY.PATCHES`.
//!
//! The screen is redrawn on every command, so a list is read through a cache and sent to the page
//! only when it has changed.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use phaisor_patch::banks;
use serde::Serialize;
use tauri::State;

use super::said::Refusal;
use super::{Held, Setting, Side, View, change};
use crate::patches;
use crate::side::BySide;

#[cfg(test)]
mod tests;

/// What one list keeps between commands, so that drawing the screen does not read its bank again.
#[derive(Default)]
pub(super) struct ListCache {
    /// The names of the patches in the bank the list shows.
    ///
    /// The screen asks for these on every command. Read afresh, they open every file in the bank
    /// each time: at 5,000 patches, ten redraws took 14.5 s, against 5.2 s at 32. A file is read
    /// again only when its length or modification time has changed.
    pub(super) names: phaisor_patch::Names,
    /// The list's rows as last read, kept until its bank changes on disk.
    bank_list: patches::BankList,
    /// What was last sent to the page for the list, so an unchanged list is not sent again.
    sent: Option<Sent>,
}

impl ListCache {
    /// The rows of the bank in `directory`, and their generation, read through this list's caches.
    fn rows(&mut self, directory: Option<&Path>) -> (Arc<patches::Rows>, u64) {
        self.bank_list.rows(&mut self.names, directory)
    }
}

/// What was last sent to the page for one list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Sent {
    /// The bank it showed.
    pub(super) bank: String,
    /// The generation of its rows, which changes whenever the rows do.
    pub(super) generation: u64,
}

/// One split's list, as the screen is about to be drawn with it.
pub(super) struct Listing {
    /// The name each patch shows and the file each belongs to.
    pub(super) rows: Arc<patches::Rows>,
    /// Whether the list differs from the one last sent to the page for this split, so it must be
    /// sent; `false` where the page already has it.
    pub(super) sending: bool,
}

/// The two lists of saved patches beside the panels, and what each split holds, as the screen
/// shows them.
#[derive(Serialize)]
pub(super) struct ListsView {
    /// Each split's list, and what that split holds.
    pub(super) splits: BySide<SplitListView>,
    /// The split whose patch the panels show. Its part of [`Self::splits`] is the patch being
    /// edited: the row it is on, what its list shows as chosen, and whether it has been changed.
    pub(super) editing: Side,
    /// The name the patch being edited shows in its list, edited or not, where it is in the list
    /// its split shows; its file name where it is not; empty where it has never been saved. This
    /// is what the naming box opens with when Save is pressed.
    pub(super) name_in_hand: String,
    /// The bank the patch being edited came from, or the bank its list shows where it came from
    /// none: what the save box's Bank drop-down opens on, unless it is HOME, which the box does not
    /// offer.
    pub(super) bank_in_hand: String,
    /// Whether the patch being edited is a saved patch in a bank the player can change, which is
    /// when Rename and Delete are enabled: not one from HOME, and not one never saved.
    pub(super) can_rename_or_delete: bool,
}

#[cfg(test)]
impl ListsView {
    /// The editing split's part of the view: the patch being edited, as [`Setting::in_hand`] is.
    pub(super) fn in_hand(&self) -> &SplitListView {
        &self.splits[self.editing]
    }
}

/// One split's list of saved patches, and what that split holds.
#[derive(Serialize)]
pub(super) struct SplitListView {
    /// What the list shows as chosen ([`Setting::name_shown`]): the file of the split's patch,
    /// with `(edited)` after it where the patch has been changed, or `(unnamed)` where it has
    /// never been saved.
    pub(super) named: String,
    /// The row of the list that is the patch this split plays, where it is a saved one and
    /// unchanged.
    pub(super) row: Option<usize>,
    /// Whether the split's patch has been changed since it was loaded or saved, so the page knows
    /// when to ask before discarding it (`ST.PATCH.06`). Both splits can hold an edit at once, so
    /// everything that can discard one asks about the right split.
    pub(super) edited: bool,
    /// Whether the split plays any key, so the page can grey it out where it does not
    /// ([`Setting::side_sounds_any_key`]). Answered here rather than worked out by the page from
    /// the slider, so the screen cannot show a split as playing while the engine plays the other
    /// patch on every key.
    pub(super) live: bool,
    /// The bank the list shows. `ST.PATCH.11`.
    pub(super) bank: String,
    /// The patches in that bank, each with the name it shows and the file it is in.
    ///
    /// `None` where the list has not changed since the last command: sending it with every redraw
    /// cost about 0.69 s per redraw at 5,000 patches, so the page keeps the last list it was given.
    pub(super) sent: Option<Vec<patches::Row>>,
    /// Why the list shows no patches, in `CMP.PATCH`'s words, where its bank could not be read.
    /// Sent with every view, unlike the rows, so that `None` always means the bank was read.
    pub(super) unreadable: Option<String>,
}

/// Show a bank in one split's list.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.UI.CHOOSER.CHOOSE
#[tauri::command]
pub(super) fn show_bank(side: Side, bank: &str, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.show_bank(side, bank))
}

impl Setting {
    /// The two lists, drawn from this setting.
    pub(super) fn lists_view(&mut self) -> ListsView {
        // The names only, never the settings: reading every patch on every redraw measured
        // 342 ms per command at 1,300 patches, against 8.5 ms for the names alone.
        let lists = BySide::from_fn(|side| self.list_for(side));
        let in_hand = &lists[self.editing];
        let split = self.in_hand();
        // The name the save box opens with: the name its row shows where its list shows its bank,
        // and otherwise its file name, which is what its heading reads without `(edited)`.
        let name_in_hand = self
            .row_listed(self.editing, &in_hand.rows)
            .and_then(|row| in_hand.rows.listed.get(row))
            .map(|row| row.name.clone())
            .or_else(|| split.loaded.as_ref().map(|saved| saved.file.clone()))
            .unwrap_or_default();
        // The bank it opens on is the one the patch came from, whichever bank its list now shows;
        // a patch never saved is offered the bank its list shows.
        let bank_in_hand = split
            .loaded
            .as_ref()
            .map_or_else(|| split.bank.clone(), |saved| saved.bank.clone());
        ListsView {
            splits: BySide::from_fn(|side| self.split_list_view(side, &lists[side])),
            editing: self.editing,
            name_in_hand,
            bank_in_hand,
            can_rename_or_delete: self.can_rename_or_delete(),
        }
    }

    /// One split's part of the view, from that split's list as [`Setting::list_for`] gave it.
    fn split_list_view(&self, side: Side, list: &Listing) -> SplitListView {
        SplitListView {
            named: self.name_shown(side),
            // Found by file each time, not remembered as an index: a patch saved under a new name
            // moves everything after it along, and names repeat. No row is highlighted while the
            // patch differs from what was saved (`ST.PATCH.05`).
            row: self.row_of(side, &list.rows),
            edited: self.side_edited(side),
            live: self.side_sounds_any_key(side),
            bank: self.bank_of(side).to_owned(),
            sent: list.sending.then(|| list.rows.listed.clone()),
            unreadable: list.rows.unreadable.clone(),
        }
    }

    /// One split's list: the patches in the bank it shows, read through that split's own cache, and
    /// whether the page needs them again.
    ///
    /// A different bank is a change even where its names happen to match. Nothing here scales with
    /// the bank's size unless the bank has changed: [`patches::BankList`] lists the directory only
    /// when it has changed, and whether the page has the rows is a comparison of two numbers.
    pub(super) fn list_for(&mut self, side: Side) -> Listing {
        let directory = self.bank_dir_of(side);
        let bank = self.bank_of(side).to_owned();
        let cache = &mut self.list_caches[side];
        let (rows, generation) = cache.rows(directory.as_deref());
        let now = Sent { bank, generation };
        let sending = cache.sent.as_ref() != Some(&now);
        if sending {
            cache.sent = Some(now);
        }
        Listing { rows, sending }
    }

    /// The bank one split's list shows.
    pub(super) fn bank_of(&self, side: Side) -> &str {
        &self.splits[side].bank
    }

    /// The directory one split's list reads its patches from.
    fn bank_dir_of(&self, side: Side) -> Option<PathBuf> {
        patches::bank_dir(&self.home, self.bank_of(side))
    }

    /// Show a bank in one split's list: the patch each split holds is untouched. A bank that is
    /// not there is refused in `CMP.PATCH`'s words. `ST.PATCH.11` criterion 1.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.BANKS
    pub(super) fn show_bank(&mut self, side: Side, bank: &str) -> Result<(), Refusal> {
        banks::bank_directory(&self.home, bank)?;
        bank.clone_into(&mut self.splits[side].bank);
        Ok(())
    }

    /// Point any list showing a bank that has gone at HOME, and any showing a renamed bank at its
    /// new name.
    pub(super) fn banks_follow(&mut self, was: &str, now: Option<&str>) {
        for side in Side::BOTH {
            let bank = &mut self.splits[side].bank;
            if bank == was {
                now.unwrap_or(patches::HOME).clone_into(bank);
            }
        }
    }

    /// The file of the first patch a split's list shows for `bank`, where the bank holds one: the
    /// rows that list would show, in its order, read through that list's own cache.
    pub(super) fn first_in(&mut self, side: Side, bank: &str) -> Option<String> {
        let directory = patches::bank_dir(&self.home, bank);
        let (rows, _) = self.list_caches[side].rows(directory.as_deref());
        rows.listed.first().map(|row| row.file.clone())
    }
}
