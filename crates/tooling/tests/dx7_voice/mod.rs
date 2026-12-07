//! A DX7 voice built for a test, as a bank file holds it, for the tests that need one whose every
//! setting they know.
//!
//! Shared by the integration tests and, through a `#[path]` attribute, by the crate's own unit
//! tests, so that a field added to the voice is set in one place.

#![allow(
    dead_code,
    reason = "each test file that includes this module uses part of it"
)]

use phaisor_patch::dx7::{Unpacked, UnpackedLfo, UnpackedOperator};

/// A DX7 bank file of 32 voices, voice `n` named `name(n)`: algorithm 1, every operator a sine at
/// coarse ratio 1 and full output, its envelope going at rates 95, 60 and 40 to levels 99, 85 and
/// 70 and held at 70 until release, with no velocity sensitivity, keyboard scaling or detuning.
///
/// Written as the DX7 packs a voice, byte by byte, because the importer reads that form and a test
/// of reading it must not be built by the code it tests.
pub fn packed_bank(name: impl Fn(usize) -> [u8; 10]) -> Vec<u8> {
    let mut bank = vec![0xf0, 0x43, 0x00, 0x09, 0x20, 0x00];
    for number in 1..=32 {
        let mut voice = Vec::with_capacity(128);
        for _ in 0..6 {
            voice.extend_from_slice(&[95, 60, 40, 70]); // envelope rates
            voice.extend_from_slice(&[99, 85, 70, 0]); // envelope levels
            voice.extend_from_slice(&[0, 0, 0, 0]); // break point, depths and curves
            voice.push(7 << 3); // detune 7, which is none
            voice.push(0); // amplitude and velocity sensitivity
            voice.push(99); // output level
            voice.push(1 << 1); // ratio, coarse 1
            voice.push(0); // fine
        }
        voice.extend_from_slice(&[99, 99, 99, 99, 50, 50, 50, 50]); // a flat pitch envelope
        voice.extend_from_slice(&[0, 1 << 3, 35, 0, 0, 0, 0, 24]); // algorithm 1 to transpose
        voice.extend_from_slice(&name(number));
        assert_eq!(voice.len(), 128, "a packed voice is 128 bytes");
        bank.extend_from_slice(&voice);
    }
    bank.extend([0, 0xf7]);
    bank
}

/// A sine operator whose envelope rises at `rates` to full level and holds there until the key is
/// released, at output level `output` and coarse frequency ratio `coarse`, with no velocity
/// sensitivity, no keyboard scaling and no detuning.
pub fn held_operator(rates: [u8; 4], output: u8, coarse: u8) -> UnpackedOperator {
    UnpackedOperator {
        rates,
        levels: [99, 99, 99, 0],
        output,
        fixed: false,
        coarse,
        fine: 0,
        detune: 7,
        rate_scaling: 0,
        velocity: 0,
        amp_mod_sensitivity: 0,
        break_point: 39,
        left_depth: 0,
        right_depth: 0,
        left_curve: 0,
        right_curve: 0,
    }
}

/// A voice of `operators`, listed as the file stores them, operator 6 first, on DX7 algorithm
/// `algorithm` at feedback `feedback`, and otherwise at rest: untransposed, with oscillator key sync,
/// the LFO at depth zero and the pitch envelope flat.
pub fn voice(
    algorithm: u8,
    feedback: u8,
    operators: [UnpackedOperator; 6],
    name: [u8; 10],
) -> Unpacked {
    Unpacked {
        operators,
        algorithm,
        feedback,
        osc_key_sync: true,
        transpose: 24,
        lfo: UnpackedLfo {
            rate: 35,
            delay: 0,
            pitch_depth: 0,
            amp_depth: 0,
            key_sync: false,
            waveform: 0,
            pitch_sensitivity: 0,
        },
        pitch_envelope: [99, 99, 99, 99, 50, 50, 50, 50],
        name,
    }
}
