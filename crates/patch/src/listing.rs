//! What a bank holds: its patches loaded, or only their names: `CAP.PATCH.COLLECT`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use yaml_rust2::YamlLoader;

use crate::banks::{patch_files_in, stem_of};
use crate::{Error, Patch, load_whole};

/// What a bank holds once it is opened: the patches that loaded, and the reasons for any that did
/// not.
#[derive(Debug, Default)]
pub struct Bank {
    /// Every patch that loaded, in file name order.
    pub patches: Vec<NamedPatch>,
    /// Why each of the others did not load.
    pub refused: Vec<Error>,
}

/// A patch and the name it was saved under.
#[derive(Debug, Clone, PartialEq)]
pub struct NamedPatch {
    /// Its name: the one it carries, or its file name where it carries none.
    pub name: String,
    /// What it plays.
    pub patch: Patch,
}

/// A patch file as a list shows it, without the patch being built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedFile {
    /// The name the patch carries, or its file name where it carries none.
    pub shown: String,
    /// Its file's stem, which no other patch in the bank shares.
    pub stem: String,
}

/// Every patch in a directory, and a reason for every one that could not be read.
///
/// A bank with one damaged patch in it still opens, so that one bad file does not lose a session's
/// work.
///
/// implements: CAP.PATCH.COLLECT
///
/// # Errors
///
/// [`Error::Unreadable`], naming the directory, only where it cannot be listed whole: where it
/// cannot be read, or its listing cannot give one of its entries. A patch file in it that cannot
/// be read is in [`Bank::refused`] rather than stopping the rest.
pub fn bank(directory: &Path) -> Result<Bank, Error> {
    let mut bank = Bank::default();
    for path in listed(directory)? {
        match load_whole(&path) {
            // The file name is the fallback, not the answer. A saved patch carries its name
            // exactly, where the file name has been through the rule that makes a name safe for a
            // file.
            Ok(loaded) => bank.patches.push(NamedPatch {
                name: loaded.name.unwrap_or_else(|| stem_of(&path)),
                patch: loaded.patch,
            }),
            Err(fault) => bank.refused.push(fault),
        }
    }
    Ok(bank)
}

/// The patch files in a directory, in name order, so that a bank opens and lists in the same order
/// every time on every machine.
fn listed(directory: &Path) -> Result<Vec<PathBuf>, Error> {
    patch_files_in(directory).map_err(|because| Error::Unreadable {
        file: directory.to_path_buf(),
        because,
    })
}

/// Every patch name in a directory, each with its file's stem, without building any patch.
///
/// A patch list needs only the names, and [`bank`], which builds every patch, does far more work:
/// at 1,300 patches [`bank`] took 342 ms, of which listing the directory and reading the files was
/// 6 ms, and this takes 8.5 ms (measured in August 2026).
///
/// Two patches can show the same name, but no two share a file: all eight ROM banks in one
/// directory give 256 patches, of which 62 names repeat. A caller that maps a name it showed back
/// to its patch must keep the file stem, because the name is not unique and, for a patch that
/// carries its own name, is not the file name either.
///
/// A saved patch carries its name on a line of its own beginning `name:`, because the writer puts
/// it there and nowhere else. This finds that line and parses it alone with the YAML reader, so a
/// name holding a quotation mark, a colon or a backslash comes back exactly as a whole-file parse
/// gives it. A file with no such line is called by its file name.
///
/// This differs from [`bank`] in one stated way. A hand-edited file that indents the `name` field,
/// or moves it inside another mapping, is still valid and [`bank`] still finds its name; this does
/// not, and lists the file under its file name. The file is not damaged and still loads. Asserted
/// by `an_indented_name_falls_back_to_the_file_name`.
///
/// A file that cannot be read is skipped, not reported. [`bank`] opens patches and must say why
/// one would not open; this lists names, a file it cannot read is a file it cannot name, and the
/// person meets the reason on loading it.
///
/// implements: CAP.PATCH.COLLECT
///
/// # Errors
///
/// [`Error::Unreadable`] only where the directory cannot be listed whole, as for [`bank`].
pub fn named_files_in(directory: &Path) -> Result<Vec<NamedFile>, Error> {
    Ok(listed(directory)?
        .iter()
        .filter_map(|path| named_file(path).ok())
        .collect())
}

/// One patch file as a list shows it.
fn named_file(path: &Path) -> std::io::Result<NamedFile> {
    let text = std::fs::read_to_string(path)?;
    let stem = stem_of(path);
    Ok(NamedFile {
        shown: name_on_its_own_line(&text).unwrap_or_else(|| stem.clone()),
        stem,
    })
}

/// The name from the line that carries it, or `None` where no line does.
///
/// The line is parsed by the YAML reader rather than trimmed by hand, so the quoting rules are the
/// writer's own rather than a second, approximate copy of them.
fn name_on_its_own_line(text: &str) -> Option<String> {
    let line = text.lines().find(|line| line.starts_with("name:"))?;
    let documents = YamlLoader::load_from_str(line).ok()?;
    documents.first()?["name"].as_str().map(str::to_owned)
}

/// A cache of the patch names in a directory, which opens only the files whose metadata has
/// changed.
///
/// [`named_files_in`] opens and parses every file in the directory. The screen asks for these names
/// on every command, because the view is rebuilt each time, so at 5,000 patches each command read
/// about 20 MB and parsed 5,000 documents: ten redraws took 14.5 s, against 5.2 s at 32 patches.
///
/// A file counts as unchanged when its path, length and modification time, all read from the
/// directory listing without opening it, match what the cache holds. A file rewritten to exactly
/// the same length within the resolution of its timestamp would be missed. Nothing this program
/// does produces that, since a save changes the length or the time, and the alternative, reading
/// every file to be sure, is the cost this cache removes.
#[derive(Debug, Default)]
pub struct Names {
    known: HashMap<PathBuf, Known>,
    /// The work it has done.
    work: NamesWork,
}

/// What the cache holds for one file.
#[derive(Debug)]
struct Known {
    /// The file's length when it was read.
    length: u64,
    /// The file's modification time when it was read, where the file system gives one.
    written: Option<SystemTime>,
    /// What it was read as.
    named: NamedFile,
}

/// The work a [`Names`] cache has done since it was made: the same on every machine however loaded
/// it is, so that a caller can count the work instead of timing it, where a timing measures the
/// load as much as the code.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NamesWork {
    /// Files opened.
    pub opened: usize,
    /// Directories listed. Listing reads every file's length and modification time, which,
    /// measured over a collection of 148,469 patches, was most of the cost of each command.
    pub listed: usize,
}

impl Names {
    /// An empty cache, which reads everything the first time it is asked.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The work this cache has done since it was made.
    #[must_use]
    pub const fn work(&self) -> NamesWork {
        self.work
    }

    /// The names in a directory, reading only the files whose metadata has changed.
    ///
    /// Returns the same as [`named_files_in`], in the same order, so a caller can move from one to
    /// the other with no other change.
    ///
    /// implements: CAP.PATCH.COLLECT
    ///
    /// # Errors
    ///
    /// When the directory cannot be listed whole, as for [`bank`].
    pub fn in_directory(&mut self, directory: &Path) -> Result<Vec<NamedFile>, Error> {
        self.work.listed += 1;
        let found: Vec<(PathBuf, u64, Option<SystemTime>)> = listed(directory)?
            .into_iter()
            .map(|path| {
                let stamp = std::fs::symlink_metadata(&path).ok();
                let length = stamp.as_ref().map_or(0, std::fs::Metadata::len);
                let written = stamp.and_then(|stamp| stamp.modified().ok());
                (path, length, written)
            })
            .collect();

        // A file no longer in the directory leaves the cache, so that a shrinking bank does not
        // keep the memory of what it held.
        let present: HashSet<&PathBuf> = found.iter().map(|(path, _, _)| path).collect();
        self.known.retain(|path, _| present.contains(path));

        let mut names = Vec::with_capacity(found.len());
        for (path, length, written) in found {
            let fresh = self
                .known
                .get(&path)
                .is_none_or(|known| known.length != length || known.written != written);
            if fresh {
                self.work.opened += 1;
                let Ok(read) = named_file(&path) else {
                    continue;
                };
                self.known.insert(
                    path.clone(),
                    Known {
                        length,
                        written,
                        named: read,
                    },
                );
            }
            if let Some(known) = self.known.get(&path) {
                names.push(known.named.clone());
            }
        }
        Ok(names)
    }
}
