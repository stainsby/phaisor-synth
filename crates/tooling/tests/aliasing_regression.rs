//! The 1 dB aliasing regression rule, enforced rather than stated.
//!
//! No oversampling setting may get worse by more than 1 dB without the worsening being answered as
//! a fault. This enforces it over the quick measurement set: the extreme test frequencies, where
//! aliasing is worst and where faults have been found. The full table remains the measurement to
//! run before a release.

use phaisor_engine::render::Quality;
use phaisor_tooling::aliasing::{
    AMOUNTS, GUARD, QUICK_PLACES, QUICK_WINDOW, RATE, pitch_of_window, sound_at_window,
};
use phaisor_tooling::spectrum::{Block, Taper, spectrum, unrelated};

/// How much worse a figure may read before the test fails, in dB.
///
/// The rule's own number: more than 1 dB of worsening at any setting is a fault to answer, not a
/// fluctuation. Loosening this weakens the test, as loosening any tolerance does.
const ALLOWED_WORSENING: f64 = 1.0;

/// The baseline: total unrelated energy relative to the note's, in dB, more negative being
/// cleaner. One row per (bin index, modulation index, oversampling setting), in the iteration
/// order of the test below. Measured on 2026-08-13 at the quick FFT size of 4,096 samples, guard 1,
/// on the fixed test waveform, by the same procedure the test runs, so the comparison is like with
/// like. A row is updated with its previous value, its new value, and the measurement behind the
/// change; a value moving in the worse direction weakens the test.
const BASELINE: [f64; 30] = [
    -66.417_823, // place 33, amount 0, Raw
    -85.230_324, // place 33, amount 0, Light
    -85.308_045, // place 33, amount 0, Balanced
    -85.308_250, // place 33, amount 0, Fine
    -85.308_249, // place 33, amount 0, Finest
    -8.733_492,  // place 33, amount 1, Raw
    -22.991_454, // place 33, amount 1, Light
    -30.328_248, // place 33, amount 1, Balanced
    -38.707_617, // place 33, amount 1, Fine
    -38.722_819, // place 33, amount 1, Finest
    4.501_835,   // place 33, amount 4, Raw
    -5.096_038,  // place 33, amount 4, Light
    -12.027_162, // place 33, amount 4, Balanced
    -23.403_150, // place 33, amount 4, Fine
    -23.616_390, // place 33, amount 4, Finest
    -16.130_492, // place 257, amount 0, Raw
    -33.930_561, // place 257, amount 0, Light
    -36.190_113, // place 257, amount 0, Balanced
    -36.194_227, // place 257, amount 0, Fine
    -36.194_248, // place 257, amount 0, Finest
    8.368_414,   // place 257, amount 1, Raw
    5.061_412,   // place 257, amount 1, Light
    -6.948_591,  // place 257, amount 1, Balanced
    -14.332_949, // place 257, amount 1, Fine
    -19.427_627, // place 257, amount 1, Finest
    15.849_990,  // place 257, amount 4, Raw
    12.790_236,  // place 257, amount 4, Light
    8.887_083,   // place 257, amount 4, Balanced
    6.262_176,   // place 257, amount 4, Fine
    -9.389_686,  // place 257, amount 4, Finest
];

/// No setting's unrelated energy reads more than [`ALLOWED_WORSENING`] worse than its baseline.
#[test]
fn no_setting_gets_worse_than_the_baseline_by_more_than_one_decibel() {
    let mut index = 0;
    let mut failures = Vec::new();
    for &place in &QUICK_PLACES {
        for &amount in &AMOUNTS {
            for quality in Quality::ALL {
                let samples = sound_at_window(quality, place, amount, QUICK_WINDOW);
                let block = Block::new(&samples).expect("the quick window is a power of two");
                let measured = spectrum(block, RATE, Taper::Rectangular);
                let note = measured
                    .note_at(pitch_of_window(place, QUICK_WINDOW))
                    .expect("every quick pitch is a whole number of places by construction");
                let split = unrelated(&measured, note, GUARD);
                let now = split.decibels();
                let was = BASELINE[index];
                if now > was + ALLOWED_WORSENING {
                    failures.push(format!(
                        "pitch place {place}, modulation {amount}, {quality:?}: {was:.3} dB \
                         in the baseline, {now:.3} dB now — {:.3} dB worse",
                        now - was
                    ));
                }
                index += 1;
            }
        }
    }
    assert_eq!(
        index,
        BASELINE.len(),
        "the baseline no longer matches the measured set"
    );
    assert!(
        failures.is_empty(),
        "aliasing got worse by more than {ALLOWED_WORSENING} dB, which is a fault to answer, not \
         a fluctuation. If the worsening is intended, the baseline update states old, new and the \
         measurement:\n{}",
        failures.join("\n")
    );
}
