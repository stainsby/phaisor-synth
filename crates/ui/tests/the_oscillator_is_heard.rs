//! The LFO and the pitch envelope are heard on the patch the instrument opens with.
//!
//! A rendering test rather than a settings test: every control on the Instrument panel could move
//! its own setting, every setting reach the engine, and every value come back on the next screen,
//! while turning a dial changed nothing audible. The LFO's pitch and amplitude modulation are each
//! scaled by a sensitivity, and with both sensitivities at 0 in the opening patch the depth dials
//! would do nothing. So these tests render.

use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, LfoDepth, LfoRate, PitchSensitivity};
use phaisor_engine::op::{Key, Moment, Span};
use phaisor_patch::Patch;
use phaisor_tooling::sweep::render_ours;

/// The tolerance table for hearing the LFO.
///
/// Each figure carries the date of the measurement it came from, and each was written after the
/// measurement was printed, not before.
mod bounds {
    /// How far a sample must change before a setting counts as heard.
    ///
    /// A chosen figure, well below what was measured, not a measurement. Measured on 2026-12-05,
    /// rendered through the player: 0.230 for pitch modulation at depth 90 and 0.124 for amplitude
    /// modulation. This bound is more than ten times smaller, so it asserts that the change is
    /// audible at all rather than pinning a value that would have to change whenever the timbre
    /// did.
    pub const HEARD: f64 = 0.01;
}

/// The note rendered, its length in seconds, and how long the key is held.
const NOTE: Key = Key::MIDDLE_C;
const SECONDS: f64 = 1.5;
const HELD: f64 = 1.0;

/// The largest difference between corresponding samples of two renderings.
fn furthest(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(
        a.len(),
        b.len(),
        "two renderings of one note are the same length"
    );
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f64::max)
}

fn heard(patch: &Patch) -> Vec<f64> {
    render_ours(
        patch,
        NOTE,
        Span::new(SECONDS).expect("a length of time"),
        Moment::new(HELD).expect("a time after note-on"),
    )
}

fn quick() -> LfoRate {
    LfoRate::new(40).expect("forty is one of the hundred settings")
}

fn deep() -> LfoDepth {
    LfoDepth::new(90).expect("ninety is one of the hundred settings")
}

/// Raising the LFO's pitch modulation depth alone is heard on the opening patch, and so is raising
/// its amplitude modulation depth alone.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "two renders of one patch are bit-identical, so the claim is a difference of exactly zero"
)]
fn the_oscillator_is_heard_on_the_patch_the_instrument_opens_with() {
    let opening = phaisor_ui::run::opening_patch();
    let still = heard(&opening);

    // The control case: the same patch rendered again must be bit-identical, or nothing below
    // means anything.
    assert_eq!(
        furthest(&still, &heard(&opening)),
        0.0,
        "the same patch rendered twice must be identical"
    );

    let mut lfo_on_pitch = opening;
    lfo_on_pitch.lfo.rate = quick();
    lfo_on_pitch.lfo.pitch_depth = deep();
    assert!(
        furthest(&still, &heard(&lfo_on_pitch)) > bounds::HEARD,
        "raising the oscillator's pitch alone must be heard on the opening patch"
    );

    let mut lfo_on_amplitude = opening;
    lfo_on_amplitude.lfo.rate = quick();
    lfo_on_amplitude.lfo.amp_depth = deep();
    assert!(
        furthest(&still, &heard(&lfo_on_amplitude)) > bounds::HEARD,
        "raising the oscillator's loudness alone must be heard on the opening patch"
    );
}

/// The two modulation sensitivities raised in the opening patch do not change how it sounds.
///
/// Both only scale an LFO depth, and both depths are 0 in the opening patch, so it must render
/// bit-identically with the sensitivities at 0. A change to the opening patch's sound made for the
/// sake of a control would be a regression nobody chose.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "two renders of one patch are bit-identical, so the claim is a difference of exactly zero"
)]
fn the_opening_sound_is_unchanged_by_opening_the_oscillators_gates() {
    let opening = phaisor_ui::run::opening_patch();
    let mut shut = opening;
    shut.lfo.pitch_sensitivity = PitchSensitivity::NONE;
    for operator in &mut shut.operators {
        operator.amp_mod_sensitivity = AmpModSensitivity::NONE;
    }
    assert_eq!(
        furthest(&heard(&opening), &heard(&shut)),
        0.0,
        "opening the oscillator's gates must not change what the instrument opens sounding like"
    );
}

/// The pitch envelope is heard on the patch the instrument opens with, and needs no sensitivity
/// raised.
///
/// Checked beside the LFO because the two are set on the same panel, and a measured "already
/// heard" is worth as much as a fix.
#[test]
fn the_pitch_envelope_is_heard_on_the_patch_the_instrument_opens_with() {
    let opening = phaisor_ui::run::opening_patch();
    let flat = heard(&opening);
    for place in 0..4 {
        let mut bending = opening;
        // Well away from 50, the level that shifts nothing.
        let mut rates = bending.pitch_envelope.rates();
        let mut levels = bending.pitch_envelope.levels();
        levels[place] = 90;
        rates[place] = 60;
        bending.pitch_envelope =
            PitchEnvelope::new(rates, levels).expect("settings within 0 to 99");
        assert!(
            furthest(&flat, &heard(&bending)) > bounds::HEARD,
            "moving place {} of the pitch envelope must be heard",
            place + 1
        );
    }
}
