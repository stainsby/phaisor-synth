//! The bank manager: the banks, each bank's patches, and creating, renaming, deleting and
//! arranging them. `CAP.UI.LIBRARY.BANKS`.
//!
//! Every action on a bank or a patch is `CMP.PATCH`'s; this adds no rule of its own about what may
//! happen to a bank, and passes a refusal on in `CMP.PATCH`'s words.

use std::path::Path;

use phaisor_patch::{arranging, banks};
use serde::{Deserialize, Serialize};
use tauri::{Manager as _, State};

use super::library::{Moved, Saved};
use super::said::Refusal;
use super::{Held, Setting, View, change, change_giving_back, off_the_window};
use crate::patches;

#[cfg(test)]
mod tests;

/// One bank, as a selector and the bank manager show it.
///
/// A bank whose folder could not be read is always refused, so the conversion never gives one
/// with neither a count nor a refusal.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub(super) struct BankView {
    /// Its name.
    pub(super) name: String,
    /// How many patches it holds, or `None` where its folder could not be read.
    pub(super) patches: Option<usize>,
    /// Why Delete bank would not delete it, where it would not, in `CMP.PATCH`'s words: it is HOME,
    /// its folder could not be read, or it holds something other than patches. The bank manager
    /// says this in place of asking.
    pub(super) refused: Option<String>,
}

impl From<banks::Listed> for BankView {
    fn from(bank: banks::Listed) -> Self {
        let name = bank.name.clone();
        let patches = bank.holds.as_ref().ok().map(|contents| contents.patches);
        Self {
            name,
            patches,
            refused: bank
                .deleting()
                .err()
                .map(|why| Refusal::Bank(why).to_string()),
        }
    }
}

/// The banks, as a selector shows them when it opens.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub(super) struct BanksView {
    /// Every bank, HOME first.
    pub(super) banks: Vec<BankView>,
    /// Why HOME could not be restored or a loose patch could not be moved, where that happened.
    pub(super) trouble: Option<String>,
}

impl BanksView {
    /// The banks in a patch directory, preparing it first.
    pub(super) fn of(home: &Path) -> Self {
        match patches::banks(home) {
            Ok((found, trouble)) => Self {
                banks: found.into_iter().map(BankView::from).collect(),
                trouble: trouble.map(|why| why.to_string()),
            },
            Err(why) => Self::nothing(&why.to_string()),
        }
    }

    /// No banks, and why.
    pub(super) fn nothing(why: &str) -> Self {
        Self {
            banks: Vec::new(),
            trouble: Some(why.to_owned()),
        }
    }
}

/// One bank's patches, as a column of the bank manager shows them.
#[derive(Serialize, Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct PatchesView {
    /// Each patch's row: the name it shows and the file it is in, which is what is sent back.
    pub(super) rows: Vec<patches::Row>,
    /// Why there are none, where the bank could not be read: in `CMP.PATCH`'s words, or
    /// [`Refusal::Internal`]'s where the patch directory could not be reached.
    pub(super) unreadable: Option<String>,
}

impl PatchesView {
    /// No patches, and why.
    fn unreadable(why: &str) -> Self {
        Self {
            unreadable: Some(why.to_owned()),
            ..Self::default()
        }
    }
}

/// The whole screen, and the bank a bank manager action left in place, as `create_bank`,
/// `rename_bank` and `import_banks` answer.
#[derive(Serialize)]
pub(super) struct BankNamed {
    /// The whole screen, as every command answers.
    pub(super) view: View,
    /// The bank made, renamed or imported into, under the name it was stored as, which is not
    /// always the name typed: a name is made safe as a file name, so "Brass & Strings" is made as
    /// "Brass - Strings". `None` where the action was refused, or left no bank behind.
    ///
    /// Given back so that the page shows the bank by the name the instrument knows, rather than
    /// working the name out from the banks it lists.
    pub(super) bank: Option<String>,
}

/// A view read from the patch directory, which holds nothing and says why where the directory
/// could not be reached.
trait Unreached {
    /// The view holding nothing, saying `why`.
    fn unreached(why: &str) -> Self;
}

impl Unreached for BanksView {
    fn unreached(why: &str) -> Self {
        Self::nothing(why)
    }
}

impl Unreached for PatchesView {
    fn unreached(why: &str) -> Self {
        Self::unreadable(why)
    }
}

/// Read from the patch directory off the window's thread ([`off_the_window`]). Where the directory
/// cannot be reached, which only an internal fault can cause, the answer is the view's own
/// [`Unreached::unreached`] with [`Refusal::Internal`]'s words, which the page shows where the
/// answer would have been.
///
/// It takes the setting rather than the application, and the view's type decides the answer where
/// the directory is not reached, so that the tests drive each way this can fail without a window.
async fn from_the_patch_directory<T: Unreached + Send + 'static>(
    held: &Held,
    read: impl FnOnce(&Path) -> T + Send + 'static,
) -> T {
    let home = match held.setting() {
        Ok(state) => state.home.clone(),
        Err(why) => return T::unreached(&why.to_string()),
    };
    off_the_window(move || read(&home))
        .await
        .unwrap_or_else(|why| T::unreached(&why.to_string()))
}

/// The banks, after HOME has been restored and loose patches moved, as a selector shows them.
///
/// Read again each time a selector or the bank manager opens, so a bank copied in by hand appears
/// without a restart and a damaged HOME is written out again (`ST.PATCH.11` criterion 4,
/// `ST.PATCH.12` criterion 3). Read off the window's thread, as each bank's patches are counted.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.BANKS
/// uses: CAP.PATCH.HOME
#[tauri::command]
pub(super) async fn banks_listed(app: tauri::AppHandle) -> BanksView {
    from_the_patch_directory(&app.state::<Held>(), BanksView::of).await
}

/// One bank's patches, for a column of the bank manager.
///
/// Read through the lists' own route, `patches::names` (`CAP.PATCH.COLLECT`), so a column names a
/// patch exactly as a list does. Read off the window's thread, as a bank of thousands of patches
/// takes tens of milliseconds to read.
///
/// implements: CAP.UI.LIBRARY.BANKS
/// uses: CAP.PATCH.COLLECT
#[tauri::command]
pub(super) async fn bank_patches(bank: String, app: tauri::AppHandle) -> PatchesView {
    from_the_patch_directory(&app.state::<Held>(), move |home| patches_in(home, &bank)).await
}

/// Create a bank, and give back the name it was stored as.
///
/// implements: CAP.UI.LIBRARY.BANKS
#[tauri::command]
pub(super) fn create_bank(name: &str, held: State<'_, Held>) -> Result<BankNamed, Refusal> {
    bank_change(held, |state| state.create_bank(name))
}

/// Rename a bank, and give back the name it was stored as.
///
/// implements: CAP.UI.LIBRARY.BANKS
#[tauri::command]
pub(super) fn rename_bank(
    from: &str,
    to: &str,
    held: State<'_, Held>,
) -> Result<BankNamed, Refusal> {
    bank_change(held, |state| state.rename_bank(from, to))
}

/// Apply an action on a bank through [`change_giving_back`], and give back beside the screen the
/// bank's name as the action stored it, or `None` where it was refused.
pub(super) fn bank_change(
    held: State<'_, Held>,
    act: impl FnOnce(&mut Setting) -> Result<String, Refusal>,
) -> Result<BankNamed, Refusal> {
    let (view, bank) = change_giving_back(held, |state| match act(state) {
        Ok(named) => (Ok(()), Some(named)),
        Err(refusal) => (Err(refusal), None),
    })?;
    Ok(BankNamed { view, bank })
}

/// Delete a bank, with the number of patches the player confirmed.
///
/// implements: CAP.UI.LIBRARY.BANKS
#[tauri::command]
pub(super) fn delete_bank(
    name: &str,
    patches: usize,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.delete_bank(name, patches))
}

/// What the bank manager does with the patches chosen in one column.
///
/// The page names it as `"remove"`, or as `{ "copy": { "to": BANK } }` or
/// `{ "move": { "to": BANK } }`; anything else is refused before the command runs, so a copy or a
/// move cannot be asked for without a bank to go to.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Arrangement {
    /// Copy them into a bank, the other column's.
    Copy {
        /// The bank.
        to: String,
    },
    /// Move them into a bank, the other column's.
    Move {
        /// The bank.
        to: String,
    },
    /// Delete them.
    Remove,
}

/// Copy, move or remove patches between banks.
///
/// implements: CAP.UI.LIBRARY.BANKS
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "a list arrives from the page owned; it cannot be borrowed from the message as a slice"
)]
pub(super) fn arrange_patches(
    how: Arrangement,
    patches: Vec<String>,
    from: &str,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.arrange(&how, &patches, from))
}

impl Setting {
    /// Create a bank, and give back the name it was stored as: the name given, made safe as a file
    /// name by `CMP.PATCH`.
    ///
    /// implements: CAP.UI.LIBRARY.BANKS
    /// uses: CAP.PATCH.BANKS
    pub(super) fn create_bank(&mut self, name: &str) -> Result<String, Refusal> {
        Ok(banks::create(&self.home, name)?)
    }

    /// Rename a bank, keeping each split's patch and list with it, and give back the name it was
    /// stored as, cleaned as [`Self::create_bank`]'s is.
    ///
    /// implements: CAP.UI.LIBRARY.BANKS
    /// uses: CAP.PATCH.BANKS
    pub(super) fn rename_bank(&mut self, from: &str, to: &str) -> Result<String, Refusal> {
        let named = banks::rename(&self.home, from, to)?;
        self.follow(&|was| Moved::to_if(was.bank == from, &Saved::new(&named, &was.file)));
        self.banks_follow(from, Some(&named));
        Ok(named)
    }

    /// Delete a bank, once the player has confirmed how many patches go with it.
    ///
    /// implements: CAP.UI.LIBRARY.BANKS
    /// uses: CAP.PATCH.BANKS
    pub(super) fn delete_bank(&mut self, name: &str, patches: usize) -> Result<(), Refusal> {
        banks::delete(&self.home, name, patches)?;
        self.follow(&|was| Moved::gone_if(was.bank == name));
        self.banks_follow(name, None);
        Ok(())
    }

    /// Copy, move or remove patches, and keep both splits' records of their patches up to date.
    ///
    /// implements: CAP.UI.LIBRARY.BANKS
    /// uses: CAP.PATCH.ARRANGE
    pub(super) fn arrange(
        &mut self,
        how: &Arrangement,
        patches: &[String],
        from: &str,
    ) -> Result<(), Refusal> {
        let (arranged, to) = match how {
            Arrangement::Copy { to } => (arranging::copy(&self.home, patches, from, to), None),
            Arrangement::Move { to } => (
                arranging::move_to(&self.home, patches, from, to),
                Some(to.as_str()),
            ),
            Arrangement::Remove => (arranging::remove(&self.home, patches, from), None),
        };
        // A copy leaves every patch where it was, so only a move or a removal is followed.
        if !matches!(how, Arrangement::Copy { .. }) {
            let done: Vec<(Saved, Option<Saved>)> = arranged
                .done
                .iter()
                .map(|done| {
                    (
                        Saved::new(from, &done.was),
                        done.now
                            .as_ref()
                            .and_then(|now| to.map(|to| Saved::new(to, now))),
                    )
                })
                .collect();
            self.follow(&|was| {
                done.iter()
                    .find(|(file, _)| file == was)
                    .map_or(Moved::Untouched, |(_, now)| {
                        now.clone().map_or(Moved::Gone, Moved::To)
                    })
            });
        }
        // A message only when it stopped short: what was done is visible in the two columns.
        let count = arranged.done.len();
        arranged
            .refused
            .map_or(Ok(()), |why| Err(Refusal::StoppedAfter { count, why }))
    }
}

/// One bank's patches as a column shows them: what [`bank_patches`] gives back. A bank that cannot
/// be read has none, and says why in `CMP.PATCH`'s words.
pub(super) fn patches_in(home: &Path, bank: &str) -> PatchesView {
    let Some(directory) = patches::bank_dir(home, bank) else {
        return PatchesView::default();
    };
    match patches::names(&directory) {
        Ok(rows) => PatchesView {
            rows,
            unreadable: None,
        },
        Err(fault) => PatchesView::unreadable(&fault.to_string()),
    }
}
