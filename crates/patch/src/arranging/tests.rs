//! Tests for copying, moving, removing and renaming patches, `CAP.PATCH.ARRANGE`.

use super::*;
use crate::banks;
use crate::tests::support::{loaded_from_text, names_in, semitones};

/// A patch directory of this test's own, with HOME written and two banks of the person's own.
fn sound_directory(named: &str) -> phaisor_test_support::Scratch {
    let place = phaisor_test_support::Scratch::new(&format!("arrange-{named}"));
    banks::prepare(&place).expect("a sound directory can be prepared");
    banks::create(&place, "Left").expect("a bank can be made");
    banks::create(&place, "Right").expect("a bank can be made");
    place
}

/// Writes a patch file into a bank, holding the given bytes.
fn put(directory: &Path, bank: &str, stem: &str, bytes: &[u8]) {
    std::fs::write(directory.join(bank).join(format!("{stem}.{ENDING}")), bytes)
        .expect("a sound can be written");
}

/// A patch file's bytes, or `None` where it is not there.
fn bytes_of(directory: &Path, bank: &str, stem: &str) -> Option<Vec<u8>> {
    std::fs::read(directory.join(bank).join(format!("{stem}.{ENDING}"))).ok()
}

/// The given stems, as the list this capability takes.
fn named(stems: &[&str]) -> Vec<String> {
    stems.iter().map(|stem| (*stem).to_owned()).collect()
}

/// A patch done: its stem where it was, and where it is now.
fn done(was: &str, now: Option<&str>) -> Done {
    Done {
        was: was.to_owned(),
        now: now.map(str::to_owned),
    }
}

/// Asserts that a request to arrange patches refused nothing.
fn nothing_refused(arranged: &Arranged) {
    assert!(
        arranged.refused.is_none(),
        "nothing is refused: {:?}",
        arranged.refused
    );
}

/// Asserts that a refusal is HOME's, in the words every route that would change HOME uses.
fn refused_as_home(why: &Refusal) {
    assert!(matches!(why, Refusal::Home), "{why:?}");
    assert!(why.to_string().contains("HOME is read-only"), "{why}");
}

/// `ST.PATCH.13` criterion 2: a copy is the same file, so both banks hold it byte for byte, and a
/// copy out of HOME is the shipped file and is not read-only. That it then plays exactly as the
/// original follows from the same bytes loading as the same patch, which
/// `a_saved_sound_loads_back_identical` covers; the rendered comparison is the interface's
/// `a_copied_patch_plays_exactly_as_the_original`.
#[test]
fn a_copy_is_the_same_file() {
    let directory = sound_directory("copy");
    put(&directory, "Left", "one", b"the first sound");
    put(&directory, "Left", "two", b"the second sound");
    let arranged = copy(&directory, &named(&["one", "two"]), "Left", "Right");
    nothing_refused(&arranged);
    assert_eq!(arranged.done.len(), 2);
    for stem in ["one", "two"] {
        assert_eq!(
            bytes_of(&directory, "Left", stem),
            bytes_of(&directory, "Right", stem)
        );
        assert!(
            bytes_of(&directory, "Left", stem).is_some(),
            "the original stays"
        );
    }

    // Out of HOME, the one thing HOME allows; the copy is the person's to change.
    let crate::home::BuiltIn {
        name: starting,
        bytes: shipped,
        ..
    } = crate::home::built_in()[0];
    let stem = starting.trim_end_matches(&format!(".{ENDING}"));
    let out = copy(&directory, &named(&[stem]), banks::HOME, "Right");
    nothing_refused(&out);
    assert_eq!(
        bytes_of(&directory, "Right", stem).as_deref(),
        Some(shipped)
    );
    let copied = std::fs::metadata(directory.join("Right").join(starting)).expect("there");
    assert!(
        !copied.permissions().readonly(),
        "a copy out of HOME can be saved over"
    );
}

/// `ST.PATCH.13` criterion 3: a move leaves the patch in the destination bank and not the source,
/// and a move into the bank it is already in is refused.
#[test]
fn a_move_leaves_the_sound_in_the_second_bank_and_not_the_first() {
    let directory = sound_directory("move");
    put(&directory, "Left", "travels", b"going");
    let arranged = move_to(&directory, &named(&["travels"]), "Left", "Right");
    nothing_refused(&arranged);
    assert_eq!(arranged.done, vec![done("travels", Some("travels"))]);
    assert_eq!(bytes_of(&directory, "Left", "travels"), None);
    assert_eq!(
        bytes_of(&directory, "Right", "travels").as_deref(),
        Some(&b"going"[..])
    );
    assert!(
        move_to(&directory, &named(&["travels"]), "Right", "Right")
            .refused
            .is_some()
    );
}

/// A patch copied or moved to where its name is taken is numbered, as `CAP.PATCH.NAME` numbers a
/// repeat, and the patch already there is unchanged.
#[test]
fn a_sound_arriving_where_its_name_is_taken_is_numbered() {
    let directory = sound_directory("numbered");
    put(&directory, "Left", "BRASS 1", b"arriving");
    put(&directory, "Right", "BRASS 1", b"already there");
    let arranged = copy(&directory, &named(&["BRASS 1"]), "Left", "Right");
    assert_eq!(arranged.done, vec![done("BRASS 1", Some("BRASS 1 (2)"))]);
    assert_eq!(
        bytes_of(&directory, "Right", "BRASS 1").as_deref(),
        Some(&b"already there"[..])
    );
    assert_eq!(
        bytes_of(&directory, "Right", "BRASS 1 (2)").as_deref(),
        Some(&b"arriving"[..])
    );
    let moved = move_to(&directory, &named(&["BRASS 1"]), "Left", "Right");
    assert_eq!(moved.done[0].now.as_deref(), Some("BRASS 1 (3)"));
}

/// A patch copied or moved into a bank never replaces one arriving under the same name at the same
/// moment. Each round MY SOUNDS is sent a patch called Mine three ways at once, as two instruments
/// open on one patch directory can: moved from Left, copied from Right, and gathered loose from the
/// patch directory, each with contents of its own. All three are in MY SOUNDS afterwards, once
/// each, the copy's original stays in Right, and neither the move nor the copy is refused.
#[test]
fn sounds_arriving_in_a_bank_at_the_same_moment_are_all_kept() {
    let directory = sound_directory("at-once");
    banks::create(&directory, banks::MY_SOUNDS).expect("MY SOUNDS can be made");
    let rounds = 100;
    for round in 0..rounds {
        put(
            &directory,
            "Left",
            "Mine",
            format!("moved {round}").as_bytes(),
        );
        put(
            &directory,
            "Right",
            "Mine",
            format!("copied {round}").as_bytes(),
        );
        std::fs::write(
            directory.join(format!("Mine.{ENDING}")),
            format!("loose {round}"),
        )
        .expect("a loose sound can be written");
        let starting = std::sync::Barrier::new(3);
        let mine = named(&["Mine"]);
        std::thread::scope(|running| {
            running.spawn(|| {
                starting.wait();
                let moved = move_to(&directory, &mine, "Left", banks::MY_SOUNDS);
                assert!(
                    moved.refused.is_none(),
                    "round {round}: the move: {:?}",
                    moved.refused
                );
            });
            running.spawn(|| {
                starting.wait();
                let copied = copy(&directory, &mine, "Right", banks::MY_SOUNDS);
                assert!(
                    copied.refused.is_none(),
                    "round {round}: the copy: {:?}",
                    copied.refused
                );
            });
            running.spawn(|| {
                starting.wait();
                banks::gather_loose(&directory).expect("the loose sound is gathered");
            });
        });
        assert_eq!(
            bytes_of(&directory, "Right", "Mine"),
            Some(format!("copied {round}").into_bytes()),
            "round {round}: the copy's original stays"
        );
    }
    let mut arrived: Vec<String> = std::fs::read_dir(directory.join(banks::MY_SOUNDS))
        .expect("MY SOUNDS can be read")
        .filter_map(Result::ok)
        .map(|entry| {
            String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap_or_default()).into_owned()
        })
        .collect();
    arrived.sort();
    let mut sent: Vec<String> = (0..rounds)
        .flat_map(|round| {
            [
                format!("moved {round}"),
                format!("copied {round}"),
                format!("loose {round}"),
            ]
        })
        .collect();
    sent.sort();
    let lost: Vec<&String> = sent
        .iter()
        .filter(|sound| !arrived.contains(sound))
        .collect();
    assert!(
        lost.is_empty(),
        "{} of {} sounds lost, among them {:?}",
        lost.len(),
        sent.len(),
        &lost[..lost.len().min(6)]
    );
    assert_eq!(
        arrived, sent,
        "every sound is in MY SOUNDS once, and nothing else is"
    );
}

/// `ST.PATCH.13` criterion 5, for this component's part: HOME may be copied from, and copying
/// into it, moving into or out of it and removing from it are refused, leaving HOME's count as
/// shipped.
#[test]
fn home_may_be_copied_from_and_nothing_else() {
    let directory = sound_directory("home");
    put(&directory, "Left", "mine", b"mine");
    let starting = crate::home::built_in()[0].name;
    let theirs = named(&[starting.trim_end_matches(&format!(".{ENDING}"))]);
    assert!(
        copy(&directory, &theirs, banks::HOME, "Left")
            .refused
            .is_none()
    );
    for refused in [
        copy(&directory, &named(&["mine"]), "Left", banks::HOME),
        move_to(&directory, &named(&["mine"]), "Left", banks::HOME),
        move_to(&directory, &theirs, banks::HOME, "Left"),
        remove(&directory, &theirs, banks::HOME),
    ] {
        let why = refused.refused.expect("refused");
        refused_as_home(&why);
        assert!(refused.done.is_empty());
    }
    assert_eq!(
        banks::count(&directory.join(banks::HOME)),
        crate::home::built_in().len()
    );
}

/// A refusal part-way through several patches says which were done, names the patch refused, and
/// tries nothing after it.
#[test]
fn a_refusal_part_way_says_which_were_done() {
    let directory = sound_directory("part-way");
    put(&directory, "Left", "first", b"1");
    put(&directory, "Left", "third", b"3");
    let arranged = move_to(
        &directory,
        &named(&["first", "second", "third"]),
        "Left",
        "Right",
    );
    assert_eq!(arranged.done, vec![done("first", Some("first"))]);
    let why = arranged.refused.expect("the missing one is refused");
    assert!(
        matches!(&why, Refusal::NoSuchPatch { patch, .. } if patch == "second"),
        "{why:?}"
    );
    assert!(
        why.to_string().contains("second"),
        "the refusal names the sound: {why}"
    );
    assert!(
        bytes_of(&directory, "Left", "third").is_some(),
        "nothing after it was tried"
    );
}

/// `ST.PATCH.13` criterion 4, for this component's part: removing deletes the named files from the
/// bank's folder and leaves the others.
#[test]
fn removing_deletes_the_files() {
    let directory = sound_directory("remove");
    put(&directory, "Left", "goes", b"x");
    put(&directory, "Left", "stays", b"y");
    let arranged = remove(&directory, &named(&["goes"]), "Left");
    assert_eq!(arranged.done, vec![done("goes", None)]);
    assert_eq!(bytes_of(&directory, "Left", "goes"), None);
    assert!(bytes_of(&directory, "Left", "stays").is_some());
}

/// A patch saved into a bank as the screen saves one: HOME's first patch, with `transpose` set so
/// that two patches saved by this can be told apart, under the given name and with the waveform
/// dial positions HOME's file carries.
fn save_a_sound(directory: &Path, bank: &str, name: &str, transpose: i8) -> crate::Patch {
    let shipped = crate::home::built_in()[0].bytes;
    let text = std::str::from_utf8(shipped).expect("HOME's sounds are text");
    let shipped = loaded_from_text(text, "HOME").expect("HOME's sound reads");
    let mut patch = shipped.patch;
    patch.transpose = semitones(transpose);
    let handles = shipped.handles;
    let file = directory.join(bank).join(format!(
        "{}.{ENDING}",
        crate::naming::safe_stem(name).expect("a usable name")
    ));
    crate::save_replacing(&patch, &file, Some(name), handles.as_deref())
        .expect("a sound can be saved");
    patch
}

/// Every file in a bank, by name, so that a file left behind by a rename is seen.
fn files_in(directory: &Path, bank: &str) -> Vec<String> {
    names_in(&directory.join(bank))
}

/// Renaming a patch renames its file and the name it carries inside, so the patch list shows the
/// new name; what it plays and its waveform dial positions are unchanged; nothing else in the bank
/// is touched and nothing is left beside it. A name differing from the file's only in what is made
/// safe for a file renames the name inside and keeps the file.
#[test]
fn renaming_a_sound_renames_its_file_and_the_name_it_carries() {
    let directory = sound_directory("rename");
    let saved = save_a_sound(&directory, "Left", "Old Name", 5);
    save_a_sound(&directory, "Left", "Other", 6);
    let other = bytes_of(&directory, "Left", "Other");
    let handles_before =
        crate::load_whole(&directory.join("Left").join(format!("Old Name.{ENDING}")))
            .expect("saved")
            .handles;

    let renamed = rename(&directory, "Left", "Old Name", "New  Name/1");
    assert_eq!(
        renamed.as_deref().ok(),
        Some("New Name-1"),
        "the file takes the name made safe: {renamed:?}"
    );
    assert_eq!(bytes_of(&directory, "Left", "Old Name"), None);
    let file = directory.join("Left").join(format!("New Name-1.{ENDING}"));
    let renamed = crate::load_whole(&file).expect("the renamed sound loads");
    assert_eq!(
        renamed.name.as_deref(),
        Some("New  Name/1"),
        "the name inside"
    );
    assert!(renamed.patch == saved, "it plays what it played");
    assert_eq!(
        renamed.handles, handles_before,
        "the waveform dials go with it"
    );
    assert_eq!(bytes_of(&directory, "Left", "Other"), other, "untouched");
    assert_eq!(
        files_in(&directory, "Left"),
        vec![format!("New Name-1.{ENDING}"), format!("Other.{ENDING}")],
        "nothing is left beside it"
    );

    let again = rename(&directory, "Left", "New Name-1", "New Name/1");
    assert_eq!(again.as_deref().ok(), Some("New Name-1"), "{again:?}");
    let called = crate::load_whole(&file).expect("it loads").name;
    assert_eq!(called.as_deref(), Some("New Name/1"));
    assert_eq!(
        files_in(&directory, "Left"),
        vec![format!("New Name-1.{ENDING}"), format!("Other.{ENDING}")]
    );
}

/// Renaming onto a name another patch in the bank has is refused, and nothing is replaced: decided
/// on the file the name would be written to, so a name differing only in what is made safe is
/// caught. Both patches are byte for byte as they were. A name with nothing usable in it is refused
/// too. This is the guarantee that nothing arriving in a bank replaces what is there, applied to a
/// rename.
#[test]
fn renaming_onto_a_name_already_in_the_bank_is_refused_and_replaces_nothing() {
    let directory = sound_directory("rename-taken");
    save_a_sound(&directory, "Left", "First", 1);
    save_a_sound(&directory, "Left", "Second", 2);
    let before = files_in(&directory, "Left");
    let bytes = [
        bytes_of(&directory, "Left", "First"),
        bytes_of(&directory, "Left", "Second"),
    ];
    for taken in ["Second", " Second  "] {
        match rename(&directory, "Left", "First", taken) {
            Err(NotRenamed {
                why: Refusal::File(Error::AlreadyThere { file }),
                came_back_as: None,
            }) => assert_eq!(
                file,
                directory.join("Left").join(format!("Second.{ENDING}")),
                "renaming to {taken:?}"
            ),
            other => panic!("renaming to {taken:?} gave {other:?}"),
        }
    }
    assert!(rename(&directory, "Left", "First", "   ").is_err());
    assert_eq!(files_in(&directory, "Left"), before, "nothing left beside");
    assert_eq!(
        [
            bytes_of(&directory, "Left", "First"),
            bytes_of(&directory, "Left", "Second"),
        ],
        bytes,
        "both byte for byte"
    );
}

/// HOME's patches cannot be renamed, and HOME is left as shipped; a patch that is not there is
/// refused, naming it. `ST.PATCH.12` criterion 2.
#[test]
fn renaming_is_refused_for_home_and_for_a_sound_not_there() {
    let directory = sound_directory("rename-home");
    let shipped = crate::home::built_in()[0];
    let stem = shipped.name.trim_end_matches(&format!(".{ENDING}"));
    let why = rename(&directory, banks::HOME, stem, "Mine")
        .expect_err("HOME is refused")
        .to_string();
    assert!(why.contains("HOME is read-only"), "{why}");
    assert_eq!(
        bytes_of(&directory, banks::HOME, stem).as_deref(),
        Some(shipped.bytes)
    );
    assert_eq!(
        banks::count(&directory.join(banks::HOME)),
        crate::home::built_in().len()
    );
    let why = rename(&directory, "Left", "Missing", "Found")
        .expect_err("refused")
        .to_string();
    assert!(why.contains("there is no patch Missing in Left"), "{why}");
}

/// A save landing on the old name while a patch is renamed is never lost, as two instruments open
/// on one patch directory can make happen: one renames a patch while the other saves over it. Each
/// round either the save landed before the patch was read, and what it saved is renamed, or it
/// landed after, and it stands under the old name beside the renamed one: kept because the old file
/// was no longer what was read, or because it landed once the old file was off its name. What the
/// other instrument saved is in the bank every round, and nothing else is left beside them.
#[test]
fn a_save_over_a_sound_while_it_is_renamed_is_never_lost() {
    let directory = sound_directory("rename-at-once");
    let rounds = 300;
    let mut lost = Vec::new();
    let (mut first, mut beside) = (0, 0);
    for round in 0..rounds {
        for file in files_in(&directory, "Left") {
            std::fs::remove_file(directory.join("Left").join(file)).expect("emptied");
        }
        save_a_sound(&directory, "Left", "Old", 1);
        let theirs = {
            let mut patch = crate::load(&directory.join("Left").join(format!("Old.{ENDING}")))
                .expect("it loads");
            patch.transpose = semitones(2);
            patch
        };
        let starting = std::sync::Barrier::new(2);
        std::thread::scope(|running| {
            running.spawn(|| {
                starting.wait();
                rename(&directory, "Left", "Old", "New").expect("the rename");
            });
            running.spawn(|| {
                starting.wait();
                crate::save_replacing(
                    &theirs,
                    &directory.join("Left").join(format!("Old.{ENDING}")),
                    Some("Old"),
                    None,
                )
                .expect("the save over it");
            });
        });
        let held: Vec<(String, i8)> = files_in(&directory, "Left")
            .into_iter()
            .map(|file| {
                let transpose = crate::load(&directory.join("Left").join(&file))
                    .map_or(i8::MIN, |patch| patch.transpose.get());
                (file, transpose)
            })
            .collect();
        let new = vec![(format!("New.{ENDING}"), 2)];
        let both = vec![(format!("New.{ENDING}"), 1), (format!("Old.{ENDING}"), 2)];
        if held == new {
            first += 1;
        } else if held == both {
            beside += 1;
        } else {
            lost.push(format!("round {round}: {held:?}"));
        }
    }
    println!(
        "of {rounds} rounds, the save landed first and was renamed in {first}, and landed after \
         the sound was read and stands beside it in {beside}"
    );
    assert!(
        lost.is_empty(),
        "{} of {rounds} rounds lost the save or left something beside it, among them {:?}",
        lost.len(),
        &lost[..lost.len().min(6)]
    );
}

/// Every patch file in a bank with the `transpose` each holds, which tells the patches of these
/// tests apart.
fn held_in(directory: &Path, bank: &str) -> Vec<(String, i8)> {
    files_in(directory, bank)
        .into_iter()
        .map(|file| {
            let transpose = crate::load(&directory.join(bank).join(&file))
                .map_or(i8::MIN, |patch| patch.transpose.get());
            (file, transpose)
        })
        .collect()
}

/// A patch renamed onto a name taken at the moment its file is moved into place replaces nothing,
/// and goes back to its own name. Each round, two operations race for one new name, as two
/// instruments open on one patch directory can make them: a rename of Old to New against a new
/// patch saved as New; and two patches, One and Two, both renamed to Same. Exactly one of the two
/// succeeds every round, and every patch is in the bank afterwards: the patch saved, or the patch
/// renamed, at the contested name, and the patch whose rename was refused back at its own name,
/// with nothing beside them. A rename that moved its file into place by a replacing rename would
/// replace the other; one that did not restore what it took would leave its patch under no name.
#[test]
fn a_sound_renamed_onto_a_name_taken_at_that_moment_replaces_nothing() {
    let directory = sound_directory("rename-onto-taken-at-once");
    let rounds = 300;
    let mut wrong = Vec::new();
    let (mut renamed, mut saved) = (0, 0);
    let empty = |directory: &Path| {
        for file in files_in(directory, "Left") {
            std::fs::remove_file(directory.join("Left").join(file)).expect("emptied");
        }
    };
    let new = |transpose| (format!("New.{ENDING}"), transpose);
    let old = |transpose| (format!("Old.{ENDING}"), transpose);
    for round in 0..rounds {
        empty(&directory);
        let theirs = crate::Patch {
            transpose: semitones(2),
            ..save_a_sound(&directory, "Left", "Old", 1)
        };
        let starting = std::sync::Barrier::new(2);
        let (renaming, saving) = std::thread::scope(|running| {
            let renaming = running.spawn(|| {
                starting.wait();
                rename(&directory, "Left", "Old", "New").is_ok()
            });
            let saving = running.spawn(|| {
                starting.wait();
                crate::save(
                    &theirs,
                    &directory.join("Left").join(format!("New.{ENDING}")),
                    Some("New"),
                    None,
                )
                .is_ok()
            });
            (
                renaming.join().expect("the rename's thread"),
                saving.join().expect("the save's thread"),
            )
        });
        let held = held_in(&directory, "Left");
        match (renaming, saving) {
            (true, false) if held == vec![new(1)] => renamed += 1,
            (false, true) if held == vec![new(2), old(1)] => saved += 1,
            outcome => wrong.push(format!(
                "a rename against a save, round {round}: renamed and saved {outcome:?}, {held:?}"
            )),
        }

        empty(&directory);
        save_a_sound(&directory, "Left", "One", 1);
        save_a_sound(&directory, "Left", "Two", 2);
        let starting = std::sync::Barrier::new(2);
        let (one, two) = std::thread::scope(|running| {
            let one = running.spawn(|| {
                starting.wait();
                rename(&directory, "Left", "One", "Same").is_ok()
            });
            let two = running.spawn(|| {
                starting.wait();
                rename(&directory, "Left", "Two", "Same").is_ok()
            });
            (
                one.join().expect("the first rename's thread"),
                two.join().expect("the second rename's thread"),
            )
        });
        let held = held_in(&directory, "Left");
        let same = |transpose| (format!("Same.{ENDING}"), transpose);
        let ok = match (one, two) {
            (true, false) => held == vec![same(1), (format!("Two.{ENDING}"), 2)],
            (false, true) => held == vec![(format!("One.{ENDING}"), 1), same(2)],
            _ => false,
        };
        if !ok {
            wrong.push(format!(
                "two renames to one name, round {round}: succeeded {:?}, {held:?}",
                (one, two)
            ));
        }
    }
    println!(
        "of {rounds} rounds of a rename against a save, the rename won {renamed} and the save \
         {saved}"
    );
    assert!(
        wrong.is_empty(),
        "{} of {} races replaced a sound, left one under no name or left something beside them, \
         among them {:?}",
        wrong.len(),
        2 * rounds,
        &wrong[..wrong.len().min(6)]
    );
}

/// A rename refused because something arrived at the patch's own name meanwhile says the name the
/// patch came back under. Each round a patch Old is renamed "Old ", the same file with a different
/// name inside, while another instrument saves over Old. Where the save landed while the patch was
/// off its name, the rename is refused, the patch is back beside the save under the next name, and
/// the refusal names it, so the screen can follow it. Where the save landed before the old file was
/// taken, the old file is no longer what was read, so it is kept as saved and the rename is
/// refused, the patch under its own name. Where the rename succeeds, Old holds what was saved over
/// it. Nothing else is in the bank, and the first refusal is met at least once in 300 rounds.
#[test]
fn a_rename_refused_says_the_name_the_sound_came_back_under() {
    let directory = sound_directory("rename-came-back");
    let rounds = 300;
    let mut wrong = Vec::new();
    let (mut came_back, mut renamed, mut kept) = (0, 0, 0);
    for round in 0..rounds {
        for file in files_in(&directory, "Left") {
            std::fs::remove_file(directory.join("Left").join(file)).expect("emptied");
        }
        let theirs = crate::Patch {
            transpose: semitones(2),
            ..save_a_sound(&directory, "Left", "Old", 1)
        };
        let starting = std::sync::Barrier::new(2);
        let outcome = std::thread::scope(|running| {
            let renaming = running.spawn(|| {
                starting.wait();
                rename(&directory, "Left", "Old", "Old ")
            });
            running.spawn(|| {
                starting.wait();
                // Started a little later each round, by up to half a millisecond, so that the save
                // lands at every point of the rename: started at once, it landed before the patch
                // was taken in 299 rounds of 300, and was renamed.
                let after = std::time::Instant::now();
                let wait = std::time::Duration::from_micros((round % 50) * 10);
                while after.elapsed() < wait {
                    std::hint::spin_loop();
                }
                crate::save_replacing(
                    &theirs,
                    &directory.join("Left").join(format!("Old.{ENDING}")),
                    Some("Old"),
                    None,
                )
                .expect("the save over it");
            });
            renaming.join().expect("the rename's thread")
        });
        let held = held_in(&directory, "Left");
        match outcome {
            Ok(_) if held == vec![(format!("Old.{ENDING}"), 2)] => renamed += 1,
            Err(NotRenamed {
                came_back_as: Some(back),
                ..
            }) if {
                let mut both = vec![
                    (format!("Old.{ENDING}"), 2),
                    (format!("{back}.{ENDING}"), 1),
                ];
                both.sort();
                held == both
            } =>
            {
                came_back += 1;
            }
            Err(NotRenamed {
                why,
                came_back_as: None,
            }) if saved_over_meanwhile(&why) && held == vec![(format!("Old.{ENDING}"), 2)] => {
                kept += 1;
            }
            outcome => wrong.push(format!("round {round}: {outcome:?}, {held:?}")),
        }
    }
    println!(
        "of {rounds} rounds, the rename was refused and named where the sound came back in \
         {came_back}, was refused with the save kept as saved in {kept}, and succeeded in \
         {renamed}"
    );
    assert!(
        wrong.is_empty(),
        "{} of {rounds} rounds did not say where the sound is, among them {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(6)]
    );
    // The refusal must be met at least once, or every round could pass by succeeding while what a
    // refusal says went unchecked.
    assert!(
        came_back > 0,
        "no round met the refusal, so what it says was never read"
    );
}

/// Whether a refused rename of Old says that Old was saved over while it was being renamed: the
/// refusal that keeps the save as saved, and no other.
fn saved_over_meanwhile(why: &Refusal) -> bool {
    matches!(why, Refusal::SavedOver { patch } if patch == "Old")
        && why.to_string()
            == "Old was saved over while it was being renamed, so nothing was renamed"
}

/// Every file in a bank, by name, with its bytes: what a rename cut short has left, hidden or not.
fn everything_in(directory: &Path, bank: &str) -> Vec<(String, Vec<u8>)> {
    files_in(directory, bank)
        .into_iter()
        .map(|file| {
            let bytes = std::fs::read(directory.join(bank).join(&file)).unwrap_or_default();
            (file, bytes)
        })
        .collect()
}

/// A rename cut short, as a killed instrument cuts one, leaves the patch in the bank's list and
/// loses nothing. The patch is written under its new name first and the old file removed last, so
/// a rename of Old to New cut short before the renamed file is in place leaves Old as it was; cut
/// short once it is in place, both are listed, Old byte for byte; cut short once the old file is
/// taken off its name to be compared, New is listed and the old file is beside it under a name
/// ending `.renaming`, byte for byte.
///
/// A rename that changes only the name inside, Old to "Old ", which keeps the file name, replaces
/// the file, and loses nothing at any moment either: cut short between taking the old file and
/// putting the renamed one in its place, both are beside the name, ending `.renaming` and
/// `.writing`, and neither is listed.
#[test]
fn a_rename_cut_short_leaves_the_patch_in_view_and_loses_nothing() {
    let mut wrong = Vec::new();
    for moment in [Moment::Written, Moment::InPlace, Moment::Taken] {
        for to in ["New", "Old "] {
            let directory = sound_directory(&format!("rename-cut-short-{moment:?}-{}", to.len()));
            save_a_sound(&directory, "Left", "Old", 1);
            let was = bytes_of(&directory, "Left", "Old").expect("saved");
            let cut = renaming(&directory, "Left", "Old", to, &mut |now| {
                if now == moment {
                    ControlFlow::Break(Refusal::CutShort.into())
                } else {
                    ControlFlow::Continue(())
                }
            });
            let listed: Vec<String> = banks::stems_in(&directory.join("Left"))
                .into_iter()
                .collect();
            let held = everything_in(&directory, "Left");
            let named = |stem: &str| {
                let file = directory.join("Left").join(format!("{stem}.{ENDING}"));
                crate::load_whole(&file)
                    .ok()
                    .map(|loaded| (loaded.patch.transpose.get(), loaded.name))
            };
            if !held.iter().any(|(_, bytes)| *bytes == was) {
                wrong.push(format!(
                    "{moment:?}, renamed to {to:?}: the patch as it was is nowhere: {:?}",
                    files_in(&directory, "Left")
                ));
            }
            let expected: &[&str] = match (moment, to) {
                (Moment::Written, _) | (Moment::InPlace, "Old ") => &["Old"],
                (Moment::InPlace, _) => &["New", "Old"],
                (Moment::Taken, "New") => &["New"],
                (Moment::Taken, _) => &[],
            };
            if listed != expected {
                wrong.push(format!(
                    "{moment:?}, renamed to {to:?}: listed {listed:?}, not {expected:?}; \
                     the bank holds {:?}; the rename gave {cut:?}",
                    files_in(&directory, "Left")
                ));
            }
            // Old, where it is listed, holds the patch as it was; only a rename of the name inside
            // that is in place holds the renamed patch there, under the name typed.
            if listed.contains(&"Old".to_owned()) {
                let right = if (to, moment) == ("Old ", Moment::InPlace) {
                    named("Old") == Some((1, Some("Old ".into())))
                } else {
                    bytes_of(&directory, "Left", "Old").as_deref() == Some(&was[..])
                };
                if !right {
                    wrong.push(format!(
                        "{moment:?}, renamed to {to:?}: Old is listed but holds {:?}",
                        named("Old")
                    ));
                }
            }
            if listed.contains(&"New".to_owned()) && named("New") != Some((1, Some("New".into()))) {
                wrong.push(format!(
                    "{moment:?}: New is listed but is {:?}",
                    named("New")
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A save landing on a patch's old name at any moment of a rename is kept, as another instrument
/// open on the same patch directory can make happen. At each moment, the other instrument saves
/// over Old.
///
/// Renamed to New: the renamed patch is New, as it was read, and the save is Old, beside it, and
/// the rename succeeds. The old file is removed only where it is still what was read, and here it
/// never is, or the save has landed on a name the rename no longer holds.
///
/// Renamed to "Old ", which keeps the file name: a save landing before the renamed file is put in
/// place is kept under Old, and the rename is refused. Landing once the old file is taken off its
/// name, the save is Old and the patch as read comes back beside it, under the next name, which
/// the refusal names; landing after the renamed file is in place, the save replaces it, as any
/// later save does.
#[test]
fn a_save_over_the_old_name_at_any_moment_of_a_rename_is_kept() {
    let mut wrong = Vec::new();
    for moment in [Moment::Written, Moment::InPlace, Moment::Taken] {
        for to in ["New", "Old "] {
            let directory = sound_directory(&format!("rename-saved-over-{moment:?}-{}", to.len()));
            let theirs = crate::Patch {
                transpose: semitones(2),
                ..save_a_sound(&directory, "Left", "Old", 1)
            };
            let renamed = renaming(&directory, "Left", "Old", to, &mut |now| {
                if now == moment {
                    crate::save_replacing(
                        &theirs,
                        &directory.join("Left").join(format!("Old.{ENDING}")),
                        Some("Old"),
                        None,
                    )
                    .expect("the other instrument's save");
                }
                ControlFlow::Continue(())
            });
            let held = held_in(&directory, "Left");
            let file = |stem: &str, transpose| (format!("{stem}.{ENDING}"), transpose);
            let as_expected = match (to, moment, &renamed) {
                ("New", _, Ok(stem)) => {
                    stem == "New" && held == vec![file("New", 1), file("Old", 2)]
                }
                ("Old ", Moment::Written, Err(NotRenamed { why, came_back_as })) => {
                    saved_over_meanwhile(why)
                        && came_back_as.is_none()
                        && held == vec![file("Old", 2)]
                }
                ("Old ", Moment::Taken, Err(NotRenamed { came_back_as, .. })) => {
                    came_back_as.as_deref() == Some("Old (2)")
                        && held == vec![file("Old (2)", 1), file("Old", 2)]
                }
                ("Old ", Moment::InPlace, Ok(_)) => held == vec![file("Old", 2)],
                _ => false,
            };
            if !as_expected {
                wrong.push(format!(
                    "saved over at {moment:?}, renamed to {to:?}: {renamed:?}, {held:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Renaming a file that is not a patch is refused, and the file stays where it was, byte for byte,
/// with nothing beside it: a patch damaged on disk after it was loaded, then renamed from the
/// screen, is not lost by the attempt.
#[test]
fn renaming_a_file_that_is_not_a_patch_leaves_it_where_it_was() {
    let directory = sound_directory("rename-damaged");
    put(&directory, "Left", "Damaged", b"this is not a patch\n");
    let refused = rename(&directory, "Left", "Damaged", "Mended");
    assert!(refused.is_err(), "it is refused: {refused:?}");
    assert_eq!(
        files_in(&directory, "Left"),
        vec![format!("Damaged.{ENDING}")],
        "it is where it was, with nothing beside it"
    );
    assert_eq!(
        bytes_of(&directory, "Left", "Damaged").as_deref(),
        Some(&b"this is not a patch\n"[..]),
        "byte for byte"
    );
}

/// A rename to the name a patch already has, file and name inside alike, touches nothing: the file
/// is the same inode with the same modification time, not rewritten, so it is never moved off its
/// name. Pressing Rename and confirming the name offered does this.
#[test]
fn renaming_a_sound_to_its_own_name_touches_nothing() {
    use std::os::unix::fs::MetadataExt as _;
    let directory = sound_directory("rename-unchanged");
    save_a_sound(&directory, "Left", "Kept", 3);
    let file = directory.join("Left").join(format!("Kept.{ENDING}"));
    let before = std::fs::metadata(&file).expect("there");
    let bytes = std::fs::read(&file).expect("there");
    assert_eq!(
        rename(&directory, "Left", "Kept", "Kept").ok().as_deref(),
        Some("Kept")
    );
    let after = std::fs::metadata(&file).expect("still there");
    assert_eq!(
        (after.ino(), after.mtime(), after.mtime_nsec()),
        (before.ino(), before.mtime(), before.mtime_nsec()),
        "the same file, not written"
    );
    assert_eq!(std::fs::read(&file).ok(), Some(bytes));
    assert_eq!(files_in(&directory, "Left"), vec![format!("Kept.{ENDING}")]);
}
