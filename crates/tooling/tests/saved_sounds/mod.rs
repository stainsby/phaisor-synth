//! Finding saved patch files, for the tests that play every patch they can find.

use std::path::{Path, PathBuf};

/// Every `.phaisor` file under a directory, at any depth, in a fixed order.
///
/// # Panics
///
/// If the directory, or any directory under it, cannot be read: a test that plays every saved
/// patch fails then, rather than passing on the patches it happened to reach.
pub fn sounds_under(directory: &Path, into: &mut Vec<PathBuf>) {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(directory)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect()
        })
        .unwrap_or_else(|why| panic!("{}: {why}", directory.display()));
    paths.sort();
    for path in paths {
        if path.is_dir() {
            sounds_under(&path, into);
        } else if path.extension().is_some_and(|ending| ending == "phaisor") {
            into.push(path);
        }
    }
}
