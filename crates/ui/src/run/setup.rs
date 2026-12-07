//! The settings menu: oversampling, note cutoff, the computer keyboard, the Defaults button, and
//! the audio output and MIDI input in use. `CAP.UI.SETUP.RATES`, `CAP.UI.SETUP.CUTOFF`,
//! `CAP.UI.SETUP.COMPUTER.KEYS`, `CAP.UI.SETUP.DEFAULTS` and `CAP.UI.SETUP.DEVICES.CHOOSE`.

use phaisor_engine::op::Key;
use phaisor_engine::render::{Quality, SampleRate};
use phaisor_io::audio::Output;
use phaisor_io::midi::{Keyboard, NO_PORT};
use phaisor_io::notes::Message;
use phaisor_io::run::{self, Instrument, start};
use phaisor_io::sound::{ReleaseCurve, Sound};
use serde::Serialize;
use tauri::State;

use super::said::Refusal;
use super::{Held, Setting, View, change, off_the_window};
use crate::devices::{Available, what_this_machine_has};
use crate::instrument::{self, CutoffPart, CutoffSwitch};
use crate::rates;
use crate::side::Side;

#[cfg(test)]
mod tests;

/// The settings menu and the rates, as the screen shows them.
#[derive(Serialize)]
pub(super) struct SetupView {
    /// The output sample rate, as text.
    pub(super) rate: String,
    /// Which oversampling setting is in force, as its index in the engine's list, which the
    /// constants send as `qualities` and `quality_factors`.
    pub(super) quality: usize,
    /// Whether the computer keyboard plays notes. `ST.PLAY.24`.
    pub(super) computer_keys: bool,
    /// The settings menu's Note cutoff settings.
    pub(super) cutoff: CutoffView,
    /// The audio output last used, by name, or `None` where none has been.
    ///
    /// So that the two lists open on what was last used (`ST.PLAY.19`). The page matches by name
    /// rather than by index in the list, because a device appearing or disappearing moves every
    /// entry after it.
    pub(super) chose_output: Option<String>,
    /// The MIDI keyboard last used, by name. See `chose_output`.
    pub(super) chose_keyboard: Option<String>,
    /// Whether the instrument is playing.
    pub(super) playing: bool,
}

/// The settings menu's Note cutoff controls: their settings.
///
/// The page carries none of these numbers. Each control's setting comes from the instrument here,
/// and its range and the curve names with the constants, so that each is changed in one place, as
/// with every other list on this screen.
#[derive(Serialize)]
pub(super) struct CutoffView {
    /// Whether a released note is ended once it falls far enough below its own peak.
    pub(super) on: bool,
    /// How far below its own peak, in dB.
    pub(super) threshold: f64,
    /// Whether Masking is on: a note is also ended once it falls far enough below the other notes
    /// sounding.
    pub(super) mask: bool,
    /// How far below the instrument's whole output, in dB.
    pub(super) masking_threshold: f64,
    /// The length of the ramp to silence, in milliseconds.
    pub(super) release: f64,
    /// How long a note must stay below the threshold before it is ended, in milliseconds.
    pub(super) hold: f64,
    /// Which curve the ramp follows, as its index in the constants' list of curves.
    pub(super) curve: usize,
}

/// Choose the oversampling factor.
///
/// implements: CAP.UI.SETUP.RATES
/// uses: CAP.ENGINE.RENDER.SETTINGS
#[tauri::command]
pub(super) fn set_quality(which: usize, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_quality(which))
}

/// Switch one of the two note cutoff triggers on or off: Note cutoff, or Masking, by their place in
/// [`CutoffSwitch::ALL`].
///
/// implements: CAP.UI.SETUP.CUTOFF
#[tauri::command]
pub(super) fn set_cutoff_on(
    which: usize,
    on: bool,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.set_cutoff_on(which, on))
}

/// Set one of note cutoff's five values, named by its place in [`CutoffPart::ALL`].
///
/// implements: CAP.UI.SETUP.CUTOFF
#[tauri::command]
pub(super) fn set_cutoff(part: usize, value: f64, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_cutoff(part, value))
}

/// Switch Computer keys on or off: playing notes from the computer keyboard.
///
/// implements: CAP.UI.SETUP.COMPUTER.KEYS
#[tauri::command]
pub(super) fn set_computer_keys(on: bool, held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| state.set_computer_keys(on))
}

/// Put every setting in the settings menu back to what a new instrument opens with, except the MIDI
/// input, the audio output and the window size: the Defaults button.
///
/// It asks nothing: the page has already asked.
///
/// implements: CAP.UI.SETUP.DEFAULTS
#[tauri::command]
pub(super) fn settings_to_defaults(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, |state| {
        state.settings_to_defaults();
    })
}

/// A key on the computer keyboard went down or came up. Returns nothing, so a note costs one
/// message and no redraw.
///
/// implements: CAP.UI.SETUP.COMPUTER.KEYS
/// uses: CAP.IO.SEND
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri gives a command its `State` by value"
)]
pub(super) fn computer_key(note: u8, velocity: u8, down: bool, held: State<'_, Held>) {
    if let Ok(state) = held.0.lock() {
        state.computer_key(note, velocity, down);
    }
}

/// List every audio output and every MIDI input this machine has.
///
/// implements: CAP.UI.SETUP.DEVICES.CHOOSE
/// uses: CAP.IO.DEVICES
///
/// `shown` is the MIDI input the list showed before it was asked again, where it was asked again:
/// the list stays on it while it is connected.
///
/// # Errors
///
/// [`Refusal::Internal`] where the asking failed part way or the setting cannot be reached, which
/// the page shows in the settings menu; an empty list would read as a machine with no devices.
#[tauri::command]
pub(super) async fn devices_available(
    shown: Option<String>,
    app: tauri::AppHandle,
) -> Result<Available, Refusal> {
    use tauri::Manager as _;
    // Asked off the window's thread and before the setting is locked: asking every device what it
    // supports takes over 200 ms, and neither the window nor anything else waiting on the setting
    // may wait that long.
    let found = off_the_window(what_this_machine_has).await?;
    let held = app.state::<Held>();
    Ok(devices_listed(&*held.setting()?, shown.as_deref(), found))
}

/// Start the audio and MIDI, so that a change to the patch is heard as well as seen. Also how the
/// player changes the audio output or the MIDI input: the page starts the instrument again on the
/// devices chosen.
///
/// implements: CAP.UI.RUN
/// implements: CAP.UI.SETUP.DEVICES.CHOOSE
/// uses: CAP.IO.RUN
#[tauri::command]
pub(super) fn start_playing(
    output: Option<String>,
    keyboard: Option<String>,
    held: State<'_, Held>,
) -> Result<View, Refusal> {
    change(held, |state| state.start_playing(output, keyboard))
}

/// Stop the audio and MIDI and release both devices.
///
/// implements: CAP.UI.RUN
/// uses: CAP.IO.RUN
#[tauri::command]
pub(super) fn stop_playing(held: State<'_, Held>) -> Result<View, Refusal> {
    change(held, Setting::stop_playing)
}

/// Each oversampling setting's name on screen, in the engine's order: the words the page shows for
/// Oversampling, "Oversampling off" and "2× oversampling", which are `CAP.UI.WORDS`'s. Display
/// only: the settings file keeps the engine's name for it.
pub(super) fn qualities() -> Vec<String> {
    Quality::ALL
        .iter()
        .map(|quality| match quality.factor() {
            1 => "Oversampling off".to_owned(),
            factor => format!("{factor}× oversampling"),
        })
        .collect()
}

/// Each oversampling setting's factor, in the same order, which its button shows.
pub(super) fn quality_factors() -> Vec<usize> {
    Quality::ALL
        .iter()
        .map(|quality| quality.factor())
        .collect()
}

/// Each oversampling setting's hover text, in the same order: its name on screen, then what it is
/// for, as `ST.TONE.02` criterion 1 asks, in the form the chorus settings' hover text takes.
pub(super) fn quality_explains() -> Vec<String> {
    Quality::ALL
        .iter()
        .zip(qualities())
        .map(|(quality, name)| format!("{name}: {}", rates::purpose(*quality)))
        .collect()
}

/// The name of each curve Note cutoff's ramp to silence can follow, in the engine's order.
pub(super) fn cutoff_curves() -> Vec<String> {
    ReleaseCurve::ALL
        .iter()
        .map(|shape| shape.name().to_owned())
        .collect()
}

impl Setting {
    /// The work of the `set_quality` command: the oversampling setting at that place in the
    /// engine's list. A place beyond the list changes nothing.
    pub(super) fn set_quality(&mut self, which: usize) {
        if let Some(quality) = Quality::ALL.get(which) {
            self.quality = *quality;
        }
    }

    /// The work of the `set_cutoff_on` command. A place beyond the two switches changes nothing,
    /// as `CAP.UI.SETUP.CUTOFF` says of a setting named that does not exist.
    pub(super) fn set_cutoff_on(&mut self, which: usize, on: bool) {
        if let Some(switch) = CutoffSwitch::ALL.get(which) {
            self.cutoff = instrument::set_cutoff_on(self.cutoff, *switch, on);
        }
    }

    /// The work of the `set_cutoff` command. A place beyond the five changes nothing, as
    /// `CAP.UI.SETUP.CUTOFF` says of a setting named that does not exist.
    pub(super) fn set_cutoff(&mut self, part: usize, value: f64) {
        if let Some(part) = CutoffPart::ALL.get(part) {
            self.cutoff = instrument::set_cutoff(self.cutoff, *part, value);
        }
    }

    /// The work of the `set_computer_keys` command.
    pub(super) const fn set_computer_keys(&mut self, on: bool) {
        self.computer_keys = on;
    }

    /// The work of the `stop_playing` command: stop the audio and MIDI and release both devices.
    pub(super) fn stop_playing(&mut self) {
        if let Some(instrument) = self.playing.take() {
            instrument.stop();
        }
        self.granted = None;
    }

    /// The work of the `start_playing` command, on this machine's devices: see
    /// [`Setting::start_playing_with`].
    pub(super) fn start_playing(
        &mut self,
        output: Option<String>,
        keyboard: Option<String>,
    ) -> Result<(), Refusal> {
        self.start_playing_with(output, keyboard, start)
    }

    /// The settings menu and the rates, drawn from this setting.
    pub(super) fn setup_view(&self) -> SetupView {
        SetupView {
            rate: rates::running(self.granted),
            quality: Quality::ALL
                .iter()
                .position(|candidate| *candidate == self.quality)
                .expect("`Quality::ALL` lists every oversampling setting"),
            computer_keys: self.computer_keys,
            cutoff: CutoffView {
                on: self.cutoff.on,
                threshold: self.cutoff.threshold,
                mask: self.cutoff.mask,
                masking_threshold: self.cutoff.masking_threshold,
                release: self.cutoff.release,
                hold: self.cutoff.hold,
                curve: self.cutoff.curve.place(),
            },
            chose_output: self.output.clone(),
            chose_keyboard: self.keyboard.clone(),
            playing: self.playing.is_some(),
        }
    }

    /// The work of the `settings_to_defaults` command.
    ///
    /// What a new instrument opens with is read from [`Setting::opening_on`], the one place it is
    /// written, and never copied here. The menu's settings are Oversampling, Polyphony, Concert
    /// tuning, Computer keys and the seven of Note cutoff. The MIDI input, the audio output and the
    /// window size are left, because they name the player's equipment and screen, and so is
    /// everything outside the menu, the patch included.
    pub(super) fn settings_to_defaults(&mut self) {
        let new = Self::opening_on(self.home.clone());
        self.quality = new.quality;
        self.polyphony = new.polyphony;
        self.performance.tune = new.performance.tune;
        self.computer_keys = new.computer_keys;
        self.cutoff = new.cutoff;
    }

    /// The work of the `computer_key` command.
    ///
    /// No note-on is sent while Computer keys is off, so a key pressed just after it is turned off
    /// plays nothing. A note-off is sent regardless, so a note held when it was turned off still
    /// ends. A note number or velocity outside MIDI's range is ignored.
    pub(super) fn computer_key(&self, note: u8, velocity: u8, down: bool) -> bool {
        let Some(instrument) = self.playing.as_ref() else {
            return false;
        };
        let Some(note) = Key::new(note).filter(|_| velocity <= 127) else {
            return false;
        };
        let message = match (down, velocity) {
            (true, 1..) if self.computer_keys => Message::NoteOn { note, velocity },
            (true, _) => return false,
            (false, _) => Message::NoteOff { note },
        };
        instrument.send(message)
    }
}

/// What [`devices_available`] returns, with the positions of the remembered devices in the two
/// lists.
///
/// The one place that decides whether a remembered device is still connected. Decided twice, by
/// device name for the list's entry and by whole label for "no longer connected", a device saved by
/// its bare name would be both chosen and declared gone. The MIDI input is matched the same way,
/// by whole port name and then by the name without the port numbers that change when it is
/// reconnected. This also decides which MIDI input the list starts on where no remembered one is
/// connected.
fn devices_listed(state: &Setting, shown: Option<&str>, mut found: Available) -> Available {
    found.output_at = state
        .output
        .as_deref()
        .and_then(|wanted| phaisor_io::audio::place_in(&found.outputs, wanted));
    // Where no remembered output is attached, the list starts where the instrument would choose,
    // not on its first entry, which on Linux is ALSA's null output and plays nothing.
    found.output_start = found.output_at.or(found.output_start);
    found.keyboard_at = state
        .keyboard
        .as_deref()
        .and_then(|wanted| phaisor_io::midi::place_in(&found.keyboards, wanted));
    // Where no remembered input is connected, the list starts where the instrument would choose,
    // not on its first entry, which on Linux is the "Midi Through" loopback. A list asked again
    // stays on the input it showed while that is connected, and where it has gone falls back the
    // same way, rather than to its first entry.
    found.keyboard_start = shown
        .and_then(|wanted| phaisor_io::midi::place_in(&found.keyboards, wanted))
        .or(found.keyboard_at)
        .or_else(|| phaisor_io::midi::first_keyboard(&found.keyboards));
    found
}

/// The MIDI input to remember after starting: what the player chose, or else the port the
/// instrument opened, but never "no MIDI input", so a controller connected later is found again.
fn keyboard_to_remember(chosen: Option<String>, opened: &str) -> Option<String> {
    chosen.or_else(|| Some(opened.to_owned()).filter(|port| port != phaisor_io::midi::NO_PORT))
}

impl Setting {
    /// Start the audio and MIDI on the devices chosen, opening them with `open`, which is
    /// [`start`] in use and a stand-in in tests.
    ///
    /// Devices that open replace the ones in use; devices that will not open leave the instrument
    /// playing as it was, and the words returned say which device failed and why. It never falls
    /// back to a device the player did not choose (`ST.PLAY.04` criterion 4).
    ///
    /// The new devices are opened before the old ones are let go, so that a device that will not
    /// open leaves the instrument playing on the old ones rather than with none; for that moment,
    /// two instruments hold devices. Where the audio output chosen is the one already playing, a
    /// device that one program at a time may hold refuses the second opening. So where opening it
    /// fails, the old instrument is stopped and the opening tried once more, and where that fails
    /// too, the old devices are opened again.
    ///
    /// implements: CAP.UI.SETUP.DEVICES.CHOOSE
    fn start_playing_with(
        &mut self,
        output: Option<String>,
        keyboard: Option<String>,
        open: impl Fn(&Output, &Keyboard, &Sound, &Sound) -> Result<Instrument, run::Error>,
    ) -> Result<(), Refusal> {
        let chosen = output.clone().map_or(Output::SystemDefault, Output::Named);
        let port = keyboard.clone().map_or(Keyboard::First, Keyboard::Named);
        let (lower, upper) = (self.sound_of(Side::Lower), self.sound_of(Side::Upper));
        let computer_keys = self.computer_keys;
        let open_chosen = || {
            let started = open(&chosen, &port, &lower, &upper);
            // With Computer keys on, a missing MIDI controller does not stop the audio: the
            // instrument starts with no MIDI input and plays from the computer keyboard alone.
            // `ST.PLAY.24` is for trying a patch with no controller connected.
            if computer_keys && matches!(started, Err(run::Error::Midi(_))) {
                open(&chosen, &Keyboard::Nothing, &lower, &upper)
            } else {
                started
            }
        };
        let instrument = match open_chosen() {
            Ok(instrument) => {
                if let Some(old) = self.playing.take() {
                    old.stop();
                }
                instrument
            }
            Err(fault @ run::Error::Audio(_)) => {
                // Whatever was playing on another output is left playing, as below.
                let Some(old) = self
                    .playing
                    .take_if(|old| plays_through(old, output.as_deref()))
                else {
                    return Err(Refusal::NotStarted(fault));
                };
                let (device, port_was) = (old.device().to_owned(), old.port().to_owned());
                old.stop();
                match open_chosen() {
                    Ok(instrument) => instrument,
                    Err(fault) => {
                        let port_was = if port_was == NO_PORT {
                            Keyboard::Nothing
                        } else {
                            Keyboard::Named(port_was)
                        };
                        self.playing = open(&Output::Named(device), &port_was, &lower, &upper).ok();
                        self.granted = self
                            .playing
                            .as_ref()
                            .and_then(Instrument::granted_rate)
                            .map(SampleRate::get);
                        return Err(Refusal::NotStarted(fault));
                    }
                }
            }
            // Whatever was playing is left playing, as `CAP.UI.SETUP.DEVICES.CHOOSE` guarantees.
            Err(fault) => return Err(Refusal::NotStarted(fault)),
        };
        // Nothing is said on success: the status bar's Out and In readings already show the
        // devices, and a message repeating them is noise. A failure says so, above, since the
        // readings cannot.
        self.granted = instrument.granted_rate().map(SampleRate::get);
        // What the player chose, and what the instrument opened only where the player chose
        // nothing. The two are different strings: the output list shows a device's name followed
        // by the settings it will run at, while the instrument reports the bare name, which would
        // match nothing in the list when the instrument opened again. The MIDI input's list carries
        // the plain port name, which is what the instrument reports.
        self.output = output.or_else(|| Some(instrument.device().to_owned()));
        self.keyboard = keyboard_to_remember(keyboard, instrument.port());
        self.playing = Some(instrument);
        Ok(())
    }
}

/// Whether `instrument` plays through the audio output named, as the output list names it. The
/// system's default output is never taken to be the one playing: which device it is is the
/// system's to say.
fn plays_through(instrument: &Instrument, output: Option<&str>) -> bool {
    output.is_some_and(|label| {
        phaisor_io::audio::place_in(&[instrument.device().to_owned()], label).is_some()
    })
}
