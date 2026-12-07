//! The audio output and MIDI input lists: what each starts on, and the names the devices are
//! remembered by.

use crate::run::Setting;
use crate::run::setup::devices_listed;
use crate::run::test_support::opened_on_my_sounds;

/// The instrument remembers the audio output and MIDI input by the names they were chosen under.
///
/// The audio output list shows each device's name followed by the format it will run at, while the
/// instrument reports the bare name. A remembered bare name would match nothing in the list the
/// next time, and the instrument would silently take the first entry. The MIDI input list carries
/// the plain port name, which is what the instrument reports.
///
/// This asserts the rule, not the hardware: what is remembered is exactly what was chosen,
/// whatever form that takes.
#[test]
fn the_equipment_is_remembered_by_the_name_it_was_chosen_under() {
    let mut state = Setting::default();
    // An entry from the audio output list: a device's name, then the format it will run at.
    let label = "Scarlett Solo USB, USB Audio — 48000 Hz, 2 ch";
    let port = "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 32:0";
    state.output = Some(label.to_owned());
    state.keyboard = Some(port.to_owned());

    let remembered = state.remembered();
    assert_eq!(
        remembered.output.as_deref(),
        Some(label),
        "what is remembered must be what the player chose, label and all"
    );
    assert_eq!(remembered.keyboard.as_deref(), Some(port));

    // It comes back onto the screen in the same form, so the list can find it.
    let view = state.view(None);
    assert_eq!(view.setup.chose_output.as_deref(), Some(label));
    assert_eq!(view.setup.chose_keyboard.as_deref(), Some(port));
}

/// An audio output saved on closing is found attached on opening while it is still there: in the
/// form the instrument saves, as a bare device name, and as listed at another sample rate. A MIDI
/// input is found again after its client and port numbers change.
///
/// A saved bare name, without the format the device runs at, must still match the listed entry by
/// the part before the dash, and so must the check that reports a device as no longer attached;
/// otherwise the device is reported missing while the list shows it chosen and the instrument
/// plays through it.
///
/// It drives the whole round trip: the setting is written by the instrument's own saving, read by
/// its own loading and taken up, and then [`crate::run::setup::devices_available`] is asked what
/// it returns. The device lists are given rather than queried, because a test cannot rely on what
/// this machine has.
///
/// Long because the round trip is run for each form a remembered device can take.
#[test]
fn a_device_saved_as_listed_is_found_attached_on_reopening() {
    let discard = "Discard all samples (playback) or generate zero samples (capture)";
    let listed = format!("{discard} — 48000 Hz, 2 ch");
    let port = "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 28:0";
    let found = || crate::devices::Available {
        outputs: vec![
            "HDA NVidia, E2240 — 48000 Hz, 2 ch".to_owned(),
            listed.clone(),
            "Scarlett Solo USB, USB Audio — 48000 Hz, 2 ch".to_owned(),
        ],
        keyboards: vec![
            "Midi Through:Midi Through Port-0 14:0".to_owned(),
            port.to_owned(),
        ],
        output_at: None,
        output_start: None,
        keyboard_at: None,
        keyboard_start: None,
    };
    let reopened_with = |output: &str, keyboard: &str| {
        let directory = phaisor_test_support::Scratch::new(&format!(
            "ui-device-reopened-{}-{}",
            output.len(),
            keyboard.len()
        ));
        let mut closing = opened_on_my_sounds(&directory.join("patches"));
        closing.output = Some(output.to_owned());
        closing.keyboard = Some(keyboard.to_owned());
        crate::settings::tests::save(&closing.remembered(), &directory).expect("it can be written");
        let mut opening = opened_on_my_sounds(&directory.join("patches"));
        let (remembered, _) = crate::settings::tests::load(&directory, &opening.remembered());
        opening.take_up(remembered);
        devices_listed(&opening, None, found())
    };
    let reopened = |output: &str| reopened_with(output, port);

    // As listed, which is what the instrument saves.
    let now = reopened(&listed);
    assert_eq!(
        now.output_at,
        Some(1),
        "the output saved as listed is attached"
    );
    assert_eq!(now.keyboard_at, Some(1), "and so is the keyboard");

    // The bare device name, which older settings files carry and which is still saved where the
    // instrument was started with no output chosen.
    assert_eq!(
        reopened(discard).output_at,
        Some(1),
        "an output saved by its bare name is the same device"
    );
    // As listed when the device ran at another sample rate: it is the same device.
    assert_eq!(
        reopened(&format!("{discard} — 44100 Hz, 2 ch")).output_at,
        Some(1),
        "an output saved while it ran at another rate is the same device"
    );

    // Nothing is guessed: part of a name does not match, and a device that is not there is not
    // found.
    assert_eq!(
        reopened("Discard all samples").output_at,
        None,
        "part of a device's name does not say which device"
    );
    assert_eq!(
        reopened("Focusrite Clarett 2Pre — 48000 Hz, 2 ch").output_at,
        None,
        "a device that is not attached is not found"
    );

    // A MIDI input's port name ends in its client and port numbers, which the ALSA sequencer
    // assigns afresh when the device is plugged in, so an input saved at 32:0 can be listed at 28:0
    // after replugging. Only those numbers are ignored; the rest of the name must be equal.
    assert_eq!(
        reopened_with(
            &listed,
            "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 32:0"
        )
        .keyboard_at,
        Some(1),
        "a keyboard saved at other port numbers is the same keyboard"
    );
    assert_eq!(
        reopened_with(&listed, "KOMPLETE KONTROL M32").keyboard_at,
        None,
        "part of a keyboard's name does not say which keyboard"
    );
    assert_eq!(
        reopened_with(
            &listed,
            "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 2 28:0"
        )
        .keyboard_at,
        None,
        "another port on the same keyboard is not this one"
    );
    assert_eq!(
        reopened_with(&listed, "Arturia KeyStep 37:Arturia KeyStep 37 MIDI 1 28:0").keyboard_at,
        None,
        "a keyboard that is not attached is not found at the port numbers it had"
    );
}

/// With no MIDI input remembered, or the remembered one no longer attached, the list starts on a
/// real MIDI input, and on Midi Through only where nothing else is attached or it was the one
/// remembered.
///
/// Linux lists "Midi Through", the ALSA loopback that never sends anything, first, and the
/// instrument listens to whatever the list shows, so starting on the first entry would leave a
/// player's keyboard unheard.
#[test]
fn with_no_keyboard_remembered_the_list_starts_on_a_real_keyboard() {
    let through = "Midi Through:Midi Through Port-0 14:0";
    let m32 = "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 28:0";
    let listed = |keyboards: &[&str], remembered: Option<&str>| {
        let state = Setting {
            keyboard: remembered.map(str::to_owned),
            ..Setting::default()
        };
        let found = crate::devices::Available {
            outputs: Vec::new(),
            keyboards: keyboards.iter().map(|&name| name.to_owned()).collect(),
            output_at: None,
            output_start: None,
            keyboard_at: None,
            keyboard_start: None,
        };
        devices_listed(&state, None, found)
    };

    let first = listed(&[through, m32], None);
    assert_eq!(
        first.keyboard_start,
        Some(1),
        "with nothing remembered, the keyboard is chosen over Midi Through"
    );
    assert_eq!(first.keyboard_at, None, "and nothing remembered is found");

    assert_eq!(
        listed(
            &[through, m32],
            Some("Arturia KeyStep 37:Arturia KeyStep 37 MIDI 1 28:0")
        )
        .keyboard_start,
        Some(1),
        "a remembered keyboard that is gone gives way to the attached one, not to Midi Through"
    );
    assert_eq!(
        listed(&[through, m32], Some(through)).keyboard_start,
        Some(0),
        "Midi Through is chosen where it is what was remembered"
    );
    assert_eq!(
        listed(&[through], None).keyboard_start,
        Some(0),
        "Midi Through is chosen where it is all there is"
    );
    assert_eq!(
        listed(&[], None).keyboard_start,
        None,
        "nothing is chosen from an empty list"
    );
}

/// With no audio output remembered, or the remembered one no longer attached, the output list starts
/// on the output the instrument chooses on the player's behalf, and on a remembered output while it
/// is attached.
///
/// Linux lists ALSA's null output first, and the page plays whatever the list shows, so a new
/// instrument starting on the first entry would play into nothing. Which output the instrument
/// chooses is `phaisor_io::audio::outputs_offered`'s, given here as the machine's answer.
#[test]
fn with_no_output_remembered_the_list_starts_where_the_instrument_chooses() {
    let null = "Discard all samples (playback) or generate zero samples (capture) — 48000 Hz, 2 ch";
    let hdmi = "HDA NVidia, E2240 — 48000 Hz, 2 ch";
    let solo = "Scarlett Solo USB, USB Audio — 48000 Hz, 2 ch";
    let listed = |remembered: Option<&str>| {
        let state = Setting {
            output: remembered.map(str::to_owned),
            ..Setting::default()
        };
        let found = crate::devices::Available {
            outputs: [null, hdmi, solo].map(str::to_owned).to_vec(),
            keyboards: Vec::new(),
            output_at: None,
            output_start: Some(2),
            keyboard_at: None,
            keyboard_start: None,
        };
        devices_listed(&state, None, found)
    };

    assert_eq!(
        listed(None).output_start,
        Some(2),
        "with nothing remembered, the list starts where the instrument chooses"
    );
    assert_eq!(
        listed(Some(hdmi)).output_start,
        Some(1),
        "a remembered output that is attached stays remembered"
    );
    assert_eq!(
        listed(Some(null)).output_start,
        Some(0),
        "the null output is started on where it is what was remembered"
    );
    assert_eq!(
        listed(Some("Focusrite Clarett 2Pre — 48000 Hz, 2 ch")).output_start,
        Some(2),
        "a remembered output that is gone gives way to the instrument's choice, not to the first \
         entry"
    );
}

/// A rescanned MIDI input list starts on a real MIDI input when the one it showed has gone, not on
/// entry 0, which on Linux is the "Midi Through" loopback.
#[test]
fn a_rescanned_list_whose_keyboard_has_gone_starts_on_a_real_keyboard() {
    let through = "Midi Through:Midi Through Port-0 14:0";
    let m32 = "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 28:0";
    let keylab = "Arturia KeyLab mkII 61:Arturia KeyLab mkII 61 MIDI 24:0";
    let rescanned = |keyboards: &[&str], shown: &str| {
        let state = Setting {
            keyboard: Some(shown.to_owned()),
            ..Setting::default()
        };
        let found = crate::devices::Available {
            outputs: Vec::new(),
            keyboards: keyboards.iter().map(|&name| name.to_owned()).collect(),
            output_at: None,
            output_start: None,
            keyboard_at: None,
            keyboard_start: None,
        };
        devices_listed(&state, Some(shown), found).keyboard_start
    };

    assert_eq!(
        rescanned(&[through, m32], keylab),
        Some(1),
        "the KeyLab was shown and has gone: the list starts on the M32, not Midi Through"
    );
    assert_eq!(
        rescanned(&[through, m32, keylab], keylab),
        Some(2),
        "a keyboard still attached stays shown"
    );
    assert_eq!(
        rescanned(&[through], keylab),
        Some(0),
        "with only Midi Through left, it is shown"
    );
}
