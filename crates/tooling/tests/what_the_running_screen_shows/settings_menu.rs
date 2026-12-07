//! The settings popup and the status bar: the popup is modal, the devices are named, values typed
//! in read back as typed, the Oversampling buttons' hover text, Note cutoff, Defaults, and a start
//! that leaves nothing playing.

use std::collections::{BTreeMap, BTreeSet};

use phaisor_engine::render::Quality;

use crate::readings::{readings, said};
use crate::screen::{Kind, Measured};
use crate::seeding::DISCARD;

/// The settings Defaults leaves as they are, as the settings popup reports them: the MIDI input,
/// the audio output and the window size. Every other setting the popup reports is reset, so a
/// setting added to it later is covered without this list changing.
const DEFAULTS_LEAVES: [&str; 3] = ["keyboard", "output", "window-size"];

/// A press behind the open settings popup closes it and reaches nothing else.
///
/// `ST.SCREEN.03`: the settings popup is modal.
///
/// The press is on the algorithm picker, which is a hard case: it stops its own clicks reaching the
/// page, which would keep the popup open. Afterwards nothing may be open over the screen, neither
/// the settings popup nor the grid the picker would have opened.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_press_behind_the_settings_popup_reaches_nothing() {
    let drawn = readings();
    // The page reports what is open over the screen, or finding nothing open below proves nothing.
    assert!(
        drawn
            .cog_open
            .iter()
            .any(|row| row.kind == Kind::Revealed && row.name == "cog-menu"),
        "the settings popup, open, is not reported as open, so a reading of nothing open is no \
         evidence"
    );
    let opened: Vec<&str> = drawn
        .cog_then_presets
        .iter()
        .filter(|row| row.kind == Kind::Revealed)
        .map(|row| row.label.as_str())
        .collect();
    assert!(
        opened.is_empty(),
        "pressing the algorithm picker behind the open settings popup left open: {opened:?}"
    );
}

/// The Out reading names the output that is playing, whatever the setup menu says beside it.
///
/// Opened with a remembered device gone, the instrument starts on another and plays, so the Out
/// reading must name what is playing; "not started" is kept for a start that failed. Here the
/// remembered MIDI input is the one gone, so what starts is ALSA's null output, which nobody could
/// hear; the setup menu says the input is no longer connected, which is the condition that could
/// set the reading wrong.
#[test]
#[ignore = "needs the release build of the interface, Xvfb, and ALSA's null output"]
fn the_out_reading_names_the_output_playing() {
    let drawn = readings();
    let Some(rows) = &drawn.opened_with_the_keyboard_gone else {
        panic!(
            "this machine lists no ALSA null output, so the reading was not taken: the instrument \
             would start on a real output"
        );
    };
    let reads = |name: &str| said(rows, Kind::Said, name).unwrap_or_default().to_owned();
    assert_eq!(
        reads("setup-problem"),
        "a keyboard no machine has is no longer connected; using the devices available.",
        "the opening says the remembered keyboard is gone, or this reading did not reach the case"
    );
    assert!(
        reads("rate").ends_with(" Hz"),
        "the instrument is playing, or the Out reading has nothing to name: the rate read {:?}",
        reads("rate")
    );
    assert!(
        reads("out-reads").starts_with(DISCARD),
        "playing on the null output, the Out reading names it; it read {:?}",
        reads("out-reads")
    );
}

/// A new instrument's audio output list opens on an output that plays, not on ALSA's null output,
/// which ALSA lists first and which plays nothing when Play is pressed.
///
/// Read with the settings popup open on an instrument with nothing remembered. Where the system's
/// default output is listed, the instrument chooses it, which
/// `with_nothing_chosen_the_list_starts_on_an_output_that_plays` asserts; a machine may list none,
/// so this asserts only that the list does not open on the null output while it holds another. It
/// needs a machine that lists an output besides the null output, and fails on one that does not.
#[test]
#[ignore = "needs the release build of the interface, Xvfb, and an audio output other than ALSA's null output"]
fn a_new_instrument_opens_on_an_output_that_plays() {
    let drawn = readings();
    assert!(
        !drawn
            .outputs_listed
            .iter()
            .all(|label| label.starts_with(DISCARD)),
        "this machine lists no audio output but the null output, so there is no output that plays \
         for the list to open on: {:?}",
        drawn.outputs_listed
    );
    let shown = settings_read(&drawn.cog_open)
        .get("output")
        .copied()
        .unwrap_or_default()
        .to_owned();
    assert!(
        !shown.is_empty(),
        "the output list shows an output while this machine lists some"
    );
    assert!(
        !shown.starts_with(DISCARD),
        "a new instrument's output list opens on the null output, {shown:?}, while this machine \
         lists outputs that play: {:?}",
        drawn.outputs_listed
    );
}

/// A number typed into Concert tuning is read in hertz, the unit its reading shows, so that what is
/// read off the screen types back as the same setting (`ST.PLAY.11`, `ST.SCREEN.04`). 442 typed
/// reads 442.0 Hz; read as cents, it would set the top of the range, 459.5 Hz.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn concert_tuning_takes_a_typed_frequency_in_hertz() {
    let drawn = readings();
    let opening = settings_read(&drawn.cog_open);
    assert_eq!(
        opening.get("Concert tuning").copied(),
        Some("440.0 Hz"),
        "a new instrument opens at concert pitch"
    );
    let typed = settings_read(&drawn.tuning_typed);
    assert_eq!(
        typed.get("Concert tuning").copied(),
        Some("442.0 Hz"),
        "442 typed into Concert tuning reads back as 442.0 Hz"
    );
}

/// Each Oversampling button's hover text names its setting, then says what the setting is for.
///
/// `ST.TONE.02` criterion 1 asks that each oversampling setting have a name saying what it is for,
/// not only a number; `ST.SCREEN.05` criterion 4 that the hover text read "Oversampling off" for ×1
/// and "2× oversampling" and so on for the others. Read button by button off the open settings
/// popup. The faults it catches are a hover text stopping at the name, and one description on
/// every button, such as that of the setting in force. The words of each description are the
/// instrument's, asserted by
/// `each_oversampling_setting_is_sent_with_hover_text_saying_what_it_is_for`.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn each_oversampling_buttons_hover_text_says_what_it_is_for() {
    let drawn = readings();
    let rows = &drawn.cog_open;
    let buttons = rows
        .iter()
        .filter(|row| row.kind == Kind::Hover && row.name.starts_with("quality "))
        .count();
    assert_eq!(
        buttons,
        Quality::ALL.len(),
        "the settings popup reports the hover text of {buttons} Oversampling buttons, and the \
         instrument has {} settings",
        Quality::ALL.len()
    );
    let mut wrong: Vec<String> = Vec::new();
    let mut descriptions: BTreeSet<&str> = BTreeSet::new();
    for quality in Quality::ALL {
        let factor = quality.factor();
        let name = match factor {
            1 => "Oversampling off".to_owned(),
            _ => format!("{factor}× oversampling"),
        };
        let hover = said(rows, Kind::Hover, &format!("quality ×{factor}")).unwrap_or_default();
        match hover.strip_prefix(&format!("{name}: ")) {
            Some(description) if !description.is_empty() => {
                if !descriptions.insert(description) {
                    wrong.push(format!(
                        "the ×{factor} button repeats another button's description: {hover:?}"
                    ));
                }
            }
            _ => wrong.push(format!("the ×{factor} button's hover text reads {hover:?}")),
        }
    }
    assert!(
        wrong.is_empty(),
        "the Oversampling buttons' hover text:\n  {}",
        wrong.join("\n  ")
    );
}

/// Note cutoff's Threshold and Masking level read as a fall below a level, "-25 dB", and a value
/// typed as it reads, minus sign and all, sets the fall it reads (`ST.PLAY.21`, `ST.SCREEN.04`).
/// The fault this catches: typed "-30", Threshold read -10 dB, the smallest fall. That the size of
/// the fall typed without the sign still works is asserted by
/// `a_fall_typed_with_or_without_its_sign_is_the_fall`.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_threshold_typed_as_it_reads_is_the_threshold_it_reads() {
    let drawn = readings();
    let typed = settings_read(&drawn.thresholds_typed);
    assert_eq!(
        typed.get("Threshold").copied(),
        Some("-30 dB"),
        "\"-30\" typed into Threshold reads back as -30 dB"
    );
    assert_eq!(
        typed.get("Masking level").copied(),
        Some("-35 dB"),
        "\"-35 dB\" typed into Masking level reads back as -35 dB"
    );
}

/// The status bar's In and Out readings name the MIDI input and the audio output the two lists show
/// from the moment the instrument opens, not "none" until something is pressed.
///
/// Read with the settings popup open, which redraws nothing, so the readings are those the opening
/// left. "none" is right only where a list is empty.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_status_bar_names_the_devices_as_the_instrument_opens() {
    let drawn = readings();
    let rows = &drawn.cog_open;
    let settings = settings_read(rows);
    for (reading, list) in [("in-reads", "keyboard"), ("out-reads", "output")] {
        let shown = settings.get(list).copied().unwrap_or_default();
        let expected = if shown.is_empty() { "none" } else { shown };
        assert_eq!(
            said(rows, Kind::Said, reading),
            Some(expected),
            "the status bar's {reading} reading names what the {list} list shows"
        );
    }
}

/// The text beside Computer keys names the key A plays as every key is named on the screen, in
/// scientific pitch notation with middle C as C4: as the instrument
/// opens, A plays middle C, so the text reads "A is C4". The Split and Break readings name keys
/// the same way, asserted by `the_split_names_its_keys_as_the_break_reading_does`.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_computer_keys_text_names_middle_c_as_c4() {
    let drawn = readings();
    assert_eq!(
        said(&drawn.cog_open, Kind::Said, "computer-keys-help"),
        Some("A is C4, velocity 100. Z X octave, C V velocity.")
    );
}

/// A refused scaling factor is stated in the setup menu, and is still there once the instrument has
/// opened: redrawing the screen straight after stating it would empty the line before anyone could
/// read it. Opened at a factor past the largest, with the settings popup open and nothing else
/// pressed, so nothing the player did has cleared it.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_refused_scaling_factor_stays_said_in_the_setup_menu() {
    let drawn = readings();
    let rows = &drawn.opened_at_a_refused_factor;
    assert_eq!(
        said(rows, Kind::Said, "setup-problem"),
        Some("--scale must be 0.5 to 4; using 1."),
        "the setup menu says the factor was refused and what the instrument opened at"
    );
    let line = rows
        .iter()
        .find(|row| row.kind == Kind::Said && row.name == "setup-problem")
        .expect("the setup menu's line is reported");
    assert!(
        line.drawn(),
        "the line is on the screen with the settings popup open"
    );
}

/// A settings file the instrument cannot use is said in the setup menu, never in the status bar,
/// and the instrument opens at a new instrument's settings.
///
/// `ST.PLAY.19` criterion 7. Opened on a settings file in format 5, which this version does not
/// read, with the settings popup open and nothing else pressed, so nothing the player did has
/// cleared the line. The file sets Polyphony away from a new instrument's, so a file
/// read rather than refused shows in the comparison with a new instrument. The audio output and the
/// MIDI input are left out of it: they are whatever this machine offered each instrument as it
/// opened, and every reading opens at once.
///
/// With a problem on the screen, the status bar's whole text is its three labels and readings and
/// nothing else, white space aside: `CMP.UI`'s rule that nothing else is ever added to it, read on
/// the running screen, where anything a module puts there shows whatever it is called.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_settings_file_it_cannot_use_is_said_in_the_setup_menu() {
    let drawn = readings();
    let rows = &drawn.opened_on_settings_it_cannot_use;
    let said_here = said(rows, Kind::Said, "setup-problem").unwrap_or_default();
    assert_eq!(
        said_here,
        "The settings file could not be used, because it is in settings format 5, and this version \
         of phaisor-synth reads format 1.",
        "the setup menu says the settings file could not be used, and why"
    );
    let line = rows
        .iter()
        .find(|row| row.kind == Kind::Said && row.name == "setup-problem")
        .expect("the setup menu's line is reported");
    assert!(
        line.drawn(),
        "the line is on the screen with the settings popup open"
    );
    for reading in ["in-reads", "out-reads", "rate"] {
        let bar = said(rows, Kind::Said, reading).unwrap_or_default();
        assert!(
            !bar.contains("settings"),
            "the status bar's {reading} reading holds a reading only, and holds {bar:?}"
        );
    }
    let words = |text: &str| text.split_whitespace().collect::<String>();
    let three = format!(
        "In: {} Out: {} Sample rate: {}",
        said(rows, Kind::Said, "in-reads").unwrap_or_default(),
        said(rows, Kind::Said, "out-reads").unwrap_or_default(),
        said(rows, Kind::Said, "rate").unwrap_or_default()
    );
    let bar =
        said(rows, Kind::Said, "status-bar").expect("the status bar's whole text is reported");
    assert_eq!(
        words(bar),
        words(&three),
        "the status bar holds the three readings and nothing else"
    );
    let mut opened = settings_read(rows);
    let mut new = settings_read(&drawn.cog_open);
    for read in [&mut opened, &mut new] {
        read.retain(|name, _| !["keyboard", "output"].contains(name));
    }
    assert!(
        !new.is_empty(),
        "the open settings popup reports no settings"
    );
    assert_eq!(
        opened, new,
        "the instrument opens at a new instrument's settings"
    );
}

/// The Note cutoff switch can be pressed while Note cutoff is off, and Masking beneath it cannot.
///
/// `CAP.UI.SETUP.CUTOFF`: with Note cutoff off, every control beneath it is dimmed and
/// unreachable, and its own switch is not beneath it. A style rule taking pointer events away from
/// the whole group would leave the switch unreachable once turned off. Read as a pointer reaches a
/// control, by what lies at its centre, since a run's own presses call the control directly and
/// cannot see this. Both are read with Note cutoff on as well, where both switches must respond to
/// a press, or a reading that never reached anything would pass the second half.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn note_cutoff_can_be_turned_back_on() {
    let drawn = readings();
    let reaches = |rows: &[Measured], switch: &str| {
        said(rows, Kind::Reaches, switch)
            .unwrap_or_else(|| panic!("the reading reports whether {switch} is reached"))
            .to_owned()
    };
    let on = &drawn.cog_open;
    assert_eq!(
        reaches(on, "cutoff-on"),
        "on, reached",
        "a new instrument opens with Note cutoff on and its switch reachable"
    );
    assert!(
        reaches(on, "cutoff-mask").ends_with(", reached"),
        "with Note cutoff on, Masking takes a press"
    );
    let off = &drawn.cutoff_turned_off;
    assert_eq!(
        reaches(off, "cutoff-on"),
        "off, reached",
        "with Note cutoff off, a press on its own switch reaches it"
    );
    assert!(
        reaches(off, "cutoff-mask").ends_with(", not reached"),
        "with Note cutoff off, a press on Masking beneath it reaches nothing"
    );
}

/// What every setting in the open settings popup reads, by name: the `setting` rows.
fn settings_read(rows: &[Measured]) -> BTreeMap<&str, &str> {
    rows.iter()
        .filter(|row| row.kind == Kind::Setting)
        .map(|row| (row.name.as_str(), row.label.as_str()))
        .collect()
}

/// Whether the settings popup is open, and whether Defaults' question is absent, in one reading.
fn the_popup_is_open_and_nothing_asked(rows: &[Measured]) -> (bool, bool) {
    let open = rows
        .iter()
        .any(|row| row.kind == Kind::Revealed && row.name == "cog-menu" && row.drawn());
    let asked = rows
        .iter()
        .any(|row| row.kind == Kind::Revealed && row.name == "asking" && row.drawn());
    (open, !asked)
}

/// Defaults asks once before it changes anything, and Cancel changes nothing.
///
/// `ST.PLAY.27` criteria 3 and 4, `CAP.UI.SETUP.DEFAULTS`. Every setting in the settings popup is
/// moved and Defaults pressed: the question is shown over the open popup in its own words, with
/// every setting still as moved. Cancel then closes the question, leaves the popup open, and every
/// setting reads exactly as it did while the question was shown. The run is first checked to have
/// moved every setting the popup holds away from a new instrument's, or a Cancel that changed
/// nothing could not be told from a run that moved nothing.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn defaults_in_the_settings_menu_asks_first_and_cancel_changes_nothing() {
    let drawn = readings();
    let new = settings_read(&drawn.cog_open);
    let asked = settings_read(&drawn.defaults_asked);
    assert!(
        !new.is_empty(),
        "the open settings popup reports no settings at all"
    );
    let unmoved: Vec<String> = new
        .iter()
        .filter(|(name, reads)| !DEFAULTS_LEAVES.contains(name) && asked.get(*name) == Some(*reads))
        .map(|(name, reads)| format!("{name} ({reads})"))
        .collect();
    assert!(
        unmoved.is_empty(),
        "the run did not move these settings away from a new instrument's, so Defaults could not be \
         seen putting them back: {unmoved:?}"
    );
    assert_eq!(
        said(&drawn.defaults_asked, Kind::Said, "asking"),
        Some(
            "Put the settings in this menu back to their defaults? The MIDI input, the audio \
             output and the window size stay as they are."
        ),
        "Defaults puts its question in its own words"
    );
    assert_eq!(
        said(&drawn.defaults_asked, Kind::Said, "asking-yes"),
        Some("Defaults"),
        "the question's yes says what it does"
    );
    assert!(
        the_popup_is_open_and_nothing_asked(&drawn.defaults_asked).0,
        "the settings popup stays open behind the question"
    );

    let cancelled = settings_read(&drawn.defaults_cancelled);
    assert_eq!(
        cancelled, asked,
        "Cancel changed a setting in the popup; it must change nothing"
    );
    assert_eq!(
        the_popup_is_open_and_nothing_asked(&drawn.defaults_cancelled),
        (true, true),
        "after Cancel the question is gone and the settings popup is still open"
    );
    println!(
        "Defaults asked first, and Cancel left all {} settings as they were",
        cancelled.len()
    );
}

/// Defaults, answered yes, resets every setting in the settings popup to a new instrument's and
/// leaves the MIDI input, the audio output and the window size.
///
/// `ST.PLAY.27` criteria 1 and 2, `CAP.UI.SETUP.DEFAULTS`. A new instrument's settings are read
/// from a new instrument, the popup opened on an empty settings directory, not written out here.
/// The window opens at a size a new instrument does not have, so leaving it can be told from
/// resetting it; the MIDI input is whatever this machine offers and the audio output the null
/// output these readings remember (`remembering_the_null_output`), and both are only seen not to
/// change.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn defaults_puts_the_settings_menu_back_but_the_equipment_and_window_size() {
    let drawn = readings();
    let new = settings_read(&drawn.cog_open);
    let asked = settings_read(&drawn.defaults_asked);
    let taken = settings_read(&drawn.defaults_taken);
    assert_ne!(
        asked.get("window-size"),
        new.get("window-size"),
        "the run opened at the window size a new instrument has, so leaving it proves nothing"
    );
    assert!(
        asked
            .get("output")
            .is_some_and(|output| output.starts_with(DISCARD)),
        "the run's settings file remembers the null output, and the menu must show it, or the \
         readings compare whatever outputs happened to be free: {:?}",
        asked.get("output")
    );
    let mut wrong = Vec::new();
    for (name, reads) in &new {
        let wanted = if DEFAULTS_LEAVES.contains(name) {
            asked.get(name).copied()
        } else {
            Some(*reads)
        };
        let got = taken.get(name).copied();
        if got != wanted {
            wrong.push(format!(
                "{name} reads {got:?} after Defaults, and should read {wanted:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "after Defaults:\n  {}",
        wrong.join("\n  ")
    );
    assert_eq!(
        taken.len(),
        new.len(),
        "the popup reports a different set of settings after Defaults"
    );
    assert_eq!(
        the_popup_is_open_and_nothing_asked(&drawn.defaults_taken),
        (true, true),
        "after Defaults the question is gone and the settings popup is still open"
    );
    println!(
        "Defaults put {} settings back and left {:?}",
        new.len() - DEFAULTS_LEAVES.len(),
        DEFAULTS_LEAVES
    );
}

/// A start that leaves nothing playing makes the Out reading say "not started", since the setup
/// menu that says why may be closed (`CMP.UI.SETUP`). Play is pressed with no audio device the
/// instrument can reach, so the start fails on any machine.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_start_that_leaves_nothing_playing_says_not_started() {
    let drawn = readings();
    let rows = &drawn.started_with_no_sound_device;
    let reads = |name: &str| said(rows, Kind::Said, name).unwrap_or_default().to_owned();
    assert!(
        reads("setup-problem").starts_with("Could not start:"),
        "Play was pressed and the start failed, or this reading did not reach the case: the setup \
         menu said {:?}",
        reads("setup-problem")
    );
    assert_eq!(
        reads("out-reads"),
        "not started",
        "with nothing playing after a start, the Out reading says so"
    );
}
