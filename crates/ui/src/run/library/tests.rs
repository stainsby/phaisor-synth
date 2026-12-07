//! Tests for banks on the screen: `CAP.UI.LIBRARY.PATCHES` and `CAP.UI.LIBRARY.BANKS`.
//!
//! Each drives the methods the running commands call, against a real patch directory of its own,
//! and reads back the screen the instrument would draw and the files on disk.

use super::Saved;
use crate::patches;
use crate::patches::Saving;
use crate::run::Side;
use crate::run::test_support::told;
use crate::run::test_support::{
    every_file, home_names, listed, name_of, names_sent, opened_on, patch_directory, semitones,
};

/// The starting patch is exactly what New gives, saved as the interface saves a patch: the same
/// bytes, dials included. The reference file, `starting.phaisor`, is kept beside this test rather
/// than in HOME, which holds the built-in presets (`ST.PATCH.12`), and the test also asserts that
/// HOME holds no copy of it. Change the starting patch and this fails until the file beside it is
/// written again from it.
#[test]
fn the_starting_patch_is_exactly_what_new_gives() {
    let home = patch_directory("starting-patch");
    let mut state = opened_on(&home);
    state.in_hand_mut().bank = patches::MY_SOUNDS.to_owned();
    state.start_afresh();
    let _ = state.save_into("Init", None, Saving::New);
    let written = std::fs::read(home.join(patches::MY_SOUNDS).join("Init.phaisor"))
        .expect("the starting patch was saved");
    assert!(
        written == include_bytes!("starting.phaisor"),
        "the starting patch is not what New gives; write crates/ui/src/run/library/starting.phaisor \
         again from the file this test saved in {}",
        home.join(patches::MY_SOUNDS).display()
    );
    assert!(
        phaisor_patch::home::built_in()
            .iter()
            .all(|preset| preset.bytes != written.as_slice()),
        "HOME holds the built-in presets of `ST.PATCH.12`, not the starting patch"
    );
}

/// `ST.PATCH.11` criterion 2: a new patch is saved into the bank shown, and becomes the patch
/// being edited.
#[test]
fn a_new_patch_is_saved_into_the_bank_shown() {
    let home = patch_directory("saving");
    phaisor_patch::banks::create(&home, "Leads").expect("made");
    let mut state = opened_on(&home);
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(3);
    let said = told(state.save_into("SOLO", None, Saving::New));
    assert_eq!(said, None, "a save that worked says nothing");
    assert!(home.join("Leads").join("SOLO.phaisor").is_file());
    let screen = state.view(None);
    assert_eq!(
        names_sent(&screen.lists.splits.upper),
        Some(vec!["SOLO".to_owned()])
    );
    assert_eq!(
        screen.lists.splits.upper.row,
        Some(0),
        "the patch just saved is the one in hand"
    );
}

/// `ST.PATCH.12` criterion 2, on the screen's side: saving while HOME is shown is refused with a
/// message that HOME is read-only and leaves HOME unchanged; saving into another bank then works
/// and shows that bank, and HOME named as the destination is refused too.
#[test]
fn saving_while_home_is_shown_is_refused_and_goes_into_the_bank_offered() {
    let home = patch_directory("home-save");
    let mut state = opened_on(&home);
    let before = every_file(&home.join(patches::HOME));
    let refused = told(state.save_into("MINE", None, Saving::New)).unwrap_or_default();
    assert!(refused.contains("HOME is read-only"), "{refused}");
    assert_eq!(every_file(&home.join(patches::HOME)), before);

    phaisor_patch::banks::create(&home, patches::MY_SOUNDS).expect("made");
    let said = told(state.save_into("MINE", Some(patches::MY_SOUNDS), Saving::New));
    assert_eq!(said, None, "a save that worked says nothing");
    assert!(home.join(patches::MY_SOUNDS).join("MINE.phaisor").is_file());
    assert_eq!(state.view(None).lists.splits.upper.bank, patches::MY_SOUNDS);
    assert!(
        told(state.save_into("MINE", Some(patches::HOME), Saving::New))
            .unwrap_or_default()
            .contains("HOME is read-only"),
        "and HOME offered by name is refused too"
    );
}

/// The save box opens on the patch's own name, without "(edited)", and on the bank it came from,
/// whichever bank its list now shows. A new patch has no name and opens on the bank shown.
///
/// What the box does with HOME, which it cannot offer, is the page's:
/// `the_save_box_opens_on_the_patchs_own_bank_and_never_on_home` in
/// `crates/ui/tests/finding_a_patch.rs`.
#[test]
fn the_save_box_offers_the_patchs_own_name_and_bank_without_edited() {
    let home = patch_directory("save-box");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(7);
    assert_eq!(
        told(state.save_into("Distorted Piano", None, Saving::New)),
        None
    );
    state.patch_mut().transpose = semitones(2);
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.named, "Distorted Piano (edited)");
    assert_eq!(
        screen.lists.name_in_hand, "Distorted Piano",
        "the box is offered the name without (edited)"
    );
    assert_eq!(screen.lists.bank_in_hand, "Leads");

    let _ = state.show_bank(Side::Upper, patches::HOME);
    let screen = state.view(None);
    assert_eq!(
        (
            screen.lists.name_in_hand.as_str(),
            screen.lists.bank_in_hand.as_str()
        ),
        ("Distorted Piano", "Leads"),
        "the patch's own name and the bank it came from, not the bank its list now shows"
    );

    let from_home = home_names()[0].clone();
    assert_eq!(told(state.load_saved(Side::Upper, &from_home)), None);
    assert_eq!(state.view(None).lists.bank_in_hand, patches::HOME);

    state.start_afresh();
    let screen = state.view(None);
    assert_eq!(
        (
            screen.lists.name_in_hand.as_str(),
            screen.lists.bank_in_hand.as_str()
        ),
        ("", patches::HOME),
        "a new patch has no name and is offered the bank shown"
    );
}

/// Saving under a name a patch in the bank already has, or back over the patch being edited, writes
/// nothing until replacing is asked for; asked, it replaces, and the split shows the saved patch by
/// its name. Whether a patch is in the way is decided on the file the name would be written to, so
/// a name that differs only in the characters made safe for a file name is caught too.
///
/// Replacing a patch always asks first. The question is the page's, read off the running screen by
/// `saving_over_a_patch_asks_before_replacing_it`.
#[test]
fn saving_over_a_patch_writes_nothing_until_replacing_is_asked_for() {
    let home = patch_directory("replacing");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    let _ = state.create_bank("Pads");
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(9);
    assert_eq!(told(state.save_into("Lead/Solo", None, Saving::New)), None);
    state.patch_mut().transpose = semitones(7);
    assert_eq!(
        told(state.save_into("Distorted Piano", None, Saving::New)),
        None
    );
    let file = home.join("Leads").join("Distorted Piano.phaisor");
    let before = std::fs::read(&file).expect("saved");

    state.patch_mut().transpose = semitones(2);
    for (typed, there) in [
        ("Distorted Piano", Some("Distorted Piano")),
        ("Distorted  Piano ", Some("Distorted Piano")),
        ("Lead:Solo", Some("Lead/Solo")),
        ("Something New", None),
    ] {
        assert_eq!(
            state.in_the_way(typed, "Leads").as_deref(),
            there,
            "saving {typed:?} into Leads"
        );
    }
    assert_eq!(state.in_the_way("Distorted Piano", "Pads"), None);

    let refused = told(state.save_into("Distorted Piano", None, Saving::New)).unwrap_or_default();
    assert!(refused.contains("already in Leads"), "{refused}");
    assert_eq!(
        std::fs::read(&file).expect("still there"),
        before,
        "nothing is written over without asking"
    );
    assert!(
        state.view(None).lists.in_hand().edited,
        "the patch in hand is still unsaved"
    );

    assert_eq!(
        told(state.save_into("Distorted Piano", Some("Leads"), Saving::Replacing)),
        None
    );
    assert_eq!(
        phaisor_patch::load(&file).expect("it loads").transpose,
        semitones(2),
        "asked, it replaces"
    );
    let screen = state.view(None);
    assert_eq!(
        screen.lists.splits.upper.named, "Distorted Piano",
        "the side shows the saved patch by its name, not (edited)"
    );
    assert!(!screen.lists.in_hand().edited);
    assert_eq!(
        screen.lists.splits.upper.row,
        Some(0),
        "and it is the row in hand"
    );
    assert_eq!(screen.lists.name_in_hand, "Distorted Piano");
}

/// Where both splits hold one patch and one split replaces its file, the other split reads as
/// edited and keeps playing what it has: what it plays no longer matches the file of that name, and
/// it is not reloaded under the player, just as a patch being edited is not when its file moves or
/// is removed (`ST.PATCH.13` criterion 7). Asserted from either split.
#[test]
fn the_other_side_reads_as_edited_once_the_patch_it_holds_is_replaced() {
    let home = patch_directory("replaced-under-the-other-side");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    let _ = state.show_bank(Side::Upper, "Leads");
    let _ = state.show_bank(Side::Lower, "Leads");
    state.patch_mut().transpose = semitones(7);
    assert_eq!(
        told(state.save_into("Distorted Piano", None, Saving::New)),
        None
    );
    assert_eq!(told(state.load_saved(Side::Upper, "Distorted Piano")), None);
    assert_eq!(told(state.load_saved(Side::Lower, "Distorted Piano")), None);
    let screen = state.view(None);
    assert_eq!(
        (
            screen.lists.splits.upper.named.as_str(),
            screen.lists.splits.lower.named.as_str()
        ),
        ("Distorted Piano", "Distorted Piano"),
        "both sides hold the patch"
    );

    let upper_playing = state.sound_of(Side::Upper);
    state.patch_mut().transpose = semitones(2);
    assert_eq!(
        told(state.save_into("Distorted Piano", Some("Leads"), Saving::Replacing)),
        None
    );
    let screen = state.view(None);
    assert_eq!(
        screen.lists.splits.lower.named, "Distorted Piano",
        "the side that saved"
    );
    assert_eq!(
        screen.lists.splits.upper.named, "Distorted Piano (edited)",
        "the other side no longer matches the file"
    );
    assert_eq!(
        screen.lists.splits.upper.row, None,
        "and is not lit as the row in hand"
    );
    assert_eq!(
        state.sound_of(Side::Upper),
        upper_playing,
        "it keeps playing what it had"
    );

    let lower_playing = state.sound_of(Side::Lower);
    state.edit_side(Side::Upper);
    assert_eq!(
        told(state.save_into("Distorted Piano", Some("Leads"), Saving::Replacing)),
        None
    );
    let screen = state.view(None);
    assert_eq!(
        screen.lists.splits.upper.named, "Distorted Piano",
        "the side that saved"
    );
    assert_eq!(
        screen.lists.splits.lower.named, "Distorted Piano (edited)",
        "from the upper side, the lower side no longer matches the file"
    );
    assert_eq!(screen.lists.splits.lower.row, None);
    assert_eq!(
        state.sound_of(Side::Lower),
        lower_playing,
        "it keeps playing what it had"
    );
    assert_eq!(
        phaisor_patch::load(&home.join("Leads").join("Distorted Piano.phaisor"))
            .expect("it loads")
            .transpose,
        semitones(7),
        "the file holds what was saved last"
    );
}

/// A patch that will not load says why, which the page shows in that list's heading rather than on
/// the status bar, and the patch being edited is left exactly as it was.
#[test]
fn a_patch_that_will_not_load_says_why_and_changes_nothing() {
    let home = patch_directory("load-refused");
    phaisor_patch::banks::create(&home, "Broken Ones").expect("made");
    let broken = patches::bank_dir(&home, "Broken Ones")
        .expect("a plain name stays inside")
        .join("Broken.phaisor");
    std::fs::write(&broken, b"contents: 16\nnot a patch at all").expect("w");
    let mut state = opened_on(&home);
    let _ = state.show_bank(Side::Lower, "Broken Ones");
    let before = *state.patch();
    // The broken file itself is what is refused, not a missing file: a name that led to no file
    // would also be refused, and the test would pass for the wrong reason.
    let said = told(state.load_saved(Side::Lower, "Broken")).unwrap_or_default();
    assert!(
        said.contains("Broken.phaisor"),
        "the refusal names the file: {said}"
    );
    assert!(
        said.contains("is not a valid patch file"),
        "the refusal says the file's contents are not a patch: {said}"
    );
    assert_eq!(*state.patch(), before, "a refused load changed the patch");
}

/// Rename renames the patch being edited in its bank, and its list and heading follow: the file and
/// the name the patch carries take the new name, and the split shows it, with `(edited)` where it
/// was edited and the edits kept. The file holds what was saved, not the edits. A name another
/// patch in the bank has is refused with a message, and nothing is replaced. The box the name is
/// typed in is the page's, read off the running screen by
/// `renaming_the_patch_opens_its_name_and_refuses_one_taken`.
#[test]
fn renaming_the_patch_in_hand_renames_its_file_and_refuses_a_name_taken() {
    let home = patch_directory("rename-in-hand");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(7);
    assert_eq!(told(state.save_into("Taken", None, Saving::New)), None);
    state.patch_mut().transpose = semitones(5);
    assert_eq!(
        told(state.save_into("Bright Lead", None, Saving::New)),
        None
    );
    state.patch_mut().transpose = semitones(3);
    let leads = home.join("Leads");
    let taken = std::fs::read(leads.join("Taken.phaisor")).expect("saved");
    let mine = std::fs::read(leads.join("Bright Lead.phaisor")).expect("saved");
    assert!(state.view(None).lists.can_rename_or_delete);

    for clash in ["Taken", "  Taken "] {
        assert_eq!(
            told(state.rename_in_hand(clash)).as_deref(),
            Some("A patch called Taken is already in Leads. Nothing was renamed."),
            "renaming to {clash:?}"
        );
    }
    assert_eq!(
        std::fs::read(leads.join("Taken.phaisor")).ok(),
        Some(taken.clone()),
        "nothing is replaced"
    );
    assert_eq!(
        std::fs::read(leads.join("Bright Lead.phaisor")).ok(),
        Some(mine),
        "and the patch in hand is as it was"
    );
    assert_eq!(
        state.view(None).lists.splits.upper.named,
        "Bright Lead (edited)"
    );

    assert_eq!(
        told(state.rename_in_hand("Brighter Lead")),
        None,
        "it says nothing"
    );
    assert!(!leads.join("Bright Lead.phaisor").exists());
    let saved = phaisor_patch::load_whole(&leads.join("Brighter Lead.phaisor")).expect("it loads");
    assert_eq!(saved.name.as_deref(), Some("Brighter Lead"));
    assert_eq!(
        saved.patch.transpose,
        semitones(5),
        "the file holds what was saved, not the edits"
    );
    assert_eq!(
        std::fs::read(leads.join("Taken.phaisor")).ok(),
        Some(taken),
        "the other patch is untouched"
    );
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.named, "Brighter Lead (edited)");
    assert_eq!(screen.lists.name_in_hand, "Brighter Lead");
    assert_eq!(screen.lists.bank_in_hand, "Leads");
    assert!(screen.lists.in_hand().edited, "the edits are still in hand");
    assert_eq!(state.patch().transpose, semitones(3));
    assert_eq!(
        listed(&mut state, Side::Upper),
        vec!["Brighter Lead", "Taken"]
    );
}

/// A rename refused while another instrument saved under the patch's own name follows the patch to
/// the name it came back under, and says so. The patch came back as `Bright Lead (2)` beside the
/// other instrument's `Bright Lead`: the split holding it stays on it, not on the other, and the
/// message names both. The outcome is passed in as `CMP.PATCH` returns it, since only a race brings
/// it about; that `CMP.PATCH` returns it is asserted by
/// `a_rename_refused_says_the_name_the_sound_came_back_under`.
#[test]
fn a_refused_rename_follows_the_patch_to_the_name_it_came_back_under() {
    let home = patch_directory("rename-came-back");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(7);
    assert_eq!(told(state.save_into("Taken", None, Saving::New)), None);
    state.patch_mut().transpose = semitones(5);
    assert_eq!(
        told(state.save_into("Bright Lead", None, Saving::New)),
        None
    );
    let leads = home.join("Leads");
    // What the race left: the patch back under the next name, and the other instrument's save
    // under its own.
    std::fs::rename(
        leads.join("Bright Lead.phaisor"),
        leads.join("Bright Lead (2).phaisor"),
    )
    .expect("moved");
    let mut theirs = *state.patch();
    theirs.transpose = semitones(9);
    phaisor_patch::save(
        &theirs,
        &leads.join("Bright Lead.phaisor"),
        Some("Bright Lead"),
        None,
    )
    .expect("the other instrument's save");

    let said = told(state.after_renaming(
        "Leads",
        "Bright Lead",
        "Taken",
        Err(phaisor_patch::arranging::NotRenamed {
            why: phaisor_patch::arranging::Refusal::File(phaisor_patch::Error::AlreadyThere {
                file: leads.join("Taken.phaisor"),
            }),
            came_back_as: Some("Bright Lead (2)".to_owned()),
        }),
    ));
    assert_eq!(
        said.as_deref(),
        Some(
            "A patch called Taken is already in Leads. Nothing was renamed. This patch is now \
             Bright Lead (2): another was saved as Bright Lead meanwhile."
        )
    );
    assert_eq!(
        name_of(&state, Side::Upper).as_deref(),
        Some("Leads/Bright Lead (2)"),
        "the side holds the patch where it came back, not the other instrument's"
    );
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.named, "Bright Lead (2)");
    assert!(!screen.lists.in_hand().edited, "it is the patch as saved");
    // Listed in the order of their files, in which `Bright Lead (2)` comes before `Bright Lead`.
    assert_eq!(
        listed(&mut state, Side::Upper),
        vec!["Bright Lead (2)", "Bright Lead", "Taken"]
    );
    assert_eq!(
        screen.lists.splits.upper.row,
        Some(0),
        "and its row is the one lit"
    );
}

/// Delete removes the patch being edited from its bank and nothing else, and the first patch in the
/// bank is then selected and loaded, as saved; once the bank is empty, HOME's Piano is selected and
/// loaded (`ST.PATCH.17` criterion 6). The deleted patch is not kept in hand, edited or not. The
/// other split, where it held the same patch unchanged, loads the same patch in its place; where it
/// changed it, see
/// `deleting_the_patch_in_hand_keeps_the_other_split_s_unsaved_changes`. The question put before it
/// is the page's, read off the running screen by
/// `deleting_the_patch_asks_first_and_a_no_changes_nothing`.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "one promise followed through a sequence of edits, each step starting from the state the last left"
)]
fn deleting_the_patch_in_hand_removes_only_its_file_and_loads_the_first_in_its_bank() {
    let home = patch_directory("delete-in-hand");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(7);
    assert_eq!(told(state.save_into("Stays", None, Saving::New)), None);
    state.patch_mut().transpose = semitones(5);
    assert_eq!(told(state.save_into("Goes", None, Saving::New)), None);
    // Edited after saving, so the patch in hand is not what any file holds.
    state.patch_mut().transpose = semitones(3);
    let leads = home.join("Leads");
    let stays = std::fs::read(leads.join("Stays.phaisor")).expect("saved");
    let elsewhere = every_file(&home.join(patches::HOME));

    assert_eq!(told(state.delete_in_hand()), None, "it says nothing");
    assert!(!leads.join("Goes.phaisor").exists(), "its file is gone");
    assert_eq!(
        std::fs::read(leads.join("Stays.phaisor")).ok(),
        Some(stays.clone()),
        "the other patch is untouched"
    );
    assert_eq!(every_file(&home.join(patches::HOME)), elsewhere);
    let mut first = opened_on(&home);
    assert_eq!(
        told(first.load_onto(Side::Upper, &Saved::new("Leads", "Stays"))),
        None
    );
    assert_eq!(first.patch().transpose, semitones(7));
    assert!(
        state.patch() == first.patch(),
        "the first patch in the bank is loaded"
    );
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.named, "Stays");
    assert!(!screen.lists.in_hand().edited, "as saved");
    assert_eq!(
        screen.lists.splits.upper.bank, "Leads",
        "the list stays on its bank"
    );
    assert_eq!(listed(&mut state, Side::Upper), vec!["Stays"]);
    assert_eq!(
        screen.lists.splits.upper.row,
        Some(0),
        "and its row is the one lit"
    );
    assert!(
        screen.lists.can_rename_or_delete,
        "it can be deleted in its turn"
    );

    // The other split holding the deleted patch loads the same patch in its place. The lower list
    // is shown Leads and Stays loaded on it, which moves the panels to the lower split; the upper
    // split holds Stays too.
    assert_eq!(told(state.show_bank(Side::Lower, "Leads")), None);
    assert_eq!(told(state.load_saved(Side::Lower, "Stays")), None);
    assert_eq!(name_of(&state, Side::Upper).as_deref(), Some("Leads/Stays"));
    state.patch_mut().transpose = semitones(4);
    assert_eq!(told(state.save_into("Also", None, Saving::New)), None);
    assert_eq!(told(state.load_saved(Side::Lower, "Stays")), None);

    // The last patch in the bank but one: Also is first now, and both splits load it.
    assert_eq!(told(state.delete_in_hand()), None);
    assert!(!leads.join("Stays.phaisor").exists());
    assert_eq!(name_of(&state, Side::Lower).as_deref(), Some("Leads/Also"));
    assert_eq!(
        name_of(&state, Side::Upper).as_deref(),
        Some("Leads/Also"),
        "the other split does not keep the deleted patch"
    );
    let screen = state.view(None);
    assert_eq!(
        (
            screen.lists.splits.lower.named.as_str(),
            screen.lists.splits.upper.named.as_str()
        ),
        ("Also", "Also")
    );
    assert_eq!(
        (screen.lists.splits.lower.row, screen.lists.splits.upper.row),
        (Some(0), Some(0))
    );
    assert!(!screen.lists.in_hand().edited);

    // The last patch in the bank: HOME's Piano is selected and loaded, and its list shows HOME.
    assert_eq!(told(state.delete_in_hand()), None);
    assert!(!leads.join("Also.phaisor").exists());
    assert_eq!(listed(&mut state, Side::Lower), home_names());
    assert_eq!(
        every_file(&home.join(patches::HOME)),
        elsewhere,
        "HOME is untouched"
    );
    let mut piano = opened_on(&home);
    assert_eq!(told(piano.load_saved(Side::Upper, "Piano")), None);
    for side in [Side::Lower, Side::Upper] {
        assert_eq!(
            name_of(&state, side).as_deref(),
            Some("HOME/Piano"),
            "{side:?}"
        );
    }
    assert!(state.patch() == piano.patch(), "HOME's Piano is loaded");
    let screen = state.view(None);
    let piano_row = home_names().iter().position(|name| name == "Piano");
    assert_eq!(
        (
            screen.lists.splits.lower.named.as_str(),
            screen.lists.splits.upper.named.as_str()
        ),
        ("Piano", "Piano")
    );
    assert_eq!(
        (
            screen.lists.splits.lower.bank.as_str(),
            screen.lists.splits.upper.bank.as_str()
        ),
        (patches::HOME, patches::HOME)
    );
    assert_eq!(
        (screen.lists.splits.lower.row, screen.lists.splits.upper.row),
        (piano_row, piano_row)
    );
    assert!(!screen.lists.in_hand().edited);
    assert!(
        !screen.lists.can_rename_or_delete,
        "HOME's Piano cannot be deleted"
    );
    assert!(
        leads.is_dir() && every_file(&leads).is_empty(),
        "the bank is kept, empty"
    );
}

/// Delete never discards the other split's unsaved changes without asking: where the other split
/// holds the patch deleted and has changed it, it keeps the changed patch, unsaved, reading as
/// unnamed and edited, and only the split being edited loads the first patch in the bank. Nothing
/// unsaved is discarded without asking; the question before Delete names the patch being edited,
/// not the other split's changes.
#[test]
fn deleting_the_patch_in_hand_keeps_the_other_split_s_unsaved_changes() {
    let home = patch_directory("delete-keeps-the-other-edit");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Leads");
    let _ = state.show_bank(Side::Upper, "Leads");
    state.patch_mut().transpose = semitones(7);
    assert_eq!(told(state.save_into("Stays", None, Saving::New)), None);
    state.patch_mut().transpose = semitones(5);
    assert_eq!(told(state.save_into("Goes", None, Saving::New)), None);
    // The upper split holds Goes and changes it; then the lower split loads Goes too, which moves
    // the panels there.
    state.patch_mut().transpose = semitones(2);
    assert_eq!(told(state.show_bank(Side::Lower, "Leads")), None);
    assert_eq!(told(state.load_saved(Side::Lower, "Goes")), None);
    assert_eq!(name_of(&state, Side::Upper).as_deref(), Some("Leads/Goes"));
    assert!(
        state
            .view(None)
            .lists
            .splits
            .upper
            .named
            .ends_with("(edited)")
    );

    assert_eq!(told(state.delete_in_hand()), None, "it says nothing");
    assert!(!home.join("Leads").join("Goes.phaisor").exists());
    assert_eq!(
        name_of(&state, Side::Lower).as_deref(),
        Some("Leads/Stays"),
        "the split being edited loads the first patch in the bank"
    );
    assert_eq!(state.patch().transpose, semitones(7));
    assert_eq!(
        name_of(&state, Side::Upper),
        None,
        "the other split's edited patch is kept, unnamed"
    );
    assert_eq!(
        state.splits[Side::Upper].patch.transpose,
        semitones(2),
        "with its unsaved changes, so nothing is lost without asking"
    );
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.named, "(unnamed)");
    assert_eq!(screen.lists.splits.lower.named, "Stays");
    assert_eq!(
        screen.lists.splits.upper.bank, "Leads",
        "its list stays where it was"
    );
}

/// Rename and Delete are offered only for a patch saved in a bank the player can change: not for
/// one from HOME, which is read-only (`ST.PATCH.12` criterion 2), and not for one never saved. Both
/// are refused by the instrument as well as greyed out on the screen, and nothing changes.
#[test]
fn neither_rename_nor_delete_is_offered_for_home_or_a_patch_never_saved() {
    let home = patch_directory("not-offered");
    let mut state = opened_on(&home);
    let before = every_file(&home);
    let from_home = home_names()[0].clone();
    assert_eq!(told(state.load_saved(Side::Upper, &from_home)), None);
    assert!(
        !state.view(None).lists.can_rename_or_delete,
        "a patch from HOME"
    );
    for refused in [
        told(state.delete_in_hand()),
        told(state.rename_in_hand("Mine")),
    ] {
        let refused = refused.unwrap_or_default();
        assert!(refused.contains("HOME is read-only"), "{refused}");
    }
    assert_eq!(every_file(&home), before, "nothing changed");
    assert_eq!(state.view(None).lists.splits.upper.named, from_home);

    state.start_afresh();
    assert!(
        !state.view(None).lists.can_rename_or_delete,
        "a patch never saved"
    );
    for refused in [
        told(state.delete_in_hand()),
        told(state.rename_in_hand("Mine")),
    ] {
        assert_eq!(refused.as_deref(), Some("This patch has never been saved."));
    }
    assert_eq!(every_file(&home), before, "nothing changed");

    let _ = state.create_bank("Mine");
    let _ = state.show_bank(Side::Upper, "Mine");
    assert_eq!(told(state.save_into("Kept", None, Saving::New)), None);
    assert!(
        state.view(None).lists.can_rename_or_delete,
        "a patch saved in a bank of the person's"
    );
}
