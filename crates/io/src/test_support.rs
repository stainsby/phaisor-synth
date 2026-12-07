//! Helpers the crate's tests share: keys, notes and transposes built from plain numbers that a test
//! knows are in range.

use phaisor_engine::op::{Key, Transpose};

use crate::notes::Message;

/// The key with this number, for a test that names keys by number.
pub(crate) fn key(number: u8) -> Key {
    Key::new(number).expect("a key MIDI can send")
}

/// A note-on for the key numbered `note` at `velocity`, for a test that names keys by number.
pub(crate) fn note_on(note: u8, velocity: u8) -> Message {
    Message::NoteOn {
        note: key(note),
        velocity,
    }
}

/// A note-off for the key numbered `note`, for a test that names keys by number.
pub(crate) fn note_off(note: u8) -> Message {
    Message::NoteOff { note: key(note) }
}

/// The transpose of so many semitones, for a test that names a transpose by number.
pub(crate) fn semitones(shift: i8) -> Transpose {
    Transpose::new(shift).expect("a test's transpose is within two octaves")
}
