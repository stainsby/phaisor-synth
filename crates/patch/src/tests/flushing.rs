//! What reaches the disk before an operation returns: every save, copy, move, removal and rename of
//! a patch, every bank created, renamed or deleted, the patches gathered into MY SOUNDS, and an
//! import, at its end.
//!
//! Each test watches the flushes one operation makes, through the seam in `crate::flushing`, and
//! asserts what each flushed and what the folder concerned held at that moment, which shows where
//! the operation had got to: a file's data is flushed while the file is still under the writer's
//! own name, and a folder once the name has arrived or gone. Where the order is what keeps a patch
//! from being lost, a test also has the disk refuse that flush and asserts that the step after it
//! was not taken; where what another instrument does meanwhile decides it, a test does that at a
//! flush. Nothing here depends on timing.

use std::path::Path;

use phaisor_test_support::permissions::set_mode;

use super::support::{Voice, bank_of, distinct, imported, names_in};
use super::{a_patch, scratch};
use crate::arranging::{self, Refusal};
use crate::flushing::Flush::{self, Data, Folder};
use crate::flushing::watching::{Flushed, watch, watch_meanwhile, watch_refusing};
use crate::importing::{self, Existing, Outcome};
use crate::{Error, banks, load_whole, save, save_replacing};

/// A flush as a test states it: what was flushed, its path under the test's directory (`.` for the
/// directory itself), and the names the folder concerned held.
type Seen = (Flush, String, Vec<String>);

/// The flushes watched, as [`Seen`], each path made relative to `directory`.
fn seen(directory: &Path, flushes: &[Flushed]) -> Vec<Seen> {
    flushes
        .iter()
        .map(|flushed| {
            let under = flushed
                .path
                .strip_prefix(directory)
                .expect("every flush is under the test's own directory");
            let path = if under.as_os_str().is_empty() {
                ".".to_owned()
            } else {
                under.display().to_string()
            };
            (flushed.flush, path, flushed.names.clone())
        })
        .collect()
}

/// A flush as a test expects it.
fn flushed(flush: Flush, path: &str, names: &[&str]) -> Seen {
    (
        flush,
        path.to_owned(),
        names.iter().map(|name| (*name).to_owned()).collect(),
    )
}

/// A directory of this test's own, holding the empty banks named.
fn holding(named: &str, banks: &[&str]) -> phaisor_test_support::Scratch {
    let directory = scratch(&format!("flushing-{named}"));
    for bank in banks {
        std::fs::create_dir(directory.join(bank)).expect("a bank can be made");
    }
    directory
}

/// A save flushes the patch's data while it is under the save's own name beside it, then the bank
/// once it is under its own name; a replacing save the same, with the patch it replaces still there
/// at the first flush; and a save into a folder not there yet flushes the folder it is made in
/// first. Where the disk refuses the first flush, the save is refused and leaves nothing.
#[test]
fn a_save_flushes_its_data_before_it_takes_its_name_and_the_bank_after() {
    let directory = holding("save", &["Mine"]);
    let file = directory.join("Mine").join("Pad.phaisor");
    let (saved, flushes) = watch(|| save(&a_patch(), &file, None, None));
    saved.expect("a new patch is saved");
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Data, "Mine/Pad.writing", &["Pad.writing"]),
            flushed(Folder, "Mine", &["Pad.phaisor"]),
        ]
    );

    let (saved, flushes) = watch(|| save_replacing(&a_patch(), &file, Some("Warm Pad"), None));
    saved.expect("a patch is saved over");
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Data, "Mine/Pad.writing", &["Pad.phaisor", "Pad.writing"]),
            flushed(Folder, "Mine", &["Pad.phaisor"]),
        ]
    );
    assert_eq!(
        load_whole(&file).expect("it loads").name.as_deref(),
        Some("Warm Pad"),
        "what was flushed is the patch saved over the old one"
    );

    let elsewhere = directory.join("New").join("Pad.phaisor");
    let (saved, flushes) = watch(|| save(&a_patch(), &elsewhere, None, None));
    saved.expect("a patch is saved into a new folder");
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Folder, ".", &["Mine", "New"]),
            flushed(Data, "New/Pad.writing", &["Pad.writing"]),
            flushed(Folder, "New", &["Pad.phaisor"]),
        ]
    );

    let refused_at = directory.join("Mine").join("Lead.phaisor");
    let (saved, flushes) = watch_refusing(0, || save(&a_patch(), &refused_at, None, None));
    let fault = saved.expect_err("a save whose data the disk will not flush is refused");
    println!("the refusal a person would see: {fault}");
    assert!(matches!(fault, Error::NotWritten { .. }), "{fault:?}");
    assert_eq!(
        seen(&directory, &flushes),
        [flushed(
            Data,
            "Mine/Lead.writing",
            &["Lead.writing", "Pad.phaisor"]
        )],
        "nothing is put under the name once its data is refused"
    );
    assert_eq!(
        names_in(&directory.join("Mine")),
        ["Pad.phaisor"],
        "nothing is left of it"
    );
}

/// A copy flushes each copy's data before it takes its name, and the bank it went to once every
/// copy is there. A move puts every patch in the bank it goes to and flushes that bank once, before
/// any patch leaves the bank it came from, and flushes that bank once every patch has left; where
/// the disk refuses the first of those flushes, every patch stays where it was and nothing is left
/// where they were going. A removal flushes the bank once every patch is gone.
#[test]
fn a_copy_a_move_and_a_removal_flush_what_they_change() {
    let directory = holding("arrange", &["Left", "Right", "Spare"]);
    for stem in ["one", "two"] {
        std::fs::write(directory.join("Left").join(format!("{stem}.phaisor")), stem)
            .expect("a patch file can be written");
    }
    let both = ["one".to_owned(), "two".to_owned()];

    let (copied, flushes) = watch(|| arranging::copy(&directory, &both, "Left", "Right"));
    assert!(copied.refused.is_none(), "{:?}", copied.refused);
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Data, "Right/one.writing", &["one.writing"]),
            flushed(Data, "Right/two.writing", &["one.phaisor", "two.writing"]),
            flushed(Folder, "Right", &["one.phaisor", "two.phaisor"]),
        ]
    );

    let (moved, flushes) = watch(|| arranging::move_to(&directory, &both, "Right", "Spare"));
    assert!(moved.refused.is_none(), "{:?}", moved.refused);
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Folder, "Spare", &["one.phaisor", "two.phaisor"]),
            flushed(Folder, "Right", &[]),
        ]
    );

    let (refused, flushes) = watch_refusing(0, || {
        arranging::move_to(&directory, &both, "Spare", "Right")
    });
    assert!(refused.done.is_empty(), "{:?}", refused.done);
    assert!(
        matches!(&refused.refused, Some(Refusal::NotDone { patch, .. }) if patch == "one"),
        "{:?}",
        refused.refused
    );
    assert_eq!(
        seen(&directory, &flushes),
        [flushed(Folder, "Right", &["one.phaisor", "two.phaisor"])],
        "nothing after the refused flush"
    );
    assert_eq!(
        names_in(&directory.join("Spare")),
        ["one.phaisor", "two.phaisor"]
    );
    assert_eq!(names_in(&directory.join("Right")), Vec::<String>::new());

    let (removed, flushes) = watch(|| arranging::remove(&directory, &both, "Spare"));
    assert!(removed.refused.is_none(), "{:?}", removed.refused);
    assert_eq!(seen(&directory, &flushes), [flushed(Folder, "Spare", &[])]);
}

/// A refusal of a copy, a move or a removal says which of the three failed. A patch the disk or
/// the file system refused is named as not copied, not moved or not removed; where every patch was
/// done and the disk refused the last flush, of the bank they changed, the refusal says the last
/// was copied, moved or removed and may not survive a power cut, rather than that it was not done.
#[test]
fn a_refusal_says_whether_the_copy_the_move_or_the_removal_failed() {
    let directory = holding("arrange-said", &["Left", "Right"]);
    for stem in ["one", "two"] {
        std::fs::write(directory.join("Left").join(format!("{stem}.phaisor")), stem)
            .expect("a patch file can be written");
    }
    let both = ["one".to_owned(), "two".to_owned()];
    let said = |arranged: arranging::Arranged| {
        arranged
            .refused
            .map(|why| why.to_string())
            .expect("refused")
    };
    let refused = "refused by the test, as a failing disk refuses";
    let not_flushed = |done: &str| {
        format!(
            "two was {done}, but the disk refused to flush the change, so it may not survive a \
             power cut: {refused}"
        )
    };

    let (copied, _) = watch_refusing(0, || arranging::copy(&directory, &both, "Left", "Right"));
    assert_eq!(said(copied), format!("one could not be copied: {refused}"));

    let (copied, _) = watch_refusing(1, || arranging::copy(&directory, &both, "Left", "Right"));
    assert_eq!(said(copied), format!("two could not be copied: {refused}"));

    // The data of each copy, then the bank they went to.
    let (copied, _) = watch_refusing(2, || arranging::copy(&directory, &both, "Left", "Right"));
    assert_eq!(said(copied), not_flushed("copied"));

    let (moved, _) = watch_refusing(0, || arranging::move_to(&directory, &both, "Left", "Right"));
    assert_eq!(said(moved), format!("one could not be moved: {refused}"));

    // A bank whose folder is read-only, so that its patches cannot be deleted.
    let left = directory.join("Left");
    set_mode(&left, 0o555);
    let removed = arranging::remove(&directory, &both, "Left");
    set_mode(&left, 0o755);
    let removed = said(removed);
    assert!(
        removed.starts_with("one could not be removed: "),
        "{removed}"
    );
    assert_eq!(
        names_in(&directory.join("Left")),
        ["one.phaisor", "two.phaisor"]
    );

    let (removed, _) = watch_refusing(0, || arranging::remove(&directory, &both, "Left"));
    assert_eq!(said(removed), not_flushed("removed"));

    // Back from the bank the copies went to: the bank they arrived in, then the one they left.
    let (moved, _) = watch_refusing(1, || arranging::move_to(&directory, &both, "Right", "Left"));
    assert_eq!(said(moved), not_flushed("moved"));
}

/// A rename flushes the renamed file's data before it takes its name, the bank once it has the name
/// and before the old file is removed, and the bank again once the old file is gone; so does a
/// rename of the name inside alone, whose renamed file takes the old one's place. Where the disk
/// refuses the flush of the new name, the old file is not removed.
#[test]
fn a_rename_flushes_its_new_name_before_it_removes_the_old_one() {
    let directory = holding("rename", &["Mine"]);
    let bank = directory.join("Mine");
    save(&a_patch(), &bank.join("Old.phaisor"), Some("Old"), None).expect("saved");

    let (renamed, flushes) = watch(|| arranging::rename(&directory, "Mine", "Old", "New"));
    assert_eq!(renamed.expect("renamed"), "New");
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Data, "Mine/New.writing", &["New.writing", "Old.phaisor"]),
            flushed(Folder, "Mine", &["New.phaisor", "Old.phaisor"]),
            flushed(Folder, "Mine", &["New.phaisor"]),
        ]
    );

    // The name inside alone: a trailing space leaves the file's name as it is.
    let (renamed, flushes) = watch(|| arranging::rename(&directory, "Mine", "New", "New "));
    assert_eq!(renamed.expect("renamed"), "New");
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Data, "Mine/New.writing", &["New.phaisor", "New.writing"]),
            flushed(Folder, "Mine", &["New.phaisor", "New.renaming"]),
            flushed(Folder, "Mine", &["New.phaisor"]),
        ]
    );
    assert_eq!(
        load_whole(&bank.join("New.phaisor"))
            .expect("it loads")
            .name
            .as_deref(),
        Some("New ")
    );

    let (refused, _) = watch_refusing(1, || arranging::rename(&directory, "Mine", "New", "Newer"));
    let why = refused.expect_err("a rename whose new name the disk will not flush is refused");
    println!("the refusal a person would see: {why}");
    assert!(
        matches!(why.why, Refusal::UnderBothNames { .. }),
        "{:?}",
        why.why
    );
    assert_eq!(names_in(&bank), ["New.phaisor", "Newer.phaisor"]);

    let (refused, _) = watch_refusing(1, || {
        arranging::rename(&directory, "Mine", "Newer", "Newer ")
    });
    let why = refused.expect_err("a rename whose renamed file the disk will not flush is refused");
    println!("the refusal a person would see: {why}");
    assert!(
        matches!(why.why, Refusal::File(Error::NotWritten { .. })),
        "{:?}",
        why.why
    );
    assert_eq!(
        names_in(&bank),
        ["New.phaisor", "Newer.phaisor", "Newer.renaming"],
        "the old file is kept beside the name, as a rename cut short there keeps it"
    );
}

/// Creating, renaming and deleting a bank each flush the patch directory once the bank is made,
/// renamed or gone, and a bank made where the patch directory is not there yet flushes the folder
/// the patch directory is made in. Gathering loose patches into MY SOUNDS flushes the patch
/// directory once MY SOUNDS is made in it, MY SOUNDS once, when every patch is in it and before any
/// has left the patch directory, and the patch directory again once every patch has left it. Where
/// the disk refuses the flush of MY SOUNDS, no patch leaves the patch directory and nothing is left
/// of them in MY SOUNDS.
#[test]
fn a_bank_created_renamed_or_deleted_and_patches_gathered_are_flushed() {
    let directory = scratch("flushing-banks");
    let patches = directory.join("patches");
    let (created, flushes) = watch(|| banks::create(&patches, "Leads"));
    created.expect("a bank is created");
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(Folder, ".", &["patches"]),
            flushed(Folder, "patches", &["Leads"]),
        ]
    );

    let (renamed, flushes) = watch(|| banks::rename(&patches, "Leads", "Solos"));
    renamed.expect("a bank is renamed");
    assert_eq!(
        seen(&directory, &flushes),
        [flushed(Folder, "patches", &["Solos"])]
    );

    let (deleted, flushes) = watch(|| banks::delete(&patches, "Solos", 0));
    deleted.expect("a bank is deleted");
    assert_eq!(
        seen(&directory, &flushes),
        [flushed(Folder, "patches", &[])]
    );

    for stem in ["one", "two"] {
        std::fs::write(patches.join(format!("{stem}.phaisor")), stem)
            .expect("a loose patch can be written");
    }
    let (gathered, flushes) = watch(|| banks::gather_loose(&patches));
    assert_eq!(gathered.expect("loose patches are gathered").len(), 2);
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(
                Folder,
                "patches",
                &["MY SOUNDS", "one.phaisor", "two.phaisor"]
            ),
            flushed(Folder, "patches/MY SOUNDS", &["one.phaisor", "two.phaisor"]),
            flushed(Folder, "patches", &["MY SOUNDS"]),
        ]
    );

    for stem in ["three", "four"] {
        std::fs::write(patches.join(format!("{stem}.phaisor")), stem)
            .expect("a loose patch can be written");
    }
    let (refused, flushes) = watch_refusing(0, || banks::gather_loose(&patches));
    let why = refused.expect_err("a gathering whose MY SOUNDS the disk will not flush is refused");
    println!("the refusal a person would see: {why}");
    assert!(
        matches!(&why, banks::Error::NotGathered { file, .. } if file.ends_with("four.phaisor")),
        "{why:?}"
    );
    assert_eq!(
        seen(&directory, &flushes),
        [flushed(
            Folder,
            "patches/MY SOUNDS",
            &[
                "four.phaisor",
                "one.phaisor",
                "three.phaisor",
                "two.phaisor"
            ]
        )],
        "nothing after the refused flush"
    );
    assert_eq!(
        names_in(&patches),
        ["MY SOUNDS", "four.phaisor", "three.phaisor"],
        "no patch has left the patch directory"
    );
    assert_eq!(
        names_in(&patches.join(banks::MY_SOUNDS)),
        ["one.phaisor", "two.phaisor"],
        "nothing is left in MY SOUNDS of the patches not gathered"
    );
}

/// A gathering that stops part-way, because another instrument took a loose patch while every
/// loose patch was linked into MY SOUNDS and none had left, still flushes the patch directory for
/// the patches that left it before the one taken. The patches after that one stay loose.
#[test]
fn a_gathering_stopped_part_way_flushes_the_patch_directory_for_the_patches_that_left() {
    let directory = scratch("flushing-gathering-stopped");
    let patches = directory.join("patches");
    let elsewhere = directory.join("elsewhere");
    for folder in [&patches.join(banks::MY_SOUNDS), &elsewhere] {
        std::fs::create_dir_all(folder).expect("a folder can be made");
    }
    for stem in ["one", "three", "two"] {
        std::fs::write(patches.join(format!("{stem}.phaisor")), stem)
            .expect("a loose patch can be written");
    }
    // At the flush of MY SOUNDS another instrument takes "three", linking it under a name of its
    // own before removing its loose name.
    let (loose, taken) = (
        patches.join("three.phaisor"),
        elsewhere.join("three.phaisor"),
    );
    let take = move || {
        std::fs::hard_link(&loose, &taken).expect("linked");
        std::fs::remove_file(&loose).expect("removed");
    };
    let (stopped, flushes) = watch_meanwhile(0, take, || banks::gather_loose(&patches));
    let why = stopped.expect_err("a gathering that loses a patch to another instrument says so");
    assert!(
        matches!(&why, banks::Error::NotGathered { file, because }
            if file.ends_with("three.phaisor") && because.kind() == std::io::ErrorKind::NotFound),
        "{why:?}"
    );
    assert_eq!(
        seen(&directory, &flushes),
        [
            flushed(
                Folder,
                "patches/MY SOUNDS",
                &["one.phaisor", "three.phaisor", "two.phaisor"]
            ),
            flushed(Folder, "patches", &["MY SOUNDS", "two.phaisor"]),
        ],
        "the patch directory is flushed once the patch before the one taken has left it"
    );
    assert_eq!(names_in(&patches.join(banks::MY_SOUNDS)), ["one.phaisor"]);
    assert_eq!(names_in(&elsewhere), ["three.phaisor"]);
    assert_eq!(names_in(&patches), ["MY SOUNDS", "two.phaisor"]);
}

/// An import flushes nothing while it writes. At its end it flushes the data of every patch it
/// wrote, each by then under its name, and then the bank they are in. A patch whose data the disk
/// will not flush is reported as not saved, and the rest as written.
#[test]
fn an_import_flushes_every_patch_once_at_its_end() {
    let directory = holding("import", &["First", "Second"]);
    let bank = bank_of(&[
        distinct(Voice::named("ONE").packed()),
        distinct(Voice::named("TWO").packed()),
    ]);

    let (outcomes, flushes) =
        watch(|| imported(&bank, &directory.join("First"), None, Existing::Kept));
    let outcomes = outcomes.expect("the bank is imported");
    let files: Vec<String> = outcomes
        .iter()
        .filter_map(|(_, outcome)| match outcome {
            Outcome::Written { stem, .. } => Some(format!("{stem}.phaisor")),
            _ => None,
        })
        .collect();
    assert_eq!(files.len(), 32, "every voice of the bank is written");
    let mut every_name = files.clone();
    every_name.sort();
    let every_name: Vec<&str> = every_name.iter().map(String::as_str).collect();
    let mut expected: Vec<Seen> = files
        .iter()
        .map(|file| flushed(Data, &format!("First/{file}"), &every_name))
        .collect();
    expected.push(flushed(Folder, "First", &every_name));
    assert_eq!(seen(&directory, &flushes), expected);

    let (outcomes, _) = watch_refusing(1, || {
        imported(&bank, &directory.join("Second"), None, Existing::Kept)
    });
    let outcomes = outcomes.expect("the bank is imported");
    let Outcome::Refused(
        why @ importing::Refusal::NotSaved {
            because: Error::NotWritten { .. },
            ..
        },
    ) = &outcomes[1].1
    else {
        panic!(
            "the patch the disk would not flush is reported as not saved: {:?}",
            outcomes[1].1
        );
    };
    println!("the refusal a person would see: {why}");
    assert_eq!(
        importing::Counts::of(&outcomes).written,
        31,
        "every other patch is reported as written"
    );
}
