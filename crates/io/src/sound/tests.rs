//! Tests for the patch and instrument settings: the opening patch, the note cutoff curves, and the
//! conversion from a patch.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::Operator;
use phaisor_engine::render::Quality;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::Unit;
use phaisor_patch::testing::every_setting_moved;
use phaisor_patch::{OperatorSetting, Patch};

use super::{Cutoff, InstrumentSettings, ReleaseCurve, Sound, Volume};
use crate::convert::count_to_f64;
use crate::notes::{Glide, GlideMode, GlideTime, Polyphony};
use crate::perform::Performance;
use crate::test_support::key;

/// The default patch can be heard without the player choosing anything first: exactly one operator
/// is heard, at a level above zero, nothing modulates anything, its envelope has a release longer
/// than the shortest, and the oversampling setting is the default.
///
/// No operator may modulate another in the default patch, because the screen would not show it:
/// an operator heard through modulation that no control reaches and no drawing shows. The
/// assertion is there so that a hidden modulator added to the default fails it.
#[test]
fn the_default_sound_needs_no_choices_made_first() {
    let sound = Sound::default();

    let heard: Vec<Operator> = Operator::ALL
        .into_iter()
        .zip(&sound.operators)
        .filter(|(which, operator)| {
            sound.algorithm.is_carrier(*which) && operator.level.get() > 0.0
        })
        .map(|(which, _)| which)
        .collect();
    assert_eq!(
        heard,
        [Operator::ALL[0]],
        "the default should be exactly one carrier, at a level above silence"
    );

    for from in Operator::ALL {
        for to in Operator::ALL {
            assert!(
                !sound.algorithm.modulates(from, to),
                "the default should have nothing modulating anything: an operator no control \
                 reaches and no drawing shows"
            );
        }
    }

    assert!(
        phaisor_engine::op::longest_tail(&sound.operators[0].envelope)
            > phaisor_engine::op::Span::SHORTEST,
        "the default should fall away rather than stopping dead"
    );
    assert_eq!(
        sound.quality,
        phaisor_engine::render::Quality::DEFAULT,
        "the player should not be asked to pick a quality setting before hearing anything"
    );
}

/// Each ramp curve's stated steepest step is at least the largest step it takes, and at most twice
/// it, at five ramp lengths.
///
/// Note cutoff sets the shortest ramp from these figures, so a curve that stepped harder than its
/// stated figure would click at the settings that floor exists to protect. They are closed forms
/// because they are evaluated on the audio thread, and a closed form not checked against what it
/// describes is unverified.
#[test]
fn each_curves_steepest_step_is_the_one_it_actually_takes() {
    for shape in ReleaseCurve::ALL {
        for samples in [8_usize, 32, 96, 441, 2400] {
            let over = count_to_f64(samples);
            let mut worst = 0.0_f64;
            let mut was = shape.gain_at(0.0);
            for step in 1..=samples {
                let now = shape.gain_at(count_to_f64(step) / over);
                worst = worst.max(was - now);
                was = now;
            }
            let claimed = shape.steepest_step_over(over);
            assert!(
                claimed >= worst - 1e-12,
                "{} over {samples} samples really steps by {worst:.6} and claims {claimed:.6}, \
                 which would let a ramp be floored too short",
                shape.name()
            );
            // Nor far too cautious, or the floor would make every ramp longer than it needs to be.
            assert!(
                claimed <= worst * 2.0 + 1e-9,
                "{} over {samples} samples claims {claimed:.6} against a real {worst:.6}, which is \
                 cautious enough to be wrong",
                shape.name()
            );
        }
    }
}

/// Every ramp curve starts at exactly 1, reaches exactly 0 at its end, and stays at 0 past it.
///
/// A ramp that did not start at 1 would step the moment it began, and one that did not reach 0
/// would leave a residual step where the note stops.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the ends are promised exactly, and a tolerance would pass the residual step this \
              rules out"
)]
fn every_curve_starts_at_full_and_arrives_at_nothing() {
    for shape in ReleaseCurve::ALL {
        assert_eq!(
            shape.gain_at(0.0),
            1.0,
            "{} does not start at full",
            shape.name()
        );
        assert_eq!(
            shape.gain_at(1.0),
            0.0,
            "{} does not reach nothing",
            shape.name()
        );
        assert_eq!(
            shape.gain_at(2.0),
            0.0,
            "{} does not stay at nothing past its end",
            shape.name()
        );
    }
}

/// The quarter-circle curve falls steeply at first and arrives flat, not the other way round: its
/// first 5% falls more than four times as far as its last.
///
/// Both orientations have the same steepest step; the difference is where it falls. A step at the
/// start of a ramp happens while the note is still sounding, and a step at its end happens into
/// silence, which is why this component bounds a stop into silence more tightly than a step within
/// a tone.
#[test]
fn the_quarter_circle_falls_steeply_and_arrives_flat() {
    let curve = ReleaseCurve::QuarterCircle;
    let first = curve.gain_at(0.0) - curve.gain_at(0.05);
    let last = curve.gain_at(0.95) - curve.gain_at(1.0);
    assert!(
        first > last * 4.0,
        "the quarter circle must fall steeply at first and arrive flat, and it fell by {first:.4} \
         then {last:.4}"
    );
}

// ------------------------------------------------------------------- a patch reaching the player

/// Every setting of a patch and every instrument setting reaches what the player is given:
/// `Sound::of` passes each on as it is, each operator's from its own operator.
///
/// Both are taken apart field by field, with no `..`, so a setting added to `Patch`,
/// `OperatorSetting` or `InstrumentSettings` does not compile here until it is checked, as it does
/// not compile in the conversion until it is passed on.
#[test]
fn every_setting_of_a_patch_and_of_the_instrument_reaches_the_player() {
    let patch = every_setting_moved();
    let instrument = every_instrument_setting_moved();
    every_setting_reaches(&patch, &instrument, &Sound::of(&patch, &instrument));
}

/// Every instrument setting away from where [`Sound::default`] holds it.
fn every_instrument_setting_moved() -> InstrumentSettings {
    let unit = |value: f64| Unit::new(value).expect("within nothing to full");
    let opening = Performance::OPENS_AT;
    InstrumentSettings {
        reverb: ReverbSettings {
            amount: unit(0.3),
            size: unit(0.7),
            width: unit(0.9),
        },
        volume: Volume::new(0.5).expect("half is a volume"),
        quality: *Quality::ALL
            .iter()
            .find(|setting| **setting != Quality::DEFAULT)
            .expect("there is more than one oversampling setting"),
        performance: Performance {
            bend_on: !opening.bend_on,
            ..opening
        },
        polyphony: Polyphony::new(4).expect("four is a choice"),
        chorus: ChorusMode::Two,
        spread: Spread::new(0.5).expect("half is a spread"),
        glide: Glide {
            mode: GlideMode::Always,
            time: GlideTime::new(0.25).expect("a quarter of a second is a choice"),
            glissando: true,
        },
        split_point: Some(key(60)),
        cutoff: Cutoff::OPENS_AT,
    }
}

/// One setting, checked in what `Sound::of` gave the player.
///
/// The setting's value must differ from where [`Sound::default`] holds it, or a conversion that
/// dropped it would pass; if it does not, the fixture is reported as faulty rather than the
/// conversion.
fn reached<T: Copy + PartialEq + std::fmt::Debug>(what: &str, given: T, played: T, at_rest: T) {
    assert!(
        given != at_rest,
        "the fixture leaves {what} where `Sound::default` has it, so this cannot tell whether \
         `Sound::of` passes it"
    );
    assert!(
        played == given,
        "`Sound::of` does not pass {what}: it is given {given:?} and the player is given \
         {played:?}"
    );
}

/// Every setting of a patch and every instrument setting, read out of what `Sound::of` gave the
/// player.
///
/// Destructured field by field, with no `..`, so a setting added to `Patch`, `OperatorSetting` or
/// `InstrumentSettings` does not compile here until it is checked.
#[expect(
    clippy::too_many_lines,
    reason = "one check per setting a patch and the instrument hold, destructured with no `..` so that a setting added later fails to compile here"
)]
fn every_setting_reaches(patch: &Patch, instrument: &InstrumentSettings, sound: &Sound) {
    let rest = Sound::default();
    let Patch {
        algorithm,
        operators,
        lfo,
        pitch_envelope,
        transpose,
        osc_key_sync,
        own_pitch_envelopes,
        // Properties of the screen and of editing, which the player never reads.
        present: _,
        envelopes_linked: _,
        keyboard_scaling_linked: _,
    } = *patch;
    reached("the algorithm", algorithm, sound.algorithm, rest.algorithm);
    reached("the LFO", lfo, sound.lfo, rest.lfo);
    reached(
        "the pitch envelope",
        pitch_envelope,
        sound.pitch_envelope,
        rest.pitch_envelope,
    );
    reached(
        "the transpose",
        transpose.get(),
        sound.transpose.get(),
        rest.transpose.get(),
    );
    reached(
        "oscillator key sync",
        osc_key_sync,
        sound.osc_key_sync,
        rest.osc_key_sync,
    );
    reached(
        "each operator's own pitch envelope",
        own_pitch_envelopes,
        sound.own_pitch_envelopes,
        rest.own_pitch_envelopes,
    );
    for (which, setting) in operators.iter().enumerate() {
        let OperatorSetting {
            orientation,
            controls,
            tuning,
            start,
            amount,
            feedback,
            level,
            velocity,
            level_scaling,
            amp_mod_sensitivity,
            envelope,
        } = *setting;
        let played = sound.operators[which];
        let resting = rest.operators[which];
        let on = |what: &str| format!("operator {}'s {what}", which + 1);
        reached(
            &on("orientation"),
            orientation,
            played.orientation,
            resting.orientation,
        );
        reached(&on("waveform"), controls, played.controls, resting.controls);
        reached(&on("tuning"), tuning, played.tuning, resting.tuning);
        reached(&on("start"), start, played.start, resting.start);
        reached(&on("amount"), amount, played.amount, resting.amount);
        reached(&on("feedback"), feedback, played.feedback, resting.feedback);
        reached(&on("level"), level, played.level, resting.level);
        reached(&on("Vel sens"), velocity, played.velocity, resting.velocity);
        reached(
            &on("level scaling"),
            level_scaling,
            played.level_scaling,
            resting.level_scaling,
        );
        reached(
            &on("AMS"),
            amp_mod_sensitivity,
            played.amp_mod_sensitivity,
            resting.amp_mod_sensitivity,
        );
        reached(&on("envelope"), envelope, played.envelope, resting.envelope);
    }
    let InstrumentSettings {
        reverb,
        volume,
        quality,
        performance,
        polyphony,
        chorus,
        spread,
        glide,
        split_point,
        cutoff,
    } = *instrument;
    reached("the reverb", reverb, sound.reverb, rest.reverb);
    reached("the volume", volume, sound.volume, rest.volume);
    reached("the oversampling", quality, sound.quality, rest.quality);
    reached(
        "the performance controls",
        performance,
        sound.performance,
        rest.performance,
    );
    reached("the polyphony", polyphony, sound.polyphony, rest.polyphony);
    reached("the chorus", chorus, sound.chorus, rest.chorus);
    reached("keyboard spread", spread, sound.spread, rest.spread);
    reached("glide", glide, sound.glide, rest.glide);
    reached(
        "the split point",
        split_point,
        sound.split_point,
        rest.split_point,
    );
    reached("note cutoff", cutoff, sound.cutoff, rest.cutoff);
}
