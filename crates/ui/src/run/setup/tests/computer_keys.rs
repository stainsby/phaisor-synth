//! The computer keyboard: it plays only while it is on, and a missing MIDI input does not stop it.

use super::NO_SUCH_KEYBOARD;
use crate::run::Setting;
use crate::run::setup::keyboard_to_remember;
use crate::run::test_support::{DISCARD, playing_into_the_discard_output, told};

/// The computer keyboard plays only while it is switched on, and a key release always gets
/// through. `ST.PLAY.24`. Drives the method the `computer_key` command calls, on an instrument
/// playing into the discard output with no MIDI input, the case the setting exists for.
#[test]
fn the_computer_keyboard_plays_only_while_it_is_on() {
    let mut state = Setting::default();
    assert!(!state.computer_keys, "it opens off");
    assert!(
        !state.computer_key(60, 100, true),
        "with nothing playing, nothing is sent"
    );

    state.playing = Some(playing_into_the_discard_output(&state));

    assert!(
        !state.computer_key(60, 100, true),
        "off: a key-down is not sent"
    );
    assert!(
        state.computer_key(60, 0, false),
        "off: a key-up is still sent"
    );

    state.computer_keys = true;
    assert!(state.computer_key(60, 100, true), "on: a key-down is sent");
    assert!(state.computer_key(60, 0, false), "on: a key-up is sent");
    assert!(
        !state.computer_key(60, 0, true),
        "a key-down at no velocity is not a note"
    );
    assert!(
        !state.computer_key(128, 100, true),
        "a note outside MIDI's range is ignored"
    );

    if let Some(instrument) = state.playing.take() {
        instrument.stop();
    }
}

/// With the computer keyboard on, a MIDI input that will not open does not stop the instrument
/// starting, and starting without a MIDI input never replaces the remembered MIDI input with none.
/// `ST.PLAY.24`, through what the `start_playing` command does.
///
/// A MIDI input name that matches nothing stands in for a controller that is not attached: it fails
/// to open on any machine. With the switch off the instrument does not start; with it on, it starts
/// with no MIDI input.
#[test]
fn a_missing_midi_input_does_not_stop_the_computer_keyboard() {
    use phaisor_io::midi::NO_PORT;

    let discard = Some(DISCARD.to_owned());
    let nowhere = Some(NO_SUCH_KEYBOARD.to_owned());

    let mut off = Setting::default();
    let said = told(off.start_playing(discard.clone(), nowhere.clone()));
    assert!(
        off.playing.is_none(),
        "with the switch off, a keyboard that will not open stops the start"
    );
    assert!(
        said.as_deref()
            .is_some_and(|said| said.contains("keyboard") || said.contains("MIDI")),
        "the start must fail at the MIDI input, which needs ALSA's null output to open, but it \
         said {said:?}"
    );

    let mut on = Setting {
        computer_keys: true,
        ..Setting::default()
    };
    let said = told(on.start_playing(discard, nowhere.clone()));
    assert!(
        on.playing.is_some(),
        "with the switch on, the instrument starts with no MIDI input, but it said {said:?}"
    );
    assert_eq!(
        on.playing.as_ref().map(phaisor_io::run::Instrument::port),
        Some(NO_PORT),
        "it is playing from no MIDI input"
    );
    assert_eq!(
        on.keyboard, nowhere,
        "what the player chose is kept, so the controller is found when it is plugged in"
    );
    if let Some(instrument) = on.playing.take() {
        instrument.stop();
    }

    assert_eq!(
        keyboard_to_remember(None, NO_PORT),
        None,
        "no MIDI input is never remembered"
    );
    assert_eq!(
        keyboard_to_remember(None, "KeyLab mkII 61 MIDI"),
        Some("KeyLab mkII 61 MIDI".to_owned()),
        "a port the instrument opened by itself is remembered"
    );
}
