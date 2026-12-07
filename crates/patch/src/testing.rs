//! Patches for the tests of the crates that use this one, behind the `testing` feature.

use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{
    AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity,
};
use phaisor_engine::op::{
    Curve, Envelope, FrequencyRatio, Key, LevelScaling, ModulationIndex, Rate, RateScaling,
    ScalingDepth, Tuning, VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, Orientation, Phase, Unit};

use crate::{OperatorSetting, Patch, Transpose};

/// A patch with every setting the player reads away from where the patch the instrument opens
/// with, and the player's default sound, hold it, and each operator's different from its
/// neighbours', so that a setting dropped, reset or taken from the wrong operator on the way to the
/// player shows. The tests that use it check that each setting is moved, so a change to either of
/// those patches that met this one fails there rather than passing unseen.
///
/// The settings only the editor reads, which operators are present and whether envelopes and
/// keyboard scaling are linked, are not chosen to differ from anything: every operator is present,
/// and nothing is linked.
///
/// # Panics
///
/// Never: every value is within its setting's range, and the tests that call this build it.
#[must_use]
pub fn every_setting_moved() -> Patch {
    let unit = |value: f64| Unit::new(value).expect("within nothing to full");
    let rate = |setting: u8| Rate::new(setting).expect("at or below 99");
    let op = |which: u8| Operator::new(which).expect("six operators exist");
    let operators = std::array::from_fn(|which| {
        let small = u8::try_from(which).expect("an operator's index fits a byte");
        let along = f64::from(small) / 10.0;
        OperatorSetting {
            orientation: Orientation {
                inverted: which % 2 == 0,
                reversed: which % 2 == 1 || which % 3 == 0,
            },
            controls: Controls {
                interior: unit(0.1 + along),
                shape: [unit(0.2 + along), unit(0.35 + along), unit(0.45 + along)],
            },
            tuning: Tuning::from_ratio(
                FrequencyRatio::new(1.5 + f64::from(small))
                    .expect("ratios from 1.5 up are positive"),
            ),
            start: Phase::new(0.05 + along).expect("within the cycle"),
            amount: ModulationIndex::new(0.25 * (along * 10.0 + 1.0)).expect("a real amount"),
            feedback: ModulationIndex::new(0.02 * (along * 10.0 + 1.0)).expect("a real amount"),
            level: Level::new(0.3 + along).expect("a level from 0.3 to 0.8"),
            velocity: VelocitySensitivity::new(small % 5 + 3).expect("one of the eight settings"),
            level_scaling: LevelScaling {
                break_point: Key::new(40 + small * 5).expect("a key MIDI can send"),
                left: ScalingDepth::new(20 + small * 7).expect("at or below 99"),
                right: ScalingDepth::new(30 + small * 3).expect("at or below 99"),
                left_curve: Curve::ALL[which % 4],
                right_curve: Curve::ALL[(which + 2) % 4],
                headroom: 10 + small,
            },
            amp_mod_sensitivity: AmpModSensitivity::new(small % 2 + 1)
                .expect("one of the four settings"),
            envelope: Envelope {
                levels: [
                    unit(0.9 - along),
                    unit(0.6 + along / 2.0),
                    unit(0.4 + along),
                    unit(0.05 + along / 2.0),
                ],
                rates: [
                    rate(80 - small),
                    rate(60 - small),
                    rate(90 - small),
                    rate(50 - small),
                ],
                scaling: RateScaling::new(small % 7 + 1).expect("one of the eight settings"),
            },
        }
    });
    Patch {
        algorithm: Algorithm::empty()
            .connect(op(3), op(2))
            .expect("a chain closes no loop")
            .connect(op(2), op(1))
            .expect("a chain closes no loop")
            .set_carrier(op(4), true),
        operators,
        lfo: Lfo {
            rate: LfoRate::new(52).expect("a real speed"),
            delay: LfoDelay::new(9).expect("a real delay"),
            pitch_depth: LfoDepth::new(71).expect("a real depth"),
            amp_depth: LfoDepth::new(33).expect("a real depth"),
            pitch_sensitivity: PitchSensitivity::new(4).expect("a real setting"),
            waveform: LfoWaveform::Random,
            key_sync: true,
        },
        pitch_envelope: PitchEnvelope::new([84, 30, 61, 45], [72, 28, 55, 41])
            .expect("settings within range"),
        present: [true; OPERATORS],
        transpose: Transpose::new(-12).expect("an octave down is a transpose"),
        osc_key_sync: false,
        own_pitch_envelopes: Some(std::array::from_fn(|which| {
            let small = u8::try_from(which).expect("an operator's index fits a byte");
            PitchEnvelope::new(
                [70 + small, 40 + small, 60 - small, 20 + small],
                [80 - small, 30 + small, 55 + small, 45 - small],
            )
            .expect("settings within range")
        })),
        envelopes_linked: false,
        keyboard_scaling_linked: false,
    }
}
