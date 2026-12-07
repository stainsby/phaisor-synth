//! Starting on the devices chosen: a device that opens is switched to, and one that will not
//! open leaves the instrument playing as it was.

use super::NO_SUCH_KEYBOARD;
use crate::run::Setting;
use crate::run::test_support::{DISCARD, told};

/// A start that fails says so in one sentence ending in one full stop, whether or not the fault's
/// own words end in one: never "Could not start: Audio output … not found. Check it is connected
/// and switched on..".
///
/// Two failures that need no device: an audio output no machine has, whose fault ends in a full
/// stop; and a MIDI input no machine has, whose fault ends in one where no MIDI input is attached
/// and in a list of the inputs where some are.
#[test]
fn a_start_that_fails_says_so_in_one_sentence() {
    let mut state = Setting::default();
    let mut said = vec![told(
        state.start_playing(Some("an output no machine has".to_owned()), None),
    )];
    said.push(told(state.start_playing(
        Some(DISCARD.to_owned()),
        Some(NO_SUCH_KEYBOARD.to_owned()),
    )));
    for message in said {
        let message = message.expect("a failed start says why");
        println!("{message}");
        assert!(
            message.starts_with("Could not start: "),
            "the start failed: {message:?}"
        );
        assert!(
            message.ends_with('.') && !message.ends_with(".."),
            "a failed start ends in one full stop: {message:?}"
        );
    }
}

/// An instrument with the computer keyboard on, so that it starts with no MIDI input when the one
/// named will not open, and a test of the audio output needs no MIDI hardware.
fn needing_no_midi_input() -> Setting {
    Setting {
        computer_keys: true,
        ..Setting::default()
    }
}

/// The audio output the instrument is playing through, as the instrument reports it, or `None`
/// where it is not playing.
fn playing_through(state: &Setting) -> Option<String> {
    state
        .playing
        .as_ref()
        .map(|instrument| instrument.device().to_owned())
}

/// Stop whatever a test left playing, so its device is released.
fn stop(state: &mut Setting) {
    if let Some(instrument) = state.playing.take() {
        instrument.stop();
    }
}

/// Choosing an audio output that opens switches to it, and a second choice switches again: the
/// guarantee `CAP.UI.SETUP.DEVICES.CHOOSE` exists for. Drives what the `start_playing` command
/// does.
///
/// The one output a test may open is ALSA's null output, so the second choice names it in other
/// words, as the player may: what is checked is that the instrument follows the choice and
/// remembers it, not which hardware answers. A switch between two real outputs is checked by a
/// person, at a machine with both connected.
#[test]
fn choosing_a_device_that_works_switches_to_it() {
    let mut state = needing_no_midi_input();
    let first =
        told(state.start_playing(Some(DISCARD.to_owned()), Some(NO_SUCH_KEYBOARD.to_owned())));
    assert_eq!(first, None, "the first output opened, and nothing is said");
    assert_eq!(state.output.as_deref(), Some(DISCARD));
    let opened = playing_through(&state).expect("it is playing");
    assert!(opened.starts_with(DISCARD), "it plays through {opened}");

    let other_words = "discard all samples (playback)";
    let second = told(state.start_playing(
        Some(other_words.to_owned()),
        Some(NO_SUCH_KEYBOARD.to_owned()),
    ));
    assert_eq!(
        second, None,
        "the second output opened, and nothing is said"
    );
    assert_eq!(
        state.output.as_deref(),
        Some(other_words),
        "the instrument should follow the second choice, not stay on the first"
    );
    assert!(playing_through(&state).is_some(), "it is still playing");
    stop(&mut state);
}

/// An audio output that will not open leaves the one in use playing, and the refusal names the
/// output that failed (`ST.PLAY.04` criterion 4). Drives what the `start_playing` command does.
#[test]
fn a_device_that_will_not_open_leaves_the_old_one_working() {
    let mut state = needing_no_midi_input();
    let _ = state.start_playing(Some(DISCARD.to_owned()), Some(NO_SUCH_KEYBOARD.to_owned()));
    let before = playing_through(&state).expect("the null output opened");

    let said = told(state.start_playing(
        Some("a device that is not there".to_owned()),
        Some(NO_SUCH_KEYBOARD.to_owned()),
    ))
    .expect("a failed start says why");
    assert!(
        said.starts_with("Could not start: ") && said.contains("a device that is not there"),
        "the reason must name the output that failed, and said: {said}"
    );
    assert_eq!(
        playing_through(&state),
        Some(before),
        "the instrument must keep the output it had rather than be left with none"
    );
    assert_eq!(
        state.output.as_deref(),
        Some(DISCARD),
        "silently falling back or dropping the working output is what criterion 4 forbids"
    );
    stop(&mut state);
}

/// The same rule holds for the MIDI input: one that will not open leaves the instrument playing
/// as it was, and the MIDI input it remembers is unchanged.
///
/// The instrument first starts with the computer keyboard on, so the MIDI input named is
/// remembered while the instrument plays from none. With the computer keyboard off, a second MIDI
/// input that will not open then stops the start, as an unattached controller does.
#[test]
fn a_keyboard_that_will_not_open_leaves_the_old_one_working() {
    let mut state = needing_no_midi_input();
    let _ = state.start_playing(Some(DISCARD.to_owned()), Some(NO_SUCH_KEYBOARD.to_owned()));
    let before = playing_through(&state).expect("the null output opened");
    let port = |state: &Setting| {
        state
            .playing
            .as_ref()
            .map(|playing| playing.port().to_owned())
    };
    let reading = port(&state);
    assert_eq!(
        reading.as_deref(),
        Some(phaisor_io::midi::NO_PORT),
        "the MIDI input named never opened, so none is read"
    );

    state.computer_keys = false;
    let said = told(state.start_playing(Some(DISCARD.to_owned()), Some("gone".to_owned())));
    assert!(
        said.as_deref().is_some_and(|said| said.contains("gone")),
        "the refusal names the MIDI input that failed: {said:?}"
    );
    assert_eq!(
        playing_through(&state),
        Some(before),
        "still playing as it was"
    );
    assert_eq!(
        port(&state),
        reading,
        "still reading the MIDI input it read before"
    );
    assert_eq!(state.keyboard.as_deref(), Some(NO_SUCH_KEYBOARD));
    stop(&mut state);
}

/// A failure with nothing playing leaves nothing playing, and nothing remembered in place of what
/// was.
#[test]
fn failing_with_nothing_in_use_reports_nothing_still_in_use() {
    let mut state = needing_no_midi_input();
    let remembered = state.output.clone();
    let said = told(state.start_playing(
        Some("anything".to_owned()),
        Some(NO_SUCH_KEYBOARD.to_owned()),
    ));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.starts_with("Could not start: ")),
        "a failed start says so: {said:?}"
    );
    assert_eq!(
        playing_through(&state),
        None,
        "nothing is reported as playing"
    );
    assert!(!state.setup_view().playing);
    assert_eq!(state.output, remembered);
}

/// What a stand-in opener was asked to open, in order, and how many of its openings it refuses
/// before it opens the null output for real. It stands in for an audio device that one program at
/// a time may hold, which this machine's tests cannot open.
struct Opener {
    refusals: usize,
    asked: std::cell::RefCell<Vec<String>>,
}

impl Opener {
    fn refusing(refusals: usize) -> Self {
        Self {
            refusals,
            asked: std::cell::RefCell::default(),
        }
    }

    fn open(
        &self,
        output: &phaisor_io::audio::Output,
        _keyboard: &phaisor_io::midi::Keyboard,
        lower: &phaisor_io::sound::Sound,
        upper: &phaisor_io::sound::Sound,
    ) -> Result<phaisor_io::run::Instrument, phaisor_io::run::Error> {
        let mut asked = self.asked.borrow_mut();
        asked.push(match output {
            phaisor_io::audio::Output::Named(name) => name.clone(),
            phaisor_io::audio::Output::SystemDefault => String::new(),
        });
        if asked.len() <= self.refusals {
            return Err(phaisor_io::run::Error::Audio(
                phaisor_io::audio::Error::NoDevice {
                    wanted: "a device another instrument holds".to_owned(),
                },
            ));
        }
        phaisor_io::run::start(output, &phaisor_io::midi::Keyboard::Nothing, lower, upper)
    }

    fn asked(&self) -> Vec<String> {
        self.asked.borrow().clone()
    }
}

/// An instrument playing through the null output, started for real.
fn playing_on_the_discard_output() -> Setting {
    let mut state = needing_no_midi_input();
    let first = told(state.start_playing(Some(DISCARD.to_owned()), None));
    assert_eq!(first, None, "the null output opened");
    state
}

/// Choosing the audio output already playing, at a new sample rate say, opens it again even where
/// the device refuses a second program while the first holds it: the old instrument is let go and
/// the opening tried once more. `CAP.UI.SETUP.DEVICES.CHOOSE`.
///
/// The output is chosen by the device's own name, which the list's label for it begins with.
#[test]
fn choosing_the_output_already_playing_lets_it_go_and_tries_again() {
    let mut state = playing_on_the_discard_output();
    let device = playing_through(&state).expect("it is playing");
    let opener = Opener::refusing(1);
    let said = told(state.start_playing_with(
        Some(device.clone()),
        None,
        |output, keyboard, lower, upper| opener.open(output, keyboard, lower, upper),
    ));
    assert_eq!(said, None, "the second try opened, and nothing is said");
    assert_eq!(
        opener.asked(),
        vec![device.clone(), device.clone()],
        "the device is tried while the old instrument holds it, and once more after"
    );
    assert_eq!(
        playing_through(&state),
        Some(device.clone()),
        "it is playing"
    );
    assert!(
        state.granted.is_some(),
        "the rate granted is read from the new instrument"
    );
    assert_eq!(state.output, Some(device));
    stop(&mut state);
}

/// A different audio output that will not open is tried once, and the old one is never let go.
#[test]
fn a_different_output_that_will_not_open_is_tried_once_and_the_old_one_kept() {
    let mut state = playing_on_the_discard_output();
    let before = playing_through(&state);
    let opener = Opener::refusing(usize::MAX);
    let said = told(state.start_playing_with(
        Some("another output".to_owned()),
        None,
        |output, keyboard, lower, upper| opener.open(output, keyboard, lower, upper),
    ));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.starts_with("Could not start: ")),
        "a failed start says so: {said:?}"
    );
    assert_eq!(
        opener.asked(),
        vec!["another output".to_owned()],
        "tried once"
    );
    assert_eq!(playing_through(&state), before, "still playing as it was");
    assert_eq!(state.output.as_deref(), Some(DISCARD));
    stop(&mut state);
}

/// Where the output already playing refuses even once the old instrument has let it go, the old
/// devices are opened again, so the instrument is left playing as it was rather than with none.
#[test]
fn where_the_second_try_fails_the_old_devices_are_opened_again() {
    let mut state = playing_on_the_discard_output();
    let device = playing_through(&state).expect("it is playing");
    let opener = Opener::refusing(2);
    let said = told(state.start_playing_with(
        Some(device.clone()),
        None,
        |output, keyboard, lower, upper| opener.open(output, keyboard, lower, upper),
    ));
    assert!(
        said.as_deref()
            .is_some_and(|said| said.starts_with("Could not start: ")),
        "a failed start says so: {said:?}"
    );
    assert_eq!(
        opener.asked(),
        vec![device.clone(), device.clone(), device.clone()],
        "tried twice, then the old device opened again by the name it reported"
    );
    assert_eq!(playing_through(&state), Some(device), "playing as it was");
    assert!(state.granted.is_some(), "the rate granted is read again");
    assert_eq!(
        state.output.as_deref(),
        Some(DISCARD),
        "the output remembered is still the one chosen before"
    );
    stop(&mut state);
}
