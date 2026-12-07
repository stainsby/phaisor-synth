//! The seam through which this crate's tests see the flushes an operation makes, without timing
//! anything.

use std::cell::RefCell;
use std::io;
use std::path::{Path, PathBuf};

use super::{Flush, folder_of};
use crate::tests::support::names_in;

/// One flush an operation made, as a test watching it sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Flushed {
    /// What was flushed.
    pub(crate) flush: Flush,
    /// The file or folder flushed.
    pub(crate) path: PathBuf,
    /// Every name in the folder concerned at that moment, in name order: the file's own folder for
    /// its data, the folder itself for its names. It shows where the operation had got to: whether
    /// a file was yet under its new name, and whether an old name was yet removed.
    pub(crate) names: Vec<String>,
}

/// Something a test does at one flush, as another instrument working on the same files can.
type Meanwhile = Box<dyn FnOnce()>;

/// What a watch has seen so far, the flush it refuses, and what it does at a flush.
struct Watch {
    /// Every flush made while watching, in order.
    seen: Vec<Flushed>,
    /// The number of the flush to refuse, counting from 0.
    refusing: Option<usize>,
    /// The number of the flush, counting from 0, just before which this is done.
    meanwhile: Option<(usize, Meanwhile)>,
}

thread_local! {
    /// The watch on this thread, where a test has set one. Each test runs on a thread of its own,
    /// so a watch never sees another test's flushes.
    static WATCH: RefCell<Option<Watch>> = const { RefCell::new(None) };
}

/// Runs `operation`, and returns what it returned and every flush it made on this thread, in
/// order. Each flush is made.
pub(crate) fn watch<T>(operation: impl FnOnce() -> T) -> (T, Vec<Flushed>) {
    watching(None, None, operation)
}

/// [`watch`], with the flush numbered `refused`, counting from 0, refused as a failing disk refuses
/// one, and not made. Every other flush is made.
pub(crate) fn watch_refusing<T>(
    refused: usize,
    operation: impl FnOnce() -> T,
) -> (T, Vec<Flushed>) {
    watching(Some(refused), None, operation)
}

/// [`watch`], with `meanwhile` done just before the flush numbered `at`, counting from 0, is
/// recorded and made: for a test in which something else changes the files at that moment of the
/// operation, as another instrument open on the same patch directory can.
pub(crate) fn watch_meanwhile<T>(
    at: usize,
    meanwhile: impl FnOnce() + 'static,
    operation: impl FnOnce() -> T,
) -> (T, Vec<Flushed>) {
    watching(None, Some((at, Box::new(meanwhile))), operation)
}

/// What [`watch`], [`watch_refusing`] and [`watch_meanwhile`] share.
fn watching<T>(
    refusing: Option<usize>,
    meanwhile: Option<(usize, Meanwhile)>,
    operation: impl FnOnce() -> T,
) -> (T, Vec<Flushed>) {
    WATCH.set(Some(Watch {
        seen: Vec::new(),
        refusing,
        meanwhile,
    }));
    let done = operation();
    let seen = WATCH.take().map(|watch| watch.seen).unwrap_or_default();
    (done, seen)
}

/// What a flush is replaced by in this crate's tests: nothing while a test watches, so that the
/// flush is made, except the one it refuses; and while none watches, a flush that does nothing, so
/// that the tests' saves do not wait for the disk.
pub(super) fn instead(flush: Flush, path: &Path) -> Option<io::Result<()>> {
    let due = WATCH.with_borrow_mut(|watch| {
        let watch = watch.as_mut()?;
        let at = watch.seen.len();
        watch.meanwhile.take_if(|(when, _)| *when == at)
    });
    // Done outside the watch, and before the names are read, so that this flush records what it
    // changed.
    if let Some((_, meanwhile)) = due {
        meanwhile();
    }
    WATCH.with_borrow_mut(|watch| {
        let Some(watch) = watch else {
            return Some(Ok(()));
        };
        let refused = watch.refusing == Some(watch.seen.len());
        let folder = match flush {
            Flush::Data => folder_of(path),
            Flush::Folder => path,
        };
        watch.seen.push(Flushed {
            flush,
            path: path.to_path_buf(),
            names: names_in(folder),
        });
        refused.then(|| {
            Err(io::Error::other(
                "refused by the test, as a failing disk refuses",
            ))
        })
    })
}
