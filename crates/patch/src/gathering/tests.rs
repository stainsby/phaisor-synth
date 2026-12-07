//! Tests for `CAP.PATCH.GATHER`, against a real directory tree rather than a mock.
//!
//! A real tree, because the questions are about the file system: whether a directory is searched to
//! its full depth, and whether two paths to one file are recognised as one, are questions a mock
//! would answer by assumption.

use std::path::{Path, PathBuf};

use super::{Gathered, PassedOver, banks_under};
use crate::tests::support::write_making_folders;

/// A directory of this test's own, emptied first so that a run never depends on the last one.
fn somewhere(named: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("gathering-{named}"))
}

/// Writes a file with some bytes in it at a path, making the directories above it as needed.
fn file_at(place: &Path, relative: &str) -> PathBuf {
    let path = place.join(relative);
    write_making_folders(&path, b"not really a bank");
    path
}

/// The files gathered, as paths, so a test can say what it expects without the `named` flag.
fn files(gathered: &Gathered) -> Vec<PathBuf> {
    gathered
        .banks
        .iter()
        .map(|bank| bank.file.clone())
        .collect()
}

/// A directory is searched to its full depth: a bank three directories down and one at the top are
/// both found, and nothing else.
///
/// Real collections are nested: a cartridge archive can keep its banks four levels below the
/// directory a person would name, so a walk that stopped at the top would find nothing.
#[test]
fn a_bank_nested_three_deep_is_found() {
    let place = somewhere("deep");
    let deep = file_at(&place, "one/two/three/ROM1A.syx");
    let shallow = file_at(&place, "ROM1B.syx");

    let gathered = banks_under(std::slice::from_ref(&place));

    let found = files(&gathered);
    assert!(
        found.contains(&deep),
        "a bank three directories down was not found: {found:?}"
    );
    assert!(
        found.contains(&shallow),
        "a bank at the top was not found: {found:?}"
    );
    assert_eq!(found.len(), 2, "only the two banks should be found");
}

/// From a directory, only files ending in `.syx`, in either case, are taken.
///
/// The other extensions are the ones a real collection holds: the DX7 bank collection this project
/// measures against has eight `.LIB`, eight `.VBk` and eight `.mid` files beside its 41 banks, so
/// taking every file would try to import MIDI files as banks.
#[test]
fn only_the_bank_files_are_taken_from_a_directory() {
    let place = somewhere("only-banks");
    let bank = file_at(&place, "ROM1A.syx");
    let shouting = file_at(&place, "ROM1B.SYX");
    file_at(&place, "MASTER.LIB");
    file_at(&place, "voices.VBk");
    file_at(&place, "demo.mid");
    file_at(&place, "readme");

    let gathered = banks_under(std::slice::from_ref(&place));

    let mut found = files(&gathered);
    found.sort();
    let mut wanted = vec![bank, shouting];
    wanted.sort();
    assert_eq!(
        found, wanted,
        "a bank file in either case is taken and nothing else is"
    );
}

/// A file the person named is taken, and marked as named, whatever it is called.
///
/// Naming a file is the person's claim that it is a bank. Filtering it by its name would refuse a
/// bank saved without the usual extension, with no useful reason.
#[test]
fn a_named_file_is_taken_whatever_it_is_called() {
    let place = somewhere("named-oddly");
    let odd = file_at(&place, "my-favourite-sounds");

    let gathered = banks_under(std::slice::from_ref(&odd));

    assert_eq!(
        files(&gathered),
        vec![odd],
        "a named file is taken as a bank"
    );
    assert!(
        gathered.banks[0].named,
        "a file the person typed is marked as named"
    );
}

/// The same file reached both ways is read once and counts as named, in either order.
///
/// Importing it twice would write every voice in it twice, the second copy numbered.
#[test]
fn a_file_named_and_also_found_under_a_directory_is_read_once() {
    let place = somewhere("twice");
    let bank = file_at(&place, "ROM1A.syx");

    let gathered = banks_under(&[place.clone(), bank.clone()]);

    assert_eq!(gathered.banks.len(), 1, "one file, one bank to read");
    assert!(
        gathered.banks[0].named,
        "naming it wins over finding it, whichever order they came in"
    );

    let other_way = banks_under(&[bank, place.to_path_buf()]);
    assert_eq!(other_way.banks.len(), 1, "and the same the other way round");
    assert!(other_way.banks[0].named, "still named");
}

/// The same paths give the same order every time, and that order is the sorted order of the paths.
///
/// This makes an import repeatable. A name already taken is numbered, so which of two patches
/// called `BRASS 1` gets the plain name depends on which bank is read first. A directory listing's
/// own order is not fixed, so without sorting two runs of the same command could write different
/// names.
#[test]
fn the_same_sources_give_the_same_order_every_time() {
    let place = somewhere("order");
    for name in ["d.syx", "a.syx", "c.syx", "b.syx", "under/e.syx"] {
        file_at(&place, name);
    }

    let once = files(&banks_under(std::slice::from_ref(&place)));
    let again = files(&banks_under(std::slice::from_ref(&place)));
    assert_eq!(once, again, "two gatherings of one directory agree");

    let mut sorted = once.clone();
    sorted.sort();
    assert_eq!(
        once, sorted,
        "and the order is the one the paths sort in, which is the same on any machine"
    );
}

/// A path where nothing exists is passed over with the reason, and the others are still read.
///
/// A mistyped fourth directory should not discard the three that were right, nor pass silently.
#[test]
fn a_place_that_is_not_there_is_named_and_the_rest_go_ahead() {
    let place = somewhere("missing");
    let bank = file_at(&place, "ROM1A.syx");
    let nowhere = place.join("no-such-directory");

    let gathered = banks_under(&[nowhere.clone(), place.clone()]);

    assert_eq!(files(&gathered), vec![bank], "the real directory is read");
    assert_eq!(
        gathered.passed_over.len(),
        1,
        "one place was passed over: {:?}",
        gathered.passed_over
    );
    assert_eq!(gathered.passed_over[0].0, nowhere);
    assert!(
        matches!(gathered.passed_over[0].1, PassedOver::NothingThere),
        "{:?}",
        gathered.passed_over[0].1
    );
    assert!(
        gathered.passed_over[0]
            .1
            .to_string()
            .contains("nothing at this path"),
        "the reason says what was wrong: {}",
        gathered.passed_over[0].1
    );
}

/// A directory holding no banks is passed over with a reason naming `.syx`, rather than silently.
///
/// Naming the wrong folder is the ordinary mistake here, and an import that reports nothing and
/// writes nothing looks like one that worked.
#[test]
fn a_directory_with_no_banks_in_it_says_so() {
    let place = somewhere("empty");
    file_at(&place, "notes.txt");

    let gathered = banks_under(std::slice::from_ref(&place));

    assert!(gathered.banks.is_empty(), "there is nothing to import");
    assert_eq!(gathered.passed_over.len(), 1);
    assert_eq!(gathered.passed_over[0].0, *place);
    assert!(
        matches!(gathered.passed_over[0].1, PassedOver::NoBanksUnder),
        "{:?}",
        gathered.passed_over[0].1
    );
    assert!(
        gathered.passed_over[0].1.to_string().contains(".syx"),
        "the reason says what it was looking for: {}",
        gathered.passed_over[0].1
    );
}

/// An entry a directory's listing cannot give is named, against the directory, as an entry that
/// cannot be read, and the entries around it are still taken, in sorted order.
///
/// The listing is given directly: the operating system gives such an entry only on a failing disk
/// or file system, which a test cannot arrange.
#[test]
fn an_entry_the_listing_cannot_give_is_named_not_skipped() {
    let mut passed_over = Vec::new();
    let here = super::listed(
        Path::new("/library"),
        [
            Ok(PathBuf::from("/library/b.syx")),
            Err(std::io::Error::other("the disk failed")),
            Ok(PathBuf::from("/library/a.syx")),
        ]
        .into_iter()
        .collect(),
        &mut passed_over,
    );

    assert_eq!(
        here,
        [
            PathBuf::from("/library/a.syx"),
            PathBuf::from("/library/b.syx")
        ],
        "the entries the listing gave are taken, sorted"
    );
    assert_eq!(passed_over.len(), 1, "{passed_over:?}");
    assert_eq!(passed_over[0].0, Path::new("/library"));
    assert_eq!(
        passed_over[0].1.to_string(),
        "an entry in this directory cannot be read: the disk failed"
    );
}

/// Symbolic links back to a directory above them end the walk rather than going round it: the bank
/// beside them is taken once, nothing is reported as unreadable, and the walk finishes at once.
///
/// Two links, because the system itself stops one chain of links after forty, so a walk with no
/// record of the directories it has visited would still end on a single link. With two it would
/// branch at every level, about 2^40 directories, which is a hang; the walk is run on a thread of
/// its own and given twenty seconds so that the test fails rather than hangs.
#[test]
fn links_back_up_the_tree_are_not_followed_round() {
    let place = somewhere("loop");
    let bank = file_at(&place, "one/ROM1A.syx");
    for name in ["one/up", "one/also-up"] {
        std::os::unix::fs::symlink(place.join("one"), place.join(name))
            .expect("a link can be made");
    }

    let sources = vec![place.to_path_buf()];
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(banks_under(&sources));
    });
    let gathered = receiver
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("the walk did not finish within twenty seconds, so it is going round the links");

    assert_eq!(files(&gathered), vec![bank]);
    assert!(
        gathered.passed_over.is_empty(),
        "the walk reported {:?}",
        gathered.passed_over
    );
}
