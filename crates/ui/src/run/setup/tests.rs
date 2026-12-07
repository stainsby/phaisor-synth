//! Tests for the settings menu and the devices, one file per subject: oversampling, note cutoff,
//! Defaults, the computer keyboard, the device lists, and starting on the devices chosen.
//! `CAP.UI.SETUP`.

mod computer_keys;
mod cutoff;
mod defaults;
mod devices;
mod oversampling;
mod starting;

/// A MIDI input no machine has, standing in for a controller that is not attached.
const NO_SUCH_KEYBOARD: &str = "a keyboard no machine has";
