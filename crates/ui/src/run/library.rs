//! Saved patches on the screen: saving the patch being edited into a bank, renaming or deleting
//! it, and keeping each split's record of its saved patch true when patches or banks move.
//! `CAP.UI.LIBRARY.PATCHES`.
//!
//! Every action on a bank or a patch is `CMP.PATCH`'s; this adds no rule of its own about what may
//! happen to a bank or a patch, and passes a refusal on in `CMP.PATCH`'s words.

use std::path::{Path, PathBuf};

use phaisor_patch::arranging;
use phaisor_patch::banks;
use tauri::State;

use super::said::{NotDone, Refusal, as_a_sentence};
use super::splits::with_rooms_settled;
use super::{Held, Setting, Side, View, change, opening_patch};
use crate::patches;
use crate::patches::Saving;

#[cfg(test)]
mod tests;

/// A saved patch: the bank it is in, and its file there without the extension.
///
/// What a split remembers its patch by, so that its list can mark it wherever that list is
/// looking. The settings file writes one as `BANK/file`, which is unambiguous because neither a
/// bank's name nor a patch's file name can contain a slash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Saved {
    /// The bank it is in.
    pub(super) bank: String,
    /// Its file in that bank, without the extension.
    pub(super) file: String,
}

impl Saved {
    /// The patch in `file` in `bank`.
    pub(super) fn new(bank: &str, file: &str) -> Self {
        Self {
            bank: bank.to_owned(),
            file: file.to_owned(),
        }
    }

    /// A saved patch as the settings file writes it, `BANK/file`, or `None` where it names no bank.
    pub(super) fn read(written: &str) -> Option<Self> {
        let (bank, file) = written.split_once('/')?;
        Some(Self::new(bank, file))
    }
}

impl std::fmt::Display for Saved {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{}/{}", self.bank, self.file)
    }
}

/// What a list's heading says of a patch that will not load: its name and the reason on one line,
/// and its file's path on the next, which only the tooltip shows.
///
/// Named by its file, which is the name its list shows for a file whose own name cannot be read,
/// with the reason in the player's terms. A full path in the heading would be truncated.
pub(super) fn not_loaded(fault: &phaisor_patch::Error) -> String {
    use phaisor_patch::Error as Fault;
    let named = |file: &Path| {
        file.file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
    };
    let (words, file, more) = match fault {
        Fault::NotTheFormat { file, .. }
        | Fault::NotAPatch { file, .. }
        | Fault::Loops { file, .. } => (
            format!("{} is not a valid patch file.", named(file)),
            file,
            String::new(),
        ),
        Fault::FormatNotRead { file, found } => (
            format!(
                "{} is in patch format {found}; this version of phaisor-synth reads format {}.",
                named(file),
                phaisor_patch::CONTENTS_VERSION
            ),
            file,
            String::new(),
        ),
        Fault::Unreadable { file, because } => (
            format!("{} could not be opened.", named(file)),
            file,
            format!(": {because}"),
        ),
        // Not a loading fault: worded as the patch format words it.
        Fault::NotWritten { .. }
        | Fault::FolderInTheWay { .. }
        | Fault::HomeIsReadOnly { .. }
        | Fault::AlreadyThere { .. } => return as_a_sentence(&fault.to_string()),
    };
    format!("{words}\n{}{more}", file.display())
}

/// The patch selected and loaded in place of one deleted from a bank it leaves empty: HOME's Piano
/// (`ST.PATCH.17` criterion 6). A file of HOME's, named by its stem.
const AFTER_THE_LAST: &str = "Piano";

/// What became of a split's saved patch after patches or banks were arranged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Moved {
    /// It is where it was.
    Untouched,
    /// It is now here.
    To(Saved),
    /// It is gone.
    Gone,
}

impl Moved {
    /// Moved to `now` where `moved`, and otherwise untouched.
    pub(super) fn to_if(moved: bool, now: &Saved) -> Self {
        if moved {
            Self::To(now.clone())
        } else {
            Self::Untouched
        }
    }

    /// Gone where `gone`, and otherwise untouched.
    pub(super) const fn gone_if(gone: bool) -> Self {
        if gone { Self::Gone } else { Self::Untouched }
    }
}

impl Setting {
    /// The path of a patch given as `BANK/file`, or `None` where either part could reach outside
    /// the patch directory.
    pub(super) fn patch_path(&self, saved: &Saved) -> Option<PathBuf> {
        patches::bank_dir(&self.home, &saved.bank)
            .and_then(|bank| patches::file_of(&bank, &saved.file))
    }

    /// Save the patch being edited under a name, into the bank given (which the save box always
    /// sends) or the bank its list shows, and record it as the patch being edited.
    ///
    /// HOME is refused in `CMP.PATCH`'s words; the box never offers it. Saved into a bank other
    /// than the one shown, the list moves to that bank, so the patch just saved is in view and
    /// marked. `ST.PATCH.11` criterion 2.
    ///
    /// A patch already in the bank under that name is replaced only where `saving` is
    /// [`Saving::Replacing`], which the screen sends once the player has chosen Replace; otherwise
    /// nothing is written and the list's heading says so. The screen asks first, through
    /// [`Setting::in_the_way`].
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.SAVE
    pub(super) fn save_into(
        &mut self,
        name: &str,
        into: Option<&str>,
        saving: Saving,
    ) -> Result<(), Refusal> {
        let bank = into.map_or_else(|| self.in_hand().bank.clone(), str::to_owned);
        if into.is_some() {
            banks::bank_directory(&self.home, &bank)?;
        }
        // A name that could reach outside the patch directory is not a bank, in `CMP.PATCH`'s
        // words.
        let Some(directory) = patches::bank_dir(&self.home, &bank) else {
            return Err(Refusal::Bank(banks::Error::NoSuchBank { name: bank }));
        };
        let split = self.in_hand();
        let handles = split.handle_rows();
        match patches::save_as(&split.patch, &directory, name, Some(&handles), saving) {
            Ok(file) => {
                // Under the name the file took, which a name made safe for a file can change.
                let saved = file
                    .file_stem()
                    .map(|stem| Saved::new(&bank, &stem.to_string_lossy()));
                let patch = *self.patch();
                // What was saved is now the reference for `edited`.
                let split = self.in_hand_mut();
                split.loaded.clone_from(&saved);
                split.as_saved = patch;
                split.bank = bank;
                // So is the other split's, where it holds the same file: it keeps playing what it
                // has, and reads as edited where that is no longer what the file holds.
                let across = &mut self.splits[self.editing.across()];
                if across.loaded.is_some() && across.loaded == saved {
                    across.as_saved = patch;
                }
                // No message: the list shows the patch saved, marked as being edited.
                Ok(())
            }
            // Worded as a patch in a bank, not a path. Reached only where the screen did not ask
            // first.
            Err(phaisor_patch::Error::AlreadyThere { .. }) => Err(Refusal::AlreadyThere {
                there: self
                    .in_the_way(name, &bank)
                    .unwrap_or_else(|| name.to_owned()),
                bank,
                not: NotDone::Saved,
            }),
            Err(fault) => Err(Refusal::NotWritten(fault)),
        }
    }

    /// The patch saving under `name` into `bank` would replace, by its own name, where there is
    /// one: what the screen asks about before it saves. Saving back over the patch being edited is
    /// one of these, and is asked about too.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.NAME
    fn in_the_way(&self, name: &str, bank: &str) -> Option<String> {
        patches::bank_dir(&self.home, bank)
            .and_then(|directory| patches::in_the_way(&directory, name))
    }

    /// Bring each split's record of where its patch is up to date after patches have moved, a bank
    /// has been renamed, or patches or a bank have gone.
    ///
    /// `moved` says what became of a split's saved patch. A patch that moved keeps playing and its
    /// list shows its new bank (`ST.PATCH.13` criterion 7). One that is gone keeps playing and
    /// counts as unsaved, so choosing another patch asks before it is lost: the same answer the
    /// instrument gives a patch whose file disappeared while it was closed.
    pub(super) fn follow(&mut self, moved: &dyn Fn(&Saved) -> Moved) {
        let gone = with_rooms_settled(opening_patch());
        for side in Side::BOTH {
            let split = &mut self.splits[side];
            let Some(was) = split.loaded.as_ref() else {
                continue;
            };
            match moved(was) {
                Moved::Untouched => {}
                Moved::To(now) => {
                    split.bank.clone_from(&now.bank);
                    split.loaded = Some(now);
                }
                Moved::Gone => {
                    split.loaded = None;
                    split.as_saved = gone;
                }
            }
        }
    }

    /// The bank and file of the patch being edited, where it is a saved patch: what the Algorithm
    /// group's Rename and Delete act on. HOME is refused by `CMP.PATCH`, in its own words.
    fn saved_in_hand(&self) -> Result<Saved, Refusal> {
        self.in_hand().loaded.clone().ok_or(Refusal::NeverSaved)
    }

    /// Whether the patch being edited can be renamed or deleted: a saved patch, in a bank other
    /// than HOME. It greys out Rename and Delete, so the screen and the refusals agree.
    pub(super) fn can_rename_or_delete(&self) -> bool {
        self.saved_in_hand()
            .is_ok_and(|saved| saved.bank != patches::HOME)
    }

    /// Rename the patch being edited in its bank, and keep each split that holds it on it under its
    /// new name.
    ///
    /// A name another patch in the bank has is refused, as nothing replaces a patch without asking,
    /// and worded as for a save that met one. Unsaved edits stay; what the file holds is what was
    /// saved.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.ARRANGE
    fn rename_in_hand(&mut self, to: &str) -> Result<(), Refusal> {
        let Saved { bank, file } = self.saved_in_hand()?;
        let renamed = arranging::rename(&self.home, &bank, &file, to);
        self.after_renaming(&bank, &file, to, renamed)
    }

    /// What follows a rename of the patch `file` in `bank` to `to`: each split holding it follows
    /// it to its new name, and a refusal is worded in the screen's terms.
    ///
    /// Kept apart from [`Setting::rename_in_hand`] so a test can hand it the one outcome no
    /// single-threaded test can produce: a rename refused because another instance of the
    /// instrument saved under the patch's own name meanwhile.
    fn after_renaming(
        &mut self,
        bank: &str,
        file: &str,
        to: &str,
        renamed: Result<String, arranging::NotRenamed>,
    ) -> Result<(), Refusal> {
        let refused = match renamed {
            Ok(now) => {
                let was = Saved::new(bank, file);
                let now = Saved::new(bank, &now);
                self.follow(&|held| Moved::to_if(*held == was, &now));
                // No message: the list and the heading show the new name.
                return Ok(());
            }
            Err(refused) => refused,
        };
        let said = match refused.why {
            arranging::Refusal::File(phaisor_patch::Error::AlreadyThere { .. }) => {
                Refusal::AlreadyThere {
                    there: self
                        .in_the_way(to, bank)
                        .unwrap_or_else(|| to.trim().to_owned()),
                    bank: bank.to_owned(),
                    not: NotDone::Renamed,
                }
            }
            why => Refusal::NotArranged(why),
        };
        // Where the patch came back under another name, beside a patch another instance saved
        // under its own name meanwhile, each split holding it follows it there, so neither is left
        // holding the other instance's patch under its name; and the box says so.
        let Some(came_back) = refused.came_back_as else {
            return Err(said);
        };
        let was = Saved::new(bank, file);
        let now = Saved::new(bank, &came_back);
        self.follow(&|held| Moved::to_if(*held == was, &now));
        Err(Refusal::CameBack {
            refused: Box::new(said),
            back: came_back,
            file: file.to_owned(),
        })
    }

    /// Delete the patch being edited from its bank, once the player has confirmed, and select and
    /// load the first patch in that bank in its place, or HOME's Piano where the bank is then empty
    /// (`ST.PATCH.17` criterion 6). The deleted patch is not kept in the split being edited, whose
    /// unsaved changes the question before Delete names. The other split, where it holds the same
    /// patch unchanged, loads the same patch in its place; where it has changed that patch, it keeps
    /// the changed patch, unsaved, as a split does whose file has gone, since the question did not
    /// ask about it. Each split that loads one shows that patch's bank in its list, with the
    /// patch's row lit, and the panels stay on the split they were showing.
    ///
    /// Where the patch chosen in its place will not load, the heading says why and the split keeps
    /// the deleted patch as an unsaved patch, as a split does whose file has gone.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.ARRANGE
    /// uses: CAP.PATCH.LOAD
    fn delete_in_hand(&mut self) -> Result<(), Refusal> {
        let was = self.saved_in_hand()?;
        let removed = arranging::remove(&self.home, std::slice::from_ref(&was.file), &was.bank);
        if let Some(why) = removed.refused {
            return Err(Refusal::NotDeleted(why));
        }
        // Read before `follow` marks every split that held it as unsaved: the split being edited,
        // and the other where it has nothing unsaved to lose.
        let holding: Vec<Side> = Side::BOTH
            .into_iter()
            .filter(|side| self.splits[*side].loaded.as_ref() == Some(&was))
            .filter(|side| *side == self.editing || !self.side_edited(*side))
            .collect();
        self.follow(&|held| Moved::gone_if(*held == was));
        let instead = self.first_in(self.editing, &was.bank).map_or_else(
            || Saved::new(patches::HOME, AFTER_THE_LAST),
            |first| Saved::new(&was.bank, &first),
        );
        let showing = self.editing;
        let mut said = Ok(());
        for side in holding {
            match self.load_onto(side, &instead) {
                // The bank is the one the patch was just loaded from, so it is there.
                Ok(()) => {
                    let _ = self.show_bank(side, &instead.bank);
                }
                Err(refused) => said = said.and(Err(refused)),
            }
        }
        self.edit_side(showing);
        said
    }
}

/// "patch" or "patches", by the count.
pub(super) fn patch_or_patches(count: usize) -> &'static str {
    if count == 1 { "patch" } else { "patches" }
}

/// The patch saving under a name into a bank would replace, by its own name, or `None`: what the
/// save box asks about before it saves.
///
/// implements: CAP.UI.LIBRARY.PATCHES
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its `State` by value"
)]
pub(super) fn patch_in_the_way(name: &str, bank: &str, held: State<'_, Held>) -> Option<String> {
    held.0
        .lock()
        .ok()
        .and_then(|state| state.in_the_way(name, bank))
}

/// Rename the patch being edited in its bank: the Algorithm group's Rename, once a name is typed in
/// the save box.
///
/// implements: CAP.UI.LIBRARY.PATCHES
#[tauri::command]
pub(super) fn rename_patch_in_hand(to: &str, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.rename_in_hand(to))
}

/// Delete the patch being edited from its bank: the Algorithm group's Delete, once the player has
/// confirmed on the page. It asks nothing itself: the page has asked.
///
/// implements: CAP.UI.LIBRARY.PATCHES
#[tauri::command]
pub(super) fn delete_patch_in_hand(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::delete_in_hand)
}
