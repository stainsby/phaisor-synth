//! Finding the bank files a list of paths refers to: `CAP.PATCH.GATHER`.
//!
//! Separate from importing because it writes nothing, so it can be tested against a real directory
//! tree with nothing at stake, which is where the edge cases are. A directory of cartridges holds
//! `.LIB`, `.VBk` and `.mid` files beside the banks; the same file can be reached both by being
//! named and by being found under a named directory; and the order decided here decides the names
//! an import writes, so it must be fixed rather than whatever order the operating system returns.
//!
//! The two rules for what counts as a bank differ on purpose. A file the person named is a bank
//! because they said so, whatever it is called. A file found by searching a directory is not their
//! claim about that file, so only files that could be banks are taken from there.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::banks::Entries;

#[cfg(test)]
mod tests;

/// The extension a bank file must have to be taken when it is found rather than named.
const BANK_SUFFIX: &str = "syx";

/// A bank an import should read, and how it came to be in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bank {
    /// The file to read.
    pub file: PathBuf,
    /// Whether the person named this file, rather than it being found under a directory they
    /// named. It decides what happens when the file is not a bank: naming it is a claim that it is
    /// one, so a wrong claim stops the import, while a stray file under a directory is passed over.
    pub named: bool,
}

/// The banks a list of paths refers to.
#[derive(Debug, Default)]
pub struct Gathered {
    /// The banks to read, in import order.
    pub banks: Vec<Bank>,
    /// What was passed over, each with the reason.
    pub passed_over: Vec<(PathBuf, PassedOver)>,
}

/// Why a path was passed over. Its [`Display`](fmt::Display) is the reason as the person reads it.
#[derive(Debug)]
pub enum PassedOver {
    /// A directory with no file ending in `.syx` anywhere under it.
    NoBanksUnder,
    /// Something that is neither a file nor a directory, such as a device.
    NeitherFileNorDirectory,
    /// Nothing is at the path.
    NothingThere,
    /// A directory that cannot be read.
    Unreadable(io::Error),
    /// A directory whose listing could not give one of its entries. The entries it gave are
    /// searched.
    EntryUnreadable(io::Error),
}

impl fmt::Display for PassedOver {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoBanksUnder => write!(
                out,
                "no files ending in `.{BANK_SUFFIX}` were found anywhere under it"
            ),
            Self::NeitherFileNorDirectory => out.write_str("it is neither a file nor a directory"),
            Self::NothingThere => out.write_str("there is nothing at this path"),
            Self::Unreadable(because) => write!(out, "this directory cannot be read: {because}"),
            Self::EntryUnreadable(because) => {
                write!(out, "an entry in this directory cannot be read: {because}")
            }
        }
    }
}

/// The cause is in the words, so it is not given again as the source, as the crate's
/// documentation says of every error here.
impl std::error::Error for PassedOver {}

/// The banks the given paths refer to, in a fixed order, and what was passed over.
///
/// Each path is either a file, taken as a bank whatever it is called, or a directory, searched to
/// its full depth for files that could be banks.
///
/// The order is the order the paths were given, and within a directory the sorted order of its
/// entries, at every level. The names an import writes depend on it: a name already taken is
/// numbered, so which of two patches called `BRASS 1` gets the plain name is decided here. A
/// directory listing's own order is not fixed, and would make two runs of the same command write
/// different names.
///
/// A file reached twice is read once, and counts as named if either route named it.
///
/// implements: CAP.PATCH.GATHER
#[must_use]
pub fn banks_under(sources: &[PathBuf]) -> Gathered {
    let mut gathered = Gathered::default();
    // What has already been taken, by canonical path with symbolic links and `..` resolved, so that
    // the same file reached by two paths is recognised as one.
    let mut already: HashMap<PathBuf, usize> = HashMap::new();
    for source in sources {
        if source.is_file() {
            take(&mut gathered, &mut already, source, true);
        } else if source.is_dir() {
            let found_before = gathered.banks.len();
            let mut visited = BTreeSet::new();
            descend(&mut gathered, &mut already, &mut visited, source);
            if gathered.banks.len() == found_before {
                gathered
                    .passed_over
                    .push((source.clone(), PassedOver::NoBanksUnder));
            }
        } else if source.exists() {
            gathered
                .passed_over
                .push((source.clone(), PassedOver::NeitherFileNorDirectory));
        } else {
            gathered
                .passed_over
                .push((source.clone(), PassedOver::NothingThere));
        }
    }
    gathered
}

/// Adds one file to the list, or marks it as named if it is already there. `already` holds the
/// place in the list of every file taken, by its settled path, so that a collection of thousands of
/// banks is not searched once for each.
fn take(gathered: &mut Gathered, already: &mut HashMap<PathBuf, usize>, file: &Path, named: bool) {
    let settled = settle(file);
    if let Some(&at) = already.get(&settled) {
        // Reached twice. Naming wins, in either order, because naming is the stronger claim and the
        // one that decides whether a file that is not a bank stops the import.
        gathered.banks[at].named |= named;
        return;
    }
    already.insert(settled, gathered.banks.len());
    gathered.banks.push(Bank {
        file: file.to_path_buf(),
        named,
    });
}

/// Walks a directory and everything below it, in sorted order at every level.
///
/// `visited` prevents an infinite walk: a symbolic link to a directory above itself makes the tree
/// infinite, and following it would hang. Remembering the directories visited costs one lookup per
/// directory.
fn descend(
    gathered: &mut Gathered,
    already: &mut HashMap<PathBuf, usize>,
    visited: &mut BTreeSet<PathBuf>,
    directory: &Path,
) {
    if !visited.insert(settle(directory)) {
        return;
    }
    let entries = match Entries::of(directory) {
        Ok(entries) => entries,
        Err(because) => {
            gathered
                .passed_over
                .push((directory.to_path_buf(), PassedOver::Unreadable(because)));
            return;
        }
    };
    for path in listed(directory, entries, &mut gathered.passed_over) {
        if path.is_dir() {
            descend(gathered, already, visited, &path);
        } else if could_be_a_bank(&path) {
            take(gathered, already, &path, false);
        }
    }
}

/// The paths a directory's listing gave, sorted.
///
/// Each entry the listing could not give is named in `passed_over`, against the directory, rather
/// than left out without a word, and the entries it gave are still searched: one failing entry does
/// not stop the import of a whole collection. Apart from `descend`, so that a test can give it such
/// an entry.
fn listed(
    directory: &Path,
    entries: Entries,
    passed_over: &mut Vec<(PathBuf, PassedOver)>,
) -> Vec<PathBuf> {
    passed_over.extend(entries.not_given.into_iter().map(|because| {
        (
            directory.to_path_buf(),
            PassedOver::EntryUnreadable(because),
        )
    }));
    entries.paths
}

/// Whether a file found under a directory is one an import should try to read.
///
/// Judged by its extension alone, deliberately: reading every file in a collection would open the
/// MIDI files, librarian files and everything else beside the banks. A `.syx` file that is not a
/// bank is passed over by the import itself, with the reason.
fn could_be_a_bank(path: &Path) -> bool {
    path.extension()
        .is_some_and(|suffix| suffix.eq_ignore_ascii_case(BANK_SUFFIX))
}

/// The canonical path, with symbolic links and `..` resolved, so that two paths to one file
/// compare equal.
///
/// A path that cannot be resolved, because nothing is there, stands for itself, so two missing
/// paths are still reported separately.
fn settle(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
