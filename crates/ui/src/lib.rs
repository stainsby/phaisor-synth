//! `CMP.UI`: the instrument's interface.
//!
//! The part of the instrument the player looks at and operates: the algorithm that routes the six
//! operators, the waveform and envelope of the operator being edited, the patches saved and
//! loaded, the rates the engine is running at, and the audio output and MIDI input in use.
//!
//! One condition governs everything here: audio production takes priority over the interface, and
//! the interface must not slow it appreciably. `docs/specifications/CMP.UI.md` breaks that into six
//! points that can each be checked. Two of them are visible in the shape of this crate:
//!
//! - Nothing here runs on the audio thread. Every module below is arithmetic over engine values;
//!   the only thing that reaches the audio thread is a whole instrument setting published through
//!   the lock-free handover `CMP.IO` provides, which the audio thread reads without waiting.
//! - Redrawing is caused by change, never by a timer. The one timer here offers the audio thread a
//!   setting it had no room for, runs only while one is held, and redraws nothing.
//!
//! The modules: `wire` is the algorithm display and its routing, `envelope` the operator's
//! envelope, `patches` saving and loading patches, and `rates` the sample rate and
//! oversampling readings. [`show`] draws one operator's waveform and [`controls`] holds its four
//! waveform controls.
//!
//! Every control is a dial with concentric bands. [`band`] is the one piece of arithmetic behind
//! all eleven of them, `marks` says where the values worth finding are, and [`pitch`] splits one
//! frequency ratio into the coarse, fine and detune bands. The coarse band can rest only on a
//! useful ratio; the other two carry marks.
//!
//! `instrument` holds the settings that belong to the whole instrument rather than to one
//! operator, among them Volume, the LFO and the pitch envelope; `keyboard` an operator's keyboard
//! level scaling; `scaling` the grid the screen is laid out on; `settings` what is kept between
//! runs; and `devices` the audio outputs and MIDI inputs on offer. [`run`] is the running program.

// What the program's binary, the programs in `examples/` and the integration tests in `tests/`
// name is public; everything else is the crate's own.
pub mod band;
pub mod controls;
mod convert;
mod decibels;
mod devices;
mod envelope;
mod graph;
mod instrument;
mod keyboard;
mod marks;
#[cfg(test)]
mod node;
mod patches;
pub mod pitch;
mod rates;
pub mod run;
mod scaling;
mod settings;
pub mod show;
mod side;
mod steps;
pub mod wire;
mod words;
