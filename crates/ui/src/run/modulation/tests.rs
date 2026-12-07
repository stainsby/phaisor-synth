//! Tests for the LFO and the pitch envelope on the Instrument pane.
//! `CAP.UI.PERFORMANCE.INSTRUMENT`.

use crate::convert::count_to_f64;
use crate::patches::Saving;
use crate::run::test_support::told;
use phaisor_engine::graph::OPERATORS;
use phaisor_engine::lfo::AmpModSensitivity;
use phaisor_engine::op::Tuning;

use crate::envelope::Part;
use crate::instrument::{LfoPart, pitch_envelope_at};
use crate::run::Setting;
use crate::run::test_support::{op, opened_on_my_sounds};
use crate::side::Side;

/// The LFO's five settings as its dials show them.
fn lfo_settings(view: &crate::run::View) -> Vec<u8> {
    view.instrument
        .lfo
        .dials
        .iter()
        .map(|dial| dial.setting)
        .collect()
}

/// The pitch envelope's eight settings as the pane shows them.
fn pitch_envelope_settings(view: &crate::run::View) -> Vec<u8> {
    view.instrument
        .pitch_envelope
        .dials
        .iter()
        .map(|dial| dial.setting)
        .collect()
}

/// A patch loaded from a file puts its own LFO and pitch envelope settings on the Instrument panel.
///
/// The panel is where those settings are read as well as set, and its controls could all work
/// while a loaded patch's settings never reached them. So this saves a patch carrying settings,
/// loads it through the commands the interface uses, and checks that the screen shows what the
/// file holds and that the audio thread is given the same.
#[test]
fn a_loaded_patch_puts_its_oscillator_and_pitch_envelope_on_the_pane() {
    let directory = phaisor_test_support::Scratch::new("ui-run-pane-round-trip");

    let mut state = opened_on_my_sounds(&directory);
    // A patch with LFO modulation and a pitch envelope, with all of these settings away from their
    // opening values.
    for (part, value) in [(0, 55.0), (1, 22.0), (2, 66.0), (3, 5.0), (4, 44.0)] {
        state.move_lfo(part, value);
    }
    state.choose_lfo_shape(2);
    state.set_lfo_restarts(true);
    for part in 0..Part::ALL.len() {
        state.move_pitch_envelope(part, 30.0 + count_to_f64(part));
    }
    let before = state.view(None);
    assert!(told(state.save_into("a-moving-sound", None, Saving::New)).is_none());

    // A fresh instrument, which opens with a flat pitch envelope, then loads that file.
    let mut fresh = opened_on_my_sounds(&directory);
    assert!(fresh.patch().pitch_envelope.moves_nothing());
    assert!(told(fresh.load_saved(Side::Lower, "a-moving-sound")).is_none());
    let after = fresh.view(None);

    assert_eq!(
        lfo_settings(&after),
        lfo_settings(&before),
        "the loaded patch's oscillator did not reach the pane"
    );
    assert_eq!(after.instrument.lfo.shape, before.instrument.lfo.shape);
    assert_eq!(after.instrument.lfo.sync, before.instrument.lfo.sync);
    assert_eq!(
        pitch_envelope_settings(&after),
        pitch_envelope_settings(&before),
        "the loaded patch's pitch envelope did not reach the pane"
    );
    // What is on the panel is what the audio thread is given, the other half of the path.
    for part in 0..LfoPart::ALL.len() {
        assert_eq!(
            LfoPart::ALL[part].at(fresh.voice_in_hand().lfo),
            after.instrument.lfo.dials[part].setting,
            "oscillator setting {part} on the pane is not what is played"
        );
    }
    for part in 0..Part::ALL.len() {
        assert_eq!(
            pitch_envelope_at(fresh.voice_in_hand().pitch_envelope, Part::ALL[part]),
            after.instrument.pitch_envelope.dials[part].setting,
            "pitch envelope setting {part} on the pane is not what is played"
        );
    }

    let _ = std::fs::remove_dir_all(&directory);
}

/// The Instrument panel says which of its dials currently change nothing.
///
/// Some of its dials can be turned to no effect, depending on what else is set. A dial that
/// silently does nothing looks broken, so the instrument works it out and the page greys the dial
/// out and says why.
#[test]
fn the_pane_says_which_of_its_dials_currently_change_nothing() {
    // On the patch the instrument opens with, neither LFO depth is idle: pitch modulation
    // sensitivity and the operators' amplitude modulation sensitivity are both up, so raising
    // either depth does something.
    let opening = Setting::default().view(None);
    assert!(
        !opening.instrument.lfo.pitch_idle,
        "the pitch depth must do something on the patch the instrument opens with"
    );
    assert!(
        !opening.instrument.lfo.amp_idle,
        "the loudness depth must do something on the patch the instrument opens with"
    );
    // The sensitivity itself is idle, correctly: with the pitch depth beside it at 0 there is no
    // modulation for it to scale.
    assert!(opening.instrument.lfo.sensitivity_idle);
    assert!(
        opening.instrument.lfo.level_idle,
        "no depth means nothing for an operator to follow"
    );

    // Setting a sensitivity to 0 makes the depth it scales idle again, the rule the panel draws.
    let mut state = Setting::default();
    state.move_lfo(3, 0.0);
    assert!(
        state.view(None).instrument.lfo.pitch_idle,
        "with the sensitivity at nothing, the pitch dial moves the pitch nowhere"
    );

    let mut state = Setting::default();
    for place in 0..OPERATORS {
        state.patch_mut().operators[place].amp_mod_sensitivity = AmpModSensitivity::NONE;
    }
    assert!(
        state.view(None).instrument.lfo.amp_idle,
        "with no operator following, the loudness dial changes nothing"
    );

    // An operator that is not present does not count.
    let mut state = Setting::default();
    state.patch_mut().present = [false; OPERATORS];
    for place in 0..OPERATORS {
        state.patch_mut().operators[place].amp_mod_sensitivity = AmpModSensitivity::NONE;
    }
    state.patch_mut().operators[1].amp_mod_sensitivity =
        AmpModSensitivity::new(3).expect("three is one of the four settings");
    assert!(
        state.view(None).instrument.lfo.amp_idle,
        "an operator that is not present cannot make the loudness dial do anything"
    );

    // On the opening patch, raising the pitch depth alone makes the LFO modulate the pitch.
    let mut state = Setting::default();
    state.move_lfo(2, 60.0);
    assert!(
        !state.voice_in_hand().lfo.moves_nothing(),
        "the depth alone must be enough to make the LFO modulate the pitch"
    );
}

/// The pitch envelope's All Ops switch. Turned off, each operator keeps what it was playing: one
/// at a ratio takes the shared pitch envelope, one at a fixed frequency a flat one. The dials then
/// move only the selected operator's own. Turned back on, every operator takes the selected
/// operator's.
#[test]
fn the_pitch_envelopes_all_ops_switch_gives_each_operator_its_own_and_back() {
    use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
    let mut state = Setting::default();
    state.add_operator();
    state.add_operator();
    state.patch_mut().operators[2].tuning =
        Tuning::fixed(phaisor_engine::op::Frequency::new(300.0).expect("a real pitch"));
    state.move_pitch_envelope(0, 0.9);
    let shared = state.patch().pitch_envelope;
    assert_ne!(
        shared,
        PitchEnvelope::FLAT,
        "the dial moved the shared envelope"
    );
    assert!(
        state.view(None).instrument.pitch_envelope.all_ops,
        "All Ops opens on"
    );

    state.set_pitch_envelope_all_ops(false);
    let own = state
        .patch()
        .own_pitch_envelopes
        .expect("each operator has its own");
    assert_eq!(own[0], shared);
    assert_eq!(own[1], shared);
    assert_eq!(
        own[2],
        PitchEnvelope::FLAT,
        "a fixed operator takes a flat one"
    );
    assert!(!state.view(None).instrument.pitch_envelope.all_ops);

    // The dials now move the selected operator alone.
    state.selected = op(2);
    state.move_pitch_envelope(4, 0.1);
    let own = state.patch().own_pitch_envelopes.expect("still its own");
    assert_ne!(
        own[1], shared,
        "the operator in hand's own envelope did not move"
    );
    assert_eq!(own[0], shared, "another operator's envelope moved");
    assert_eq!(
        state.patch().pitch_envelope,
        shared,
        "the shared envelope moved"
    );
    assert_eq!(
        state.view(None).instrument.pitch_envelope.dials[4].setting,
        pitch_envelope_at(own[1], Part::ALL[4]),
        "the dials do not show the operator in hand's own envelope"
    );

    // On again: every operator takes the selected operator's.
    state.set_pitch_envelope_all_ops(true);
    assert_eq!(state.patch().own_pitch_envelopes, None);
    assert_eq!(state.patch().pitch_envelope, own[1]);
}

/// A pitch envelope setting the page names past the eighth changes nothing at all, by
/// `CAP.UI.PERFORMANCE.INSTRUMENT`'s rule, whether the operators share one envelope or each has
/// its own.
#[test]
fn a_pitch_envelope_setting_that_does_not_exist_changes_nothing() {
    for all_ops in [true, false] {
        let mut state = Setting::default();
        state.set_pitch_envelope_all_ops(all_ops);
        let before = *state.patch();
        for part in [8, 9, usize::MAX] {
            state.move_pitch_envelope(part, 12.0);
        }
        assert_eq!(
            *state.patch(),
            before,
            "a pitch envelope setting that does not exist must change nothing"
        );
    }
}
