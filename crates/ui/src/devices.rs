//! See and change the audio output and the MIDI input in use.
//!
//! Capability `CAP.UI.SETUP.DEVICES.CHOOSE`.
//!
//! This is `ST.PLAY.04` on the screen as well as on the command line, where `phaisor-play
//! --list`, `--output` and `--keyboard` do the same.

use phaisor_io::audio::outputs_offered;
use phaisor_io::midi::keyboards;

#[cfg(test)]
mod tests;

/// What this machine offers, ready to be shown as two lists. Nothing, by default.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Available {
    /// Every audio output, named as the device reports it.
    pub(crate) outputs: Vec<String>,
    /// Every MIDI input, named as the device reports it.
    pub(crate) keyboards: Vec<String>,
    /// The index of the remembered audio output in `outputs`, or `None` where it is absent.
    pub(crate) output_at: Option<usize>,
    /// The audio output the list starts on, or `None` where the list is empty: the remembered one
    /// where it is attached, otherwise the one the instrument chooses on the player's behalf, the
    /// system's default output where it is listed and otherwise the first that is not ALSA's null
    /// output. The page plays whichever audio output the list shows when Play is pressed.
    pub(crate) output_start: Option<usize>,
    /// The index of the remembered MIDI input in `keyboards`, or `None` where it is absent.
    pub(crate) keyboard_at: Option<usize>,
    /// The MIDI input the list starts on, or `None` where the list is empty: the remembered one
    /// where it is attached, otherwise the first that is not the loopback, otherwise the first
    /// entry. The instrument listens to whichever MIDI input the list shows, so this is the input
    /// it plays from when it starts by itself.
    pub(crate) keyboard_start: Option<usize>,
}

/// List the devices this machine has.
///
/// An empty list is an answer, not a failure, on the terms `CAP.IO.DEVICES` guarantees: a machine
/// with nothing attached is an ordinary situation, and the interface shows "None found" rather
/// than an error. Listing opens, holds and changes nothing, so it is safe while playing.
///
/// implements: CAP.UI.SETUP.DEVICES.CHOOSE
/// uses: CAP.IO.DEVICES
#[must_use]
pub(crate) fn what_this_machine_has() -> Available {
    let offered = outputs_offered();
    Available {
        outputs: offered.labels,
        keyboards: keyboards(),
        output_at: None,
        output_start: offered.start,
        keyboard_at: None,
        keyboard_start: None,
    }
}
