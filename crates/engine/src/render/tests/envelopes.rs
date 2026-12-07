//! Envelopes, Levels and velocity: how a note starts and ends, and what scales an operator.

use super::{CLIPPING_CEILING, OPENING_SILENCE_BOUND, envelope_rate, render_fresh, voice};
use crate::graph::FeedbackState;
use crate::lfo::LfoClock;
use crate::op::{Envelope, Rate, RateScaling, Velocity, VelocitySensitivity, tail_after};
use crate::render::{Level, Quality, Renderer};
use crate::test_support::{amount, count_to_f64, moment, peak_of, sample_rate, shapes, unit};

/// A note rendered from moment zero produces finite samples within full scale at every setting.
///
/// Not one of the specification's named tests. The renderer needs values from just before each
/// output sample to filter without delay, and at moment zero there is no "just before". Moments
/// before zero are treated as silence, because the operator was not sounding then; the choice is
/// recorded in the code, and this test makes it visible rather than incidental.
#[test]
fn a_note_starting_at_the_beginning_of_time_starts_from_silence() {
    let shapes = shapes();
    let voice = voice(&shapes[1], &shapes[0], 2.0);
    for quality in Quality::ALL.iter().copied() {
        let mut block = [0.0_f64; 64];
        render_fresh(quality, &voice, 48_000.0, 0.0, &mut block);
        for sample in block {
            assert!(sample.is_finite());
            assert!(sample.abs() <= CLIPPING_CEILING);
        }
    }
}

/// A block containing the start of a note begins at silence; a block containing the end of a
/// released note reaches silence and stays there.
///
/// The specification's sentence, asserted under its own name. The margin after the release: the
/// envelope reaches zero when the release segment ends, and the decimation filter carries a short
/// memory past that, so "stays there" is asserted from 5 ms after the envelope's end. The margin is
/// on when silence starts, not on silence itself, which is exact from then on.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "silence after the envelope's end is exact, so it is asserted exactly"
)]
fn a_note_begins_and_ends_in_silence() {
    let shapes = shapes();
    let mut voice = voice(&shapes[1], &shapes[0], 1.5);
    let envelope = Envelope {
        levels: [unit(1.0), unit(0.8), unit(0.8), unit(0.0)],
        rates: [
            envelope_rate(90),
            envelope_rate(90),
            Rate::FASTEST,
            envelope_rate(85),
        ],
        scaling: RateScaling::NONE,
    };
    for operator in &mut voice.operators {
        operator.envelope = envelope;
    }
    // Key release at 0.1 s.
    let key_up = 0.10;
    voice.released = Some(moment(key_up));

    let rate = sample_rate(48_000.0);
    // Asked of the engine rather than written here. The release time depends on how far the
    // envelope had risen at key release, so a figure typed here would be a second copy of
    // something only the engine knows.
    let ends_at = key_up + tail_after(&envelope, moment(key_up));
    let silent_from = ends_at + 0.005; // the envelope's end plus the stated margin
    let closing_from = ends_at - 0.010;

    for quality in Quality::ALL.iter().copied() {
        let mut renderer = Renderer::new(quality, 1024);

        // The block containing the start: its first sample is within the opening bound of
        // silence, and the note then sounds, so the assertion concerns a real note.
        let mut opening = [0.0_f64; 1024];
        let mut remembered = FeedbackState::new();
        renderer.render(
            &voice,
            rate,
            moment(0.0),
            LfoClock::alone(moment(0.0)),
            &mut remembered,
            &mut opening,
        );
        assert!(
            opening[0].abs() <= OPENING_SILENCE_BOUND,
            "at {quality:?} the note did not begin at silence: first sample {}",
            opening[0]
        );
        assert!(
            opening.iter().any(|sample| sample.abs() > 1e-3),
            "at {quality:?} the note never sounded, so this test was asserting nothing"
        );

        // A block containing the end of the released note: signal, then silence that stays.
        // 1,024 samples at 48 kHz span about 21 ms, so a block starting 10 ms before the end
        // crosses it with room on both sides.
        let mut closing = [0.0_f64; 1024];
        renderer.render(
            &voice,
            rate,
            moment(closing_from),
            LfoClock::alone(moment(closing_from)),
            &mut remembered,
            &mut closing,
        );
        assert!(
            closing.iter().any(|sample| sample.abs() > 0.0),
            "at {quality:?} the release tail was already silent, so the crossing is untested"
        );
        let mut silent_samples = 0_usize;
        for (index, sample) in closing.iter().enumerate() {
            let at = closing_from + count_to_f64(index) / 48_000.0;
            if at >= silent_from {
                assert_eq!(
                    *sample,
                    0.0,
                    "at {quality:?} the note was not silent {at:.4}s in, {:.4}s after its \
                     envelope ended: sample {sample}",
                    at - ends_at
                );
                silent_samples += 1;
            }
        }
        assert!(
            silent_samples > 0,
            "at {quality:?} the block ended before the margin after the envelope's end, so \
             silence was never checked"
        );
    }
}

/// The envelope scales feedback exactly as it scales modulation.
///
/// A voice whose modulator holds a sustain level of exactly one half, with a modulation index and
/// a feedback amount, must, once the envelope has settled, produce the same samples as a voice
/// whose modulator holds full sustain with both halved. Halving is exact in this arithmetic, so the
/// comparison is to the bit, and it can pass only if the renderer scales the feedback amount by the
/// envelope's level as it scales the modulation index. This makes feedback follow the note: as a
/// note decays, its feedback decays with it, and the timbre relaxes towards the plain waveform.
#[test]
fn the_envelope_scales_feedback_like_modulation() {
    let [carrier_shape, modulator_shape, _] = shapes();

    let build = |sustain: f64, index: f64, feedback: f64| {
        let mut voice = voice(&carrier_shape, &modulator_shape, index);
        voice.operators[1].feedback = amount(feedback);
        voice.operators[1].envelope = Envelope {
            levels: [unit(1.0), unit(sustain), unit(sustain), unit(0.0)],
            // Quick enough to have settled long before the moments this test reads.
            rates: [
                envelope_rate(80),
                envelope_rate(70),
                Rate::FASTEST,
                envelope_rate(60),
            ],
            scaling: RateScaling::NONE,
        };
        voice
    };

    let half_sustain = build(0.5, 0.8, 0.06);
    let pre_halved = build(1.0, 0.4, 0.03);

    // Both envelopes have settled long before half a second; from there the first voice's
    // envelope level is exactly one half and the second's exactly one.
    let mut settled_half = [0.0f64; 256];
    let mut settled_pre = [0.0f64; 256];
    render_fresh(
        Quality::DEFAULT,
        &half_sustain,
        48_000.0,
        0.5,
        &mut settled_half,
    );
    render_fresh(
        Quality::DEFAULT,
        &pre_halved,
        48_000.0,
        0.5,
        &mut settled_pre,
    );
    assert_eq!(
        settled_half.map(f64::to_bits),
        settled_pre.map(f64::to_bits),
        "half sustain with full amounts must equal full sustain with halved amounts, to the bit"
    );

    // The guard that the comparison is not vacuous: with unequal feedback amounts the two voices
    // must not produce the same samples.
    let unequal = build(1.0, 0.4, 0.06);
    let mut different = [0.0f64; 256];
    render_fresh(Quality::DEFAULT, &unequal, 48_000.0, 0.5, &mut different);
    assert_ne!(
        settled_pre.map(f64::to_bits),
        different.map(f64::to_bits),
        "a different feedback amount must be audible in the samples, or this test proves nothing"
    );
}

/// The loudest Level is the DX7's full output level raised by the strongest Vel sens at the
/// hardest velocity, 224 DX7 level steps above full output.
///
/// Vel sens only reduces level here, so no operator is louder than the DX7's hardest velocity at
/// the strongest setting made it: an operator's Level can reach that and no further, and velocity
/// never raises it.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the loudest Level is defined as this gain, so the two must be the same number"
)]
fn the_loudest_level_is_the_dx7s_at_full_velocity_and_the_strongest_vel_sens() {
    let loudest = Level::LOUDEST.get();
    assert_eq!(
        loudest,
        VelocitySensitivity::STRONGEST.dx7_gain_at(Velocity::MAX),
        "the loudest level is what the DX7 reached at its hardest velocity and strongest setting"
    );
    assert!(
        (loudest.log2() - 224.0 / 256.0).abs() < 1e-15,
        "two hundred and twenty-four of the DX7's level steps above its full output level: {loudest}"
    );
    assert!(
        Level::new(loudest).is_some(),
        "the loudest level is a level"
    );
    assert!(
        Level::new(loudest + loudest * f64::EPSILON).is_none(),
        "nothing above the loudest level is a level"
    );
    println!(
        "the loudest level is {:.4} dB above the DX7's full output level",
        20.0 * loudest.log10()
    );
}

/// The nearest level to any number is the number itself where it is a level, the nearer end of the
/// range where it is outside, and silence where it is not a number.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a level inside the range must come back as exactly the number given"
)]
fn the_nearest_level_clamps_and_takes_not_a_number_as_silence() {
    let loudest = Level::LOUDEST.get();
    for inside in [0.0, 0.25, 1.0, loudest] {
        assert_eq!(Level::nearest(inside).get(), inside, "{inside} is a level");
    }
    for (outside, nearest) in [
        (-0.5, 0.0),
        (f64::NEG_INFINITY, 0.0),
        (loudest * 2.0, loudest),
        (f64::INFINITY, loudest),
        (f64::NAN, 0.0),
    ] {
        assert_eq!(
            Level::nearest(outside).get(),
            nearest,
            "the nearest level to {outside} is {nearest}"
        );
    }
}

/// Velocity sensitivity on a modulator changes the timbre; on a carrier it changes only the level.
///
/// Per-operator velocity sensitivity can do this, and a whole-note velocity rule cannot. The test
/// is a contrast rather than a measurement: with the sensitivity on the carrier, two velocities
/// give the same waveform at two levels; with it on the modulator, they give different waveforms.
/// Both renders are normalised to their own peak first, so what is compared is waveform, never
/// level.
#[test]
fn a_modulator_following_velocity_changes_the_tone() {
    let shapes = shapes();

    let rendered =
        |on_carrier: VelocitySensitivity, on_modulator: VelocitySensitivity, velocity: u8| {
            let mut voice = voice(&shapes[0], &shapes[1], 2.0);
            voice.operators[0].velocity = on_carrier;
            voice.operators[1].velocity = on_modulator;
            voice.velocity = Velocity::new(velocity).expect("a real velocity");
            let mut out = [0.0_f64; 512];
            render_fresh(Quality::Balanced, &voice, 44_100.0, 0.1, &mut out);
            let peak = peak_of(&out);
            assert!(peak > 0.0, "a rendering with no sound in it proves nothing");
            out.map(|s| s / peak)
        };

    let shape_apart = |a: [f64; 512], b: [f64; 512]| -> f64 {
        (a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y) * (x - y))
            .sum::<f64>()
            / 512.0)
            .sqrt()
    };

    let strong = VelocitySensitivity::STRONGEST;
    // On the carrier: two velocities, one waveform.
    let heard_soft = rendered(strong, VelocitySensitivity::NONE, 40);
    let heard_hard = rendered(strong, VelocitySensitivity::NONE, 120);
    let heard_apart = shape_apart(heard_soft, heard_hard);

    // On the modulator: two velocities, two waveforms.
    let modulating_soft = rendered(VelocitySensitivity::NONE, strong, 40);
    let modulating_hard = rendered(VelocitySensitivity::NONE, strong, 120);
    let modulating_apart = shape_apart(modulating_soft, modulating_hard);

    println!(
        "shape apart with the setting on the carrier: {heard_apart:.2e}; on the modulator: \
         {modulating_apart:.2e}"
    );
    assert!(
        heard_apart < 1e-9,
        "the setting on the operator that is heard changed the shape as well as the size, by \
         {heard_apart}"
    );
    assert!(
        modulating_apart > 0.05,
        "the setting on the operator doing the modulating changed the tone by only \
         {modulating_apart}, which is not the point of it"
    );
}
