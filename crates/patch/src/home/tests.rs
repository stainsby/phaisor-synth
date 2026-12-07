//! Tests for the bank that is always there, `CAP.PATCH.HOME`.

use std::os::unix::fs::PermissionsExt as _;

use phaisor_test_support::permissions::set_mode;

use super::*;
use crate::banks::{self, ENDING, MY_SOUNDS};
use crate::importing::{Existing, Refusal};
use crate::tests::support::{Voice, bank_of, imported};

/// A patch directory of this test's own, emptied first so that a run never depends on the last one.
///
/// HOME's files are read-only; removing them needs only the directory to be writable.
fn sound_directory(named: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("home-{named}"))
}

/// What HOME holds, by file name, with the bytes of each.
fn held(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(directory.join(HOME))
        .expect("HOME can be read")
        .filter_map(Result::ok)
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read(entry.path()).unwrap_or_default(),
            )
        })
        .collect();
    files.sort();
    files
}

/// What HOME should hold: every built-in patch.
fn shipped() -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = built_in()
        .iter()
        .map(|sound| (sound.name.to_owned(), sound.bytes.to_vec()))
        .collect();
    files.sort();
    files
}

/// `ST.PATCH.12` criterion 3: with HOME missing, with a file altered and files added, and with HOME
/// deleted, each time HOME comes back holding exactly the built-in patches, byte for byte,
/// read-only; an intact HOME is left alone.
#[test]
fn home_holds_exactly_the_built_in_sounds_byte_for_byte() {
    let directory = sound_directory("exactly");
    assert_eq!(
        keep(&directory).expect("HOME is written"),
        built_in().len(),
        "a missing HOME is written, every patch of it"
    );
    assert_eq!(held(&directory), shipped());
    assert_eq!(
        keep(&directory).expect("HOME is kept"),
        0,
        "an intact HOME is left alone"
    );

    // Altered: a patch's contents changed.
    let altered = built_in()[0].name;
    let file = directory.join(HOME).join(altered);
    std::fs::remove_file(&file).expect("a read-only file can still be removed");
    std::fs::write(&file, "somebody's edit").expect("it can be written");
    // Added: a patch, a MIDI file and a folder that do not belong.
    std::fs::write(directory.join(HOME).join("stray.phaisor"), "stray").expect("written");
    std::fs::write(directory.join(HOME).join("stray.mid"), "stray").expect("written");
    std::fs::create_dir_all(directory.join(HOME).join("inside")).expect("made");
    assert_eq!(
        keep(&directory).expect("HOME is put right"),
        4,
        "the altered patch rewritten, and the three strays moved"
    );
    assert_eq!(held(&directory), shipped());

    // Deleted altogether.
    std::fs::remove_dir_all(directory.join(HOME)).expect("HOME can be removed");
    keep(&directory).expect("HOME is written again");
    assert_eq!(held(&directory), shipped());

    for name in built_in().iter().map(|sound| sound.name) {
        let marked = std::fs::metadata(directory.join(HOME).join(name))
            .expect("the file is there")
            .permissions();
        assert!(marked.readonly(), "{name} is marked read-only");
    }
}

/// What MY SOUNDS holds, by file name, with the bytes of each; empty where it does not exist.
fn in_my_sounds(directory: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(directory.join(MY_SOUNDS))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read(entry.path()).unwrap_or_default(),
            )
        })
        .collect();
    files.sort();
    files
}

/// A file in MY SOUNDS, by name, with its bytes.
fn mine(name: &str, bytes: &str) -> (String, Vec<u8>) {
    (name.to_owned(), bytes.as_bytes().to_vec())
}

/// Replaces a file in HOME as a person editing it by hand would: removes it and writes their own.
fn edit_by_hand(directory: &Path, name: &str, edit: &str) {
    let file = directory.join(HOME).join(name);
    std::fs::remove_file(&file).expect("a read-only file can still be removed");
    std::fs::write(&file, edit).expect("it can be written");
}

/// `ST.PATCH.12` criterion 3: a patch put into HOME by hand moves into MY SOUNDS unchanged,
/// numbered where MY SOUNDS already has its name, as a loose patch is, and HOME is as shipped. MY
/// SOUNDS is created where it does not exist. Nothing is asked, so nothing here answers.
#[test]
fn a_patch_put_into_home_by_hand_moves_into_my_sounds() {
    let directory = sound_directory("put-in-by-hand");
    keep(&directory).expect("HOME is written");
    std::fs::write(directory.join(HOME).join("Mine.phaisor"), "mine").expect("written");
    keep(&directory).expect("HOME is kept");
    assert_eq!(held(&directory), shipped(), "HOME is as shipped");
    assert_eq!(
        in_my_sounds(&directory),
        vec![mine("Mine.phaisor", "mine")],
        "the patch is in MY SOUNDS, made for it"
    );

    std::fs::write(directory.join(HOME).join("Mine.phaisor"), "mine again").expect("written");
    keep(&directory).expect("HOME is kept");
    assert_eq!(held(&directory), shipped());
    assert_eq!(
        in_my_sounds(&directory),
        vec![
            mine("Mine (2).phaisor", "mine again"),
            mine("Mine.phaisor", "mine"),
        ],
        "a name MY SOUNDS already has gains a number, and the one there stays"
    );
}

/// `ST.PATCH.12` criterion 3: a HOME file edited by hand is moved into MY SOUNDS before HOME is
/// restored, under its own name, numbered where MY SOUNDS already has it. An edit that left the
/// file read-only is kept too, since a text editor told to write a read-only file can leave it so.
#[test]
fn a_home_file_edited_by_hand_is_copied_into_my_sounds_before_home_is_put_back() {
    let directory = sound_directory("edited-by-hand");
    keep(&directory).expect("HOME is written");
    let sound = built_in()[0].name;
    edit_by_hand(&directory, sound, "first edit");
    keep(&directory).expect("HOME is put back");
    assert_eq!(held(&directory), shipped(), "HOME is as shipped");
    assert_eq!(in_my_sounds(&directory), vec![mine(sound, "first edit")]);

    // Edited again, in place, and left read-only.
    let file = directory.join(HOME).join(sound);
    let mut permissions = std::fs::metadata(&file).expect("there").permissions();
    #[expect(
        clippy::permissions_set_readonly_false,
        reason = "the test is the person's text editor, making the file writable to save into it"
    )]
    permissions.set_readonly(false);
    std::fs::set_permissions(&file, permissions.clone()).expect("made writable");
    std::fs::write(&file, "second edit").expect("written in place");
    permissions.set_readonly(true);
    std::fs::set_permissions(&file, permissions).expect("made read-only again");
    keep(&directory).expect("HOME is put back");
    assert_eq!(held(&directory), shipped());
    let numbered = format!(
        "{} (2).{ENDING}",
        sound.trim_end_matches(&format!(".{ENDING}"))
    );
    assert_eq!(
        in_my_sounds(&directory),
        vec![mine(&numbered, "second edit"), mine(sound, "first edit")],
        "a name MY SOUNDS already has gains a number"
    );
}

/// A file moved into MY SOUNDS from HOME can be written by its owner, so a player can edit it in a
/// text editor: there it is the player's. A HOME file edited by hand and left read-only, as HOME's
/// own are, and a patch put into HOME with no permissions at all, each arrive readable and writable
/// by their owner, with their contents unchanged.
#[test]
fn a_file_moved_into_my_sounds_from_home_can_be_written() {
    let directory = sound_directory("writable");
    keep(&directory).expect("HOME is written");
    let sound = built_in()[0].name;
    edit_by_hand(&directory, sound, "an edit");
    set_mode(&directory.join(HOME).join(sound), 0o444);
    let mine = directory.join(HOME).join("Mine.phaisor");
    std::fs::write(&mine, "mine").expect("written");
    set_mode(&mine, 0o000);
    keep(&directory).expect("HOME is put back");
    for (name, contents) in [(sound, "an edit"), ("Mine.phaisor", "mine")] {
        let arrived = directory.join(MY_SOUNDS).join(name);
        let mode = std::fs::metadata(&arrived)
            .expect("it is in MY SOUNDS")
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o600,
            0o600,
            "{name} arrives readable and writable by its owner, not {mode:o}"
        );
        assert_eq!(
            std::fs::read_to_string(&arrived).expect("readable"),
            contents
        );
    }
}

/// A HOME file left short by a write cut off part-way, by a killed start or a power cut, is HOME's
/// own and is written again, not moved into MY SOUNDS as a person's: empty, and holding the first
/// half of its bytes, each writable and each marked read-only, since a power cut can keep the mark
/// and lose the data. A file holding all of HOME's bytes and more is not the start of HOME's own,
/// and moves into MY SOUNDS as any other edit does.
#[test]
fn a_home_file_left_short_by_an_interrupted_write_is_written_again_and_not_kept_as_a_persons() {
    let directory = sound_directory("left-short");
    keep(&directory).expect("HOME is written");
    let sound = built_in()[0];
    let file = directory.join(HOME).join(sound.name);
    let half = &sound.bytes[..sound.bytes.len() / 2];
    let leave = |bytes: &[u8], mode: u32| {
        std::fs::remove_file(&file).expect("a read-only file can still be removed");
        std::fs::write(&file, bytes).expect("written");
        set_mode(&file, mode);
    };
    for (left, mode) in [
        (&[][..], 0o644),
        (half, 0o644),
        (&[][..], 0o444),
        (half, 0o444),
    ] {
        leave(left, mode);
        let case = format!(
            "{} bytes of {}, mode {mode:o}",
            left.len(),
            sound.bytes.len()
        );
        assert_eq!(
            keep(&directory).expect("HOME is put right"),
            1,
            "{case}: the file is written again"
        );
        assert_eq!(held(&directory), shipped(), "{case}: HOME is as shipped");
        assert_eq!(
            in_my_sounds(&directory),
            Vec::new(),
            "{case}: nothing of HOME's own is in MY SOUNDS"
        );
    }

    let more = [sound.bytes, b"\n# and a line of the person's own\n"].concat();
    leave(&more, 0o644);
    keep(&directory).expect("HOME is put right");
    assert_eq!(held(&directory), shipped(), "HOME is as shipped");
    assert_eq!(
        in_my_sounds(&directory),
        vec![(sound.name.to_owned(), more)],
        "HOME's bytes and more are a person's edit, kept in MY SOUNDS"
    );
}

/// A symbolic link in HOME under the name of one of HOME's own files is not HOME's file, even where
/// what it points to holds HOME's bytes: it arrives in MY SOUNDS as a link, as any link put into
/// HOME does, HOME's own file is written in its place, and what it points to is not touched, its
/// mode included.
#[test]
fn a_link_under_a_home_files_name_moves_into_my_sounds_and_its_target_is_untouched() {
    let directory = sound_directory("link-under-home-name");
    keep(&directory).expect("HOME is written");
    let sound = built_in()[0];
    let elsewhere = directory.join("a person's copy");
    std::fs::write(&elsewhere, sound.bytes).expect("written");
    set_mode(&elsewhere, 0o644);
    let file = directory.join(HOME).join(sound.name);
    std::fs::remove_file(&file).expect("a read-only file can still be removed");
    std::os::unix::fs::symlink(&elsewhere, &file).expect("linked");

    keep(&directory).expect("HOME is put right");

    assert!(
        std::fs::symlink_metadata(&file).is_ok_and(|there| there.is_file()),
        "HOME's own file is a file again, not the link"
    );
    assert_eq!(held(&directory), shipped(), "HOME is as shipped");
    let arrived = directory.join(MY_SOUNDS).join(sound.name);
    assert!(
        std::fs::symlink_metadata(&arrived).is_ok_and(|there| there.file_type().is_symlink()),
        "the link arrives in MY SOUNDS as a link"
    );
    assert_eq!(std::fs::read_link(&arrived).ok(), Some(elsewhere.clone()));
    let mode = std::fs::metadata(&elsewhere)
        .expect("what the link points to is still there")
        .permissions()
        .mode();
    assert_eq!(
        mode & 0o777,
        0o644,
        "what the link points to is not marked read-only, and is mode {mode:o}"
    );
}

/// A folder and a symbolic link put into HOME arrive in MY SOUNDS as they were, each numbered where
/// MY SOUNDS already has its name: the folder with what it holds, and the link as a link to the
/// same target, which is not touched. What MY SOUNDS held first is untouched.
#[test]
fn a_folder_and_a_link_put_into_home_arrive_in_my_sounds_as_they_were() {
    let directory = sound_directory("folder-and-link");
    keep(&directory).expect("HOME is written");
    let home = directory.join(HOME);
    std::fs::create_dir(home.join("My folder")).expect("made");
    std::fs::write(home.join("My folder").join("In.phaisor"), "inside").expect("written");
    let elsewhere = directory.join("a person's file");
    std::fs::write(&elsewhere, "the person's").expect("written");
    std::os::unix::fs::symlink(&elsewhere, home.join("Link.phaisor")).expect("linked");
    let mine = directory.join(MY_SOUNDS);
    std::fs::create_dir(&mine).expect("made");
    std::fs::create_dir(mine.join("My folder")).expect("an empty folder there first");
    std::fs::write(mine.join("Link.phaisor"), "there first").expect("written");
    keep(&directory).expect("HOME is put back");
    assert_eq!(held(&directory), shipped(), "HOME is as shipped");
    assert_eq!(
        std::fs::read_to_string(mine.join("My folder (2)").join("In.phaisor"))
            .ok()
            .as_deref(),
        Some("inside"),
        "the folder arrives with what it holds"
    );
    assert_eq!(
        std::fs::read_dir(mine.join("My folder"))
            .expect("still a folder")
            .count(),
        0,
        "the empty folder there first is untouched"
    );
    let link = mine.join("Link (2).phaisor");
    assert!(
        std::fs::symlink_metadata(&link).is_ok_and(|there| there.file_type().is_symlink()),
        "the link arrives as a link"
    );
    assert_eq!(std::fs::read_link(&link).ok(), Some(elsewhere.clone()));
    assert_eq!(
        std::fs::read_to_string(&elsewhere).ok().as_deref(),
        Some("the person's")
    );
    assert_eq!(
        std::fs::read_to_string(mine.join("Link.phaisor"))
            .ok()
            .as_deref(),
        Some("there first")
    );
}

/// HOME kept by eight threads at once, twenty times, ends as shipped and copies none of HOME's own
/// files into MY SOUNDS. Two instruments open on one patch directory, or two bank lists read
/// together, each keep HOME; without one waiting for the other, one reads a file the other is
/// part-way through writing, takes it for a person's edit, and copies it into MY SOUNDS.
#[test]
fn keeping_home_from_several_places_at_once_copies_nothing_of_its_own() {
    let directory = sound_directory("at-once");
    for round in 0..20 {
        if directory.join(HOME).exists() {
            std::fs::remove_dir_all(directory.join(HOME)).expect("HOME can be removed");
        }
        let starting = std::sync::Barrier::new(8);
        std::thread::scope(|running| {
            for _ in 0..8 {
                running.spawn(|| {
                    starting.wait();
                    keep(&directory).expect("HOME is kept");
                });
            }
        });
        assert_eq!(
            held(&directory),
            shipped(),
            "round {round}: HOME is as shipped"
        );
        assert_eq!(
            in_my_sounds(&directory),
            Vec::new(),
            "round {round}: nothing of HOME's own is in MY SOUNDS"
        );
    }
}

/// A patch moved into MY SOUNDS never replaces one arriving under the same name at the same moment.
/// Each round a patch called Mine is put into HOME by hand and another left loose in the patch
/// directory, each with contents of its own, and HOME is kept while the loose patches are gathered,
/// on two threads started together: two instruments opening on one patch directory do this, and
/// the lock HOME is kept under does not cover gathering. Every patch written is in MY SOUNDS
/// afterwards, once each, HOME is as shipped, and nothing is left loose. A move made as a rename,
/// which replaces whatever is at the destination, lost 390 of 800 (measured on 2026-11-14).
#[test]
fn keeping_home_while_loose_patches_are_gathered_loses_nothing() {
    let directory = sound_directory("keep-and-gather");
    keep(&directory).expect("HOME is written");
    let rounds = 200;
    for round in 0..rounds {
        std::fs::write(
            directory.join(HOME).join("Mine.phaisor"),
            format!("home {round}"),
        )
        .expect("written");
        std::fs::write(directory.join("Mine.phaisor"), format!("loose {round}")).expect("written");
        let starting = std::sync::Barrier::new(2);
        std::thread::scope(|running| {
            running.spawn(|| {
                starting.wait();
                keep(&directory).expect("HOME is kept");
            });
            running.spawn(|| {
                starting.wait();
                banks::gather_loose(&directory).expect("the loose patch is gathered");
            });
        });
    }
    let mut arrived: Vec<String> = in_my_sounds(&directory)
        .into_iter()
        .map(|(_, bytes)| String::from_utf8_lossy(&bytes).into_owned())
        .collect();
    arrived.sort();
    let mut written: Vec<String> = (0..rounds)
        .flat_map(|round| [format!("home {round}"), format!("loose {round}")])
        .collect();
    written.sort();
    let lost: Vec<&String> = written
        .iter()
        .filter(|patch| !arrived.contains(patch))
        .collect();
    assert!(
        lost.is_empty(),
        "{} of {} patches lost, among them {:?}",
        lost.len(),
        written.len(),
        &lost[..lost.len().min(6)]
    );
    assert_eq!(arrived, written, "every patch is in MY SOUNDS once");
    assert_eq!(held(&directory), shipped(), "HOME is as shipped");
    assert!(
        !directory.join("Mine.phaisor").exists(),
        "nothing is left loose"
    );
}

/// A file's fingerprint: the 64-bit FNV-1a hash of its bytes.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// `ST.PATCH.12` criteria 1 and 4: HOME holds its presets, the ones the story names and no others,
/// each built from its own file in `crates/patch/home/` byte for byte, and that folder holds
/// nothing else. Each is the preset's file as given, byte for byte, by the fingerprint taken when
/// the program last wrote it, with every value unchanged; a preset changed later is copied in again
/// with its fingerprint here, so no preset can change without this test failing.
#[test]
fn home_holds_its_presets_as_given() {
    let as_given: [(&str, u64); 14] = [
        ("Bass.phaisor", 0x4a73_093c_a350_5ebd),
        ("Distorted Piano.phaisor", 0x95c9_e424_31a3_a6ff),
        ("Electric Piano.phaisor", 0x553e_142d_1601_8290),
        ("Flute.phaisor", 0xbf8c_5e0d_7dd8_4099),
        ("Horn.phaisor", 0xeec0_a683_40fb_e350),
        ("Koto.phaisor", 0x1cf5_17cc_33fe_f7e1),
        ("Marimba.phaisor", 0xf557_95eb_fc83_4cb8),
        ("Organ.phaisor", 0x0ab0_164e_2df1_3c82),
        ("Piano.phaisor", 0x6085_a419_bfd1_c3a7),
        ("Pipe Organ.phaisor", 0xdb5a_1384_6062_baa4),
        ("Strings.phaisor", 0x841b_088f_68dd_acf0),
        ("Syn Clav.phaisor", 0xdaca_7c5e_ac75_375a),
        ("Tubular Bells.phaisor", 0x095a_3d3b_33eb_e7ab),
        ("Warm Lead.phaisor", 0x8f00_ed9b_0c4f_2553),
    ];
    let names: Vec<&str> = built_in().iter().map(|sound| sound.name).collect();
    assert_eq!(
        names,
        as_given.map(|(name, _)| name),
        "HOME holds its presets and no others"
    );
    for (sound, (name, given)) in built_in().iter().zip(as_given) {
        assert_eq!(
            fingerprint(sound.bytes),
            given,
            "{name} is not its file as given"
        );
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("home");
    let mut in_the_folder: Vec<String> = std::fs::read_dir(&folder)
        .expect("the folder HOME is built from")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    in_the_folder.sort();
    assert_eq!(
        in_the_folder, names,
        "the folder holds exactly the sounds built in"
    );
    for sound in built_in() {
        assert!(
            std::fs::read(folder.join(sound.name)).expect("readable") == sound.bytes,
            "{} is not its file, byte for byte",
            sound.name
        );
    }
}

/// Every HOME file is a patch the instrument opens, carrying its own file stem as its name, and
/// reads and writes back byte for byte: loaded with its waveform dial positions and saved again by
/// the program's own writer, it is the same file. A patch copied out of HOME and saved unchanged is
/// therefore the patch that shipped.
#[test]
fn every_home_file_reads_and_writes_back_byte_for_byte() {
    let directory = sound_directory("round-trip");
    for sound in built_in() {
        let place = directory.join(sound.name);
        std::fs::write(&place, sound.bytes).expect("written");
        let loaded = crate::load_whole(&place).expect("a sound the instrument opens");
        let stem = sound.name.trim_end_matches(&format!(".{ENDING}"));
        assert_eq!(
            loaded.name.as_deref(),
            Some(stem),
            "{} names itself",
            sound.name
        );
        assert!(loaded.patch.present.iter().any(|here| *here));
        let handles = loaded.handles.expect("the dials are in the file");
        let again = directory.join(format!("again.{ENDING}"));
        crate::save_replacing(
            &loaded.patch,
            &again,
            loaded.name.as_deref(),
            Some(&handles),
        )
        .expect("saved");
        assert!(
            std::fs::read(&again).expect("read back") == sound.bytes,
            "{} does not write back byte for byte",
            sound.name
        );
    }
}

/// `ST.PATCH.12` criterion 2: no write through this component reaches HOME other than this
/// capability's own. Saving over a HOME patch and beside one, importing into HOME, moving into and
/// out of it, copying into it, removing from it, and renaming or deleting the HOME bank are each
/// refused, and HOME is byte for byte as shipped afterwards. Renaming a patch inside HOME is not
/// exercised here.
#[test]
fn no_write_through_this_component_reaches_home() {
    let directory = sound_directory("refused");
    banks::prepare(&directory).expect("the sound directory can be prepared");
    let home = directory.join(HOME);
    let starting = built_in()[0].name;
    let stem = starting.trim_end_matches(&format!(".{ENDING}")).to_owned();
    let sound = crate::load(&home.join(starting)).expect("the starting sound loads");

    // Saving, over a patch in it and beside one.
    let over = crate::save(&sound, &home.join(starting), Some("over"), None);
    assert!(over.is_err_and(|fault| fault.to_string().contains("HOME is read-only")));
    assert!(crate::save(&sound, &home.join("new.phaisor"), None, None).is_err());

    // Importing: the whole bank is refused before anything is read or written.
    let refused = imported(
        &bank_of(&[Voice::named("INTO HOME").packed()]),
        &home,
        None,
        Existing::Kept,
    )
    .expect_err("an import into HOME is refused");
    assert!(
        matches!(refused.as_slice(), [(into, Refusal::Home)] if *into == home),
        "refused as HOME: {refused:?}"
    );

    // Moving into and out of, removing, and copying into.
    banks::create(&directory, MY_SOUNDS).expect("a bank of the person's own");
    std::fs::write(directory.join(MY_SOUNDS).join("mine.phaisor"), "mine").expect("written");
    let mine = vec!["mine".to_owned()];
    let theirs = vec![stem];
    assert!(
        crate::arranging::move_to(&directory, &mine, MY_SOUNDS, HOME)
            .refused
            .is_some()
    );
    assert!(
        crate::arranging::copy(&directory, &mine, MY_SOUNDS, HOME)
            .refused
            .is_some()
    );
    assert!(
        crate::arranging::move_to(&directory, &theirs, HOME, MY_SOUNDS)
            .refused
            .is_some()
    );
    assert!(
        crate::arranging::remove(&directory, &theirs, HOME)
            .refused
            .is_some()
    );

    // Renaming and deleting the HOME bank.
    assert!(banks::rename(&directory, HOME, "Other").is_err());
    assert!(banks::delete(&directory, HOME, built_in().len()).is_err());

    assert_eq!(held(&directory), shipped(), "HOME is exactly as shipped");
}

/// A patch directory that cannot be written is reported with the reason, and nothing panics.
#[test]
fn a_sound_directory_that_cannot_be_written_is_reported() {
    let directory = sound_directory("cannot");
    let in_the_way = directory.join("a file, not a directory");
    std::fs::write(&in_the_way, "in the way").expect("written");
    let refused = keep(&in_the_way).expect_err("a file cannot hold HOME");
    assert!(
        matches!(refused, Error::NotKept { .. }),
        "refused as HOME not kept: {refused:?}"
    );
    assert!(
        refused.to_string().starts_with("HOME could not be"),
        "{refused}"
    );
}
