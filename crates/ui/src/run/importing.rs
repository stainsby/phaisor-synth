//! Importing DX7 banks into a bank: choosing what to import, the import itself off the window's
//! thread, and its report. `CAP.UI.LIBRARY.BANKS`.

use crate::words::grouped;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use phaisor_patch::{banks, importing};

use super::banks::{BankNamed, bank_change};
use super::library::patch_or_patches;
use super::said::{Notice, Refusal};
use super::{Held, Setting, change};

/// What separates the thousands of a count in the import's report: a comma, as in
/// "Imported 24,717 patches".
const COUNT_SEPARATOR: char = ',';
#[cfg(test)]
mod tests;

/// Where an import is going, prepared while the instrument's state lock is held and then carried
/// to the import, which runs without holding it.
pub(super) struct ImportPlan {
    /// The bank file or folder chosen.
    source: PathBuf,
    /// The bank the patches go into.
    bank: String,
    /// That bank's directory.
    directory: PathBuf,
    /// Whether the bank was created for this import, and so is removed if it ends up empty.
    new: bool,
}

/// The event that tells the page how many patches an import has brought in so far.
const IMPORTING: &str = "import-progress";

/// How often, at most, the count is sent while an import runs: often enough to be seen moving,
/// seldom enough that sending it costs nothing beside the import.
const TOLD_EVERY: std::time::Duration = std::time::Duration::from_millis(100);

/// Ask the system's file dialogue for a DX7 bank file, or a folder of them.
///
/// Asynchronous because a synchronous command runs on the window's own thread, which the dialogue
/// needs to draw itself: waiting for it there would deadlock.
///
/// implements: CAP.UI.LIBRARY.BANKS
#[tauri::command]
pub(super) async fn choose_import_source(folder: bool, app: tauri::AppHandle) -> Option<String> {
    use tauri::Manager as _;
    use tauri_plugin_dialog::DialogExt as _;
    let mut asking = app.dialog().file().set_title(if folder {
        "Import a folder of DX7 banks"
    } else {
        "Import a DX7 bank"
    });
    // It opens where the last one left off, and the first time in the home directory rather than
    // the working directory. The setting is not held while the dialogue is open.
    let held = app.state::<Held>();
    let remembered = held
        .0
        .lock()
        .ok()
        .and_then(|state| state.import_place.clone());
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if let Some(place) = where_the_import_opens(remembered.as_deref(), home.as_deref()) {
        asking = asking.set_directory(place);
    }
    let chosen = if folder {
        asking.blocking_pick_folder()
    } else {
        asking
            .add_filter("DX7 bank", &["syx", "SYX"])
            .blocking_pick_file()
    };
    let chosen = chosen.and_then(|path| path.into_path().ok())?;
    if let (Some(place), Ok(mut state)) = (place_to_remember(&chosen), held.0.lock()) {
        state.import_place = Some(place);
    }
    Some(chosen.display().to_string())
}

/// Import a DX7 bank file, or a folder of them, into a bank, and give back that bank where the
/// import left it ([`ImportPlan::bank_left`]).
///
/// The bank is prepared and the report written under the state lock; the import itself runs off
/// the window's thread without it, so the window stays responsive through thousands of files, and
/// the page is sent the count so far ([`IMPORTING`]) as it rises.
///
/// implements: CAP.UI.LIBRARY.BANKS
/// uses: CAP.PATCH.ADOPT
#[tauri::command]
pub(super) async fn import_banks(
    source: String,
    into: String,
    new: bool,
    app: tauri::AppHandle,
) -> Result<BankNamed, Refusal> {
    use tauri::{Emitter as _, Manager as _};
    let held = app.state::<Held>();
    let planned = match held.0.lock() {
        Ok(mut state) => state.plan_import(&source, &into, new),
        Err(_) => return Err(Refusal::Internal),
    };
    let plan = match planned {
        Ok(plan) => plan,
        Err(why) => return bank_change(held, |_| Err(why)),
    };
    let telling = app.clone();
    let ran = tauri::async_runtime::spawn_blocking(move || {
        let mut told_at: Option<std::time::Instant> = None;
        let result = run_import(&plan, &mut |so_far| {
            if told_at.is_none_or(|at| at.elapsed() >= TOLD_EVERY) {
                let _ = telling.emit(IMPORTING, so_far);
                told_at = Some(std::time::Instant::now());
            }
        });
        (plan, result)
    })
    .await;
    match ran {
        Ok((plan, result)) => {
            let view = change(held, |state| state.finish_import(&plan, result))?;
            Ok(BankNamed {
                view,
                bank: plan.bank_left(),
            })
        }
        Err(why) => bank_change(held, |_| Err(Refusal::ImportFailed(why))),
    }
}

impl ImportPlan {
    /// The bank the import went into, where it is still there once [`Setting::finish_import`] has
    /// removed a new bank the import left empty.
    pub(super) fn bank_left(self) -> Option<String> {
        self.directory.is_dir().then_some(self.bank)
    }
}

impl Setting {
    /// Prepare the bank an import goes into: the one named, or a new one named after what was
    /// chosen.
    ///
    /// implements: CAP.UI.LIBRARY.BANKS
    /// uses: CAP.PATCH.BANKS
    pub(super) fn plan_import(
        &mut self,
        source: &str,
        into: &str,
        new: bool,
    ) -> Result<ImportPlan, Refusal> {
        let source = PathBuf::from(source);
        let bank = if new {
            new_bank_for(&self.home, &source, into)?
        } else {
            into.to_owned()
        };
        let directory = banks::bank_directory(&self.home, &bank)?;
        Ok(ImportPlan {
            source,
            bank,
            directory,
            new,
        })
    }

    /// Report what an import did, in one line, and remove a new bank that ended up empty, so a
    /// refused import leaves nothing behind.
    ///
    /// One line and no list of files ([`import_report`]): a collection can hold thousands of files,
    /// and a line for each would bury the result.
    ///
    /// implements: CAP.UI.LIBRARY.BANKS
    /// uses: CAP.PATCH.BANKS
    pub(super) fn finish_import(
        &mut self,
        plan: &ImportPlan,
        result: Result<importing::Import, Vec<(PathBuf, importing::Refusal)>>,
    ) -> Result<Notice, Refusal> {
        // A new bank that could not be removed stays in the bank selectors, empty. The import's own
        // report is what the player asked for, so this is said on standard error beside it.
        if plan.new
            && banks::count(&plan.directory) == 0
            && let Err(why) = banks::delete(&self.home, &plan.bank, 0)
        {
            eprintln!("The empty bank {} was left behind: {why}", plan.bank);
        }
        match result {
            Ok(import) => Ok(Notice::Imported {
                import,
                bank: plan.bank.clone(),
            }),
            Err(refused) => Err(Refusal::NothingImported(refused)),
        }
    }
}

/// Run an import, passing `so_far` the number of patches written after each bank.
///
/// implements: CAP.UI.LIBRARY.BANKS
/// uses: CAP.PATCH.ADOPT
pub(super) fn run_import(
    plan: &ImportPlan,
    so_far: &mut dyn FnMut(usize),
) -> Result<importing::Import, Vec<(PathBuf, importing::Refusal)>> {
    importing::banks_counting(
        std::slice::from_ref(&plan.source),
        &plan.directory,
        None,
        importing::Existing::Kept,
        so_far,
    )
    .map_err(|nothing| nothing.refused)
}

/// Where an Import dialogue opens: the remembered directory while it still exists, and otherwise
/// the home directory.
///
/// implements: CAP.UI.LIBRARY.BANKS
fn where_the_import_opens(remembered: Option<&Path>, home: Option<&Path>) -> Option<PathBuf> {
    remembered
        .filter(|place| place.is_dir())
        .or(home)
        .map(Path::to_path_buf)
}

/// What to remember after something is chosen for import: the directory containing it, so a
/// folder chosen is shown among its neighbours next time.
///
/// implements: CAP.UI.LIBRARY.BANKS
fn place_to_remember(chosen: &Path) -> Option<PathBuf> {
    chosen.parent().map(Path::to_path_buf)
}

/// An "s" where a count is not one.
pub(super) fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

/// A file as the report names it: its file name, without its directory.
fn shown_file(file: &Path) -> String {
    file.file_name().map_or_else(
        || file.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// Create the new bank an import goes into, named as asked or after what was chosen, numbered
/// where that name is taken.
fn new_bank_for(home: &Path, source: &Path, asked: &str) -> Result<String, banks::Error> {
    let wanted = if asked.trim().is_empty() {
        source.file_stem().map_or_else(
            || "IMPORTED".to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        )
    } else {
        asked.to_owned()
    };
    let taken = banks::list(home)
        .unwrap_or_default()
        .into_iter()
        .map(|bank| bank.name)
        .collect();
    let named = phaisor_patch::naming::safe_stem(&wanted).unwrap_or(wanted);
    banks::create(home, &phaisor_patch::naming::made_unique(&named, &taken))
}

/// What an import that refused every file says: each file, with why.
pub(super) fn nothing_imported(refused: &[(PathBuf, importing::Refusal)]) -> String {
    let mut said = String::from("Nothing imported: ");
    said.push_str(
        &refused
            .iter()
            .map(|(file, why)| format!("{} — {why}", shown_file(file)))
            .collect::<Vec<_>>()
            .join("; "),
    );
    said
}

/// What an import did, in one line: how many patches came in and where, how many duplicates were
/// skipped, and how many patches and files could not be read, naming the first five files and
/// counting the rest.
///
/// implements: CAP.UI.WORDS
pub(super) fn import_report(import: &importing::Import, bank: &str) -> String {
    /// How many of the files that could not be read are named; the rest are counted.
    const NAMED_AT_MOST: usize = 5;
    let mut written = 0;
    let mut repeats = 0;
    let mut refused_patches = 0;
    for from in &import.banks {
        let counts = importing::Counts::of(&from.outcomes);
        written += counts.written;
        // The same patch as one already imported or in the bank, whatever either is called.
        repeats += counts.repeated;
        refused_patches += counts.refused;
    }
    let mut said = format!(
        "Imported {} {} into {bank}",
        grouped(written, COUNT_SEPARATOR),
        patch_or_patches(written)
    );
    // Writing into a `String` cannot fail.
    if repeats > 0 {
        let _ = write!(
            said,
            "; {} duplicate{} skipped",
            grouped(repeats, COUNT_SEPARATOR),
            plural(repeats)
        );
    }
    if refused_patches > 0 {
        let _ = write!(
            said,
            "; {} {} could not be read",
            grouped(refused_patches, COUNT_SEPARATOR),
            patch_or_patches(refused_patches)
        );
    }
    let unreadable = &import.passed_over;
    if !unreadable.is_empty() {
        let _ = write!(
            said,
            "; {} file{} could not be read",
            grouped(unreadable.len(), COUNT_SEPARATOR),
            plural(unreadable.len())
        );
        said.push_str(": ");
        said.push_str(
            &unreadable
                .iter()
                .take(NAMED_AT_MOST)
                .map(|(file, _)| shown_file(file))
                .collect::<Vec<_>>()
                .join(", "),
        );
        if unreadable.len() > NAMED_AT_MOST {
            let _ = write!(
                said,
                " and {} more",
                grouped(unreadable.len() - NAMED_AT_MOST, COUNT_SEPARATOR)
            );
        }
    }
    said.push('.');
    said
}
