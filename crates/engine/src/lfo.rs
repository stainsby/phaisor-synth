//! The LFO and the pitch envelope.
//!
//! Component: `CMP.ENGINE.LFO`, specified in `docs/specifications/CMP.ENGINE.LFO.md`.
//!
//! The LFO is global: one for the instrument, not one per voice, so every operator of every
//! sounding voice reads the same LFO phase and a chord is modulated in step. It supplies pitch
//! modulation to all six operators of a voice and amplitude modulation to each operator whose
//! amplitude modulation sensitivity is non-zero. With Key sync on, the LFO phase restarts at the
//! first note of a phrase, a note struck while no other note is sounding; with it off, the LFO
//! runs freely from when the instrument began producing sound. The delay restarts at the first
//! note of a phrase either way. This module holds none of that state: the caller supplies, as
//! [`LfoClock`], how long the delay and the LFO have each been running.
//!
//! Every value here is a closed-form function of the moment asked about and nothing else: no
//! state, no accumulation, no memory of the last call. The DX7 computes three of these quantities
//! by stepping, and each has a closed form here:
//!
//! 1. The phase advances by a fixed increment per step, so the phase at any moment is the
//!    starting phase plus the frequency times the elapsed time.
//! 2. The delay integrates at one rate and then a second, so it is two linear segments with a
//!    known join.
//! 3. Sample-and-hold steps an 8-bit counter once per LFO cycle. The counter's sequence repeats
//!    after 128 steps, so the value after any number of cycles is a table lookup.
//!
//! So an operator's value at a moment stays computable from that moment alone, the property the
//! rest of the engine is organised around. The one exception in the engine remains the operator's
//! feedback, `op::feedback_value`, and this module adds no second one.
//!
//! LFO pitch modulation reaches an operator as a phase offset, the integral of the frequency ratio
//! less one, which the DX7 builds up sample by sample. It has a closed form wherever the depth is
//! constant. While the delay climbs it is summed half an LFO cycle at a time instead, and those
//! sums are kept by the [`Vibrato`] a block asks through; they are worked out from when the note
//! began and nothing else, so a moment's value still does not depend on which block asks for it.
//!
//! # Where the numbers come from
//!
//! Every figure here was read out of `lfo.cc` and `dx7note.cc` in msfa, the DX7 reference engine.
//! Its arithmetic is in integers scaled to its own sample rate; here the same arithmetic is
//! expressed in seconds and hertz, so this instrument's sample rate never enters. Feedback does the
//! same with `op::REFERENCE_PERIOD`, for the same reason: the rate a modulation runs at is part of
//! the patch, and it is the reference's rate.
//!
//! # What the reference comparison cannot check
//!
//! The reference renderer this project compares against renders one note per run and restarts its
//! LFO each time. A comparison against it therefore cannot check that the LFO is shared between
//! voices or that it runs freely with Key sync off; both are asserted by tests in `CMP.IO`. This is
//! recorded in `docs/reference/dx7-reference-renderer.md`, beside oscillator key sync, which is in
//! the same position.

pub mod pitch_envelope;

mod dx7;
mod integral;
mod prepared;
mod settings;
mod vibrato;

#[cfg(test)]
mod tests;

pub(crate) use dx7::SCALE_OFFSET;
pub use prepared::{LfoClock, LfoState, PreparedLfo};
pub use settings::{
    AmpModSensitivity, ControlDepth, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform,
    PitchSensitivity,
};
pub use vibrato::Vibrato;
