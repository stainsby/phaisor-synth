//! A patch played through the instrument's own conversion and player, `CAP.IO.PLAY`, with every
//! instrument setting at its default, for the tests that play saved patches.

#![allow(
    dead_code,
    reason = "each test file that includes this module uses part of it"
)]

use std::num::NonZeroUsize;

use phaisor_engine::op::Key;
use phaisor_engine::render::SampleRate;
use phaisor_io::notes::Message;
use phaisor_io::sound::{InstrumentSettings, Sound};
use phaisor_patch::Patch;
use phaisor_tooling::convert::samples_in;
use phaisor_tooling::offline;

/// The sample rate everything here is played at, in Hz.
pub const RATE: f64 = 48_000.0;

/// The block size the player renders in here, chosen for these tests rather than taken from the
/// audio thread's: a message waits for the start of the next block, so each cue is applied within
/// 256 samples of its time, 5.3 ms at [`RATE`].
const BLOCK: NonZeroUsize = NonZeroUsize::new(256).expect("256 is not zero");

/// One message to the player, and its time in seconds.
pub type Cue = (f64, Message);

/// Plays a patch through the instrument's own player and returns `seconds` of its output.
///
/// A message is applied at the first start of a block at or after its time, as in the running
/// instrument: a message arriving while a block is being filled waits for the next one, because a
/// block is never half-changed. Messages applied at the same start of a block are applied in order
/// of their times.
#[must_use]
pub fn perform(patch: &Patch, seconds: f64, cues: &[Cue]) -> Vec<f64> {
    let mut cues = cues.to_vec();
    cues.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at_block_starts: Vec<offline::Cue> = cues
        .iter()
        .map(|&(time, message)| {
            (
                samples_in(time, RATE).next_multiple_of(BLOCK.get()),
                message,
            )
        })
        .collect();
    let mut player = offline::player(
        &Sound::of(patch, &InstrumentSettings::default()),
        SampleRate::new(RATE).expect("a real rate"),
        BLOCK,
    );
    offline::play(&mut player, &at_block_starts, samples_in(seconds, RATE))
}

/// A note-on at one time and its note-off at another.
#[must_use]
pub fn key(note: u8, velocity: u8, down: f64, up: f64) -> Vec<Cue> {
    let note = Key::new(note).expect("a key MIDI can send");
    vec![
        (down, Message::NoteOn { note, velocity }),
        (up, Message::NoteOff { note }),
    ]
}

/// One note held for a given time, rendered for a given length.
#[must_use]
pub fn one_note(patch: &Patch, note: u8, velocity: u8, held: f64, seconds: f64) -> Vec<f64> {
    perform(patch, seconds, &key(note, velocity, 0.0, held))
}
