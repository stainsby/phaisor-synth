//! What the integration tests share: a directory of a test's own, running the page's scripts under
//! Node, walking a folder, and reading the page's markup and stylesheets. The directory and the
//! walk are the workspace's shared test support; running under Node is the crate's own, the file
//! its unit tests use, compiled in here.
//!
//! Each file in `tests/` is a crate of its own, and includes this module.

#![allow(
    unused_imports,
    dead_code,
    reason = "each test file that includes this module uses part of it"
)]

use std::path::{Path, PathBuf};

#[path = "../../src/node.rs"]
mod node;

pub mod page;

pub use node::run_under_node;
pub use phaisor_test_support::{Scratch, files_under};

/// A stand-in document for driving the page's modules under Node, read ahead of the driving
/// script. Its own comment says what it holds and what the script must define first.
pub const DOCUMENT: &str = include_str!("document.cjs");

/// The page's elements with an id, as the page's markup declares them, written as the stand-in
/// document's `PAGE_ELEMENTS`.
///
/// # Panics
///
/// Where the page's markup cannot be read.
pub fn page_elements() -> String {
    let markup = std::fs::read_to_string(page_folder().join("index.html"))
        .expect("the page must be readable");
    let elements: Vec<serde_json::Value> = page::tags(&markup)
        .into_iter()
        .filter_map(|tag| {
            let id = tag.get("id")?.to_owned();
            let attributes: serde_json::Map<String, serde_json::Value> = tag
                .attributes
                .into_iter()
                .map(|(name, value)| (name, serde_json::Value::String(value)))
                .collect();
            Some(serde_json::json!({ "tag": tag.name, "id": id, "attributes": attributes }))
        })
        .collect();
    serde_json::to_string(&elements).expect("the elements can be written out")
}

/// The page's folder: every file the instrument ships to its window.
pub fn page_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("ui")
}

/// Every file under the page's folder with one of these extensions, with its text, in order of
/// its path.
///
/// # Panics
///
/// Where a file cannot be read, or the page's folder holds none: a test of the page that read
/// nothing would pass having checked nothing.
pub fn page_files(extensions: &[&str]) -> Vec<(PathBuf, String)> {
    let found: Vec<(PathBuf, String)> = files_under(&page_folder(), |path| {
        path.extension()
            .and_then(|it| it.to_str())
            .is_some_and(|it| extensions.contains(&it))
    })
    .into_iter()
    .map(|path| {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("{} cannot be read: {error}", path.display()));
        (path, text)
    })
    .collect();
    assert!(
        !found.is_empty(),
        "the page's folder holds no {extensions:?} files, so it is not where the page is"
    );
    found
}

/// `text` with every comment that opens with `opens` and closes with `closes` taken out. One left
/// open runs to the end of the text.
pub fn without_comments(text: &str, opens: &str, closes: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(opens) {
        kept.push_str(&rest[..at]);
        rest = rest[at + opens.len()..]
            .split_once(closes)
            .map_or("", |(_, after)| after);
    }
    kept.push_str(rest);
    kept
}
