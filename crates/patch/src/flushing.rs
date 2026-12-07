//! Flushing what a save, a rename or a removal changed to the disk, so it survives a power cut.
//!
//! A file system keeps a change in its cache and writes it to the disk in its own time, seconds
//! later. A power cut in between loses the change, and can keep a file's new name while losing the
//! data behind it, leaving the name on an empty or partly written file. Two flushes close the gap,
//! in this order:
//! - a file's data ([`data`]), before the file is put under its name, so that the name never
//!   reaches the disk ahead of what it names;
//! - the folder ([`folder`]), once a name in it has been added or removed, so that the change of
//!   name is on the disk before the operation returns. Where a file leaves one name only once it is
//!   under another, as in a move or a rename, the folder holding the new name is flushed before the
//!   old name is removed, so that no power cut can leave the file under neither.
//!
//! A folder made to hold patches is flushed in the folder it was made in ([`create_folders`]), so
//! that a patch put into it does not reach the disk only to be lost with its folder.
//!
//! An operation on several patches flushes each folder it changed once, at its end, and in between
//! makes only the flushes its next step waits for. A copy flushes each copy's data before it takes
//! its name. A move, and the gathering of loose patches, put every patch under its new name and
//! flush the folder they went to once, before any patch leaves its old name, so that the order
//! above holds for all of them with one flush of each folder. An import is the exception: it writes
//! hundreds of patches, puts each in place unflushed, and at its end flushes the data of all of
//! them at once ([`data_of_every`]) and then its folder. A power cut during an import can leave the
//! patches written so far empty or partly written; once it has returned, every one of them
//! survives.
//!
//! A flush the disk refuses fails the operation, as a write it refuses does. What was already
//! changed stays changed: undoing it would need the disk that has just failed.
//!
//! In this crate's own tests nothing is flushed unless a test watches for it (`watching`), so that
//! the race tests' thousands of saves do not each wait for the disk. A test that watches sees every
//! flush an operation makes, in order, with what the folder held at that moment, and the flushes
//! are made. The crates that use this one turn on its `testing` feature for their own tests, and
//! only for those, so that their hundreds of saves do not wait for the disk either.

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

#[cfg(test)]
pub(crate) mod watching;

#[cfg(test)]
use watching::instead;

/// When what an operation writes is flushed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum When {
    /// As it is written: a file's data before it is put under its name, and the folder once it is.
    Now,
    /// By the caller, once everything it writes is in place: an import's.
    AtTheEnd,
}

/// What a flush makes reach the disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flush {
    /// A file's data.
    Data,
    /// A folder's names: what was added to it or removed from it.
    Folder,
}

/// What a flush is replaced by: nothing, in the instrument; a flush that does nothing, with the
/// `testing` feature, in the tests of the crates that use this one. In this crate's own tests
/// `watching` decides.
#[cfg(not(test))]
fn instead(_: Flush, _: &Path) -> Option<io::Result<()>> {
    cfg!(feature = "testing").then_some(Ok(()))
}

/// Flushes the data of `file`, open at `path`, to the disk.
pub(crate) fn data(file: &File, path: &Path) -> io::Result<()> {
    instead(Flush::Data, path).unwrap_or_else(|| file.sync_data())
}

/// Flushes the names in `folder` to the disk.
pub(crate) fn folder(folder: &Path) -> io::Result<()> {
    instead(Flush::Folder, folder)
        .unwrap_or_else(|| File::open(folder).and_then(|opened| opened.sync_all()))
}

/// The folder `path` is in: its parent, or the current folder where it is a bare name.
pub(crate) fn folder_of(path: &Path) -> &Path {
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    }
}

/// Creates `folder` and every folder above it that is missing, as [`std::fs::create_dir_all`]
/// does, and flushes the folder each was made in.
pub(crate) fn create_folders(folder: &Path) -> io::Result<()> {
    if folder.as_os_str().is_empty() || folder.is_dir() {
        return Ok(());
    }
    let above = folder_of(folder);
    create_folders(above)?;
    match std::fs::create_dir(folder) {
        Ok(()) => self::folder(above),
        // Made by something else meanwhile, which `create_dir_all` also accepts.
        Err(why) if why.kind() == io::ErrorKind::AlreadyExists && folder.is_dir() => Ok(()),
        Err(why) => Err(why),
    }
}

/// How many threads [`data_of_every`] flushes on.
///
/// A file system with a journal commits the flushes that are waiting together in one write to it,
/// so each further thread waiting takes a share of the cost. Measured on an overlay file system,
/// importing the 41 banks of the DX7 collection, 1,280 patches, in three runs each: 7.0 s on one
/// thread (one run 1.06 s), 3.5 s on four, 1.8 s on eight, 0.75 to 1.0 s on sixteen, 0.59 to 0.60 s
/// on thirty-two and 0.39 s on sixty-four, against 0.17 s unflushed. Thirty-two takes most of the
/// gain for a moderate number of threads, each of which does nothing but wait for the disk.
const FLUSHING_THREADS: usize = 32;

/// Flushes the data of every file in `files` to the disk, on [`FLUSHING_THREADS`] threads at once,
/// and returns each file that could not be flushed, with why.
pub(crate) fn data_of_every(files: &[PathBuf]) -> Vec<(PathBuf, io::Error)> {
    let mut failed = Vec::new();
    let mut flushing = Vec::with_capacity(files.len());
    for file in files {
        match instead(Flush::Data, file) {
            None => flushing.push(file),
            Some(Ok(())) => {}
            Some(Err(why)) => failed.push((file.clone(), why)),
        }
    }
    let share = flushing.len().div_ceil(FLUSHING_THREADS).max(1);
    std::thread::scope(|scope| {
        let threads: Vec<_> = flushing
            .chunks(share)
            .map(|some| {
                scope.spawn(move || {
                    some.iter()
                        .filter_map(|file| {
                            File::open(file)
                                .and_then(|opened| opened.sync_data())
                                .err()
                                .map(|why| ((*file).clone(), why))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for thread in threads {
            failed.extend(
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            );
        }
    });
    failed
}
