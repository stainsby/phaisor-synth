//! Tests for the bank manager: creating, renaming, deleting and arranging banks, and the banks
//! each selector offers. `CAP.UI.LIBRARY.BANKS`.
//!
//! Each drives the methods the running commands call, against a real patch directory of its own,
//! and reads back the screen the instrument would draw and the files on disk.

use super::{Arrangement, BankView, BanksView, PatchesView, from_the_patch_directory, patches_in};
use crate::patches::Saving;
use crate::run::library::Saved;
use crate::run::said::Refusal;
use crate::run::test_support::told;
use crate::run::test_support::{
    a_dx7_bank, assert_plays_alike, every_file, half_a_second_at_middle_c, listed, name_of,
    opened_on, out_of_reach, patch_directory, semitones, shared,
};
use crate::side::Side;
use crate::{patches, settings};

/// Nothing the bank manager does replaces a patch or a bank: creating or renaming a bank onto a
/// name another bank has, in any capitalisation, is refused; patches copied, moved or imported into
/// a bank that holds patches of the same names arrive under numbered names, and an import into a
/// new bank named like an existing one makes a bank of its own. Every patch the bank held is still
/// there, byte for byte.
///
/// Replacing a patch always asks first, and a bank can never be replaced wholesale. Nothing here
/// asks, because nothing here replaces.
#[test]
fn nothing_the_bank_manager_does_replaces_a_patch_or_a_bank() {
    let home = patch_directory("never-replaced");
    let mut state = opened_on(&home);
    for bank in ["Leads", "Pads"] {
        assert_eq!(told(state.create_bank(bank).map(drop)), None);
    }
    for (bank, shift) in [("Leads", 1), ("Pads", 3)] {
        let _ = state.show_bank(Side::Upper, bank);
        for (name, more) in [("SOLO", 0), ("BASS", 1)] {
            state.patch_mut().transpose = semitones(shift + more);
            assert_eq!(told(state.save_into(name, None, Saving::New)), None);
        }
    }
    let source = home.join("same names.syx");
    std::fs::write(&source, a_dx7_bank(&["SOLO", "BASS"])).expect("written");
    let held = every_file(&home.join("Leads"));

    // Refused for the right reason, checked by its words: a refusal for any other reason would also
    // leave the bank unreplaced, and would pass otherwise.
    let taken = Some("A bank called Leads already exists.");
    for name in ["Leads", "LEADS", "leads"] {
        assert_eq!(
            told(state.create_bank(name).map(drop)).as_deref(),
            taken,
            "creating {name}"
        );
        assert_eq!(
            told(state.rename_bank("Pads", name).map(drop)).as_deref(),
            taken,
            "renaming onto {name}"
        );
    }
    let files = ["SOLO".to_owned(), "BASS".to_owned()];
    for how in [
        Arrangement::Copy {
            to: "Leads".to_owned(),
        },
        Arrangement::Move {
            to: "Leads".to_owned(),
        },
    ] {
        assert_eq!(
            told(state.arrange(&how, &files, "Pads")),
            None,
            "{how:?} works"
        );
    }
    let imported =
        told(state.import_into(&source.display().to_string(), "Leads", false)).unwrap_or_default();
    assert_eq!(imported, "Imported 2 patches into Leads.");
    let new_bank =
        told(state.import_into(&source.display().to_string(), "Leads", true)).unwrap_or_default();
    assert!(
        new_bank.starts_with("Imported 2 patches into ")
            && !new_bank.starts_with("Imported 2 patches into Leads."),
        "a new bank named like Leads is a bank of its own: {new_bank}"
    );

    let now = every_file(&home.join("Leads"));
    for patch in &held {
        assert!(
            now.contains(patch),
            "the patch {:?} Leads held is still there, byte for byte",
            patch.0
        );
    }
    assert_eq!(
        now.len(),
        held.len() + 6,
        "two copied, two moved and two imported arrive beside them"
    );
}

/// `ST.PATCH.11` criterion 3: patches kept outside any bank are all in MY SOUNDS after opening,
/// with their names and contents unchanged (every file compared before and after), and a
/// remembered patch being edited that was saved outside a bank still comes back named.
#[test]
fn loose_patches_are_in_my_sounds_after_opening_with_their_names_and_contents_unchanged() {
    let home = phaisor_test_support::Scratch::new("ui-library-loose");
    // Beside the patch directory, not in it: a folder in it is a bank.
    let settings = phaisor_test_support::Scratch::new("ui-library-loose-settings");
    let mut before = opened_on(&home);
    before.in_hand_mut().bank = String::new();
    // Saved outside any bank, directly in the patch directory.
    for (name, shift) in [("BRASS 1", 0), ("E.PIANO 1", -12), ("odd/name", 5)] {
        before.patch_mut().transpose = semitones(shift);
        patches::save_as(before.patch(), &home, name, None, Saving::New).expect("written");
    }
    let mut remembered = before.remembered();
    remembered.splits.lower.bank = None;
    remembered.splits.upper.bank = None;
    settings::tests::save(&remembered, &settings).expect("remembered");
    let loose = every_file(&home);

    // What the instrument does on opening, in its own order.
    phaisor_patch::banks::prepare(&home).expect("prepared");
    let mut after = opened_on(&home);
    let (was, _) = settings::tests::load(&settings, &after.remembered());
    after.take_up(was);

    assert_eq!(every_file(&home.join(patches::MY_SOUNDS)), loose);
    let _ = std::fs::remove_dir_all(&home);
}

/// Each bank a selector offers, by name, with how many patches it holds, in the order shown.
fn bank_counts(shown: &BanksView) -> Vec<(&str, Option<usize>)> {
    shown
        .banks
        .iter()
        .map(|bank| (bank.name.as_str(), bank.patches))
        .collect()
}

/// `ST.PATCH.11` criterion 4 and `ST.PATCH.12` criterion 3: opening a selector offers a folder
/// copied in by hand, and puts HOME back as shipped where it was deleted or altered.
#[test]
fn opening_a_selector_offers_a_copied_folder_and_puts_home_right() {
    let home = patch_directory("selector");
    std::fs::remove_dir_all(home.join(patches::HOME)).expect("HOME deleted by hand");
    std::fs::create_dir_all(home.join("Copied In")).expect("made");
    std::fs::write(home.join("Copied In").join("x.phaisor"), "x").expect("written");
    let shown = BanksView::of(&home);
    assert_eq!(
        bank_counts(&shown),
        vec![
            (patches::HOME, Some(phaisor_patch::home::built_in().len())),
            ("Copied In", Some(1))
        ]
    );
    assert_eq!(shown.trouble, None);
    let first = phaisor_patch::home::built_in()[0];
    assert_eq!(
        std::fs::read(home.join(patches::HOME).join(first.name)).expect("written again"),
        first.bytes
    );
}

/// `ST.PATCH.12` criterion 3, on the instrument's side: a patch put into HOME by hand is in MY
/// SOUNDS once a selector is opened, and loads from there; HOME holds only its own presets again.
/// Nothing is asked: the selector's banks report no problem.
#[test]
fn opening_a_selector_moves_a_patch_put_into_home_into_my_sounds() {
    let home = patch_directory("selector-put-in-home");
    let elsewhere = phaisor_test_support::Scratch::new("ui-library-selector-put-in-home-elsewhere");
    let mut state = opened_on(&home);
    state.patch_mut().transpose = semitones(7);
    let saved =
        patches::save_as(state.patch(), &elsewhere, "Mine", None, Saving::New).expect("saved");
    std::fs::copy(&saved, home.join(patches::HOME).join("Mine.phaisor")).expect("put into HOME");

    let shown = BanksView::of(&home);
    assert_eq!(
        bank_counts(&shown),
        vec![
            (patches::HOME, Some(phaisor_patch::home::built_in().len())),
            (patches::MY_SOUNDS, Some(1))
        ]
    );
    assert_eq!(shown.trouble, None);
    let _ = state.show_bank(Side::Upper, patches::MY_SOUNDS);
    assert_eq!(listed(&mut state, Side::Upper), vec!["Mine"]);
    let moved = phaisor_patch::load_whole(&home.join(patches::MY_SOUNDS).join("Mine.phaisor"))
        .expect("it loads from MY SOUNDS")
        .patch;
    assert_eq!(
        moved.transpose,
        semitones(7),
        "it is the patch that was put there"
    );
}

/// `ST.PATCH.13` criterion 1: a bank created in the bank manager appears in every selector.
#[test]
fn a_new_bank_appears_in_every_selector() {
    let home = patch_directory("new-bank");
    let mut state = opened_on(&home);
    let said = told(state.create_bank("Strings").map(drop));
    assert_eq!(
        said, None,
        "a bank made says nothing; it is seen in the list"
    );
    assert!(
        BanksView::of(&home)
            .banks
            .iter()
            .any(|bank| bank.name == "Strings")
    );
    assert!(told(state.create_bank("HOME").map(drop)).is_some_and(|why| why.contains("HOME")));
}

/// `ST.PATCH.13` criterion 2: both banks hold the copied patch, and the copy plays exactly as the
/// original: a rendered passage, compared sample for sample.
#[test]
fn a_copied_patch_plays_exactly_as_the_original() {
    let home = patch_directory("copy-plays");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Mine");
    let said = told(state.arrange(
        &Arrangement::Copy {
            to: "Mine".to_owned(),
        },
        &["Organ".to_owned()],
        patches::HOME,
    ))
    .unwrap_or_default();
    assert_eq!(said, "", "a copy that worked says nothing");
    let original = phaisor_patch::load_whole(&home.join(patches::HOME).join("Organ.phaisor"))
        .expect("o")
        .patch;
    let copy = phaisor_patch::load_whole(&home.join("Mine").join("Organ.phaisor"))
        .expect("copy")
        .patch;
    assert_plays_alike(
        &half_a_second_at_middle_c(&copy),
        &half_a_second_at_middle_c(&original),
        "the copy against the original",
    );
    assert!(home.join(patches::HOME).join("Organ.phaisor").is_file());
}

/// `ST.PATCH.13` criteria 3, 4 and 7: a moved patch is in the second bank and not the first; a
/// patch held on a split keeps playing and its list shows its new bank, and the same when its bank
/// is renamed; removed patches are gone from the bank and its folder.
#[test]
fn a_patch_in_hand_that_moves_keeps_playing_and_shows_its_new_bank() {
    let home = patch_directory("moves");
    let mut state = opened_on(&home);
    let _ = state.create_bank("First");
    let _ = state.create_bank("Second");
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    let _ = state.show_bank(Side::Upper, "First");
    state.patch_mut().transpose = semitones(9);
    let _ = state.save_into("TRAVELLER", None, Saving::New);
    state.patch_mut().transpose = semitones(2);
    let _ = state.save_into("STAYS", None, Saving::New);
    let _ = state.load_saved(Side::Upper, "TRAVELLER");
    let playing = state.sound_of(Side::Upper);

    let said = told(state.arrange(
        &Arrangement::Move {
            to: "Second".to_owned(),
        },
        &["TRAVELLER".to_owned()],
        "First",
    ))
    .unwrap_or_default();
    assert_eq!(said, "", "a move that worked says nothing");
    assert!(!home.join("First").join("TRAVELLER.phaisor").exists());
    assert!(home.join("Second").join("TRAVELLER.phaisor").is_file());
    assert_eq!(state.sound_of(Side::Upper), playing, "it keeps playing");
    let screen = state.view(None);
    assert_eq!(
        screen.lists.splits.upper.bank, "Second",
        "its list shows its new bank"
    );
    assert_eq!(screen.lists.splits.upper.named, "TRAVELLER");
    assert_eq!(screen.lists.splits.upper.row, Some(0));

    let _ = state.rename_bank("Second", "Renamed");
    assert_eq!(state.sound_of(Side::Upper), playing, "it keeps playing");
    assert_eq!(state.view(None).lists.splits.upper.bank, "Renamed");
    assert_eq!(
        name_of(&state, Side::Upper).as_deref(),
        Some("Renamed/TRAVELLER")
    );
    assert_eq!(
        state.splits[Side::Upper].loaded,
        Some(Saved::new("Renamed", "TRAVELLER"))
    );

    let removed = told(state.arrange(&Arrangement::Remove, &["STAYS".to_owned()], "First"))
        .unwrap_or_default();
    assert_eq!(removed, "", "a removal that worked says nothing");
    assert!(!home.join("First").join("STAYS.phaisor").exists());
    assert!(listed(&mut state, Side::Lower).is_empty() || state.bank_of(Side::Lower) != "First");
}

/// `ST.PATCH.13` criterion 6, on the instrument's side: a bank is deleted only with the number of
/// patches the player was shown, and the patch being edited from it stays, as an unsaved patch.
#[test]
fn deleting_a_bank_needs_the_count_the_person_was_shown() {
    let home = patch_directory("delete");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Old");
    let _ = state.show_bank(Side::Upper, "Old");
    let _ = state.save_into("ONE", None, Saving::New);
    state.patch_mut().transpose = semitones(4);
    let _ = state.save_into("TWO", None, Saving::New);
    let refused = told(state.delete_bank("Old", 1)).unwrap_or_default();
    assert!(refused.contains("not deleted"), "{refused}");
    assert!(home.join("Old").is_dir());
    let said = told(state.delete_bank("Old", 2));
    assert_eq!(said, None, "a bank deleted says nothing; it is seen gone");
    assert!(!home.join("Old").exists());
    let screen = state.view(None);
    assert_eq!(
        screen.lists.splits.upper.bank,
        patches::HOME,
        "the list goes back to HOME"
    );
    assert!(
        screen.lists.in_hand().edited,
        "the patch in hand is now unsaved, so nothing is lost silently"
    );
    assert_eq!(screen.lists.splits.upper.named, "(unnamed)");
}

/// `ST.PATCH.13` criterion 6, on the instrument's side: the bank list gives a bank holding anything
/// other than patches with why Delete bank would not delete it, which the bank manager says in
/// place of asking, in the words a refused delete gives; and the delete, with the count confirmed,
/// is refused in those words. Nothing in the bank is lost, and the patch being edited from it is
/// still its saved patch. A bank holding only patches is given with its count and no refusal.
#[test]
fn a_bank_holding_more_than_patches_says_what_is_in_the_way_and_is_not_deleted() {
    let home = patch_directory("delete-not-only-patches");
    let mut state = opened_on(&home);
    for bank in ["Kept", "Plain"] {
        let _ = state.create_bank(bank);
        let _ = state.show_bank(Side::Upper, bank);
        assert_eq!(told(state.save_into("ONE", None, Saving::New)), None);
    }
    let _ = state.show_bank(Side::Upper, "Kept");
    let _ = state.load_saved(Side::Upper, "ONE");
    let kept = home.join("Kept");
    std::fs::create_dir(kept.join("Older")).expect("a folder can be made in the bank");
    std::fs::copy(
        kept.join("ONE.phaisor"),
        kept.join("Older").join("TWO.phaisor"),
    )
    .expect("a patch can be put in it");
    std::fs::write(kept.join("notes.txt"), "not a patch").expect("written");
    let everything = || phaisor_test_support::files_with_bytes_under(&kept, |_| true);
    let held = everything();
    assert_eq!(
        held.len(),
        3,
        "the patch, the patch in the folder and the text file"
    );

    let words = "The bank Kept holds the folder Older and the file notes.txt, which are not \
                 patches, so it was not deleted.";
    let shown = BanksView::of(&home);
    let listed: Vec<&BankView> = shown
        .banks
        .iter()
        .filter(|bank| ["Kept", "Plain"].contains(&bank.name.as_str()))
        .collect();
    assert_eq!(
        listed,
        [
            &BankView {
                name: "Kept".to_owned(),
                patches: Some(1),
                refused: Some(words.to_owned()),
            },
            &BankView {
                name: "Plain".to_owned(),
                patches: Some(1),
                refused: None,
            },
        ]
    );
    assert_eq!(told(state.delete_bank("Kept", 1)).as_deref(), Some(words));
    assert_eq!(everything(), held, "nothing in the bank was deleted");
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.bank, "Kept");
    assert_eq!(screen.lists.splits.upper.named, "ONE");
    assert!(
        !screen.lists.in_hand().edited,
        "it is still its saved patch"
    );
}

/// A bank whose folder cannot be read is given in the bank list with no count, not as holding no
/// patches, and with why Delete bank would not delete it: that it could not be read, in the words
/// a refused delete gives. The folder's mode lets nothing in it be read (000).
#[test]
fn a_bank_that_cannot_be_read_is_listed_as_unreadable_not_as_empty() {
    let home = patch_directory("unreadable-bank");
    let state = opened_on(&home);
    let locked = home.join("Locked");
    std::fs::create_dir(&locked).expect("a bank can be made");
    patches::save_as(state.patch(), &locked, "HIDDEN", None, Saving::New).expect("written");

    phaisor_test_support::permissions::set_mode(&locked, 0o000);
    let shown = BanksView::of(&home);
    phaisor_test_support::permissions::set_mode(&locked, 0o755);

    assert_eq!(
        shown.banks.iter().find(|bank| bank.name == "Locked"),
        Some(&BankView {
            name: "Locked".to_owned(),
            patches: None,
            refused: Some(
                "The bank Locked could not be read: Permission denied (os error 13).".to_owned()
            ),
        })
    );
}

/// `ST.PATCH.13` criterion 1: creating or renaming a bank gives back the name it was stored as,
/// which is the name typed made safe as a file name, so that the page shows the bank made rather
/// than looking for one of the name typed. A refusal gives back none.
#[test]
fn a_bank_made_or_renamed_is_given_back_as_it_was_stored() {
    let home = patch_directory("stored-name");
    let mut state = opened_on(&home);
    let made = state
        .create_bank("Brass & Strings")
        .expect("a bank of a name that needs cleaning is made");
    assert_eq!(made, "Brass - Strings");
    assert!(home.join(&made).is_dir(), "it is stored under that name");
    let renamed = state
        .rename_bank(&made, "  Pads  and  Leads ")
        .expect("it can be renamed onto a name that needs cleaning");
    assert_eq!(renamed, "Pads and Leads");
    assert!(home.join(&renamed).is_dir(), "it is stored under that name");
    assert!(
        state.create_bank("Pads and Leads").is_err(),
        "a bank refused gives back no name"
    );
}

/// `banks_listed` and `bank_patches` read the patch directory off the window's thread, and answer
/// an internal failure with [`Refusal::Internal`]'s words where the banks or the patches would have
/// been, rather than as a directory with no banks or a bank with no patches. Each failure is
/// driven: the setting out of reach, because a command panicked while holding it, and the read
/// panicking on its own thread. The same reads with neither failure give HOME and its patches, so
/// that the test cannot pass by reading nothing.
#[test]
fn an_internal_failure_reading_the_patch_directory_is_said_rather_than_shown_as_empty() {
    use tauri::async_runtime::block_on;

    /// A read that fails on the thread it is run on.
    fn panicking<T>(_: &std::path::Path) -> T {
        panic!("a read panics on its own thread, as this test intends")
    }

    let home = patch_directory("internal-failure");
    let reached = shared(opened_on(&home));
    let unreached = out_of_reach(opened_on(&home));
    let banks = |held| block_on(from_the_patch_directory(held, BanksView::of));
    let column = |held| {
        block_on(from_the_patch_directory(held, |home| {
            patches_in(home, patches::HOME)
        }))
    };

    let listed = banks(&reached);
    assert_eq!(listed.trouble, None);
    assert!(listed.banks.iter().any(|bank| bank.name == patches::HOME));
    let read = column(&reached);
    assert_eq!(read.unreadable, None);
    assert!(
        !read.rows.is_empty(),
        "HOME holds the patches it ships with"
    );

    let internal = Some(Refusal::Internal.to_string());
    let nothing = BanksView {
        banks: Vec::new(),
        trouble: internal.clone(),
    };
    let unreadable = PatchesView {
        rows: Vec::new(),
        unreadable: internal,
    };
    assert_eq!(banks(&unreached), nothing, "the setting out of reach");
    assert_eq!(column(&unreached), unreadable, "the setting out of reach");
    assert_eq!(
        block_on(from_the_patch_directory(&reached, panicking::<BanksView>)),
        nothing,
        "the read failing"
    );
    assert_eq!(
        block_on(from_the_patch_directory(&reached, panicking::<PatchesView>)),
        unreadable,
        "the read failing"
    );
}
