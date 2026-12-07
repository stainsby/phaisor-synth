//! Tests for `CAP.IO.MIDI.LISTEN` and the MIDI-input half of `CAP.IO.DEVICES`.
//!
//! As with the audio output, the tests that open a port are `#[ignore]`d with what they need
//! named, run with `cargo test -p phaisor-io -- --ignored`, and fail saying what is missing where
//! it is.

use std::sync::Arc;

use super::{Error, Keyboard, choose_port, keyboards, listen};
use crate::events::Events;

/// The MIDI inputs listed on the machine running the test, for a test that needs at least one.
///
/// # Panics
///
/// Where there is none, saying so: every test that calls this is `#[ignore]`d with what it needs.
fn the_midi_inputs() -> Vec<String> {
    let listed = keyboards();
    assert!(
        !listed.is_empty(),
        "this test needs a MIDI input, and none is listed"
    );
    listed
}

/// Asking for a port that is not there returns a fault naming the port asked for and listing every
/// port present, without trying to open anything. With no ports, or no MIDI system at all, it still
/// names the port asked for.
#[test]
fn a_missing_port_says_what_is_available() {
    let wanted = "no keyboard has this name";
    let present = keyboards();
    match listen(&Keyboard::Named(wanted.to_owned()), Arc::new(Events::new())) {
        Ok(_) => panic!("a port that cannot exist was opened"),
        Err(Error::WouldNotOpen { .. }) => panic!("it should not have tried to open anything"),
        Err(fault) => {
            let said = fault.to_string();
            assert!(
                said.contains(wanted),
                "it should name what was asked for: {said}"
            );
            for port in &present {
                assert!(
                    said.contains(port.as_str()),
                    "it should list {port:?}, which is present: {said}"
                );
            }
        }
    }
}

/// The port `listen` opens, chosen from those listed, with every outcome reached without a MIDI
/// system: a port named is the first whose name contains what was asked for, ignoring case on both
/// sides; one not found is refused, naming it and listing what is present, whether or not anything
/// is; and with nothing named, the first real keyboard is chosen, and an empty list is no MIDI
/// input at all.
#[test]
fn the_port_opened_is_chosen_from_those_listed() {
    let listed = [
        "Midi Through:Midi Through Port-0 14:0".to_owned(),
        "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 28:0".to_owned(),
    ];
    assert_eq!(
        choose_port(Some("Kontrol m32"), &listed).ok(),
        Some(1),
        "part of a name, in a case of its own, finds the port"
    );
    assert_eq!(
        choose_port(Some("midi"), &listed).ok(),
        Some(0),
        "where two names contain what was asked for, the first is chosen"
    );
    assert_eq!(
        choose_port(None, &listed).ok(),
        Some(1),
        "with nothing named, the first real keyboard is chosen, not the loopback"
    );
    let nothing = choose_port(None, &[]);
    assert!(
        matches!(nothing, Err(Error::NoPorts)),
        "nothing named and nothing listed is no MIDI input, and it said {nothing:?}"
    );

    for present in [&listed[..], &[]] {
        match choose_port(Some("Keystation"), present) {
            Err(fault @ Error::NoSuchPort { .. }) => {
                let said = fault.to_string();
                assert!(
                    said.contains("Keystation"),
                    "it did not name the port: {said}"
                );
                for port in present {
                    assert!(
                        said.contains(port.as_str()),
                        "it did not list {port:?}: {said}"
                    );
                }
            }
            other => panic!("a port not listed must be refused by name, and gave {other:?}"),
        }
    }
}

/// A second connection to a MIDI port that is already open succeeds, as it does for two programs
/// reading one keyboard: criterion 2 of `ST.PLAY.03`.
///
/// `midir` connects through ALSA's sequencer, where ports are shared, not to raw MIDI devices,
/// which are exclusive; each connection here is its own sequencer client.
#[test]
#[ignore = "needs a MIDI input"]
fn a_port_can_be_read_by_more_than_one_program_at_once() {
    println!("MIDI inputs present: {}", the_midi_inputs().join(", "));

    let first = listen(&Keyboard::First, Arc::new(Events::new()))
        .unwrap_or_else(|fault| panic!("the chosen port would not open even once: {fault}"));

    match listen(&Keyboard::First, Arc::new(Events::new())) {
        Ok(second) => {
            println!("two connections to {} at once, as expected", first.port());
            second.close();
        }
        Err(fault) => panic!(
            "a second connection to the same port was refused: {fault}. If this system makes \
             MIDI ports exclusive, the specification is wrong and should be corrected rather \
             than this test relaxed"
        ),
    }

    first.close();
}

/// Closing a connection releases the port, so it can be opened again.
///
/// Criterion 4 of `ST.PLAY.03`, checked by opening the port a second time.
#[test]
#[ignore = "needs a MIDI input"]
fn closing_the_connection_releases_the_port() {
    the_midi_inputs();
    let first = listen(&Keyboard::First, Arc::new(Events::new()))
        .unwrap_or_else(|fault| panic!("the first port would not open at all: {fault}"));
    let name = first.port().to_owned();
    first.close();

    match listen(&Keyboard::First, Arc::new(Events::new())) {
        Ok(second) => second.close(),
        Err(fault) => panic!("the port {name} was not released by closing: {fault}"),
    }
}

/// The faults tell the player what to act on: with no MIDI input found, to check the keyboard's
/// connection; with a port that will not open, the port's name and what the MIDI system said,
/// without guessing that another program holds it; and with a port named where the MIDI system
/// will not start, the port's name and what the MIDI system said. `listen` gives that fault only
/// where there is no MIDI system, as on the continuous-integration runner, where
/// `a_keyboard_name_that_does_not_exist_is_refused` drives it.
#[test]
fn every_fault_says_what_to_do_about_it() {
    let no_ports = Error::NoPorts.to_string();
    assert!(
        no_ports.contains("Check the keyboard is connected"),
        "the no-keyboard message should say to check the keyboard's connection: {no_ports}"
    );

    let no_midi = Error::NoMidi {
        wanted: Some("the M32".to_owned()),
        because: midir::InitError,
    }
    .to_string();
    assert!(
        no_midi.contains("the M32"),
        "it did not name the port: {no_midi}"
    );
    assert!(
        no_midi.contains(&midir::InitError.to_string()),
        "it did not pass on what the MIDI system said: {no_midi}"
    );

    let refused = Error::WouldNotOpen {
        port: "the M32".to_owned(),
        because: midir::ConnectErrorKind::Other("no such device"),
    }
    .to_string();
    assert!(
        refused.contains("the M32"),
        "it did not name the port: {refused}"
    );
    assert!(
        refused.contains("no such device"),
        "it did not pass on what the MIDI system said: {refused}"
    );
    assert!(
        !refused.contains("held by another program"),
        "the message guesses at a cause it cannot see; ports here are not exclusive: {refused}"
    );
}

/// ALSA's "Midi Through" loopback port is recognised as a loopback, and a keyboard or an audio
/// device name is not.
///
/// The loopback is listed before any hardware port, and nothing plays into it. An instrument that
/// chose it would start, report success, and never sound, with nothing to show what is wrong.
#[test]
fn the_loopback_port_is_not_mistaken_for_a_keyboard() {
    assert!(super::is_a_loopback(
        "Midi Through:Midi Through Port-0 14:0"
    ));
    assert!(super::is_a_loopback("midi through:whatever"));
    assert!(!super::is_a_loopback(
        "KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 32:0"
    ));
    assert!(!super::is_a_loopback("USB Audio CODEC"));
}

/// Where a MIDI input other than the loopback is present, the default choice is not the loopback.
#[test]
#[ignore = "needs a MIDI input other than ALSA's loopback"]
fn the_default_choice_is_a_real_keyboard_where_there_is_one() {
    assert!(
        the_midi_inputs()
            .iter()
            .any(|name| !super::is_a_loopback(name)),
        "this test needs a MIDI input other than the loopback, and the loopback is all that is \
         listed"
    );
    let open = listen(&Keyboard::First, Arc::new(Events::new()))
        .unwrap_or_else(|fault| panic!("the chosen port would not open: {fault}"));
    assert!(
        !super::is_a_loopback(open.port()),
        "the default choice was the loopback {} while a real keyboard was present",
        open.port()
    );
    println!("the default keyboard here is {}", open.port());
    open.close();
}

/// Criteria 1 and 6 of ST.PLAY.04, for MIDI inputs: listing always returns, and every name listed
/// is non-blank and not a bare number.
///
/// The same form as `asking_what_outputs_exist_always_answers`, for the same reason: a machine
/// with no keyboard attached gives an empty list rather than an error, so no device may be
/// asserted present.
#[test]
fn asking_what_keyboards_exist_always_answers() {
    let names = keyboards();
    if names.is_empty() {
        println!(
            "asking_what_keyboards_exist_always_answers: no MIDI inputs are listed here. \
             That is the empty case of criterion 6 and it passed; the non-empty half was not \
             exercised."
        );
        return;
    }
    println!("{} MIDI input name(s) are listed here", names.len());
    for name in &names {
        assert!(
            !name.trim().is_empty(),
            "a MIDI input was listed under a blank name, so a person could not choose it"
        );
        assert!(
            name.parse::<u64>().is_err(),
            "the MIDI input {name:?} is listed as a bare number; criterion 1 asks for the name \
             the equipment reports, not a position in a list"
        );
    }
}

/// Criterion 4 of ST.PLAY.04, for MIDI inputs: a port name that does not exist is refused with an
/// error naming it, never silently substituted.
#[test]
fn a_keyboard_name_that_does_not_exist_is_refused() {
    let events = Arc::new(Events::new());
    let absent = Keyboard::Named("no such keyboard exists with this name".to_owned());
    match listen(&absent, events) {
        Err(fault) => {
            let said = fault.to_string();
            println!("naming an absent keyboard failed, as it must: {said}");
            assert!(
                said.contains("no such keyboard exists with this name"),
                "the error must name the keyboard that could not be found, and said instead: \
                 {said}"
            );
        }
        Ok(open) => {
            drop(open);
            panic!(
                "asking for a keyboard that does not exist opened something else instead. \
                 That is the silent substitution criterion 4 forbids."
            );
        }
    }
}
