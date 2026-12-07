//! Save the patch, load it back, list a bank.
//!
//! Capability `CAP.UI.LIBRARY.PATCHES`.
//!
//! HOME is a read-only bank of presets built into the program (`CAP.PATCH.HOME`). Patches the
//! player builds are saved to the other banks, which is what makes them outlive the program
//! (`ST.PATCH.01`).
//!
//! The interface adds no wording of its own to a failure. Anything unreadable is reported by
//! `CMP.PATCH`, whose messages already name the file, say what is wrong with it and say that
//! nothing has changed. Two wordings for one failure would be two things to keep in step.

use std::path::{Path, PathBuf};

use phaisor_patch::naming::safe_stem;
use phaisor_patch::{
    Error, HANDLES_PER_OPERATOR, NamedFile, Patch, load_whole, named_files_in, save, save_replacing,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// A patch file's extension.
///
/// `CMP.PATCH` lists a bank by looking for this extension, so a patch saved under any other would
/// exist and never appear in the list. Written here once, matching `CMP.PATCH`'s own behaviour.
const ENDING: &str = "phaisor";

/// Where a patch named by the player is written.
///
/// The rule that makes a name safe for a file belongs to `CMP.PATCH`, not here. It owns turning a
/// patch name into a file name, because imported DX7 patches are named by their authors and go
/// through the same rule. A second rule here could disagree with it, for example about full stops
/// and underscores, and a patch the importer wrote as `E.PIANO 1.phaisor` would be looked for as
/// `E-PIANO 1.phaisor` and would not load.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.NAME
#[must_use]
pub(crate) fn file_for(home: &Path, name: &str) -> PathBuf {
    let stem = safe_stem(name).unwrap_or_else(|| "untitled".to_owned());
    home.join(format!("{stem}.{ENDING}"))
}

/// The file of the patch a list is showing, or `None` where the name could reach outside the
/// directory it came from.
///
/// Nothing is made safe here, deliberately. The name in the list is the file's own name, read from
/// the directory a moment earlier; putting it back through a rule that decides what a name may
/// contain can only turn a name that exists into one that does not. The only thing refused is a
/// name that could reach outside the directory it came from, which nothing this instrument lists
/// can be and which is cheap to rule out.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.BANKS
#[must_use]
pub(crate) fn file_of(home: &Path, shown: &str) -> Option<PathBuf> {
    phaisor_patch::banks::stays_inside(shown).then(|| home.join(format!("{shown}.{ENDING}")))
}

/// The bank loose patches are gathered into; the tests name it.
#[cfg(test)]
pub(crate) use phaisor_patch::banks::MY_SOUNDS;
pub(crate) use phaisor_patch::banks::{Error as BankError, HOME, Listed};

/// A bank's directory: a directory directly inside the patch directory, or `None` where the name
/// could leave the patch directory, the same guard [`file_of`] keeps for a patch.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.BANKS
#[must_use]
pub(crate) fn bank_dir(home: &Path, bank: &str) -> Option<PathBuf> {
    phaisor_patch::banks::stays_inside(bank).then(|| home.join(bank))
}

/// The banks, HOME first, each with how many patches it holds, after HOME has been restored and
/// any loose patches have been moved into MY SOUNDS.
///
/// This is what a bank selector shows when it opens, so a bank copied in by hand appears without a
/// restart and a damaged HOME is written out again, as `ST.PATCH.11` and `ST.PATCH.12` require of
/// opening the selector.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.BANKS
/// uses: CAP.PATCH.HOME
///
/// # Errors
///
/// Where the patch directory cannot be read. A HOME that cannot be restored is not an error here:
/// the banks are listed as they are, and the reason comes back beside them.
pub(crate) fn banks(home: &Path) -> Result<(Vec<Listed>, Option<BankError>), BankError> {
    let trouble = phaisor_patch::banks::prepare(home).err();
    Ok((phaisor_patch::banks::list(home)?, trouble))
}

/// What a save does where a patch in the bank already has the file the name is written to, which
/// `save_patch` reads as the page names it, `"new"` or `"replacing"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Saving {
    /// Refuses it ([`Error::AlreadyThere`]) and writes nothing: replacing a patch always asks
    /// first.
    New,
    /// Writes over it: for a caller that has asked.
    Replacing,
}

/// Save the current patch under a name, into the bank directory `home`.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.SAVE
///
/// # Errors
///
/// When the file cannot be written, or a patch is already there and `saving` is [`Saving::New`].
/// Whatever was there before is untouched, which is what `CMP.PATCH` guarantees and says in its own
/// message.
pub(crate) fn save_as(
    patch: &Patch,
    home: &Path,
    name: &str,
    handles: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
    saving: Saving,
) -> Result<PathBuf, Error> {
    let file = file_for(home, name);
    // The name the player typed is written inside the patch as well as into the file name.
    // `file_for` makes the file name safe, so the two can differ; the name inside keeps it exact.
    //
    // The waveform dials' handle positions are written too, because at a pure sine they cannot be
    // worked out from the patch again. A caller with none to give writes none.
    match saving {
        Saving::New => save(patch, &file, Some(name), handles)?,
        Saving::Replacing => save_replacing(patch, &file, Some(name), handles)?,
    }
    Ok(file)
}

/// The name of the patch that saving under `name` into a bank would replace, where there is one.
///
/// Decided on the file the name would be written to, through [`file_for`], so a name that differs
/// from the one already there only in what is made safe on the way to a file (a run of spaces, a
/// slash) is found too. The name given back is the patch's own, as it carries it inside, or its
/// file name where it carries none or cannot be read: it is the patch that would be replaced, so
/// it is the one the confirmation names.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.NAME
/// uses: CAP.PATCH.LOAD
#[must_use]
pub(crate) fn in_the_way(bank: &Path, name: &str) -> Option<String> {
    let file = file_for(bank, name);
    if !file.is_file() {
        return None;
    }
    let own = load_whole(&file).ok().and_then(|loaded| loaded.name);
    own.or_else(|| {
        file.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
    })
}

/// Every patch in a bank as a [`Row`], the name it shows with the file it is in, without loading
/// any of them.
///
/// This is what the patch list needs, rather than [`phaisor_patch::bank`]. The screen is rebuilt
/// after every command, the list is part of the screen, and building it through `bank` would load
/// every file in the patch directory as a full patch only to discard it: about a third of a second
/// per command at 1,295 patches, about twelve seconds at 45,145, measured on 2026-08-22.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.COLLECT
///
/// # Errors
///
/// When the directory cannot be read.
pub(crate) fn names(directory: &Path) -> Result<Vec<Row>, Error> {
    named_files_in(directory).map(as_rows).map(told_apart)
}

/// The listing as rows, each patch's shown name with its file.
fn as_rows(files: Vec<NamedFile>) -> Vec<Row> {
    files
        .into_iter()
        .map(|file| Row {
            name: file.shown,
            file: file.stem,
        })
        .collect()
}

/// The same rows, each shown by a name no other row in the list shares.
///
/// A row whose shown name another row also shows is shown by its file name instead, which is
/// always different: a patch arriving where its name is taken is stored as `INIT (2)` and still
/// carries `INIT` inside, so two rows would read `INIT` and could not be told apart
/// (`ST.PATCH.13`). A name no other row shares is shown as the patch carries it, padding and all.
/// Repeated until no two rows match, since a file name can be another patch's own name.
///
/// Names are matched as the page shows them, with every run of spaces read as one: a DX7 pads a
/// name with spaces, so `BASS 1` and `BASS    1` are two patches that read alike on the screen.
fn told_apart(mut rows: Vec<Row>) -> Vec<Row> {
    let as_seen = |name: &str| name.split_whitespace().collect::<Vec<_>>().join(" ");
    loop {
        let mut seen = std::collections::HashMap::<String, usize>::new();
        for row in &rows {
            *seen.entry(as_seen(&row.name)).or_default() += 1;
        }
        let shared: std::collections::HashSet<String> = seen
            .into_iter()
            .filter(|(_, rows)| *rows > 1)
            .map(|(shown, _)| shown)
            .collect();
        let mut changed = false;
        for row in &mut rows {
            if shared.contains(&as_seen(&row.name)) && row.name != row.file {
                row.file.clone_into(&mut row.name);
                changed = true;
            }
        }
        if !changed {
            return rows;
        }
    }
}

/// The same names, without re-reading a file whose stamp has not changed.
///
/// This is what the screen uses, because it asks on every command. [`names`] above opens every
/// file every time, which at five thousand patches makes the interface unusable. The cache is
/// `CMP.PATCH`'s and the reasoning is with it.
///
/// implements: CAP.UI.LIBRARY.PATCHES
/// uses: CAP.PATCH.COLLECT
pub(crate) fn names_cached(
    cache: &mut phaisor_patch::Names,
    directory: &Path,
) -> Result<Vec<Row>, Error> {
    cache.in_directory(directory).map(as_rows).map(told_apart)
}

/// One row of a list: the name a patch shows and the file it is in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Row {
    /// The name the row shows ([`told_apart`]).
    pub(crate) name: String,
    /// The file the patch is in, without its extension.
    ///
    /// This is what the page sends back when a row is clicked, never the name, because the file
    /// cannot be recovered from the name. Two patches can carry the same name (62 of the 256 in a
    /// patch directory built from the eight DX7 ROM banks do), and since a patch carries its
    /// author's name inside it, the name shown is not the file name either: `PIANO   1` is in
    /// `PIANO 1.phaisor`. A file looked up by the name shown can be the wrong file.
    pub(crate) file: String,
}

/// One list's rows, as last read and made distinct, with an index from each file to its row.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Rows {
    /// The rows, in the order the list shows them.
    pub(crate) listed: Vec<Row>,
    /// Why there are no rows, in `CMP.PATCH`'s words, where the bank could not be read.
    pub(crate) unreadable: Option<String>,
    /// Each file's row.
    index: std::collections::HashMap<String, usize>,
}

impl From<Vec<Row>> for Rows {
    /// The rows given, in the order given, with each file's row indexed.
    fn from(listed: Vec<Row>) -> Self {
        let index = listed
            .iter()
            .enumerate()
            .map(|(at, row)| (row.file.clone(), at))
            .collect();
        Self {
            listed,
            unreadable: None,
            index,
        }
    }
}

impl Rows {
    /// No rows, because the bank could not be read, and why.
    fn unreadable(fault: &Error) -> Self {
        Self {
            unreadable: Some(fault.to_string()),
            ..Self::default()
        }
    }

    /// The row a file is on, where it is listed.
    #[must_use]
    pub(crate) fn row_of(&self, file: &str) -> Option<usize> {
        self.index.get(file).copied()
    }
}

/// How long after a bank directory's modification time it is trusted to show the next change.
///
/// A file system's timestamps move in ticks, a few milliseconds on most, and two changes inside one
/// tick leave the directory's time as it was after the first. A directory changed this recently is
/// therefore listed again on every command until the time has settled, which costs a few listings
/// after a change and never misses one.
const SETTLING: std::time::Duration = std::time::Duration::from_secs(1);

/// One list's names, kept until its bank changes on disk.
///
/// Asking the disk for the whole bank on every command (the size and time of every file, through
/// [`names_cached`]), then making the rows distinct and comparing every name with the list last
/// sent, costs 1.5 seconds per command at 148,469 patches and 0.2 at 24,717. The bank directory has
/// a modification time of its own, which changes whenever a file arrives in it, leaves it or is
/// renamed, and a patch is saved by writing beside it and renaming into place, so a save changes it
/// too. So the bank is listed only when that time has changed, or has changed too recently to be
/// trusted ([`SETTLING`]); otherwise the rows from last time are given back, with the generation
/// number that says whether they are the ones the page already has.
///
/// What it cannot see: a file rewritten in place by another program, which changes the file and
/// not the directory. Nothing this instrument does writes in place, and the `CMP.PATCH` name cache
/// has the same limit for a file rewritten within one tick at the same length.
///
/// A bank that could not be read is listed again at every command, because making a folder
/// readable again leaves its time alone.
#[derive(Debug, Default)]
pub(crate) struct BankList {
    /// The directory last listed and its time then, where that time can be trusted.
    listed: Option<(PathBuf, std::time::SystemTime)>,
    /// The rows from that listing.
    rows: std::sync::Arc<Rows>,
    /// Raised whenever the rows change, so a caller can tell the page's copy is current without
    /// comparing them.
    generation: u64,
}

impl BankList {
    /// The rows of the bank in `directory`, listing it only where it has changed, and their
    /// generation. No directory has no rows; a directory that cannot be read has none either, and
    /// says why.
    ///
    /// implements: CAP.UI.LIBRARY.PATCHES
    /// uses: CAP.PATCH.COLLECT
    pub(crate) fn rows(
        &mut self,
        cache: &mut phaisor_patch::Names,
        directory: Option<&Path>,
    ) -> (std::sync::Arc<Rows>, u64) {
        let Some(directory) = directory else {
            self.listed = None;
            return self.replace_rows(Rows::default());
        };
        // Read before listing, so a change made while the listing runs leaves a later time behind
        // it and is seen at the next command.
        let changed = std::fs::metadata(directory)
            .and_then(|stamp| stamp.modified())
            .ok();
        if let (Some((was_directory, was_changed)), Some(changed)) = (&self.listed, changed)
            && was_directory == directory
            && *was_changed == changed
        {
            return (std::sync::Arc::clone(&self.rows), self.generation);
        }
        let listing_at = std::time::SystemTime::now();
        let rows = names_cached(cache, directory)
            .map_or_else(|fault| Rows::unreadable(&fault), Rows::from);
        self.listed = changed
            .filter(|_| rows.unreadable.is_none())
            .filter(|changed| {
                changed
                    .checked_add(SETTLING)
                    .is_some_and(|settled| settled <= listing_at)
            })
            .map(|changed| (directory.to_path_buf(), changed));
        self.replace_rows(rows)
    }

    /// Keep `rows` as the rows last listed, a new generation where they differ, and give them back
    /// with their generation.
    fn replace_rows(&mut self, rows: Rows) -> (std::sync::Arc<Rows>, u64) {
        if *self.rows != rows {
            self.rows = std::sync::Arc::new(rows);
            self.generation += 1;
        }
        (std::sync::Arc::clone(&self.rows), self.generation)
    }
}
