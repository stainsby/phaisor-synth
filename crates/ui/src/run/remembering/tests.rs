//! Tests for what the instrument comes back set to when it opens again. `CAP.UI.REMEMBER`.

use crate::patches::Saving;
use crate::run::test_support::told;
use phaisor_io::sound::Volume;

use crate::run::Setting;
use crate::run::test_support::{
    Second, name_of, op, opened_on, opened_on_my_sounds, patch_directory, semitones, two_patches,
    with_every_operator,
};
use crate::side::Side;
use crate::{patches, settings};

/// What the interface is set to survives being saved and taken up again.
///
/// `ST.PLAY.19`, driven through the two methods the running program uses rather than around them.
/// This is the end-to-end half: the settings module's own tests check the file, and this checks
/// that the screen comes back showing what it showed.
///
/// Long because every setting the screen shows is moved, saved, taken up and compared in one
/// round trip, and a setting left out would pass unseen.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a setting saved and loaded must come back exactly as it was shown"
)]
fn the_interface_comes_back_set_the_way_it_was_left() {
    use phaisor_engine::chorus::ChorusMode;
    let directory = phaisor_test_support::Scratch::new("ui-run-remembered");

    let mut state = opened_on_my_sounds(&directory.join("patches"));
    // Set many settings away from their opening values.
    with_every_operator(&mut state);
    state.volume = Volume::new(1.4).expect("a real gain");
    state.reverb = phaisor_engine::reverb::ReverbSettings::nearest(0.3, 0.8).with_width(0.4);
    state.chorus = ChorusMode::Two;
    state.spread = phaisor_engine::render::spread::Spread::nearest(0.7);
    state.choose_polyphony(2);
    state.glide = crate::instrument::set_glide(state.glide, 3);
    state.glide = crate::instrument::set_glide_time(state.glide, 6);
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    state.patch_mut().transpose = semitones(-5);
    state.output = Some("a sound output of some kind".to_owned());
    state.keyboard = Some("a keyboard of some kind".to_owned());
    let was = state.view(None);

    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    // A fresh interface, at its opening values, takes up what was written.
    let mut opened = opened_on_my_sounds(&directory.join("patches"));
    let (remembered, trouble) = crate::settings::tests::load(&directory, &opened.remembered());
    assert!(
        matches!(trouble, crate::settings::Outcome::Read { lost: 0 }),
        "nothing should have been lost: {trouble:?}"
    );
    opened.take_up(remembered);
    let now = opened.view(None);

    // Compared as the screen shows them, the only comparison that says the player would see what
    // was left.
    assert_eq!(
        now.instrument.volume, was.instrument.volume,
        "how loud it is"
    );
    assert_eq!(now.instrument.reverb, was.instrument.reverb, "the room");
    assert_eq!(
        now.instrument.reverb_width, was.instrument.reverb_width,
        "the room's width"
    );
    assert!(
        now.instrument.reverb_width < 1.0,
        "the width came back as set, not as it opens"
    );
    assert_eq!(now.instrument.chorus, was.instrument.chorus, "the chorus");
    assert_eq!(
        now.instrument.spread, was.instrument.spread,
        "the keyboard spread"
    );
    assert!(
        now.instrument.spread > 0.0,
        "the spread came back as set, not as off"
    );
    assert_eq!(
        now.setup.quality, was.setup.quality,
        "the oversampling setting"
    );
    assert_eq!(
        now.instrument.polyphony, was.instrument.polyphony,
        "how many notes at once"
    );
    assert_eq!(
        (now.instrument.glide, now.instrument.glide_time),
        (was.instrument.glide, was.instrument.glide_time),
        "how a note joins the one before it"
    );
    assert_eq!(
        now.instrument.split_point, was.instrument.split_point,
        "where the keyboard is divided"
    );
    let settings = |view: &crate::run::View| {
        view.instrument
            .perform
            .dials
            .iter()
            .map(|dial| dial.setting)
            .collect::<Vec<_>>()
    };
    assert_eq!(settings(&now), settings(&was), "the wheel settings");
    assert_eq!(
        now.instrument.transpose, was.instrument.transpose,
        "the patch being edited"
    );
    let present = |view: &crate::run::View| {
        view.panels
            .operators
            .iter()
            .map(|operator| operator.which)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        present(&now),
        present(&was),
        "which parts that patch is built from, and how many of them there are"
    );
    assert_eq!(
        (now.setup.chose_output, now.setup.chose_keyboard),
        (was.setup.chose_output, was.setup.chose_keyboard),
        "the equipment it was played through"
    );
    assert!(
        !now.lists.in_hand().edited,
        "a patch taken up again has not been edited since it was taken up"
    );
}

/// A patch whose file has gone comes back, reads as unnamed, and counts as having unsaved changes.
///
/// A saved patch is loaded and left unedited, the instrument is closed, the file is deleted, and
/// the instrument is reopened. It comes back holding the patch, reading as unnamed, and marked
/// edited, so that selecting another patch asks before discarding one that now exists nowhere else.
///
/// The warning compares against `as_saved`, the patch as last loaded or saved. When the file cannot
/// be read, `as_saved` must not be left equal to the patch being edited, which would declare it
/// identical to a file that does not exist.
///
/// The patch is kept and only its name lost, with no warning at start-up; the existing warning
/// fires at the moment something would be lost.
#[test]
fn a_patch_whose_file_has_gone_comes_back_with_something_to_lose() {
    let directory = phaisor_test_support::Scratch::new("ui-run-file-went-away");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = opened_on_my_sounds(&home);
    // A patch of its own, saved and then loaded, so the patch being edited is a named saved patch.
    state.patch_mut().transpose = semitones(-7);
    let _ = state.save_into("dee", None, Saving::New);
    let _ = state.load_saved(Side::Lower, "dee");
    assert!(
        !state.view(None).lists.in_hand().edited,
        "a patch just loaded has nothing to lose"
    );

    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");
    // The file is removed while the instrument is closed, which is the case under test.
    std::fs::remove_file(home.join(patches::MY_SOUNDS).join("dee.phaisor"))
        .expect("it can be removed");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);

    let screen = opened.view(None);
    assert_eq!(
        opened.patch().transpose,
        semitones(-7),
        "the patch itself must come back — it exists nowhere else now"
    );
    assert!(
        screen.lists.in_hand().row.is_none(),
        "and it must read unnamed, because no file on disk matches it"
    );
    assert!(
        screen.lists.in_hand().edited,
        "and it must count as having something to lose, or picking another patch throws it away \
         with no question asked"
    );
}

/// The upper split's patch comes back on reopening, not only the split point.
///
/// `ST.PLAY.19`. When the upper split's patch file has since been deleted, the upper split comes
/// back with no name rather than half set; the test asserts the name only.
#[test]
fn the_patch_on_the_upper_side_comes_back_and_a_missing_one_does_not_break_it() {
    let directory = phaisor_test_support::Scratch::new("ui-run-upper-remembered");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = opened_on_my_sounds(&home);
    // A patch of its own on the upper split, saved so there is something to come back to.
    two_patches(&mut state, Second::Unsaved);
    assert_eq!(
        name_of(&state, crate::run::Side::Upper).unwrap_or_default(),
        "MY SOUNDS/the one up top",
        "it is playing up there"
    );

    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);
    assert_eq!(
        name_of(&opened, crate::run::Side::Upper).unwrap_or_default(),
        "MY SOUNDS/the one up top",
        "the far side of the keyboard must come back playing what it was playing"
    );
    assert_eq!(
        opened.splits[crate::run::Side::Upper].patch.transpose,
        semitones(-12),
        "and it must be that patch rather than merely its name"
    );

    // A patch deleted since leaves the upper split with no name.
    std::fs::remove_file(home.join(patches::MY_SOUNDS).join("the one up top.phaisor"))
        .expect("it can be removed");
    let mut later = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &later.remembered());
    later.take_up(remembered);
    assert_eq!(
        name_of(&later, crate::run::Side::Upper).unwrap_or_default(),
        "",
        "a patch that is no longer there leaves the upper side as it opens"
    );
}

/// The waveform dials come back where they were left when a patch is saved and loaded, even at a
/// pure sine.
///
/// The dial positions are kept in the saved patch, because a better conversion could not do it: at
/// a pure sine there is no direction to have departed in, so converting the waveform back to dial
/// positions has nothing to work from and returns wherever the dials opened. The waveform itself
/// is unaffected (it has its own test); only the dial positions set would be lost, and nothing in
/// the waveform could recover them.
///
/// This drives save and load rather than the writer, because a test of the writer alone would
/// pass while the round trip lost the positions.
#[test]
fn the_waveform_dials_come_back_where_they_were_left_at_a_pure_sine() {
    let directory = phaisor_test_support::Scratch::new("ui-run-dials-come-back");

    let mut state = opened_on_my_sounds(&directory);
    // The instrument opens on the most sine-like waveform it can make, the case where the
    // conversion has nothing to go on. The dials are moved and the waveform deliberately left as it
    // is.
    let patch_before = *state.patch();
    for (slot, value) in [(1, 0.2), (2, 0.8)] {
        state.in_hand_mut().panels[0].set(slot, value);
    }
    let moved: Vec<f64> = (0..4)
        .map(|slot| state.in_hand().panels[0].value(slot))
        .collect();
    assert!(
        (moved[1] - 0.2).abs() < 1e-12 && (moved[2] - 0.8).abs() < 1e-12,
        "the dials must actually be where this test put them, and read {moved:?}"
    );

    let _ = state.save_into("plain", None, Saving::New);
    // Different dial positions before loading, so that loading must restore the saved ones rather
    // than find them already there.
    state.in_hand_mut().panels[0].set(1, 0.5);
    state.in_hand_mut().panels[0].set(2, 0.5);
    let _ = state.load_saved(Side::Lower, "plain");

    let after: Vec<f64> = (0..4)
        .map(|slot| state.in_hand().panels[0].value(slot))
        .collect();
    for slot in 0..4 {
        assert!(
            (after[slot] - moved[slot]).abs() < 1e-12,
            "dial {slot} came back at {} where it was left at {}: the whole set reads {after:?} \
             against {moved:?}",
            after[slot],
            moved[slot]
        );
    }
    assert_eq!(
        state.patch().operators[0].controls,
        patch_before.operators[0].controls,
        "and the patch itself must be untouched — at a pure sine these dials cannot change it"
    );
}

/// A patch file with no dial positions still loads, and its dial positions are computed from its
/// waveform controls.
///
/// Patch files written by anything other than the interface carry no dial positions, so a format
/// that could not read them would lose those patches.
#[test]
fn a_patch_saved_before_the_dials_were_kept_still_loads() {
    let directory = phaisor_test_support::Scratch::new("ui-run-dials-older-file");

    let mut state = opened_on_my_sounds(&directory);
    state.patch_mut().transpose = semitones(-5);
    // Saved as everything other than the interface saves: with no dial positions at all.
    phaisor_patch::save(
        state.patch(),
        &crate::patches::file_for(&directory.join(patches::MY_SOUNDS), "older"),
        Some("older"),
        None,
    )
    .expect("saving to a scratch directory works");

    let message = told(state.load_saved(Side::Lower, "older"));
    assert!(
        message.is_none(),
        "a patch with no dial positions must still load"
    );
    assert_eq!(
        state.patch().transpose,
        semitones(-5),
        "and must be the patch it was"
    );
    // Computed from the waveform controls.
    let expected = super::super::opening::handles_for(&state.patch().operators[0]);
    for slot in 0..4 {
        assert!(
            (state.in_hand().panels[0].value(slot) - expected.value(slot)).abs() < 1e-12,
            "dial {slot} must be worked out from the patch where the file carries none"
        );
    }
}

/// The upper split always holds a patch of its own; there is no state in which it plays whatever
/// the lower split plays.
///
/// The one command that could reach such a state is loading the empty name, which no saved patch
/// can have. It changes nothing, so a page that sent it would do nothing rather than empty the
/// upper split.
#[test]
fn the_far_side_always_holds_a_patch_of_its_own() {
    let directory = phaisor_test_support::Scratch::new("ui-run-upper-always-has-one");

    let mut state = opened_on_my_sounds(&directory);
    // The second patch is left on the lower split, as an unsaved change to the first.
    state.edit_side(crate::run::Side::Lower);
    two_patches(&mut state, Second::Unsaved);
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -12,
        "the upper side plays the patch chosen for it"
    );

    // The empty name, which the removed "none" row sent.
    let _ = state.load_saved(Side::Upper, "");
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -12,
        "an empty name must change nothing: there is no way to empty a side any more"
    );
    assert_eq!(
        name_of(&state, crate::run::Side::Upper).unwrap_or_default(),
        "MY SOUNDS/the one up top",
        "and the side must still be showing the patch it holds"
    );

    // Editing the lower split does not reach the upper one, which is what a patch of its own means.
    // Loading a patch onto the upper split moved the panels to the upper split, so they are moved
    // back first; otherwise this would edit the very patch it then reads.
    state.edit_side(crate::run::Side::Lower);
    state.patch_mut().transpose = semitones(7);
    assert_eq!(
        state.sound_of(Side::Upper).transpose.get(),
        -12,
        "editing the patch in hand must not move the other side's patch"
    );
}

/// Reopening gives the upper split the patch it was playing, not the lower split's.
///
/// `take_up` must not overwrite the remembered upper patch with the patch being edited, which would
/// bring the upper split back showing the right name and playing the wrong patch. The two splits
/// hold different patches here, because with one patch on both an overwrite would pass unseen.
///
/// The instrument is closed while the upper split is being edited. The test compares names and
/// transposes only; `each_split_reopens_with_its_own_waveform_dials` checks the waveform dials.
#[test]
fn reopening_gives_the_upper_side_its_own_patch_rather_than_the_one_below() {
    let directory = phaisor_test_support::Scratch::new("ui-run-upper-not-clobbered");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = opened_on_my_sounds(&home);
    // A different patch for the lower split, saved and loaded so that the instrument remembers
    // both splits.
    two_patches(&mut state, Second::LoadedBelow);

    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);

    assert_eq!(
        name_of(&opened, crate::run::Side::Upper).unwrap_or_default(),
        "MY SOUNDS/the one up top",
        "the far side must come back named as what it was playing"
    );
    assert_eq!(
        opened.sound_of(Side::Upper).transpose.get(),
        -12,
        "and it must play that patch rather than the one being edited below it"
    );
    // Read from the lower split by name, not from the patch being edited: the instrument comes back
    // on the split it was left on, here the upper one, so the patch in hand is the upper split's.
    assert_eq!(
        opened.splits[crate::run::Side::Lower].patch.transpose,
        semitones(5),
        "while the patch below is unchanged by any of this"
    );
}

/// Both splits come back named on reopening, not only the upper one.
///
/// `ST.PATCH.07` criterion 5: the player can read off the screen which patch each hand will play.
/// The test above asserts the upper split's name and both splits' patches but not the lower
/// split's name, so this asserts what the screen shows, through `name_shown`, rather than an inner
/// value the heading is derived from. The instrument is closed while the upper split is being
/// edited.
#[test]
fn both_sides_come_back_named_and_not_only_the_upper_one() {
    let directory = phaisor_test_support::Scratch::new("ui-run-both-names");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");

    let mut state = opened_on_my_sounds(&home);
    two_patches(&mut state, Second::LoadedBelow);

    assert_eq!(
        state.name_shown(crate::run::Side::Lower),
        "the one down below",
        "the lower heading must read its patch's name before the instrument is even closed"
    );

    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);

    assert_eq!(
        opened.name_shown(crate::run::Side::Upper),
        "the one up top",
        "the upper heading must read its patch's name after a close and a reopen"
    );
    assert_eq!(
        opened.name_shown(crate::run::Side::Lower),
        "the one down below",
        "and the lower heading must read its patch's name after a close and a reopen too"
    );
}

/// Each split's waveform dials reopen where that split's were left, and neither split's waveform
/// changes until a dial is moved.
///
/// `ST.PLAY.19`, `CAP.UI.REMEMBER`. The two splits' dials are left at different positions, so
/// dials taken up from the other split read differently from where they were left. The upper
/// split's are left at a pure sine with Bearing and Tilt moved, where working the dials out from
/// the waveform cannot recover them, so dials worked out rather than remembered read differently
/// too. The instrument is closed with each split being edited in turn.
///
/// After reopening, each split is shown and its first operator's dials are read as the screen
/// draws them. Then one dial is moved to the position it already reads. That lays all four out
/// again from where they sit, so dials in the wrong place change the waveform at that moment;
/// dials in the right place give back exactly the waveform that was left.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "dials reopened must be exactly the dials left, and the two splits need only differ at all"
)]
fn each_split_reopens_with_its_own_waveform_dials() {
    use crate::run::Side;
    for closed_on in [Side::Upper, Side::Lower] {
        let directory = phaisor_test_support::Scratch::new("ui-run-dials-each-split");
        let home = directory.join("patches");
        std::fs::create_dir_all(&home).expect("a temporary directory can be made");
        let fresh = || opened_on_my_sounds(&home);
        // The dials as the screen draws them and the waveform they play, on one split's first
        // operator.
        let shown_on = |state: &mut Setting, side: Side| {
            state.edit_side(side);
            (
                state.view(None).panels.operators[0].controls,
                state.patch().operators[0].controls,
            )
        };

        let mut state = fresh();
        // A split point with keys on both sides, so both splits can be edited and the panels come
        // back on the split they were left on.
        state.split_point = crate::instrument::set_split_point(state.split_point, 4);
        // Departure and Bearing moved on the lower split; Bearing and Tilt on the upper, whose
        // Departure stays at the sine. Each to a step its reading shows.
        state.edit_side(Side::Lower);
        state.move_control(op(1), 1, 0.2);
        state.move_control(op(1), 2, 0.8);
        state.edit_side(Side::Upper);
        state.move_control(op(1), 2, 0.3);
        state.move_control(op(1), 3, 0.7);
        let lower_left = shown_on(&mut state, Side::Lower);
        let upper_left = shown_on(&mut state, Side::Upper);
        assert_ne!(
            lower_left.0, upper_left.0,
            "the two splits' dials must differ, or dials taken from the wrong split would pass"
        );
        state.edit_side(closed_on);
        crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

        let mut opened = fresh();
        let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
        opened.take_up(remembered);
        assert!(
            (opened.editing == closed_on),
            "closed on the {closed_on:?} split, it must reopen there"
        );

        for (side, (dials, waveform)) in [(Side::Upper, upper_left), (Side::Lower, lower_left)] {
            let (dials_now, waveform_now) = shown_on(&mut opened, side);
            assert_eq!(
                dials_now, dials,
                "closed on the {closed_on:?} split: the {side:?} split's dials must reopen where \
                 they were left"
            );
            assert_eq!(
                waveform_now, waveform,
                "closed on the {closed_on:?} split: the {side:?} split's waveform must reopen as it \
                 was left"
            );
            opened.move_control(op(1), 1, dials_now[1]);
            assert_eq!(
                opened.patch().operators[0].controls,
                waveform,
                "closed on the {closed_on:?} split: moving the {side:?} split's Departure to where \
                 it already reads must leave its waveform as it was left"
            );
        }
    }
}

/// An upper split that reopens with no patch file of its own takes the lower split's dials along
/// with the lower split's patch.
///
/// `CAP.UI.REMEMBER`. Where the upper split's own file (`current-upper.phaisor`) is missing,
/// `take_up` gives the upper split a copy of the lower split's patch. Copying the patch alone would
/// leave the upper split's dials and ratio bands as a fresh instrument opens them, reading the
/// opening sine over the lower split's waveform, and moving one would change it.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the dials are carried across unchanged, so exact equality is the claim"
)]
fn an_upper_split_given_the_lower_patch_takes_its_dials_too() {
    use crate::run::Side;
    let directory = phaisor_test_support::Scratch::new("ui-run-dials-no-upper-file");
    let home = directory.join("patches");
    std::fs::create_dir_all(&home).expect("a temporary directory can be made");
    let fresh = || opened_on_my_sounds(&home);

    let mut state = fresh();
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    state.edit_side(Side::Lower);
    state.move_control(op(1), 1, 0.2);
    state.move_control(op(1), 2, 0.8);
    // A ratio away from the opening one, so that ratio bands left behind show up as well.
    state.set_pitch_bands(op(1), 3, 0.0, 0.0);
    let lower = (
        state.view(None).panels.operators[0].controls,
        state.patch().operators[0].controls,
        state.in_hand().pitch_bands[0],
    );
    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");
    std::fs::remove_file(crate::settings::patch_file(&directory, Side::Upper))
        .expect("the upper split's file was written, and can be removed");

    let mut opened = fresh();
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    assert!(
        remembered.splits.upper.patch.is_none(),
        "with its file gone, the upper split must come back with no patch of its own"
    );
    opened.take_up(remembered);
    opened.edit_side(Side::Upper);
    assert_eq!(
        opened.patch().operators[0].controls,
        lower.1,
        "the upper split must be given the lower split's patch, which is the case under test"
    );
    let dials = opened.view(None).panels.operators[0].controls;
    assert_eq!(
        dials, lower.0,
        "the upper split must take the lower split's dials with its patch"
    );
    assert_eq!(
        opened.in_hand().pitch_bands[0],
        lower.2,
        "and its ratio bands with its tuning"
    );
    opened.move_control(op(1), 1, dials[1]);
    assert_eq!(
        opened.patch().operators[0].controls,
        lower.1,
        "moving the upper split's Departure to where it reads must leave its waveform as it was"
    );
}

/// A freshly opened instrument has no unsaved changes and does not claim otherwise.
///
/// `Setting::default` must take its reference copy of the patch after computing each operator's
/// headroom, as `start_afresh` does: taken before, the patch would differ from its own reference
/// copy before anything was touched, and selecting a saved patch would warn of losing changes that
/// do not exist.
#[test]
fn a_freshly_opened_instrument_has_nothing_at_stake() {
    let opened = Setting::default();

    assert!(
        !opened.in_hand().edited(),
        "a freshly opened instrument reads as edited before anybody has touched it, so it warns \
         about losing work that does not exist"
    );
    assert_eq!(
        opened.name_shown(opened.editing),
        "(unnamed)",
        "the opening patch has no name, which is a different thing from having been changed"
    );
}

/// A patch edited and not saved is still unsaved after the instrument is closed and reopened, and
/// its heading reads its name with `(edited)`.
///
/// Remembering only the patch being edited and the file it came from, with nothing saying the two
/// differ, would bring it back as identical to the saved file; selecting another patch would then
/// discard the edits without a question.
///
/// This drives the sequence the running instrument drives (`remembered`, `settings::save`,
/// `settings::load`, then `take_up`) rather than setting the state directly.
#[test]
fn a_patch_edited_and_not_saved_is_still_unsaved_after_a_reopen() {
    let directory = phaisor_test_support::Scratch::new("ui-run-still-unsaved");
    let home = directory.join("patches");

    let mut state = opened_on_my_sounds(&home);
    let _ = state.save_into("alpha", None, Saving::New);
    assert_eq!(
        state.name_shown(state.editing),
        "alpha",
        "the patch just saved is the one in hand"
    );

    // One dial dragged, and nothing saved afterwards. These are the two lines the `set_control`
    // command runs, in its order: the handle moves and the waveform follows from it, never the
    // other way.
    state.in_hand_mut().panels[0].set(1, 0.1);
    state.patch_mut().operators[0].controls = state.in_hand().panels[0].as_controls();
    assert!(
        state.in_hand().edited(),
        "moving a control changes the patch"
    );
    assert_eq!(
        state.name_shown(state.editing),
        "alpha (edited)",
        "and an edited patch keeps its name and says it has been changed"
    );

    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);

    assert!(
        opened.in_hand().edited(),
        "the instrument came back believing the patch had been saved, so the warning that stops a \
         player losing work will never come"
    );
    assert_eq!(
        opened.name_shown(opened.editing),
        "alpha (edited)",
        "and it says the patch has been changed rather than reading as the saved patch, which \
         would tell the player their edits were safe"
    );
}

/// A patch saved and left unedited still reads as its own name, and as unedited, after a close and
/// reopen.
///
/// The other half of the test above: declaring everything edited would pass that one, and every
/// load would then ask an unnecessary question, which trains the player to ignore it, as
/// `ST.PATCH.06` criterion 5 warns.
#[test]
fn a_patch_saved_and_left_alone_still_reads_as_its_own_name_after_a_reopen() {
    let directory = phaisor_test_support::Scratch::new("ui-run-left-alone");
    let home = directory.join("patches");

    let mut state = opened_on_my_sounds(&home);
    state.in_hand_mut().panels[0].set(1, 0.2);
    state.patch_mut().operators[0].controls = state.in_hand().panels[0].as_controls();
    let _ = state.save_into("beta", None, Saving::New);
    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);

    assert!(
        !opened.in_hand().edited(),
        "a patch saved and left alone came back reading as edited"
    );
    assert_eq!(
        opened.name_shown(opened.editing),
        "beta",
        "and stopped showing the name it was saved under"
    );
}

/// A remembered patch whose file has since gone comes back with no name.
///
/// The instrument cannot say the patch being edited matches a saved file it cannot read, so it
/// shows the patch as unnamed. The patch itself is not lost: it comes back exactly as it was left.
#[test]
fn a_remembered_patch_whose_file_has_gone_comes_back_unnamed() {
    let directory = phaisor_test_support::Scratch::new("ui-run-file-gone");
    let home = directory.join("patches");

    let mut state = opened_on_my_sounds(&home);
    state.in_hand_mut().panels[0].set(1, 0.3);
    state.patch_mut().operators[0].controls = state.in_hand().panels[0].as_controls();
    let _ = state.save_into("gamma", None, Saving::New);
    let was = *state.patch();
    crate::settings::tests::save(&state.remembered(), &directory).expect("it can be written");

    // The player's library is emptied between one session and the next.
    std::fs::remove_dir_all(&home).expect("the library can be emptied");

    let mut opened = opened_on_my_sounds(&home);
    let (remembered, _) = crate::settings::tests::load(&directory, &opened.remembered());
    opened.take_up(remembered);

    assert_eq!(
        opened.name_shown(opened.editing),
        "(unnamed)",
        "the instrument named a saved patch it cannot read"
    );
    // The operator being edited is compared, not the whole patch. A saved file holds only the
    // operators present, so the five absent ones come back at the format's defaults rather than at
    // the values the instrument sets up in memory. That holds for loading any saved patch;
    // comparing the whole patch would assert against the file format.
    assert_eq!(
        opened.patch().operators[0],
        was.operators[0],
        "and the patch in hand must still be the one the player left, whatever its name"
    );
    assert_eq!(
        opened.patch().present,
        was.present,
        "with the same parts present"
    );
}

/// `ST.PATCH.11` criterion 5: closed with a bank and a patch on each split, the instrument opens on
/// the same bank and patch on each split.
#[test]
fn each_side_comes_back_on_its_bank_and_patch() {
    let home = patch_directory("comes-back");
    let settings = phaisor_test_support::Scratch::new("ui-library-comes-back-settings");
    for bank in ["Pads", "Basses"] {
        phaisor_patch::banks::create(&home, bank).expect("made");
    }
    let mut state = opened_on(&home);
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    let _ = state.show_bank(Side::Upper, "Pads");
    state.patch_mut().transpose = semitones(7);
    let _ = state.save_into("UP HIGH", None, Saving::New);
    let _ = state.show_bank(Side::Lower, "Basses");
    let _ = state.load_saved(Side::Lower, "DOES NOT EXIST");
    state.edit_side(Side::Lower);
    state.patch_mut().transpose = semitones(-12);
    let _ = state.save_into("DOWN LOW", None, Saving::New);
    settings::tests::save(&state.remembered(), &settings).expect("remembered");

    let mut again = opened_on(&home);
    let (was, _) = settings::tests::load(&settings, &again.remembered());
    again.take_up(was);
    let screen = again.view(None);
    assert_eq!(
        (
            screen.lists.splits.upper.bank.as_str(),
            screen.lists.splits.lower.bank.as_str()
        ),
        ("Pads", "Basses")
    );
    assert_eq!(screen.lists.splits.upper.named, "UP HIGH");
    assert_eq!(screen.lists.splits.lower.named, "DOWN LOW");
    assert_eq!(screen.lists.splits.upper.row, Some(0));
    assert_eq!(screen.lists.splits.lower.row, Some(0));
}

/// `ST.PATCH.11` criterion 5, for a bank only viewed: a bank shown in a list while the patch being
/// edited is from another bank is the bank the list shows after a restart.
#[test]
fn a_bank_only_looked_at_comes_back() {
    let home = patch_directory("looked-at");
    let settings = phaisor_test_support::Scratch::new("ui-library-looked-at-settings");
    for bank in ["Pads", "Basses"] {
        phaisor_patch::banks::create(&home, bank).expect("made");
    }
    let mut state = opened_on(&home);
    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    let first = phaisor_patch::home::built_in()[0]
        .name
        .trim_end_matches(".phaisor")
        .to_owned();
    let _ = state.load_saved(Side::Lower, &first);
    let _ = state.show_bank(Side::Upper, "Pads");
    let _ = state.show_bank(Side::Lower, "Basses");
    settings::tests::save(&state.remembered(), &settings).expect("remembered");

    let mut again = opened_on(&home);
    let (was, _) = settings::tests::load(&settings, &again.remembered());
    again.take_up(was);
    let screen = again.view(None);
    assert_eq!(
        (
            screen.lists.splits.upper.bank.as_str(),
            screen.lists.splits.lower.bank.as_str()
        ),
        ("Pads", "Basses")
    );
}
