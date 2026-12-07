//! Audio out and MIDI in.
//!
//! Component: `CMP.IO`.
//!
//! This crate hands the engine's samples to the operating system's audio output and reads the
//! player's MIDI keyboard.
//!
//! Its main job is to join two unsynchronised clocks: the audio device requests each block on a
//! hard deadline, and MIDI messages arrive whenever the player sends them. On the audio thread
//! nothing allocates, takes a lock or can fail, apart from one request for real-time priority
//! before it fills its first block ([`Deadline`]); each thread-crossing says which atomic orderings
//! it relies on and why. The modules are:
//!
//! - [`sound`]: the patch and the instrument settings the player takes, and the one conversion from
//!   a patch to them.
//! - [`notes`]: `CAP.IO.NOTES`. MIDI messages in, sounding notes out. No hardware and no threads;
//!   most of the logic that could be wrong is here.
//! - [`events`]: the fixed-size ring buffer that carries messages between threads without the
//!   audio thread ever waiting.
//! - [`perform`]: `CAP.IO.PERFORM`. The performance controls other than the keys: pitch bend, the
//!   mod wheel, the sustain pedal and master tuning.
//! - [`play`]: `CAP.IO.PLAY`. Fills each block the device requests.
//! - [`audio`]: `CAP.IO.AUDIO.OPEN`. Opens and closes an audio output.
//! - [`midi`]: `CAP.IO.MIDI.LISTEN`. Opens a MIDI input and receives messages.
//! - [`run`]: `CAP.IO.RUN`. The whole instrument running, shut down cleanly on any exit.
//!
//! Polyphony is a player setting from 1 to 128 notes, opening at 16 ([`notes::Polyphony`]). How it
//! is bounded and how a note ends are stated with their reasons in `docs/specifications/CMP.IO.md`.
//!
//! Every error here puts its cause in its own message and gives none as its
//! [`source`](std::error::Error::source), so that a report walking the chain prints each cause
//! once. The message is what a player reads, and one of the causes, `midir`'s connection failure,
//! has no `Error` implementation to be a source at all. [`run::Error`] is transparent.
//!
//! A note rendered without any device:
//!
//! ```
//! use phaisor_engine::op::Key;
//! use phaisor_engine::render::{Quality, SampleRate};
//! use phaisor_io::{Message, Player, Settings, Sound};
//!
//! let rate = SampleRate::new(48_000.0).expect("a positive rate");
//! let settings = Settings { quality: Quality::DEFAULT, rate, largest_block: 512 };
//! let mut player = Player::new(settings, &Sound::default());
//! player.apply(Message::NoteOn { note: Key::MIDDLE_C, velocity: 100 }, 0);
//! let mut block = [0.0; 512];
//! player.fill_without_reading_messages(&mut block, 0);
//! assert!(block.iter().any(|sample| *sample != 0.0));
//! ```

pub mod audio;
pub mod events;
pub mod midi;
pub mod notes;
pub mod perform;
pub mod play;
pub mod run;
pub mod sound;

mod convert;
mod deadline;
#[cfg(test)]
mod test_support;

pub use deadline::Deadline;
pub use events::Events;
pub use notes::Message;
pub use perform::{Performance, Wheels};
pub use play::{Player, Settings};
pub use run::Instrument;
pub use sound::Sound;
