//! Tests for `CMP.ENGINE.LFO`, one file per subject.
//!
//! They establish first that every LFO value is a closed-form function of the moment, the property
//! the engine is organised around and the reason the DX7's stepping arithmetic is rewritten rather
//! than ported. Then that the rewrite is faithful: the rates, waveforms, delay, pitch modulation
//! and amplitude modulation are the DX7's.

use super::{
    Lfo, LfoClock, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity, PreparedLfo, Vibrato,
};
use crate::test_support::moment;

mod amplitude;
mod climb;
mod closed_form;
mod delay;
mod figures;
mod integral;
mod pitch;
mod waveform;

/// An LFO from plain settings, with Key sync off.
fn lfo(rate: u8, delay: u8, pitch: u8, amp: u8, sensitivity: u8, shape: LfoWaveform) -> Lfo {
    Lfo {
        rate: LfoRate::new(rate).expect("a rate at or below 99"),
        delay: LfoDelay::new(delay).expect("a delay at or below 99"),
        pitch_depth: LfoDepth::new(pitch).expect("a depth at or below 99"),
        amp_depth: LfoDepth::new(amp).expect("a depth at or below 99"),
        pitch_sensitivity: PitchSensitivity::new(sensitivity).expect("a setting at or below 7"),
        waveform: shape,
        key_sync: false,
    }
}

/// What `lfo_clock_at` in `CMP.IO` passes the engine for the first note of a phrase with Key sync
/// off, on an instrument that has been producing sound for `age` seconds: the delay starts with the
/// note, and the LFO's clock has run since the instrument started.
fn first_note_after(age: f64) -> LfoClock {
    LfoClock {
        delay: 0.0,
        phase: age,
    }
}

/// The largest deviation of the frequency ratio from 1 the LFO's own depth allows: the top of the
/// swing at the depth the delay climbs to, read from the engine. A depth of `d` octaves reaches
/// `2^d` at the top and `2^-d` at the bottom, and the phase offset's rate of change is the
/// frequency ratio minus one.
fn allowed_by_the_depth(prepared: &PreparedLfo) -> f64 {
    prepared.pitch_depth_at(1.0).exp2() - 1.0
}

/// The rate of change of a note's phase offset at a time into the note: the frequency ratio minus
/// one, read as a central difference over `step` either side.
///
/// A central difference is the mean of the rate over the interval, so it never reads above the
/// largest rate in it.
fn pitch_ratio_at(vibrato: &Vibrato, at: f64, step: f64) -> f64 {
    let before = vibrato.phase_offset_per_hz(moment((at - step).max(0.0)));
    let after = vibrato.phase_offset_per_hz(moment(at + step));
    (after - before) / (at + step - (at - step).max(0.0))
}
