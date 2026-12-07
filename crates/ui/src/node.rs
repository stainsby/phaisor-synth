//! Running the page's scripts under Node, for the tests that check the page's own rules against
//! the instrument's.
//!
//! Compiled into the crate's tests, and into its integration tests through `tests/common`, so both
//! run Node the same way.

#![allow(
    dead_code,
    reason = "the crate's tests and each integration test use part of it"
)]

use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use phaisor_test_support::Scratch;

/// Runs `script` under Node with `page_file`, one of the page's modules, named by its path under
/// `crates/ui/ui/`, given as its first argument (`process.argv[2]`), and returns what it printed.
///
/// The script takes the module with Node's `require`, which gives its exports by name:
/// `const Dials = require(process.argv[2]);`, then `Dials.parseTyped(text)`.
///
/// The script is written to a directory of its own, named for this process and numbered within it
/// so that two runs and two tests at once never share one, and removed once Node has answered.
///
/// # Panics
///
/// Where the page's file is missing, Node cannot be started or fails, or it answers in something
/// other than text. A missing `node` fails the test rather than skipping it: Node.js is one of the
/// tests' stated requirements (`README.md`), and a test that skipped without it would pass having
/// checked nothing.
pub fn run_under_node(script: &str, page_file: &str) -> String {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let page = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("ui")
        .join(page_file);
    assert!(
        page.exists(),
        "the page's script must be at {}",
        page.display()
    );
    let which = MADE.fetch_add(1, Ordering::Relaxed);
    let directory = Scratch::new(&format!("ui-driver-{which}"));
    let driver = directory.join("drive.cjs");
    std::fs::write(&driver, script).expect("the driver must be written");
    let ran = Command::new("node")
        .arg(&driver)
        .arg(&page)
        .output()
        .expect("node must be available; the tests require Node.js");
    assert!(
        ran.status.success(),
        "{page_file} could not be run: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).expect("node must answer in text")
}
