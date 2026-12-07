//! Tests for the two splits: loading onto one, editing either, and what the split point does to
//! them. `CAP.UI.LIBRARY.PATCHES`.

use crate::patches::Saving;
use crate::run::test_support::told;
use std::path::Path;

use phaisor_engine::op::{FrequencyRatio, Tuning};
use phaisor_io::sound::Volume;

use crate::patches;
use crate::run::Setting;
use crate::run::opening::opening_patch;
use crate::run::test_support::{
    Second, name_of, op, opened_on_my_sounds, semitones, two_patches, with_every_operator,
};
use crate::side::Side;

/// Loading a patch replaces the whole patch being edited, and a refused load leaves it exactly as
/// it was.
#[test]
fn loading_replaces_the_whole_setting_and_a_refusal_leaves_it_alone() {
    let directory = phaisor_test_support::Scratch::new("ui-run-loading");

    let mut state = opened_on_my_sounds(&directory);
    with_every_operator(&mut state);

    // Save something distinctive, change everything, then load it back.
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(6), op(1))
        .expect("one connection closes no loop")
        .set_carrier(op(2), true);
    state.patch_mut().operators[0].tuning =
        Tuning::from_ratio(FrequencyRatio::new(3.5).expect("a positive ratio"));
    let saved = *state.patch();
    // Saved and loaded through the interface's own two methods, not through the store beneath
    // them. Each operator's headroom is computed from its output level, and the file does not carry
    // it for an operator with no keyboard level scaling. Loading through the interface computes it
    // again and loading through the store does not, so a comparison through the store would report
    // a difference that is not a fault.
    assert!(
        told(state.save_into("a whole setting", None, Saving::New)).is_none(),
        "it can be written"
    );

    *state.patch_mut() = opening_patch();
    assert_ne!(
        *state.patch(),
        saved,
        "the setting was not actually changed"
    );

    assert!(
        told(state.load_saved(Side::Lower, "a whole setting")).is_none(),
        "it can be read back"
    );
    assert_eq!(
        *state.patch(),
        saved,
        "loading did not replace the whole setting"
    );

    // Then a file that will not load: nothing may change.
    let before = *state.patch();
    std::fs::write(directory.join("broken.phaisor"), "not a patch\n").expect("it can be written");
    let fault = phaisor_patch::load_whole(&directory.join("broken.phaisor"))
        .expect_err("this should be refused");
    assert_eq!(
        *state.patch(),
        before,
        "a refused load changed the instrument: {fault}"
    );

    let _ = std::fs::remove_dir_all(&directory);
}

/// The patch list shows the patch being edited, and follows both loading and saving.
///
/// A list that always reads its placeholder says nothing about which patch is being edited.
#[test]
fn the_picker_shows_the_patch_that_is_loaded() {
    let directory = phaisor_test_support::Scratch::new("ui-run-picker");

    let mut state = opened_on_my_sounds(&directory);
    assert_eq!(
        state.view(None).lists.in_hand().row,
        None,
        "nothing is in hand before anything is chosen"
    );

    // Two patches, one named as a DX7 bank's voices are named. Saved as the running program saves
    // them, not by going around it.
    for name in ["E.PIANO 1", "a plain one"] {
        let _ = state.save_into(name, None, Saving::New);
    }
    // Saving makes the patch just written the one being edited.
    let after_saving = state.view(None);
    let rows = after_saving
        .lists
        .splits
        .lower
        .sent
        .clone()
        .expect("the first view after saving carries the list, because the list just changed");
    assert_eq!(
        after_saving
            .lists
            .in_hand()
            .row
            .map(|which| rows[which].name.clone()),
        Some("a plain one".to_owned()),
        "the patch just saved should be the one shown"
    );

    // Loading another makes that one the patch being edited instead.
    let wanted = rows
        .iter()
        .position(|row| row.name == "E.PIANO 1")
        .expect("the imported-style name is listed");
    // Selected by its file, as the page selects it. The row shows a name and sends back the file it
    // stands for; the two are the same string here only because this name was typed.
    let _ = state.load_saved(Side::Lower, &rows[wanted].file);
    assert_eq!(
        state.view(None).lists.in_hand().row,
        Some(wanted),
        "the patch just loaded should be the one shown"
    );

    let _ = std::fs::remove_dir_all(&directory);
}

/// The patch being edited reads as unnamed until it is saved; once saved it reads as its name, and
/// the moment it is edited the name gains `(edited)`.
///
/// `ST.PATCH.05`'s first, third, fourth and sixth criteria. The sixth is the boundary most likely
/// to be got wrong: changing a setting of the instrument is not changing the patch, so the name
/// must stand. The test changes the master volume and the reverb; it does not change the tuning.
#[test]
fn a_patch_reads_as_unnamed_until_it_is_one_of_the_saved_ones() {
    // A patch directory of its own, as every test here that saves anything has: a test that wrote
    // into the player's own library would leave patches in it.
    let directory = phaisor_test_support::Scratch::new("ui-run-unnamed");
    let mut state = opened_on_my_sounds(&directory);
    assert_eq!(
        state.view(None).lists.in_hand().named,
        "(unnamed)",
        "the patch the instrument opens with has never been saved and must say so"
    );

    // A patch saved under a name reads as that name.
    let said = told(state.save_into("a plain tone", None, Saving::New));
    assert!(
        said.is_none(),
        "the patch must save, or the rest of this test proves nothing"
    );
    let named = state.view(None).lists.in_hand().named.clone();
    assert_ne!(named, "(unnamed)", "a patch just saved carries its name");
    assert!(
        !state.view(None).lists.in_hand().edited,
        "and is not edited"
    );

    // Changing a setting of the instrument leaves the name standing.
    state.volume = Volume::new(1.0).expect("a real gain");
    state.reverb = phaisor_engine::reverb::ReverbSettings::nearest(0.5, 0.5).with_width(1.0);
    assert_eq!(
        state.view(None).lists.in_hand().named,
        named,
        "changing how loud the instrument is, or the room, is not changing the patch"
    );

    // Changing the patch itself marks the name at once and keeps it: the name stays and `(edited)`
    // is added, so that a player editing two patches can still tell which one is being edited.
    state.patch_mut().transpose = semitones(-12);
    assert_eq!(
        state.view(None).lists.in_hand().named,
        "a plain tone (edited)",
        "a patch changed since it was saved keeps its name and says it has been changed"
    );
    assert!(
        state.view(None).lists.in_hand().edited,
        "and the screen is told it was edited"
    );
    assert!(
        state.view(None).lists.in_hand().row.is_none(),
        "and no row of the picker claims to be what is playing"
    );

    // Saved again, it is a saved patch again.
    let _ = state.save_into("a plain tone shifted", None, Saving::New);
    assert_ne!(
        state.view(None).lists.in_hand().named,
        "(unnamed)",
        "saving it again makes it one of the saved patches again"
    );
}

/// New puts the patch back to the one the instrument opens with, and leaves the instrument's own
/// settings alone.
///
/// `ST.PATCH.04`'s first, second and fifth criteria. The fifth is the one worth asserting: New
/// concerns the patch being built, not how the player has set up the instrument.
#[test]
fn starting_a_new_patch_leaves_the_instruments_own_settings_alone() {
    let directory = phaisor_test_support::Scratch::new("ui-run-new-patch");
    let mut state = opened_on_my_sounds(&directory);
    let opening = *state.patch();

    let _ = state.save_into("something of my own", None, Saving::New);
    state.patch_mut().transpose = semitones(7);
    state.volume = Volume::new(1.0).expect("a real gain");
    state.polyphony = phaisor_io::notes::Polyphony::new(4).expect("a real choice");
    state.glide = crate::instrument::set_glide(state.glide, 1);
    let volume = state.volume;
    let notes = state.polyphony;
    let glide = state.glide;

    state.start_afresh();

    assert_eq!(
        *state.patch(),
        opening,
        "the patch must be the one the instrument opens with"
    );
    assert_eq!(
        state.view(None).lists.in_hand().named,
        "(unnamed)",
        "and it is no longer any saved patch"
    );
    assert!(
        !state.view(None).lists.in_hand().edited,
        "a patch just started afresh has not been edited"
    );
    assert_eq!(
        state.volume, volume,
        "how loud the instrument is is untouched"
    );
    assert_eq!(
        state.polyphony, notes,
        "how many notes sound at once is untouched"
    );
    assert_eq!(
        state.glide, glide,
        "how a note joins the one before it is untouched"
    );
}

/// A split the split point switches off gives up an unsaved edit to its dials along with the edit
/// to its waveform, in the same session and after closing and reopening.
///
/// `CAP.UI.REMEMBER`. Switching a split off discards its unsaved edit. Were the patch reverted and
/// the dials not, they would go on reading where the discarded edit put them, over a waveform they
/// no longer describe, and, since each split's dials are saved with its patch, come back that way
/// on reopening. Either split can be switched off: the upper one by taking the split point to Lower
/// only, the lower one by taking it to Upper only.
///
/// The split's first operator starts at the opening sine, where the dials cannot be worked out
/// from the waveform, so dials left behind read differently from the dials it goes back to. It goes
/// back either to the patch it was opened with, never saved, or to a saved patch whose Bearing and
/// Tilt were moved at the sine, whose dials only its file can give back. After the split is switched
/// on again its dials are read, then Departure is moved to where it reads, which lays all four out
/// again from where they sit: stale dials change the waveform at that moment.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "dials put back are the dials kept, unchanged, and the edit need only move them at all"
)]
fn a_split_switched_off_gives_up_its_dials_with_its_edit() {
    use crate::run::Side;
    // Lower only switches the upper split off; Upper only switches the lower split off.
    for (side, switched_off_at) in [(Side::Upper, 13), (Side::Lower, 0)] {
        for (saved, reopened) in [(false, true), (false, false), (true, true), (true, false)] {
            let directory = phaisor_test_support::Scratch::new("ui-run-dials-switched-off");
            let home = directory.join("patches");
            std::fs::create_dir_all(&home).expect("a temporary directory can be made");
            let fresh = || opened_on_my_sounds(&home);
            let case = format!(
                "{}, {}",
                if saved { "saved" } else { "never saved" },
                if reopened {
                    "closed and reopened"
                } else {
                    "in the same session"
                }
            );

            let mut state = fresh();
            state.set_split_point(4);
            state.edit_side(side);
            if saved {
                state.move_control(op(1), 2, 0.3);
                state.move_control(op(1), 3, 0.7);
                assert_eq!(
                    told(state.save_into("as saved", None, Saving::New)),
                    None,
                    "the patch to go back to can be saved"
                );
            }
            let opened_with = (
                state.view(None).panels.operators[0].controls,
                state.patch().operators[0].controls,
            );
            state.move_control(op(1), 1, 0.2);
            state.move_control(op(1), 2, 0.8);
            assert_ne!(
                state.view(None).panels.operators[0].controls,
                opened_with.0,
                "the edit must move the dials, or dials left behind would pass"
            );
            state.set_split_point(switched_off_at);
            if reopened {
                crate::settings::tests::save(&state.remembered(), &directory)
                    .expect("it can be written");
                state = fresh();
                let (remembered, _) = crate::settings::tests::load(&directory, &state.remembered());
                state.take_up(remembered);
            }
            state.set_split_point(4);
            state.edit_side(side);

            let dials = state.view(None).panels.operators[0].controls;
            assert_eq!(
                state.patch().operators[0].controls,
                opened_with.1,
                "{case}: the {side:?} split switched off must have given up its edit"
            );
            assert_eq!(
                dials, opened_with.0,
                "{case}: the {side:?} split's dials must have gone back with its waveform"
            );
            state.move_control(op(1), 1, dials[1]);
            assert_eq!(
                state.patch().operators[0].controls,
                opened_with.1,
                "{case}: moving the {side:?} split's Departure to where it reads must leave its \
                 waveform as it was"
            );
        }
    }
}

/// A file the instrument cannot use is refused by name, and the upper split keeps its patch.
///
/// The patch list shows every file in the bank's folder, including files that are not valid
/// patches, so it offers some that will be refused. The list is deliberately not filtered.
/// Filtering means deciding what to do with an unreadable file, and both answers are worse than
/// refusing: dropping it makes the player's own file vanish without a word, and marking it adds to
/// the screen something only a broken file needs. Instead the player gets a refusal naming the
/// file and saying what is wrong with it, while the upper split's patch is unchanged.
#[test]
fn a_file_that_is_not_a_usable_patch_is_refused_by_name_and_the_upper_side_stays_put() {
    let directory = phaisor_test_support::Scratch::new("ui-run-upper-refuses");

    let mut state = opened_on_my_sounds(&directory);
    two_patches(&mut state, Second::Unsaved);

    // A file listed with the saved patches that is not one.
    let bank = directory.join(patches::MY_SOUNDS);
    std::fs::create_dir_all(&bank).expect("the bank can be made");
    std::fs::write(bank.join("rubbish.phaisor"), "this is not a patch at all\n")
        .expect("it can be written");
    assert!(
        crate::patches::names(&bank)
            .expect("the folder can be listed")
            .iter()
            .any(|row| row.file == "rubbish"),
        "the chooser's own list offers it"
    );

    let said = told(state.load_saved(Side::Upper, "rubbish")).expect("a refusal says something");
    assert!(
        said.contains("rubbish"),
        "the refusal must name the file the player picked, so they know which one it was: {said}"
    );
    assert!(
        said.contains("is not a valid patch"),
        "and it must say why: {said}"
    );
    assert_eq!(
        name_of(&state, crate::run::Side::Upper).unwrap_or_default(),
        "MY SOUNDS/the one up top",
        "the upper side must still be named as what it was playing"
    );
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -12,
        "and must still be playing it"
    );
}

/// A patch that will not load is named by the name its list shows, with a reason in plain words,
/// on the first line of the message, which is what the list's heading shows; the file's path is
/// on the line after, which only the hover text shows.
///
/// The heading must not hold the whole path, which would be cut off, or the file format's internal
/// terms. Both lists are driven, through what their two commands call.
#[test]
fn a_patch_that_will_not_load_is_named_plainly_with_its_path_after() {
    let directory = phaisor_test_support::Scratch::new("ui-run-named-plainly");
    let bank = directory.join(patches::MY_SOUNDS);
    std::fs::create_dir_all(&bank).expect("a temporary bank can be made");
    let cases = [
        (
            "Bell Pad (2)",
            Some("this is not a patch\n"),
            "Bell Pad (2) is not a valid patch file.",
        ),
        (
            "Torn",
            Some("contents: [3\n"),
            "Torn is not a valid patch file.",
        ),
        (
            "From Later",
            Some("contents: 999\n"),
            "From Later is in patch format 999; this version of phaisor-synth reads format 1.",
        ),
        ("Gone", None, "Gone could not be opened."),
    ];
    for (file, text, words) in cases {
        if let Some(text) = text {
            std::fs::write(bank.join(format!("{file}.phaisor")), text)
                .expect("the file can be written");
        }
        let path = bank.join(format!("{file}.phaisor")).display().to_string();
        let mut state = opened_on_my_sounds(&directory);
        for (list, said) in [
            ("lower", told(state.load_saved(Side::Lower, file))),
            ("upper", told(state.load_saved(Side::Upper, file))),
        ] {
            let said = said.unwrap_or_default();
            let mut lines = said.lines();
            assert_eq!(
                lines.next(),
                Some(words),
                "the {list} list's heading for {file}: all that was said was {said:?}"
            );
            assert!(
                lines.next().is_some_and(|after| after.starts_with(&path)),
                "the {list} list's hover text for {file} gives the file's path, {path:?}: {said:?}"
            );
        }
    }
}

/// An instrument on `home` holding two saved patches told apart by one number, their transpose:
/// `down` (+5) loaded from the lower list, the keyboard split at its sixth point, and then `up`
/// (−12) chosen in the upper list, so the panels show the upper split.
fn up_and_down_on_their_splits(home: &Path) -> Setting {
    let mut state = opened_on_my_sounds(home);
    state.patch_mut().transpose = semitones(-12);
    let _ = state.save_into("up", None, Saving::New);
    state.patch_mut().transpose = semitones(5);
    let _ = state.save_into("down", None, Saving::New);
    let _ = state.load_saved(Side::Lower, "down");
    state.split_point = crate::instrument::set_split_point(state.split_point, 6);
    let _ = state.load_saved(Side::Upper, "up");
    state
}

/// Either split can be edited, and selecting on one list does not touch the other split's edits.
///
/// The panels show and edit the patch of whichever list was last selected in, and a patch can be
/// selected or changed in one list without discarding unsaved edits in the other. Both halves are
/// asserted: the panels follow the list selected in, and a patch left part-edited on one split is
/// still edited after the other split is changed.
#[test]
fn either_side_can_be_edited_and_neither_loses_the_other_s_work() {
    let directory = phaisor_test_support::Scratch::new("ui-run-both-sides");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    // Selecting on the upper list points the panels at the upper split.
    let mut state = up_and_down_on_their_splits(&home);
    assert!(
        (state.editing == crate::run::Side::Upper),
        "choosing in the upper list must show that patch in the panels"
    );
    assert_eq!(
        state.patch().transpose,
        semitones(-12),
        "and the panels must be showing the patch that was chosen"
    );

    // Edit it, without saving.
    state.patch_mut().transpose = semitones(-1);
    assert!(
        state.side_edited(crate::run::Side::Upper),
        "the upper side now has a patch that has been changed since it was loaded"
    );
    assert!(
        !state.side_edited(crate::run::Side::Lower),
        "and the lower side does not"
    );

    // Then select on the lower list: the upper split's unsaved edits must survive.
    let _ = state.load_saved(Side::Lower, "up");
    assert!(
        (state.editing == crate::run::Side::Lower),
        "choosing in the lower list must show that patch in the panels"
    );
    assert_eq!(
        state.patch().transpose,
        semitones(-12),
        "and the panels must be showing what was chosen on the lower side"
    );
    assert_eq!(
        state.splits[crate::run::Side::Upper].patch.transpose,
        semitones(-1),
        "the upper side must still hold the change that was made to it"
    );
    assert!(
        state.side_edited(crate::run::Side::Upper),
        "and must still read as changed since it was loaded"
    );
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -1,
        "and the upper side must play what it holds, not what the lower side holds"
    );
    assert_eq!(
        state.voice_in_hand().transpose.get(),
        -12,
        "while the lower side plays its own"
    );

    // Both splits edited at once is a state the instrument must support.
    state.patch_mut().transpose = semitones(7);
    assert!(
        state.side_edited(crate::run::Side::Lower) && state.side_edited(crate::run::Side::Upper),
        "both sides must be able to hold changes at the same time"
    );

    // Removing the split restores the upper split's saved patch, since its edits can no longer be
    // reached.
    state.split_point = None;
    state.drop_what_no_side_can_reach();
    assert_eq!(
        state.splits[crate::run::Side::Upper].patch.transpose,
        semitones(-12),
        "a side nothing can reach gives up the change that was made to it, which is what the \
         question the screen asks first is about"
    );
    assert_eq!(
        state.patch().transpose,
        semitones(7),
        "and the side still being played keeps its own"
    );
}

/// Selecting a patch on the upper list, editing it, then selecting a patch on the lower list asks
/// no question, and the upper split's edits can be returned to.
///
/// The screen asks its question about the split being loaded into, so this asserts the
/// instrument's half: after the sequence neither split has lost anything, and the lower split was
/// never in a state that would have raised the question.
#[test]
fn choosing_on_one_list_after_editing_the_other_puts_nothing_at_stake() {
    let directory = phaisor_test_support::Scratch::new("ui-run-nothing-at-stake");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = up_and_down_on_their_splits(&home);
    state.patch_mut().transpose = semitones(-3);

    assert!(
        !state.side_edited(crate::run::Side::Lower),
        "nothing is at stake on the lower side, so choosing there must ask nothing"
    );
    assert_eq!(
        state.name_shown(crate::run::Side::Upper),
        "up (edited)",
        "a side holding a change says so, which is what a person presses to come back to it"
    );

    let _ = state.load_saved(Side::Lower, "up");
    assert_eq!(
        state.name_shown(crate::run::Side::Upper),
        "up (edited)",
        "and it still says so after the other side has been chosen in"
    );

    // Pressing the upper heading brings the panels back to the upper split, with the edit there.
    state.edit_side(crate::run::Side::Upper);
    assert_eq!(
        state.patch().transpose,
        semitones(-3),
        "coming back to a side must find the change that was left in it"
    );
}

/// The split the Split slider leaves with keys is the split that plays, and the split the panels
/// show.
///
/// At both ends of the slider it asserts which patch every key plays and which patch the panels
/// show. The panels show the upper split's patch when the upper split has keys and the lower
/// split's otherwise.
#[test]
fn the_side_the_slider_leaves_playing_is_the_one_that_plays_and_is_shown() {
    let directory = phaisor_test_support::Scratch::new("ui-run-slider-ends");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = up_and_down_on_their_splits(&home);
    // Put the panels back on the lower split, as when editing the lower split's patch.
    state.edit_side(crate::run::Side::Lower);

    // Fully left: every key is in the upper split, so every key must play the upper patch.
    state.split_point = crate::instrument::set_split_point(state.split_point, 0);
    state.drop_what_no_side_can_reach();
    state.settle_which_side_is_live();
    assert!(
        !state.side_sounds_any_key(crate::run::Side::Lower),
        "all the way left, the lower side plays no key at all"
    );
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -12,
        "all the way left, every key is upper, so every key must play the upper patch"
    );
    assert!(
        (state.editing == crate::run::Side::Upper),
        "and the panels must be showing the patch that is playing, not the silent one"
    );

    // Fully right: the keyboard has no split, so every key must play the lower patch.
    state.split_point = crate::instrument::set_split_point(state.split_point, 13);
    state.drop_what_no_side_can_reach();
    state.settle_which_side_is_live();
    assert!(
        !state.side_sounds_any_key(crate::run::Side::Upper),
        "all the way right, the upper side plays no key at all"
    );
    assert_eq!(
        state.sound_of(Side::Lower).transpose.get(),
        5,
        "all the way right, the keyboard is undivided, so every key must play the lower patch"
    );
    assert!(
        (state.editing == crate::run::Side::Lower),
        "and the panels must be showing that one"
    );
}

/// The Split slider's left end plays the upper split's own patch, and the panels follow it.
///
/// The screen marks the lower split inactive and the upper active from the slider's position
/// alone, so the instrument must agree: at the left end every key is in the upper split and plays
/// the upper split's patch. The upper split always has a patch of its own. The change is audible
/// where the two patches differ, which is the control working, the same change as dragging the
/// other way.
#[test]
fn the_left_end_plays_the_upper_sides_own_patch() {
    let directory = phaisor_test_support::Scratch::new("ui-run-left-end-bare");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = up_and_down_on_their_splits(&home);
    state.edit_side(crate::run::Side::Lower);

    // Then fully left: every key is in the upper split.
    state.split_point = crate::instrument::set_split_point(state.split_point, 0);
    state.drop_what_no_side_can_reach();
    state.settle_which_side_is_live();

    assert!(
        !state.side_sounds_any_key(crate::run::Side::Lower),
        "all the way left, the lower side plays no key"
    );
    assert!(
        state.side_sounds_any_key(crate::run::Side::Upper),
        "so the upper side must be the one that does: a slider end must not leave neither side \
         playing"
    );
    assert!(
        (state.editing == crate::run::Side::Upper),
        "and the panels must be on it"
    );
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -12,
        "and every key must play the upper side's own patch"
    );
}

/// A patch list is offered whenever its split has any keys, and only then.
///
/// The split point alone decides which list is offered. Whether a split has keys, which is what the
/// screen greys out on, must not be confused with whether it has a patch the panels can edit; if it
/// were, a list could be greyed out while its keys still sounded, with no way to choose a patch for
/// them.
///
/// Both patch lists are always visible, one of them greyed out at either end of the Split slider.
#[test]
fn a_list_is_offered_whenever_its_side_sounds_any_key() {
    let directory = phaisor_test_support::Scratch::new("ui-run-upper-list-stays-live");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = opened_on_my_sounds(&home);
    state.patch_mut().transpose = semitones(5);
    let _ = state.save_into("down", None, Saving::New);
    let _ = state.load_saved(Side::Lower, "down");
    state.patch_mut().transpose = semitones(-12);
    let _ = state.save_into("up", None, Saving::New);

    // A split point in the middle: both splits have keys, so both lists are offered.
    state.split_point = crate::instrument::set_split_point(state.split_point, 6);
    let _ = state.load_saved(Side::Upper, "up");
    let view = state.view(None);
    assert!(
        view.lists.splits.upper.live,
        "the upper half sounds keys, so its list is offered"
    );
    assert!(view.lists.splits.lower.live, "and so does the lower half");

    // With no split, the upper list is greyed out, because the upper split has no keys.
    state.split_point = crate::instrument::set_split_point(state.split_point, 13);
    state.drop_what_no_side_can_reach();
    state.settle_which_side_is_live();
    let view = state.view(None);
    assert!(
        !view.lists.splits.upper.live,
        "an undivided keyboard has no upper half, so its list has nothing to say"
    );
    assert!(
        view.lists.splits.lower.live,
        "and every key is lower, so that list is offered"
    );

    // Fully the other way: every key is in the upper split, and the lower list is greyed out.
    state.split_point = crate::instrument::set_split_point(state.split_point, 0);
    state.drop_what_no_side_can_reach();
    state.settle_which_side_is_live();
    let view = state.view(None);
    assert!(
        view.lists.splits.upper.live,
        "every key is upper, so that list is offered"
    );
    assert!(
        !view.lists.splits.lower.live,
        "and the lower half sounds no key at all"
    );
}

/// Discarding on close discards: both splits come back as they were saved, not as edited.
///
/// When the player answers the close question by discarding unsaved changes, the patches remembered
/// on the way out must be the saved ones, not the edited ones.
#[test]
fn discarding_on_close_brings_both_sides_back_as_saved() {
    let directory = phaisor_test_support::Scratch::new("ui-run-discard-on-close");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = opened_on_my_sounds(&home);
    state.patch_mut().transpose = semitones(-12);
    let _ = state.save_into("down low", None, Saving::New);
    state.patch_mut().transpose = semitones(12);
    let _ = state.save_into("up top", None, Saving::New);
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    let _ = state.load_saved(Side::Lower, "down low");
    let _ = state.load_saved(Side::Upper, "up top");

    // Both splits edited and not saved.
    state.patch_mut().transpose = semitones(5);
    state.edit_side(crate::run::Side::Lower);
    state.patch_mut().transpose = semitones(-5);
    assert!(
        state.side_edited(crate::run::Side::Lower) && state.side_edited(crate::run::Side::Upper),
        "the fixture must have both sides edited, or this proves nothing"
    );

    state.discard_changes();

    for (side, transpose) in [
        (crate::run::Side::Lower, -12),
        (crate::run::Side::Upper, 12),
    ] {
        assert!(!state.side_edited(side), "{side:?} still reads as edited");
        assert_eq!(
            state.splits[side].patch.transpose,
            semitones(transpose),
            "{side:?} must be the patch as saved once its changes are discarded"
        );
    }
    let _ = std::fs::remove_dir_all(&directory);
}

/// Selecting a patch returns no message when it loads; a patch that will not load still returns
/// one.
///
/// `CAP.UI.LIBRARY.PATCHES`: each list already shows the name of the patch selected in it, so a
/// message confirming the load would add nothing. A patch that will not load still says so, the
/// half that must not be lost.
#[test]
fn choosing_a_patch_says_nothing_on_the_message_line() {
    let directory = phaisor_test_support::Scratch::new("ui-run-quiet-choosing");

    let mut state = opened_on_my_sounds(&directory);
    state.patch_mut().transpose = semitones(-12);
    let _ = state.save_into("below", None, Saving::New);
    state.patch_mut().transpose = semitones(12);
    let _ = state.save_into("above", None, Saving::New);
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);

    let said = told(state.load_saved(Side::Lower, "below"));
    assert_eq!(said, None, "choosing in the lower list said {said:?}");
    assert_eq!(
        state.patch().transpose,
        semitones(-12),
        "and it did load the lower patch"
    );

    let said = told(state.load_saved(Side::Upper, "above"));
    assert_eq!(said, None, "choosing in the upper list said {said:?}");
    assert_eq!(
        state.patch().transpose,
        semitones(12),
        "and it did load the upper patch"
    );

    assert!(
        told(state.load_saved(Side::Lower, "not there")).is_some(),
        "a patch that will not load in the lower list must still say so"
    );
    assert!(
        told(state.load_saved(Side::Upper, "not there")).is_some(),
        "a patch that will not load in the upper list must still say so"
    );
}
