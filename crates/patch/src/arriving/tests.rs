//! Tests for how a file arrives in a bank.

use super::*;
use crate::flushing::Flush;
use crate::flushing::watching::{watch, watch_refusing};
use crate::tests::support::names_in;

/// A directory of this test's own.
fn place(named: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("arriving-{named}"))
}

/// Whatever is at the destination, a file or folder moved there is refused with `AlreadyExists` and
/// both are left as they were: a file, a folder holding something, and an empty folder, which a
/// rename of a folder would replace. The same holds for a writer's own file moved there by
/// `put_own`, the route a save and a copy take.
#[test]
fn nothing_is_put_where_something_already_is() {
    let at = place("refused");
    std::fs::write(at.join("arriving file"), "arriving").expect("written");
    std::fs::create_dir(at.join("arriving folder")).expect("made");
    std::fs::write(at.join("arriving folder").join("inside"), "inside").expect("written");
    std::fs::write(at.join("a file"), "there first").expect("written");
    std::fs::create_dir(at.join("a folder")).expect("made");
    std::fs::write(at.join("a folder").join("kept"), "kept").expect("written");
    std::fs::create_dir(at.join("an empty folder")).expect("made");
    for arriving in ["arriving file", "arriving folder"] {
        for there in ["a file", "a folder", "an empty folder"] {
            let refused = put(&at.join(arriving), &at.join(there))
                .expect_err("nothing is put where something already is");
            assert_eq!(
                refused.kind(),
                io::ErrorKind::AlreadyExists,
                "{arriving} onto {there}: {refused}"
            );
        }
    }
    for there in ["a file", "a folder", "an empty folder"] {
        let refused = put_own(&at.join("arriving file"), &at.join(there))
            .expect_err("nothing is placed where something already is");
        assert_eq!(
            refused.kind(),
            io::ErrorKind::AlreadyExists,
            "arriving file placed onto {there}: {refused}"
        );
    }
    let read = |path: &str| std::fs::read_to_string(at.join(path)).ok();
    assert_eq!(read("arriving file").as_deref(), Some("arriving"));
    assert_eq!(read("arriving folder/inside").as_deref(), Some("inside"));
    assert_eq!(read("a file").as_deref(), Some("there first"));
    assert_eq!(read("a folder/kept").as_deref(), Some("kept"));
    assert_eq!(
        std::fs::read_dir(at.join("an empty folder"))
            .expect("still a folder")
            .count(),
        0
    );
}

/// `claim_then_rename`, the route `put` and `put_own` fall back to on a file system without hard
/// links: a file arrives whole and leaves nothing where it was, a name already taken is refused
/// with both files as they were, and a failed rename removes its claim. It is called directly; the
/// fallback from a refused link is not exercised here.
#[test]
fn a_file_that_cannot_be_linked_arrives_by_claiming_its_name() {
    let at = place("claimed");
    std::fs::write(at.join("arriving"), "arriving").expect("written");
    std::fs::write(at.join("taken"), "there first").expect("written");
    let refused = claim_then_rename(&at.join("arriving"), &at.join("taken"), Claim::File)
        .expect_err("a taken name is refused");
    assert_eq!(refused.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(
        std::fs::read_to_string(at.join("taken")).expect("there"),
        "there first"
    );
    claim_then_rename(&at.join("arriving"), &at.join("free"), Claim::File)
        .expect("a free name is taken");
    assert_eq!(
        std::fs::read_to_string(at.join("free")).expect("arrived"),
        "arriving"
    );
    assert!(
        !at.join("arriving").exists(),
        "nothing is left where it was"
    );

    // A rename that fails removes its claim.
    let failed = claim_then_rename(&at.join("not there"), &at.join("claimed"), Claim::File)
        .expect_err("nothing to move");
    assert_eq!(failed.kind(), io::ErrorKind::NotFound);
    assert!(!at.join("claimed").exists(), "the claim is taken back");
}

/// A file written beside another is a file of this writer's own: a `.writing` name already in use
/// beside it, as another writer's would be, is passed over for `.2.writing` rather than written
/// into.
#[test]
fn a_file_written_beside_another_never_shares_a_writer_s_file() {
    let at = place("beside");
    let file = at.join("Mine.phaisor");
    std::fs::write(at.join("Mine.writing"), "another writer's").expect("written");
    let beside = write_beside(&file, b"mine", When::Now).expect("written");
    assert_eq!(beside, at.join("Mine.2.writing"));
    assert_eq!(std::fs::read(&beside).expect("there"), b"mine");
    assert_eq!(
        std::fs::read_to_string(at.join("Mine.writing")).expect("there"),
        "another writer's"
    );
}

/// A move into a folder that does not exist is refused at once with `NotFound`, and the patch stays
/// where it was. Another instrument can rename or delete the destination bank after the move has
/// checked it. The link is then refused as `NotFound`, as it is while a save replaces the file
/// being moved, and retrying while the file is still there would retry for ever and hang the
/// instrument. The move runs on another thread with two seconds to answer, so that the fault fails
/// the test rather than hanging it.
#[test]
fn a_move_into_a_folder_that_has_gone_is_refused_at_once() {
    let at = place("into-a-folder-gone");
    std::fs::write(at.join("S.phaisor"), "sound").expect("written");
    let (from, to) = (at.join("S.phaisor"), at.join("Gone").join("S.phaisor"));
    let (said, hears) = std::sync::mpsc::channel();
    let moving = (from.clone(), to.clone());
    std::thread::spawn(move || {
        let _ = said.send(put(&moving.0, &moving.1).map_err(|why| why.kind()));
    });
    let answer = hears
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("the move answers within two seconds");
    assert_eq!(answer, Err(io::ErrorKind::NotFound));
    assert_eq!(
        std::fs::read_to_string(&from).expect("still there"),
        "sound",
        "the sound stays where it was"
    );
    assert!(!to.exists());
}

/// Files moved into a folder together are all linked there before any leaves its old name, so one
/// taken off its old name in between by another mover, as a second instrument gathering the same
/// loose patches takes it, is found gone when its turn comes. The files before it have arrived; it
/// stays with the mover that took it, its new name here removed so that it is not kept twice; and
/// the files after it are taken off their new names and stay where they were.
#[test]
fn files_moved_together_stop_at_one_another_mover_took_and_the_rest_stay_where_they_were() {
    let at = place("together");
    let [from, to, elsewhere] = ["from", "to", "elsewhere"].map(|folder| at.join(folder));
    for folder in [&from, &to, &elsewhere] {
        std::fs::create_dir(folder).expect("made");
    }
    for name in ["a", "b", "c"] {
        std::fs::write(from.join(name), name).expect("written");
    }
    let mut moving = Moving::new(&to, None, BTreeSet::new());
    for name in ["a", "b", "c"] {
        moving.add(&from.join(name), name).expect("linked");
    }
    assert_eq!(names_in(&to), ["a", "b", "c"], "every file is linked first");
    assert_eq!(names_in(&from), ["a", "b", "c"], "and none has left");
    // Another mover takes b, linking it under a name of its own before removing its old one.
    std::fs::hard_link(from.join("b"), elsewhere.join("b")).expect("linked");
    std::fs::remove_file(from.join("b")).expect("removed");

    let moved = moving.finish();
    assert_eq!(moved.arrived, ["a"]);
    assert_eq!(
        moved.refused.map(|why| why.kind()),
        Some(io::ErrorKind::NotFound)
    );
    assert_eq!(names_in(&to), ["a"], "only the file before it arrived");
    assert_eq!(
        names_in(&elsewhere),
        ["b"],
        "the file taken stays with what took it"
    );
    assert_eq!(names_in(&from), ["c"], "the file after it is where it was");
    for (folder, name) in [(&to, "a"), (&elsewhere, "b"), (&from, "c")] {
        assert_eq!(
            std::fs::read_to_string(folder.join(name)).expect("there"),
            name
        );
    }
}

/// A file the system will not link, among files moved together, is moved on its own once the
/// others are linked and their folder flushed, with a flush of its own, and every file arrives, in
/// the order added. A folder stands in for such a file, since the file system the tests run on
/// links every file; the instrument moves only patch files this way.
#[test]
fn a_file_that_cannot_be_linked_is_moved_once_the_others_are_flushed() {
    let at = place("unlinkable");
    let [from, to] = ["from", "to"].map(|folder| at.join(folder));
    for folder in [&from, &to] {
        std::fs::create_dir(folder).expect("made");
    }
    std::fs::write(from.join("a"), "a").expect("written");
    std::fs::create_dir(from.join("f")).expect("made");
    std::fs::write(from.join("f").join("inside"), "inside").expect("written");
    std::fs::write(from.join("c"), "c").expect("written");

    let (moved, flushes) = watch(|| {
        let mut moving = Moving::new(&to, None, BTreeSet::new());
        for name in ["a", "f", "c"] {
            moving.add(&from.join(name), name).expect("added");
        }
        moving.finish()
    });
    assert!(moved.refused.is_none(), "{:?}", moved.refused);
    assert_eq!(moved.arrived, ["a", "f", "c"]);
    let seen: Vec<(Flush, &Path, Vec<String>)> = flushes
        .iter()
        .map(|flushed| (flushed.flush, flushed.path.as_path(), flushed.names.clone()))
        .collect();
    let names = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    assert_eq!(
        seen,
        [
            (Flush::Folder, to.as_path(), names(&["a", "c"])),
            (Flush::Folder, to.as_path(), names(&["a", "c", "f"])),
        ],
        "the files linked are flushed first, and the folder arrives after them with its own flush"
    );
    assert_eq!(names_in(&from), Vec::<String>::new(), "everything has left");
    assert_eq!(
        std::fs::read_to_string(to.join("f").join("inside")).expect("there"),
        "inside"
    );
}

/// A folder `from` and a folder `to` in a directory of this test's own named for `test`, `from`
/// holding a file for each of `files`, its contents its name.
fn from_and_to(test: &str, files: &[&str]) -> (phaisor_test_support::Scratch, PathBuf, PathBuf) {
    let at = place(test);
    let [from, to] = ["from", "to"].map(|folder| at.join(folder));
    for folder in [&from, &to] {
        std::fs::create_dir(folder).expect("made");
    }
    for file in files {
        std::fs::write(from.join(file), file).expect("written");
    }
    (at, from, to)
}

/// A file among files moved together whose old name something else removes outright, keeping no
/// other name for it, after it is linked and before its turn, still arrives: its new name holds the
/// only copy left, so it is not taken off it.
#[test]
fn a_file_whose_old_name_something_else_removed_stays_under_its_new_one() {
    let (_at, from, to) = from_and_to("removed", &["a", "b", "c"]);
    let mut moving = Moving::new(&to, None, BTreeSet::new());
    for name in ["a", "b", "c"] {
        moving.add(&from.join(name), name).expect("linked");
    }
    std::fs::remove_file(from.join("b")).expect("removed");

    let moved = moving.finish();
    assert!(moved.refused.is_none(), "{:?}", moved.refused);
    assert_eq!(moved.arrived, ["a", "b", "c"]);
    assert_eq!(names_in(&to), ["a", "b", "c"]);
    assert_eq!(names_in(&from), Vec::<String>::new());
    assert_eq!(
        std::fs::read_to_string(to.join("b")).expect("kept under its new name"),
        "b"
    );
}

/// Where files moved together stop at one another mover took, a file after it whose old name
/// something else has removed outright is not taken off its new name with the rest, since that
/// name holds the only copy left.
#[test]
fn a_file_after_the_one_refused_whose_old_name_went_stays_under_its_new_one() {
    let (at, from, to) = from_and_to("rest-removed", &["a", "b", "c"]);
    let elsewhere = at.join("elsewhere");
    std::fs::create_dir(&elsewhere).expect("made");
    let mut moving = Moving::new(&to, None, BTreeSet::new());
    for name in ["a", "b", "c"] {
        moving.add(&from.join(name), name).expect("linked");
    }
    std::fs::hard_link(from.join("b"), elsewhere.join("b")).expect("linked");
    std::fs::remove_file(from.join("b")).expect("removed");
    std::fs::remove_file(from.join("c")).expect("removed");

    let moved = moving.finish();
    assert_eq!(moved.arrived, ["a"]);
    assert_eq!(
        moved.refused.map(|why| why.kind()),
        Some(io::ErrorKind::NotFound)
    );
    assert_eq!(names_in(&to), ["a", "c"]);
    assert_eq!(names_in(&elsewhere), ["b"]);
    assert_eq!(
        std::fs::read_to_string(to.join("c")).expect("kept under its new name"),
        "c"
    );
}

/// A file moved on its own whose new folder the disk refuses to flush is taken off its new name
/// again and stays where it was: nothing is left under the new name, which the disk may not keep.
#[test]
fn a_file_moved_on_its_own_whose_flush_is_refused_stays_where_it_was() {
    let (_at, from, to) = from_and_to("put-refused", &["a"]);
    let (put_done, flushes) = watch_refusing(0, || put(&from.join("a"), &to.join("a")));
    let refused = put_done.expect_err("a move whose flush is refused is refused");
    assert_eq!(refused.kind(), io::ErrorKind::Other, "{refused}");
    let seen: Vec<(Flush, &Path, Vec<String>)> = flushes
        .iter()
        .map(|flushed| (flushed.flush, flushed.path.as_path(), flushed.names.clone()))
        .collect();
    assert_eq!(
        seen,
        [(Flush::Folder, to.as_path(), vec!["a".to_owned()])],
        "the file was under its new name when the flush was refused"
    );
    assert_eq!(names_in(&from), ["a"]);
    assert_eq!(names_in(&to), Vec::<String>::new());
    assert_eq!(std::fs::read_to_string(from.join("a")).expect("there"), "a");
}

/// Files moved together stop at one that has gone from where it was given before it could be
/// linked, and say so: the files before it arrive, and the files after it are where they were.
#[test]
fn files_moved_together_stop_at_one_that_has_gone_and_say_so() {
    let (_at, from, to) = from_and_to("gone", &["a", "c"]);
    let moved = move_all_into(
        ["a", "gone", "c"].map(|name| (from.join(name), name)),
        &to,
        None,
        BTreeSet::new(),
    );
    assert_eq!(moved.arrived, ["a"]);
    assert_eq!(
        moved.refused.map(|why| why.kind()),
        Some(io::ErrorKind::NotFound)
    );
    assert_eq!(names_in(&to), ["a"]);
    assert_eq!(names_in(&from), ["c"]);
}
