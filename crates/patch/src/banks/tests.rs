//! Tests for keeping patches in banks, `CAP.PATCH.BANKS`.
//!
//! Every one runs against a real directory of its own, not a mock: what is promised is what ends
//! up on the disk.

use phaisor_test_support::files_with_bytes_under;
use phaisor_test_support::permissions::set_mode;

use super::*;
use crate::tests::support::{held_back, hold, write_making_folders};

/// A patch directory of this test's own, emptied first so that a run never depends on the last one.
fn sound_directory(named: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("banks-{named}"))
}

/// Writes a file with the patch file extension holding the given bytes.
fn a_sound(bank: &Path, stem: &str, bytes: &str) {
    write_making_folders(&bank.join(format!("{stem}.{ENDING}")), bytes);
}

/// `ST.PATCH.11` criterion 4: every directory is offered, including one copied in by hand after the
/// list was last read; HOME comes first and the rest in name order, each with its count.
#[test]
fn every_directory_in_the_sound_directory_is_offered_as_a_bank() {
    let directory = sound_directory("offered");
    prepare(&directory).expect("the sound directory can be prepared");
    a_sound(&directory.join("Pads"), "warm", "one");
    a_sound(&directory.join("Pads"), "cold", "two");
    a_sound(&directory.join("Basses"), "deep", "three");
    let first = list(&directory).expect("the banks can be listed");
    assert_eq!(
        patches_listed(&first),
        [
            (HOME, Some(crate::home::built_in().len())),
            ("Basses", Some(1)),
            ("Pads", Some(2)),
        ]
    );
    assert!(
        first.iter().all(|bank| bank
            .holds
            .as_ref()
            .is_ok_and(|holds| holds.others.is_empty())),
        "each holds patches and nothing else: {first:?}"
    );

    // A folder copied in from outside, without telling the instrument.
    a_sound(&directory.join("Copied In"), "found", "four");
    let second = list(&directory).expect("the banks can be listed");
    assert!(
        patches_listed(&second).contains(&("Copied In", Some(1))),
        "a folder copied in by hand is offered the next time the list is asked for: {second:?}"
    );
}

/// Each bank listed, by name, with the number of patches it holds, or `None` where it could not be
/// read.
fn patches_listed(banks: &[Listed]) -> Vec<(&str, Option<usize>)> {
    banks
        .iter()
        .map(|bank| {
            (
                bank.name.as_str(),
                bank.holds.as_ref().ok().map(|holds| holds.patches),
            )
        })
        .collect()
}

/// `ST.PATCH.11` criterion 3: every loose patch ends up in MY SOUNDS byte for byte, a repeated name
/// is numbered rather than lost, a file that is not a patch file is left alone, and a second call
/// moves nothing.
#[test]
fn loose_sounds_are_moved_into_my_sounds_unchanged_and_nothing_is_lost() {
    let directory = sound_directory("loose");
    a_sound(&directory, "BRASS 1", "the loose brass");
    a_sound(&directory, "E.PIANO 1", "the loose piano");
    a_sound(
        &directory.join(MY_SOUNDS),
        "BRASS 1",
        "the brass already there",
    );
    std::fs::write(directory.join("notes.txt"), "not a sound").expect("it can be written");

    let moved = prepare(&directory).expect("the sound directory can be prepared");
    assert_eq!(moved.len(), 2, "both loose sounds are moved: {moved:?}");

    let into = directory.join(MY_SOUNDS);
    let read = |stem: &str| std::fs::read_to_string(into.join(format!("{stem}.{ENDING}")));
    assert_eq!(read("BRASS 1").expect("kept"), "the brass already there");
    assert_eq!(read("BRASS 1 (2)").expect("numbered"), "the loose brass");
    assert_eq!(read("E.PIANO 1").expect("moved"), "the loose piano");
    assert!(
        !directory.join(format!("BRASS 1.{ENDING}")).exists(),
        "nothing is left loose"
    );
    assert!(
        directory.join("notes.txt").is_file(),
        "a file that is not a sound is left where it is"
    );

    let again = prepare(&directory).expect("the sound directory can be prepared again");
    assert!(
        again.is_empty(),
        "a second opening moves nothing: {again:?}"
    );
    assert_eq!(count(&into), 3);
}

/// A bank's name is made safe by `CAP.PATCH.NAME`'s rule for a typed name, an empty name is
/// refused, and two banks cannot share a name, ignoring case, by creation or by renaming.
#[test]
fn a_banks_name_is_made_safe_and_two_banks_cannot_share_one() {
    let directory = sound_directory("names");
    assert_eq!(
        create(&directory, "  Pads/Strings  ").expect("a name with a slash is made safe"),
        "Pads-Strings"
    );
    assert!(directory.join("Pads-Strings").is_dir());
    assert!(create(&directory, "Pads-Strings").is_err(), "a name in use");
    assert!(
        create(&directory, "pads-strings").is_err(),
        "a name in use, differing only in capitals"
    );
    assert!(
        create(&directory, "   ").is_err(),
        "a name with nothing in it"
    );
    assert!(
        create(&directory, "/").is_ok(),
        "a slash alone becomes a hyphen"
    );
    create(&directory, "Leads").expect("a fresh name");
    assert!(
        rename(&directory, "Leads", "Pads-Strings").is_err(),
        "renaming onto a name in use is refused"
    );
}

/// HOME cannot be renamed or deleted, and no other bank may be created or renamed as HOME, in any
/// case.
#[test]
fn home_cannot_be_renamed_or_deleted_and_no_other_bank_may_be_called_home() {
    let directory = sound_directory("home-rules");
    prepare(&directory).expect("the sound directory can be prepared");
    let holds = count(&directory.join(HOME));
    assert!(rename(&directory, HOME, "Mine").is_err());
    assert!(delete(&directory, HOME, holds).is_err());
    assert!(create(&directory, "HOME").is_err());
    assert!(create(&directory, "home").is_err());
    create(&directory, "Mine").expect("an ordinary bank");
    assert!(rename(&directory, "Mine", "Home").is_err());
    assert!(directory.join(HOME).is_dir() && directory.join("Mine").is_dir());
}

/// `ST.PATCH.13` criterion 6, for this component's part: a bank holding patches is deleted only
/// with the number the person was shown, a different number is refused with the actual count, and a
/// bank that is not there is refused.
#[test]
fn deleting_a_bank_needs_its_count_confirmed() {
    let directory = sound_directory("delete");
    a_sound(&directory.join("Old"), "one", "1");
    a_sound(&directory.join("Old"), "two", "2");
    let refused = delete(&directory, "Old", 1).expect_err("one is not the count");
    assert!(
        matches!(
            &refused,
            Error::CountChanged { name, holds: 2, shown: 1 } if name == "Old"
        ),
        "{refused:?}"
    );
    assert!(
        refused.to_string().contains('2'),
        "the refusal says how many: {refused}"
    );
    assert!(directory.join("Old").is_dir(), "nothing was deleted");
    assert_eq!(delete(&directory, "Old", 2).expect("the count is right"), 2);
    assert!(!directory.join("Old").exists());
    assert!(delete(&directory, "Never There", 0).is_err());
}

/// `ST.PATCH.13` criterion 6: a bank holding anything other than patches is not deleted, whatever
/// count the person confirmed, and the refusal names what is in the way; the bank list says the
/// same before anything is asked. One bank holds only a folder of patches, as a bank folder
/// arranged by hand can, and so no patches of its own; another holds a patch, a folder holding a
/// patch and a file that is not a patch; a third holds five files that are not patches, of which
/// the refusal names three and counts the rest. Every file is still there afterwards, byte for
/// byte.
#[test]
fn a_bank_holding_anything_but_patches_is_not_deleted() {
    let directory = sound_directory("delete-not-only-patches");
    let nested = directory.join("Nested");
    a_sound(&nested.join("Older"), "one", "1");
    a_sound(&nested.join("Older"), "two", "2");
    let mixed = directory.join("Mixed");
    a_sound(&mixed, "top", "3");
    a_sound(&mixed.join("Older"), "under", "4");
    write_making_folders(&mixed.join("notes.txt"), "not a patch");
    let texts = ["a", "b", "c", "d", "e"].map(|name| format!("{name}.txt"));
    for text in &texts {
        write_making_folders(&directory.join("Crowded").join(text), text);
    }
    let kept = files_with_bytes_under(&directory, |_| true);

    let older = || Other::Folder("Older".to_owned());
    for (bank, patches, others, words) in [
        (
            "Nested",
            0,
            vec![older()],
            "the bank Nested holds the folder Older, which is not a patch, so it was not deleted",
        ),
        (
            "Mixed",
            1,
            vec![older(), Other::File("notes.txt".to_owned())],
            "the bank Mixed holds the folder Older and the file notes.txt, which are not patches, \
             so it was not deleted",
        ),
        (
            "Crowded",
            0,
            texts.clone().map(Other::File).to_vec(),
            "the bank Crowded holds the file a.txt, the file b.txt, the file c.txt and 2 more, \
             which are not patches, so it was not deleted",
        ),
    ] {
        let refused = delete(&directory, bank, patches)
            .expect_err("a bank holding anything but patches is not deleted");
        assert!(
            matches!(
                &refused,
                Error::NotOnlyPatches { name, others: in_the_way }
                    if name == bank && *in_the_way == others
            ),
            "{refused:?}"
        );
        assert_eq!(refused.to_string(), words, "{bank}, as deleting it says");

        let listed = list(&directory)
            .expect("the banks can be listed")
            .into_iter()
            .find(|listed| listed.name == bank)
            .expect("the bank is listed");
        assert_eq!(
            listed.holds.as_ref().ok(),
            Some(&Contents { patches, others }),
            "{bank}, as listed"
        );
        let said = listed
            .deleting()
            .expect_err("the bank list says it would not be deleted");
        assert_eq!(said.to_string(), words, "{bank}, as the bank list says it");
    }
    assert_eq!(
        files_with_bytes_under(&directory, |_| true),
        kept,
        "nothing was deleted"
    );
}

/// Deleting a bank that is a link to a folder elsewhere removes the link, and leaves the folder it
/// points to, and the patches in it, as they were. It returns the count confirmed, which is the
/// number of patches left there.
#[test]
fn deleting_a_linked_bank_removes_the_link_and_keeps_what_it_points_to() {
    let directory = sound_directory("delete-linked");
    let elsewhere = sound_directory("delete-linked-elsewhere");
    a_sound(&elsewhere.join("Shared"), "bright", "3");
    std::os::unix::fs::symlink(elsewhere.join("Shared"), directory.join("Linked")).expect("linked");
    let kept = files_with_bytes_under(&elsewhere, |_| true);

    assert_eq!(
        delete(&directory, "Linked", 1).expect("the count confirmed is right"),
        1,
        "the count confirmed, which is the patches left where the link points"
    );
    assert!(
        std::fs::symlink_metadata(directory.join("Linked")).is_err(),
        "the link is gone"
    );
    assert_eq!(
        files_with_bytes_under(&elsewhere, |_| true),
        kept,
        "what it points to is untouched"
    );
}

/// A bank whose folder cannot be read is listed as unreadable, with the reason, not as holding no
/// patches, and the bank list says it would not be deleted because it could not be read; the bank
/// beside it is listed as usual. The folder's mode lets nothing in it be read (000), and the same
/// through a link to such a folder.
#[test]
fn a_bank_that_cannot_be_read_is_listed_as_unreadable() {
    let directory = sound_directory("list-unreadable");
    let elsewhere = sound_directory("list-unreadable-elsewhere");
    a_sound(&directory.join("Pads"), "warm", "1");
    a_sound(&directory.join("Leads"), "bright", "2");
    a_sound(&elsewhere.join("Shared"), "shared", "3");
    std::os::unix::fs::symlink(elsewhere.join("Shared"), directory.join("Linked")).expect("linked");

    let locked = [directory.join("Pads"), elsewhere.join("Shared")];
    for folder in &locked {
        set_mode(folder, 0o000);
    }
    let listed = list(&directory);
    for folder in &locked {
        set_mode(folder, 0o755);
    }

    let listed = listed.expect("the banks can be listed");
    assert_eq!(
        patches_listed(&listed),
        [("Leads", Some(1)), ("Linked", None), ("Pads", None)]
    );
    for bank in listed {
        let name = bank.name.clone();
        let why = bank.holds.as_ref().err().map(io::Error::kind);
        let said = bank.deleting();
        if name == "Leads" {
            assert_eq!(
                said.ok(),
                Some(1),
                "a bank that can be read is deleted on asking"
            );
            continue;
        }
        assert_eq!(why, Some(io::ErrorKind::PermissionDenied), "{name}");
        let refused = said.expect_err("a bank that cannot be read is not deleted");
        assert!(
            matches!(
                &refused,
                Error::Bank { name: bank, doing: Doing::Reading, .. } if *bank == name
            ),
            "{refused:?}"
        );
        assert!(
            refused
                .to_string()
                .starts_with(&format!("the bank {name} could not be read: ")),
            "{refused}"
        );
    }
}

/// `ST.PATCH.13` criterion 6: a bank that cannot be listed whole is not deleted, whatever count the
/// person was shown: deleting lists the bank itself, and refuses, saying the bank could not be read.
/// The count it holds is refused, and so is 0.
///
/// The bank is a folder whose mode lets nothing in it be read (000), and a link to such a folder.
/// Removing a link needs nothing it points to to be read, so there the refusal is all that keeps
/// the bank.
#[test]
fn a_bank_that_cannot_be_listed_whole_is_not_deleted_on_the_count_shown() {
    let directory = sound_directory("delete-unreadable");
    let elsewhere = sound_directory("delete-unreadable-elsewhere");
    a_sound(&directory.join("Pads"), "warm", "1");
    a_sound(&directory.join("Pads"), "cold", "2");
    a_sound(&elsewhere.join("Shared"), "bright", "3");
    std::os::unix::fs::symlink(elsewhere.join("Shared"), directory.join("Linked")).expect("linked");

    for (bank, folder, holds) in [
        ("Pads", directory.join("Pads"), 2),
        ("Linked", elsewhere.join("Shared"), 1),
    ] {
        set_mode(&folder, 0o000);
        let deleted = [0, holds].map(|shown| delete(&directory, bank, shown));
        set_mode(&folder, 0o755);

        for deleted in deleted {
            let refused = deleted.expect_err("a bank that cannot be listed whole is not deleted");
            assert!(
                matches!(
                    &refused,
                    Error::Bank { name, doing: Doing::Reading, .. } if name == bank
                ),
                "{refused:?}"
            );
            assert!(
                refused
                    .to_string()
                    .starts_with(&format!("the bank {bank} could not be read: ")),
                "{refused}"
            );
        }
        assert_eq!(
            count(&directory.join(bank)),
            holds,
            "{bank} still holds its patches"
        );
    }
}

/// A bank is not created or renamed where the patch directory cannot be read to tell whether its
/// name is free, since a bank the listing could not show might be the one holding it. The patch
/// directory here can be written and its names looked up but not listed (mode 300), so a creation
/// or rename that went ahead would make a second bank of a name in use.
#[test]
fn no_bank_is_created_or_renamed_where_the_patch_directory_cannot_be_read() {
    let directory = sound_directory("names-unreadable");
    create(&directory, "Pads").expect("created");
    create(&directory, "Leads").expect("created");

    set_mode(&directory, 0o300);
    let created = create(&directory, "pads");
    let renamed = rename(&directory, "Leads", "PADS");
    set_mode(&directory, 0o755);

    for (doing, result) in [("created", created), ("renamed", renamed)] {
        let refused = result.expect_err(doing);
        assert!(
            matches!(
                &refused,
                Error::Directory { path, doing: Doing::Reading, .. } if *path == *directory
            ),
            "not {doing}: {refused:?}"
        );
        assert!(
            refused
                .to_string()
                .starts_with(&format!("{} could not be read: ", directory.display())),
            "{refused}"
        );
    }
    assert_eq!(
        crate::tests::support::names_in(&directory),
        ["Leads", "Pads"],
        "no bank was made or renamed"
    );
}

/// Renaming a bank keeps the patches in it, byte for byte.
#[test]
fn renaming_a_bank_keeps_its_sounds() {
    let directory = sound_directory("rename");
    a_sound(&directory.join("Before"), "kept", "unchanged");
    assert_eq!(
        rename(&directory, "Before", "After").expect("the bank is renamed"),
        "After"
    );
    assert_eq!(
        std::fs::read_to_string(directory.join("After").join(format!("kept.{ENDING}")))
            .expect("the sound came with it"),
        "unchanged"
    );
    assert!(!directory.join("Before").exists());
}

/// A directory whose name begins with a full stop is hidden on this platform and is not offered as
/// a bank; one beside it that is not hidden is.
#[test]
fn a_hidden_directory_is_not_offered_as_a_bank() {
    let directory = sound_directory("hidden");
    a_sound(&directory.join(".backup"), "kept", "one");
    a_sound(&directory.join("Shown"), "kept", "two");
    let banks = list(&directory).expect("the banks can be listed");
    assert!(
        banks.iter().any(|bank| bank.name == "Shown"),
        "the ordinary directory is a bank: {banks:?}"
    );
    assert!(
        !banks.iter().any(|bank| bank.name.starts_with('.')),
        "a hidden directory is not offered: {banks:?}"
    );
}

/// The guard against a name reaching outside its directory refuses every such name and accepts
/// plain ones, and two routes that turn a name into a path, `bank_directory` and
/// `arranging::remove`, refuse such a name through it. The other routes are not exercised here.
#[test]
fn a_name_that_could_leave_its_directory_is_refused() {
    for unsafe_name in ["", ".", "..", "../Pads", "Pads/warm"] {
        assert!(
            !stays_inside(unsafe_name),
            "{unsafe_name:?} could reach outside its directory"
        );
    }
    for plain in ["Pads", "PIANO 1 (2)", ".hidden", "E.PIANO"] {
        assert!(stays_inside(plain), "{plain:?} is a plain name");
    }
    let directory = sound_directory("outside");
    a_sound(&directory.join("Pads"), "warm", "one");
    assert!(bank_directory(&directory.join("Pads"), "..").is_err());
    let arranged = crate::arranging::remove(&directory, &["../Pads/warm".to_owned()], "Pads");
    assert!(
        arranged.refused.is_some() && arranged.done.is_empty(),
        "a sound named outside the bank is not removed: {arranged:?}"
    );
    assert!(
        directory
            .join("Pads")
            .join(format!("warm.{ENDING}"))
            .is_file()
    );
}

/// A loose patch gathered by two callers at once is kept once in MY SOUNDS, and nothing is left
/// loose. Each round a loose patch with contents of its own is gathered by two callers on two
/// threads started together and held back as [`held_back`] says, as two instruments opening on one
/// patch directory do. Each move links the patch under its new name before removing the old one,
/// so the caller that finds it already taken holds a second name for the other's file, which it
/// must remove; this test covers that removal.
#[test]
fn a_loose_sound_gathered_by_two_at_once_is_kept_once() {
    let directory = sound_directory("gathered-by-two");
    prepare(&directory).expect("the sound directory can be prepared");
    let rounds = 400;
    for round in 0..rounds {
        a_sound(&directory, "Mine", &format!("loose {round}"));
        gathered_by_two_at_once(&directory, round);
    }
    let gathered: Vec<String> = (0..rounds).map(|round| format!("loose {round}")).collect();
    each_kept_once_and_nothing_left(&directory, gathered);
}

/// One round of a race: the loose patches gathered by two callers started together, one held back
/// as [`held_back`] gives for the round.
fn gathered_by_two_at_once(directory: &Path, round: u64) {
    let (one_held, other_held) = held_back(round);
    let starting = std::sync::Barrier::new(2);
    std::thread::scope(|running| {
        for held in [one_held, other_held] {
            let starting = &starting;
            running.spawn(move || {
                starting.wait();
                hold(held);
                // The caller that finds a patch taken reports it, which is not tested here.
                let _ = gather_loose(directory);
            });
        }
    });
}

/// Asserts that MY SOUNDS holds exactly the patches whose contents are `gathered`, each once, and
/// that nothing is left loose in the patch directory or beside it.
fn each_kept_once_and_nothing_left(directory: &Path, mut gathered: Vec<String>) {
    let mut kept: Vec<String> = std::fs::read_dir(directory.join(MY_SOUNDS))
        .expect("MY SOUNDS can be read")
        .filter_map(Result::ok)
        .map(|entry| {
            String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap_or_default()).into_owned()
        })
        .collect();
    kept.sort();
    gathered.sort();
    assert_eq!(
        kept, gathered,
        "every sound is in MY SOUNDS once, and nothing else is"
    );
    let left: Vec<String> = std::fs::read_dir(directory)
        .expect("the sound directory can be read")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        left,
        Vec::<String>::new(),
        "nothing is left loose or beside"
    );
}

/// Several loose patches gathered by two callers at once are each kept once in MY SOUNDS, and
/// nothing is left loose. Each caller links every patch into MY SOUNDS before any leaves the patch
/// directory, so the caller that finds one already taken holds second names for the other's files:
/// for that one, which it removes, and for every patch after it, which it takes back off their new
/// names. Each round four loose patches with contents of their own are gathered as in
/// `a_loose_sound_gathered_by_two_at_once_is_kept_once`.
#[test]
fn several_loose_sounds_gathered_by_two_at_once_are_each_kept_once() {
    let directory = sound_directory("several-gathered-by-two");
    prepare(&directory).expect("the sound directory can be prepared");
    let (rounds, each_round) = (200, 4);
    let contents = |round: u64, which: u64| format!("loose {round} {which}");
    for round in 0..rounds {
        for which in 0..each_round {
            a_sound(
                &directory,
                &format!("Mine {which}"),
                &contents(round, which),
            );
        }
        gathered_by_two_at_once(&directory, round);
    }
    let gathered: Vec<String> = (0..rounds)
        .flat_map(|round| (0..each_round).map(move |which| contents(round, which)))
        .collect();
    each_kept_once_and_nothing_left(&directory, gathered);
}

/// A listing that could not give one of its entries is not whole: [`Entries::whole`] gives why,
/// not the entries it has. One that gave every entry gives them in name order, however the
/// operating system ordered them.
#[test]
fn a_listing_missing_an_entry_is_refused_and_a_whole_one_is_in_name_order() {
    let given = |failing: bool| -> Entries {
        [
            Ok(PathBuf::from("b")),
            Err(io::Error::other("a failing disk")),
            Ok(PathBuf::from("a")),
        ]
        .into_iter()
        .filter(|entry| failing || entry.is_ok())
        .collect()
    };
    let refused = given(true)
        .whole()
        .expect_err("a listing missing an entry is not whole");
    assert_eq!(refused.to_string(), "a failing disk");
    assert_eq!(
        given(false)
            .whole()
            .expect("a listing with every entry is whole"),
        [PathBuf::from("a"), PathBuf::from("b")]
    );
}
