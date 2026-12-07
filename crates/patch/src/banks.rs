//! Patches kept in named banks: `CAP.PATCH.BANKS`.
//!
//! A bank is a directory directly inside the patch directory, holding patch files. Nothing else
//! marks it as one, so a folder copied in by hand, restored from a backup or shared is a bank like
//! any other (`ST.PATCH.11`). This lists the banks, creates, renames and deletes them, and moves
//! patches kept loose in the patch directory, outside any bank, into MY SOUNDS. A bank created,
//! renamed or deleted is flushed to the disk before this returns, so that the change survives a
//! power cut.
//!
//! HOME can be read like any other bank, and everything here that would change it refuses. Keeping
//! its contents correct is `CAP.PATCH.HOME`'s job, in [`crate::home`].

use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::flushing;
use crate::naming::safe_stem;

#[cfg(test)]
mod tests;

/// The bank of patches built into the instrument.
pub const HOME: &str = "HOME";

/// The bank that patches kept loose in the patch directory are moved into.
pub const MY_SOUNDS: &str = "MY SOUNDS";

/// The patch file extension.
pub const ENDING: &str = "phaisor";

/// How many of the things that keep a bank from being deleted its refusal names; the rest are
/// counted, so that a folder holding hundreds of other files still gives a refusal that can be
/// read in one line. Reasoned, not measured.
const NAMED_IN_THE_WAY: usize = 3;

/// One bank, as the bank list shows it.
#[derive(Debug)]
pub struct Listed {
    /// Its name, which is its directory's name.
    pub name: String,
    /// What its directory holds; or, where the directory could not be read whole, why. A bank that
    /// cannot be read is not shown as holding no patches.
    pub holds: io::Result<Contents>,
}

/// What a bank's directory holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contents {
    /// The number of patches.
    pub patches: usize,
    /// Everything else directly in it, in name order. Anything here keeps the bank from being
    /// deleted.
    pub others: Vec<Other>,
}

/// Something in a bank's directory that is not a patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Other {
    /// A folder, by its name.
    Folder(String),
    /// A file that is not a patch file, by its name.
    File(String),
}

impl Other {
    /// What is at `path`, by its name.
    fn at(path: &Path) -> Self {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        if path.is_dir() {
            Self::Folder(name)
        } else {
            Self::File(name)
        }
    }
}

impl fmt::Display for Other {
    /// "the folder Archive", "the file notes.txt".
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Folder(name) => write!(out, "the folder {name}"),
            Self::File(name) => write!(out, "the file {name}"),
        }
    }
}

impl Listed {
    /// The count [`delete`] needs confirmed for this bank, which is the number of patches it holds
    /// and what the question before deleting it says; or why [`delete`] would refuse it, as the
    /// bank stood when it was listed.
    ///
    /// For a bank that is a link to a directory elsewhere, deleting removes only the link, and the
    /// patches counted stay in the directory it points to.
    ///
    /// implements: CAP.PATCH.BANKS
    ///
    /// # Errors
    ///
    /// [`Error::HomeNotDeleted`] for HOME, [`Error::Bank`] where its directory could not be read
    /// whole, and [`Error::NotOnlyPatches`] where it holds anything other than patches.
    pub fn deleting(self) -> Result<usize, Error> {
        if self.name == HOME {
            return Err(Error::HomeNotDeleted);
        }
        let Contents { patches, others } = self.holds.map_err(bank(&self.name, Doing::Reading))?;
        only_patches(&self.name, others)?;
        Ok(patches)
    }
}

/// [`Error::NotOnlyPatches`] for the bank `name`, where it holds anything other than patches.
fn only_patches(name: &str, others: Vec<Other>) -> Result<(), Error> {
    if others.is_empty() {
        Ok(())
    } else {
        Err(Error::NotOnlyPatches {
            name: name.to_owned(),
            others,
        })
    }
}

/// A bank's directory, read whole: the paths of its patch files, in name order, and everything
/// else in it.
struct Scanned {
    /// Its patch files.
    patches: Vec<PathBuf>,
    /// Everything else, in name order.
    others: Vec<Other>,
}

impl Scanned {
    /// What the directory `bank` holds, or why it cannot be read whole.
    fn of(bank: &Path) -> io::Result<Self> {
        let (patches, others) = entries_in(bank)?
            .into_iter()
            .partition::<Vec<_>, _>(|path| is_sound_file(path));
        Ok(Self {
            patches,
            others: others.iter().map(|path| Other::at(path)).collect(),
        })
    }

    /// What the bank list shows of it.
    fn contents(self) -> Contents {
        Contents {
            patches: self.patches.len(),
            others: self.others,
        }
    }
}

/// One patch moved out of the patch directory into MY SOUNDS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gathered {
    /// Its file stem where it was.
    pub was: String,
    /// Its file stem in MY SOUNDS, numbered where that name was taken.
    pub now: String,
}

/// Why a bank could not be listed, made, renamed or deleted.
///
/// Each variant's [`Display`](fmt::Display) is the sentence the person reads.
#[derive(Debug)]
pub enum Error {
    /// Something would change HOME.
    HomeIsReadOnly,
    /// HOME was to be renamed.
    HomeNotRenamed,
    /// HOME was to be deleted.
    HomeNotDeleted,
    /// Another bank was to be called HOME.
    NameReserved,
    /// A name with nothing a bank name can hold.
    NoName,
    /// Another bank has the name, ignoring case.
    NameTaken {
        /// The bank that has it.
        taken: String,
    },
    /// No bank of that name is there.
    NoSuchBank {
        /// The name asked for.
        name: String,
    },
    /// A bank to be deleted holds a different number of patches from the number the person was
    /// shown.
    CountChanged {
        /// The bank.
        name: String,
        /// What it holds now.
        holds: usize,
        /// What the person was shown.
        shown: usize,
    },
    /// A bank to be deleted holds something other than patches, which deleting it would take
    /// with it.
    NotOnlyPatches {
        /// The bank.
        name: String,
        /// What else it holds, in name order.
        others: Vec<Other>,
    },
    /// The patch directory, or MY SOUNDS, could not be made or read.
    Directory {
        /// Which directory.
        path: PathBuf,
        /// What was being done to it.
        doing: Doing,
        /// What the operating system said.
        because: io::Error,
    },
    /// A bank could not be made, renamed or deleted.
    Bank {
        /// Which bank.
        name: String,
        /// What was being done to it.
        doing: Doing,
        /// What the operating system said.
        because: io::Error,
    },
    /// A patch kept loose in the patch directory could not be moved into MY SOUNDS.
    NotGathered {
        /// The patch's file.
        file: PathBuf,
        /// What the operating system said.
        because: io::Error,
    },
    /// HOME could not be kept as shipped.
    Home(crate::home::Error),
}

/// What was being done to a directory when it failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Making it.
    Making,
    /// Reading it.
    Reading,
    /// Renaming it.
    Renaming,
    /// Deleting it.
    Deleting,
}

impl fmt::Display for Doing {
    /// The past participle: "made", "read", "renamed", "deleted".
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Making => "made",
            Self::Reading => "read",
            Self::Renaming => "renamed",
            Self::Deleting => "deleted",
        })
    }
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // One wording for every route that refuses to change HOME, so that the person reads the
            // same reason whichever action they took.
            Self::HomeIsReadOnly => out.write_str("HOME is read-only; use another bank"),
            Self::HomeNotRenamed => out.write_str("HOME is read-only and cannot be renamed"),
            Self::HomeNotDeleted => out.write_str("HOME is read-only and cannot be deleted"),
            Self::NameReserved => out.write_str("HOME is a reserved name"),
            Self::NoName => out.write_str(
                "a bank name needs at least one character other than a space or a full stop",
            ),
            Self::NameTaken { taken } => write!(out, "a bank called {taken} already exists"),
            Self::NoSuchBank { name } => write!(out, "there is no bank called {name}"),
            Self::CountChanged { name, holds, shown } => write!(
                out,
                "{name} now holds {holds} patches, not the {shown} you were asked about, so it \
                 was not deleted"
            ),
            Self::NotOnlyPatches { name, others } => {
                let named = others.len().min(NAMED_IN_THE_WAY);
                let mut items: Vec<String> = others[..named].iter().map(Other::to_string).collect();
                if others.len() > named {
                    items.push(format!("{} more", others.len() - named));
                }
                let listed = crate::in_a_list(&items);
                let what = if others.len() == 1 {
                    "is not a patch"
                } else {
                    "are not patches"
                };
                write!(
                    out,
                    "the bank {name} holds {listed}, which {what}, so it was not deleted"
                )
            }
            Self::Directory {
                path,
                doing,
                because,
            } => write!(out, "{} could not be {doing}: {because}", path.display()),
            Self::Bank {
                name,
                doing,
                because,
            } => write!(out, "the bank {name} could not be {doing}: {because}"),
            Self::NotGathered { file, because } => write!(
                out,
                "{} could not be moved into {MY_SOUNDS}: {because}",
                file.display()
            ),
            Self::Home(why) => write!(out, "{why}"),
        }
    }
}

/// The cause is in the words, so it is not given again as the source, as the crate's
/// documentation says of every error here.
impl std::error::Error for Error {}

impl From<crate::home::Error> for Error {
    fn from(why: crate::home::Error) -> Self {
        Self::Home(why)
    }
}

/// [`Error::Directory`] for `path`, as a function to hand to `map_err`.
fn directory(path: &Path, doing: Doing) -> impl FnOnce(io::Error) -> Error + '_ {
    move |because| Error::Directory {
        path: path.to_path_buf(),
        doing,
        because,
    }
}

/// [`Error::Bank`] for the bank `name`, as a function to hand to `map_err`.
fn bank(name: &str, doing: Doing) -> impl FnOnce(io::Error) -> Error + '_ {
    move |because| Error::Bank {
        name: name.to_owned(),
        doing,
        because,
    }
}

/// Makes the patch directory ready to be shown as banks: creates it if it is not there, keeps HOME
/// as `CAP.PATCH.HOME` does, and moves any patches kept loose in it into MY SOUNDS.
///
/// Returns the patches moved.
///
/// implements: CAP.PATCH.BANKS
/// uses: CAP.PATCH.HOME
///
/// # Errors
///
/// Where the directory cannot be made, HOME cannot be kept, or a loose patch cannot be moved.
/// Whatever was done before the fault stays done, and nothing is lost: a move leaves a patch where
/// it was until it is in its new place.
pub fn prepare(directory: &Path) -> Result<Vec<Gathered>, Error> {
    flushing::create_folders(directory).map_err(self::directory(directory, Doing::Making))?;
    crate::home::keep(directory)?;
    gather_loose(directory)
}

/// Moves every patch file kept directly in the patch directory into MY SOUNDS.
///
/// Moved unchanged, and nothing is lost. Each file is moved on disk into MY SOUNDS; where MY SOUNDS
/// already holds a file of that name, or one arrives under it at the same moment, the arriving one
/// is numbered as `CAP.PATCH.NAME` numbers a repeat. A file that is not a patch file stays where it
/// is. Once moved, nothing is loose, so a second call moves nothing. `ST.PATCH.11` criterion 3.
///
/// Every patch is put in MY SOUNDS and MY SOUNDS flushed to the disk, once, before any leaves the
/// patch directory, which is flushed once they have left it, so that a power cut neither loses one
/// nor brings one back to be gathered twice.
///
/// implements: CAP.PATCH.BANKS
/// uses: CAP.PATCH.NAME
///
/// # Errors
///
/// Where the directory cannot be read, MY SOUNDS cannot be made, or a patch cannot be moved, with
/// that patch named and the patches after it left where they were; or, with the last patch moved
/// named, where the disk refuses to flush the patch directory.
pub fn gather_loose(directory: &Path) -> Result<Vec<Gathered>, Error> {
    let loose = sound_files_in(directory).map_err(self::directory(directory, Doing::Reading))?;
    if loose.is_empty() {
        return Ok(Vec::new());
    }
    let into = directory.join(MY_SOUNDS);
    flushing::create_folders(&into).map_err(self::directory(&into, Doing::Making))?;
    let crate::arriving::Moved { arrived, refused } = crate::arriving::move_all_into(
        loose.iter().map(|file| (file, stem_of(file))),
        &into,
        Some(ENDING),
        stems_in(&into),
    );
    // The patch refused is the one after the last that arrived.
    let mut refused = refused.map(|because| not_gathered(&loose[arrived.len()], because));
    let gathered: Vec<Gathered> = loose
        .iter()
        .zip(arrived)
        .map(|(file, now)| Gathered {
            was: stem_of(file),
            now,
        })
        .collect();
    // Flushed for the patches that left, whether or not the rest could.
    if let Some(last) = loose[..gathered.len()].last()
        && let Err(because) = flushing::folder(directory)
    {
        refused.get_or_insert(not_gathered(last, because));
    }
    refused.map_or(Ok(gathered), Err)
}

/// [`Error::NotGathered`] for `file`.
fn not_gathered(file: &Path, because: io::Error) -> Error {
    Error::NotGathered {
        file: file.to_path_buf(),
        because,
    }
}

/// Every bank in the patch directory, HOME first and the rest in name order, each with the number
/// of patches it holds and anything else in it, or why it could not be read.
///
/// Every directory in the patch directory is offered, including one copied in by hand since the
/// list was last read: the directory is read afresh every time. `ST.PATCH.11` criterion 4. A
/// hidden directory, one whose name begins with a full stop, is not offered; nothing this
/// instrument writes is hidden. Nor is a directory whose name is not UTF-8: a bank's name is shown
/// and typed as text, and such a name cannot be turned back into its directory's. A bank that
/// cannot be read is offered, as unreadable, so that one such bank does not stop the others being
/// listed.
///
/// implements: CAP.PATCH.BANKS
///
/// # Errors
///
/// Where the patch directory cannot be read, or its listing cannot give one of its entries.
pub fn list(directory: &Path) -> Result<Vec<Listed>, Error> {
    let entries = entries_in(directory).map_err(self::directory(directory, Doing::Reading))?;
    let mut banks: Vec<Listed> = entries
        .iter()
        .filter(|path| path.is_dir())
        .filter_map(|path| path.file_name()?.to_str().map(str::to_owned))
        .filter(|name| !name.starts_with('.'))
        .map(|name| Listed {
            holds: Scanned::of(&directory.join(&name)).map(Scanned::contents),
            name,
        })
        .collect();
    banks.sort_by(|one, two| {
        (one.name != HOME)
            .cmp(&(two.name != HOME))
            .then_with(|| one.name.cmp(&two.name))
    });
    Ok(banks)
}

/// Creates a bank, and returns the name it was created under, which is what the person sees.
///
/// The name is made safe by `CAP.PATCH.NAME`'s rule for a typed name. Two banks cannot share a
/// name, ignoring case, and no other bank may be called HOME.
///
/// implements: CAP.PATCH.BANKS
/// uses: CAP.PATCH.NAME
///
/// # Errors
///
/// Where the name is unusable or taken, the patch directory cannot be read to tell, or the
/// directory cannot be made or flushed, with the bank named.
pub fn create(directory: &Path, name: &str) -> Result<String, Error> {
    let named = usable_name(name)?;
    if let Some(taken) = taken_by(directory, &named, None)? {
        return Err(Error::NameTaken { taken });
    }
    flushing::create_folders(directory).map_err(self::directory(directory, Doing::Making))?;
    std::fs::create_dir(directory.join(&named))
        .and_then(|()| flushing::folder(directory))
        .map_err(bank(&named, Doing::Making))?;
    Ok(named)
}

/// Renames a bank, and returns its new name.
///
/// HOME cannot be renamed, and no bank may be renamed to HOME or to a name another bank has,
/// ignoring case.
///
/// implements: CAP.PATCH.BANKS
/// uses: CAP.PATCH.NAME
///
/// # Errors
///
/// Where the bank is HOME or is not there, the new name is unusable or taken, the patch directory
/// cannot be read to tell, or the rename cannot be made or flushed.
pub fn rename(directory: &Path, from: &str, to: &str) -> Result<String, Error> {
    if from == HOME {
        return Err(Error::HomeNotRenamed);
    }
    let was = bank_directory(directory, from)?;
    let named = usable_name(to)?;
    if let Some(taken) = taken_by(directory, &named, Some(from))? {
        return Err(Error::NameTaken { taken });
    }
    std::fs::rename(&was, directory.join(&named))
        .and_then(|()| flushing::folder(directory))
        .map_err(bank(from, Doing::Renaming))?;
    Ok(named)
}

/// Deletes a bank that holds patches and nothing else, and those patches.
///
/// Deleting needs the bank's count confirmed: the caller passes the number of patches it showed
/// the person, 0 for an empty bank, and a bank now holding a different number is not deleted,
/// because the person was asked about something no longer true. A bank holding anything other
/// than patches, a folder or a file of another kind, is not deleted either, since the person was
/// asked only about its patches. `ST.PATCH.13` criterion 6. HOME cannot be deleted.
///
/// Only the patch files counted are removed, one by one, and then the directory, which the
/// operating system removes only while it is empty. Anything that arrives in the bank after it was
/// read is therefore kept, with the directory, and the delete fails; by then the patch files
/// counted have been removed. A bank that is a link to a directory elsewhere is removed as a link,
/// and the directory it points to is left as it is, with its patches.
///
/// Returns the count confirmed: the number of patches deleted with the bank, or, for a bank that
/// is a link, the number left in the directory it pointed to.
///
/// implements: CAP.PATCH.BANKS
///
/// # Errors
///
/// Before anything is removed, where the bank is HOME, is not there, cannot be read whole, or
/// holds anything other than patches or a different number of patches. Part-way, as
/// [`Error::Bank`] while deleting, where a patch file or the directory cannot be removed: what was
/// removed before it stays removed, and it and whatever follows it are kept. After the removal,
/// the same error where the disk refuses to flush it.
pub fn delete(directory: &Path, name: &str, sounds_shown: usize) -> Result<usize, Error> {
    if name == HOME {
        return Err(Error::HomeNotDeleted);
    }
    let deleting = bank_directory(directory, name)?;
    // Read here rather than taken from the bank list, which may be out of date, so that the bank
    // is deleted only as it now stands.
    let Scanned { patches, others } = Scanned::of(&deleting).map_err(bank(name, Doing::Reading))?;
    only_patches(name, others)?;
    if patches.len() != sounds_shown {
        return Err(Error::CountChanged {
            name: name.to_owned(),
            holds: patches.len(),
            shown: sounds_shown,
        });
    }
    remove_bank(&deleting, &patches)
        .and_then(|()| flushing::folder(directory))
        .map_err(bank(name, Doing::Deleting))?;
    Ok(patches.len())
}

/// Removes the bank directory `bank`, holding the patch files `patches` and nothing else: each of
/// them, then the directory, or only the link where the bank is a link to a directory.
fn remove_bank(bank: &Path, patches: &[PathBuf]) -> io::Result<()> {
    if std::fs::symlink_metadata(bank)?.is_symlink() {
        return std::fs::remove_file(bank);
    }
    for patch in patches {
        std::fs::remove_file(patch)?;
    }
    std::fs::remove_dir(bank)
}

/// The directory of a bank that exists.
///
/// A name that could reach outside the patch directory is not a bank; nothing this instrument lists
/// can be one, and it is cheap to rule out.
///
/// implements: CAP.PATCH.BANKS
///
/// # Errors
///
/// [`Error::NoSuchBank`] where no bank of that name is there.
pub fn bank_directory(directory: &Path, name: &str) -> Result<PathBuf, Error> {
    let bank = directory.join(name);
    if stays_inside(name) && bank.is_dir() {
        Ok(bank)
    } else {
        Err(Error::NoSuchBank {
            name: name.to_owned(),
        })
    }
}

/// Whether a bank or patch name, joined to its directory, names something directly inside that
/// directory and cannot reach anywhere else.
///
/// The one copy of this safety check: every route that turns a name it was given into a path asks
/// it here, for a bank (`bank_directory`), a patch in a bank ([`crate::arranging`]), and the
/// interface's lists. A name that is empty, is `.` or `..`, or holds a slash or the platform's
/// separator is refused; nothing this instrument lists can be any of them.
///
/// implements: CAP.PATCH.BANKS
#[must_use]
pub fn stays_inside(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains(std::path::MAIN_SEPARATOR)
}

/// The number of patch files a directory holds, or 0 where it cannot be listed whole.
///
/// It answers 0 rather than failing, for a caller that needs only to know whether a bank it made
/// is still empty; the bank list says instead that a bank could not be read ([`Listed::holds`]).
/// Nothing is decided on that 0: [`delete`] reads the bank whole itself, and refuses one it
/// cannot.
#[must_use]
pub fn count(bank: &Path) -> usize {
    sound_files_in(bank).map_or(0, |files| files.len())
}

/// The stems of the patch files in a directory, or none where it cannot be listed whole.
///
/// It is a first guess at which names in a bank are taken, for numbering a patch copied, moved or
/// gathered into it, and may answer none: each of those arrives through `crate::arriving`, which
/// finds a name taken at the moment the patch would take it and numbers past it, so a name this
/// could not see is still never written over.
#[must_use]
pub fn stems_in(bank: &Path) -> BTreeSet<String> {
    sound_files_in(bank)
        .unwrap_or_default()
        .iter()
        .map(|file| stem_of(file))
        .collect()
}

/// A directory's listing: the entries it gave, by path in name order, and why it could not give
/// any others.
///
/// The operating system fails to give an entry only on a failing disk or file system. Such an
/// entry is a part of the directory that cannot be read. A caller with nowhere to report it fails
/// as for a directory that cannot be read ([`entries_in`]), and the search for banks to import
/// names it and goes on with the rest. Two answer without failing, for a directory that cannot be
/// listed whole: [`count`] gives 0 and [`stems_in`] no stems, each for the reason its own
/// documentation gives.
#[derive(Debug, Default)]
pub(crate) struct Entries {
    /// The path of every entry the listing gave, in name order.
    pub(crate) paths: Vec<PathBuf>,
    /// Why the listing could not give each of the others.
    pub(crate) not_given: Vec<io::Error>,
}

impl Entries {
    /// The listing of `directory`.
    pub(crate) fn of(directory: &Path) -> io::Result<Self> {
        Ok(std::fs::read_dir(directory)?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect())
    }

    /// Every path, or why the first entry not given could not be.
    pub(crate) fn whole(self) -> io::Result<Vec<PathBuf>> {
        match self.not_given.into_iter().next() {
            Some(because) => Err(because),
            None => Ok(self.paths),
        }
    }
}

/// Collected from what a directory's listing gives, which a test can give directly: no test can
/// make the operating system fail to give an entry.
impl FromIterator<io::Result<PathBuf>> for Entries {
    fn from_iter<Given: IntoIterator<Item = io::Result<PathBuf>>>(given: Given) -> Self {
        let mut entries = Self::default();
        for entry in given {
            match entry {
                Ok(path) => entries.paths.push(path),
                Err(because) => entries.not_given.push(because),
            }
        }
        entries.paths.sort();
        entries
    }
}

/// The path of every entry in a directory, in name order, so that a bank opens and lists in the
/// same order every time on every machine; or why the directory, or one of its entries, cannot be
/// read. The one place this crate lists a directory, apart from the search for banks to import.
pub(crate) fn entries_in(directory: &Path) -> io::Result<Vec<PathBuf>> {
    Entries::of(directory)?.whole()
}

/// Every path in a directory ending in [`ENDING`], in name order: [`entries_in`], for patches.
pub(crate) fn patch_files_in(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = entries_in(directory)?;
    files.retain(|path| has_patch_ending(path));
    Ok(files)
}

/// The patch files directly in a directory, in name order ([`is_sound_file`]): unlike
/// [`patch_files_in`], without a folder that happens to end in [`ENDING`].
fn sound_files_in(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = entries_in(directory)?;
    files.retain(|path| is_sound_file(path));
    Ok(files)
}

/// Whether `path` is a patch file: a file, or a link to one, ending in [`ENDING`].
fn is_sound_file(path: &Path) -> bool {
    has_patch_ending(path) && path.is_file()
}

/// Whether `path` ends in [`ENDING`], whatever it is.
fn has_patch_ending(path: &Path) -> bool {
    path.extension().is_some_and(|ending| ending == ENDING)
}

/// A file's stem, which for a patch file is its name in the bank.
pub(crate) fn stem_of(file: &Path) -> String {
    file.file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
}

/// A typed bank name made safe, or why it cannot be one.
fn usable_name(name: &str) -> Result<String, Error> {
    let named = safe_stem(name).ok_or(Error::NoName)?;
    if named.eq_ignore_ascii_case(HOME) {
        return Err(Error::NameReserved);
    }
    Ok(named)
}

/// The bank already holding a name, ignoring case, other than the one being renamed.
///
/// A patch directory not made yet holds none. One that cannot be read whole is refused, since the
/// bank it could not show might be the one holding the name.
fn taken_by(directory: &Path, name: &str, renaming: Option<&str>) -> Result<Option<String>, Error> {
    let entries = match entries_in(directory) {
        Ok(entries) => entries,
        Err(because) if because.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(because) => return Err(self::directory(directory, Doing::Reading)(because)),
    };
    Ok(entries
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .filter(|existing| Some(*existing) != renaming)
        .find(|existing| existing.eq_ignore_ascii_case(name))
        .map(str::to_owned))
}
