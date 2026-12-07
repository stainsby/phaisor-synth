//! Every setting reaches the samples the device receives: oversampling, velocity, transpose,
//! the room, and each patch setting moved one at a time.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::Operator;
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoDepth, LfoRate, PitchSensitivity};
use phaisor_engine::op::{Envelope, Frequency, FrequencyRatio, Rate, RateScaling, Tuning};
use phaisor_engine::op::{LevelScaling, ModulationIndex, ScalingDepth, VelocitySensitivity};
use phaisor_engine::render::spread::Spread;
use phaisor_engine::render::{Level, Quality};
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::Unit;

use super::{
    BLOCK, blocks_in, built_at, fade_samples, falling_to, largest_difference, note_off, note_on,
    ordinary_tone, peak, play, play_in_time, player_for, shaped,
};
use crate::notes::{Glide, GlideMode, GlideTime};
use crate::sound::{Cutoff, Sound, Volume};
use crate::test_support::semitones;

/// Oversampling changes the samples the player outputs: at a high note the raw and the finest
/// settings differ by more than 0.01 of the peak.
///
/// The engine's own aliasing table measures the difference at up to 57 dB, but on the renderer
/// directly. This checks that the setting reaches the samples handed to the audio device, through
/// `Player`, as the interface plays.
///
/// It prints the difference for a low, a middle and a high note. Oversampling has work to do only
/// where the waveform's harmonics extend past the Nyquist frequency, which happens at high pitch
/// with a bright waveform. On a low note the settings are near enough identical, and hearing no
/// difference there is correct behaviour rather than a fault.
#[test]
fn oversampling_changes_the_samples_that_come_out() {
    // A deliberately bright waveform, with almost none of its energy at the fundamental and
    // plenty high up, where aliasing occurs.
    let bright = Sound::one_operator(shaped(0.9));

    let render = |quality: Quality, note: u8| -> Vec<f64> {
        let mut player = built_at(quality, &bright);
        player.apply(note_on(note, 100), 0);
        play(&mut player, 16, |_, _| {})
    };

    println!("note   raw vs finest: largest sample difference, and as dB below the peak");
    let mut high_note_difference = 0.0_f64;
    for note in [36u8, 60, 96] {
        let raw = render(Quality::Raw, note);
        let finest = render(Quality::Finest, note);
        let worst = largest_difference(&raw, &finest);
        let peak = peak(&raw);
        let decibels = if worst > 0.0 {
            20.0 * (worst / peak).log10()
        } else {
            f64::NEG_INFINITY
        };
        println!("{note:>4}   {worst:.6}   {decibels:.1} dB");
        if note == 96 {
            high_note_difference = worst / peak;
        }
    }

    // The assertion is on the high note only, because that is where oversampling has work to do.
    assert!(
        high_note_difference > 0.01,
        "at a high note the cheapest and the cleanest oversampling settings produced samples \
         differing by only {high_note_difference} of the peak, so the setting is not reaching the \
         sound"
    );
}

/// A higher velocity is louder: the default patch at velocities 30, 80 and 127 peaks in that
/// order, with more than a doubling from 30 to 127.
///
/// Criterion 7 of `ST.PLAY.01`. Velocity reaches level only through each operator's velocity
/// sensitivity, as on the DX7, so the criterion depends on the default patch carrying velocity
/// sensitivity, and this fails if that default is dropped. It is measured through the whole signal
/// path: the same note at three velocities, rendered.
#[test]
fn a_higher_velocity_is_louder() {
    let loudest_at = |velocity: u8| {
        let mut player = built_at(Quality::DEFAULT, &Sound::default());
        player.apply(note_on(60, velocity), 0);
        peak(&play(&mut player, 8, |_, _| {}))
    };

    let soft = loudest_at(30);
    let firm = loudest_at(80);
    let hard = loudest_at(127);
    println!("velocity 30: {soft:.5}, at 80: {firm:.5}, at 127: {hard:.5}");
    assert!(
        soft < firm && firm < hard,
        "a higher velocity did not make the opening sound louder: {soft}, {firm}, {hard}"
    );
    // And the difference is large enough to play with. 6 dB is a doubling; less than that across
    // the whole velocity range would not feel like playing.
    assert!(
        hard / soft.max(f64::MIN_POSITIVE) > 2.0,
        "the whole velocity range gave less than a doubling: {soft} to {hard}"
    );
}

/// Transpose moves an operator that tracks the key with the note, and leaves a fixed-frequency
/// operator where it is; both are asserted exactly.
///
/// The two halves are opposites. Transpose is a patch setting acting on the note played, so an
/// operator that tracks the key moves with it. A fixed-frequency operator ignores the note, so it
/// does not move at all, as on the DX7; that follows from transposing the note once before any
/// operator applies its own tuning, rather than from a separate rule that could be forgotten.
///
/// Both halves are asserted exactly rather than to a tolerance. The envelope here holds full
/// level while the key is down, so the output is the waveform alone, and at the raw setting
/// nothing is filtered. A note an octave up is then the same waveform read at twice the speed,
/// sample for sample. A count of zero crossings would not show this, because the waveform's
/// harmonics cross zero too and the count does not double with the pitch.
#[test]
fn an_operator_at_a_fixed_pitch_does_not_move_with_the_sound() {
    let sounded = |tuning: Tuning, shift: i8| -> Vec<f64> {
        let mut sound = Sound::one_operator(ordinary_tone());
        sound.operators[0].tuning = tuning;
        sound.transpose = semitones(shift);
        let mut player = player_for(&sound);
        player.apply(note_on(60, 127), 0);
        play_in_time(&mut player, 16, |_, _| {})
    };

    // An operator that tracks the key moves an octave with a transpose of +12: the same waveform
    // read at twice the speed, so each sample of the transposed note is every second sample of
    // the untransposed one.
    let plain = sounded(Tuning::from_ratio(FrequencyRatio::ONE), 0);
    let up = sounded(Tuning::from_ratio(FrequencyRatio::ONE), 12);
    assert!(
        plain.iter().any(|value| value.abs() > 1e-6),
        "the fixture must actually sound"
    );
    // Compared past the opening ramp, legitimately. The ramp that fades a note in is a function
    // of time, not of phase, so during it the two renderings are at different points of the same
    // ramp and differ. Past it both are at full level and the relation is exact. Twice the ramp's
    // length puts both clear of it.
    let past_the_ramp = fade_samples() * 2;
    let mut compared = 0;
    for which in past_the_ramp..plain.len() / 2 {
        assert!(
            (up[which] - plain[which * 2]).abs() < 1e-12,
            "sample {which} an octave up should be sample {} of the plain sound: {} against {}",
            which * 2,
            up[which],
            plain[which * 2]
        );
        compared += 1;
    }
    assert!(
        compared > 1000,
        "only {compared} samples were actually compared, which is not enough to mean anything"
    );

    // A fixed-frequency operator does not move at all, exactly. The samples themselves are
    // compared, because the same pitch measured by zero crossings would pass a note that had
    // changed in some other way.
    let fixed = Tuning::fixed(Frequency::new(440.0).expect("a real pitch"));
    let still = sounded(fixed, 0);
    for shift in [-24i8, -12, 7, 12, 24] {
        assert_eq!(
            sounded(fixed, shift),
            still,
            "an operator at a fixed pitch moved when the sound was shifted by {shift} semitones"
        );
    }
}

/// The reverb is heard through the signal path, and off it changes no sample.
///
/// A control carried all the way to the audio thread that still changes no sample is a recurring
/// defect, so the reverb is not checked by reading a setting back: the same note is rendered with
/// the reverb off and on, and the samples compared. Off twice is identical bit for bit; on, the
/// output differs; and the first 200 samples, before any reflection can return, are unchanged.
#[test]
fn the_room_is_heard_through_the_sound_path_and_off_it_changes_nothing() {
    // Long enough for a reflection to return: the shortest delay line is about 5 ms and the
    // longest about 37 ms.
    let blocks = 12;

    let played = |reverb: ReverbSettings| {
        let mut player = built_at(
            Quality::default(),
            &Sound {
                reverb,
                ..Sound::one_operator(ordinary_tone())
            },
        );
        player.apply(note_on(60, 100), 0);
        play(&mut player, blocks, |_, _| {})
    };

    let dry = played(ReverbSettings::OFF);
    // Off twice is the same output twice, bit for bit: off means absent, not quiet.
    assert_eq!(
        played(ReverbSettings::OFF),
        dry,
        "the reverb being off must leave the signal path exactly as it was"
    );

    let wet = played(ReverbSettings::nearest(1.0, 0.7));
    let moved = largest_difference(&dry, &wet);
    assert!(
        moved > 1e-4,
        "the reverb must be heard through the signal path, and moved {moved}"
    );

    // And the dry signal is untouched underneath. The first samples arrive before any reflection
    // could return, so they are unchanged.
    for index in 0..200 {
        assert!(
            (dry[index] - wet[index]).abs() < 1e-12,
            "sample {index} arrives before any reflection could and must be untouched"
        );
    }
}

/// The patch [`every_setting_reaches_the_sound_path`] moves its settings away from: two
/// operators, the second modulating the first, so that a setting on a modulator has somewhere to
/// be heard. Everything else at rest.
fn two_operators_at_rest() -> Sound {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.operators[1] = sound.operators[0];
    sound.operators[1].level = Level::SILENT;
    sound.operators[1].amount = ModulationIndex::new(0.6).expect("a real amount");
    sound.operators[1].tuning =
        Tuning::from_ratio(FrequencyRatio::new(2.0).expect("a positive ratio"));
    sound.algorithm = sound
        .algorithm
        .connect(
            Operator::new(2).expect("operator two exists"),
            Operator::new(1).expect("operator one exists"),
        )
        .expect("one connection cannot loop");
    sound
}

/// One note at an oversampling setting, six blocks of it.
///
/// Two octaves above middle C, deliberately. Keyboard level scaling acts either side of a break
/// point, which rests at middle C, so a note exactly there is the one note that setting cannot
/// change. Velocity 70 rather than 127, so that velocity sensitivity has room to act in both
/// directions.
fn heard_at(sound: &Sound, quality: Quality) -> Vec<f64> {
    let mut player = built_at(quality, sound);
    player.apply(note_on(84, 70), 0);
    play(&mut player, 6, |_, _| {})
}

/// [`two_operators_at_rest`] with one setting moved by `change`.
fn moved(change: impl Fn(&mut Sound)) -> Sound {
    let mut sound = two_operators_at_rest();
    change(&mut sound);
    sound
}

/// An LFO at rate 40 with the depths and the pitch modulation sensitivity given.
fn an_lfo(amp_depth: LfoDepth, pitch_depth: LfoDepth, sensitivity: PitchSensitivity) -> Lfo {
    Lfo {
        rate: LfoRate::new(40).expect("in range"),
        amp_depth,
        pitch_depth,
        pitch_sensitivity: sensitivity,
        ..Lfo::STILL
    }
}

/// A pitch envelope that moves from the first sample.
fn a_pitch_envelope() -> PitchEnvelope {
    PitchEnvelope::new([99, 50, 50, 50], [40, 40, 40, 40]).expect("every setting in range")
}

/// The LFO's and the pitch's settings, each moved away from [`two_operators_at_rest`], named as a
/// failure prints it.
fn the_lfo_and_pitch_settings_moved() -> Vec<(&'static str, Sound)> {
    let tremolo = an_lfo(LfoDepth::LARGEST, LfoDepth::NONE, PitchSensitivity::NONE);
    vec![
        (
            "the LFO moving the pitch",
            moved(|sound| {
                sound.lfo = an_lfo(
                    LfoDepth::NONE,
                    LfoDepth::LARGEST,
                    PitchSensitivity::STRONGEST,
                );
            }),
        ),
        (
            "amplitude modulation sensitivity on the carrier",
            moved(|sound| {
                sound.lfo = tremolo;
                sound.operators[0].amp_mod_sensitivity = AmpModSensitivity::STRONGEST;
            }),
        ),
        (
            "the LFO moving the loudness of the modulator",
            moved(|sound| {
                sound.lfo = tremolo;
                sound.operators[1].amp_mod_sensitivity = AmpModSensitivity::STRONGEST;
            }),
        ),
        (
            "the pitch envelope",
            moved(|sound| sound.pitch_envelope = a_pitch_envelope()),
        ),
        ("transpose", moved(|sound| sound.transpose = semitones(7))),
        (
            "the operators' own pitch envelopes",
            moved(|sound| sound.own_pitch_envelopes = Some([a_pitch_envelope(); 6])),
        ),
        (
            "an operator fixed to a pitch",
            moved(|sound| {
                sound.operators[1].tuning =
                    Tuning::fixed(Frequency::new(700.0).expect("a real pitch"));
            }),
        ),
    ]
}

/// The operators' own settings, each moved away from [`two_operators_at_rest`] on the operator
/// heard and on its modulator, named as a failure prints it.
fn the_operator_settings_moved() -> Vec<(String, Sound)> {
    let across_the_keyboard = LevelScaling {
        left: ScalingDepth::new(60).expect("a setting within range"),
        right: ScalingDepth::new(60).expect("a setting within range"),
        headroom: 40,
        ..LevelScaling::NONE
    };
    // A slow attack falling to a lower sustain, which differs from the resting envelope from the
    // first sample.
    let unit = |value: f64| Unit::new(value).expect("in range");
    let slow = Envelope {
        levels: [unit(1.0), unit(0.5), unit(0.5), unit(0.0)],
        rates: [Rate::new(40).expect("a setting"); 4],
        scaling: RateScaling::NONE,
    };
    let mut moved_on_each = Vec::new();
    for (operator, which) in [(0, "the carrier"), (1, "the modulator")] {
        let named = |what: &str| format!("{what}, on {which}");
        moved_on_each.extend([
            (
                named("velocity sensitivity"),
                moved(|sound| sound.operators[operator].velocity = VelocitySensitivity::STRONGEST),
            ),
            (
                named("level across the keyboard"),
                moved(|sound| sound.operators[operator].level_scaling = across_the_keyboard),
            ),
            (
                named("the envelope"),
                moved(|sound| sound.operators[operator].envelope = slow),
            ),
        ]);
    }
    moved_on_each.extend([
        (
            "feedback".to_owned(),
            moved(|sound| {
                sound.operators[0].feedback = ModulationIndex::new(0.3).expect("a real amount");
            }),
        ),
        (
            "how much a modulator reaches what it modulates".to_owned(),
            moved(|sound| {
                sound.operators[1].amount = ModulationIndex::new(0.9).expect("a real amount");
            }),
        ),
    ]);
    moved_on_each
}

/// The whole instrument's settings, each moved away from [`two_operators_at_rest`], named as a
/// failure prints it.
fn the_instrument_settings_moved() -> Vec<(&'static str, Sound)> {
    vec![
        (
            "the room",
            moved(|sound| sound.reverb = ReverbSettings::nearest(1.0, 0.8)),
        ),
        (
            "how loud the whole instrument is",
            moved(|sound| sound.volume = Volume::new(1.5).expect("a real volume")),
        ),
        ("the chorus", moved(|sound| sound.chorus = ChorusMode::One)),
        (
            "keyboard spread",
            moved(|sound| sound.spread = Spread::WIDEST),
        ),
    ]
}

/// Each patch setting that acts on one note played at the start of a stream, moved away from
/// [`two_operators_at_rest`] one at a time, named as a failure prints it.
fn each_setting_moved() -> Vec<(String, Sound)> {
    the_lfo_and_pitch_settings_moved()
        .into_iter()
        .chain(the_instrument_settings_moved())
        .map(|(what, sound)| (what.to_owned(), sound))
        .chain(the_operator_settings_moved())
        .collect()
}

/// A note played half a second into the stream, a second key eight blocks later, and both
/// released eight blocks after that and held well past their fall: where the settings that act
/// only on a later note, a second note or a note's ending are heard.
fn heard_later(sound: &Sound) -> Vec<f64> {
    let mut player = built_at(Quality::Balanced, sound);
    let half_a_second = (blocks_in(0.5) * BLOCK) as u64;
    play(&mut player, 400, |player, at| {
        if at == half_a_second {
            player.apply(note_on(84, 70), at);
        } else if at == half_a_second + 8 * BLOCK as u64 {
            player.apply(note_on(72, 70), at);
        } else if at == half_a_second + 16 * BLOCK as u64 {
            player.apply(note_off(84), at);
            player.apply(note_off(72), at);
        }
    })
}

/// The patch [`heard_later`] plays at rest: [`two_operators_at_rest`] with a carrier that
/// releases to silence, so that note cutoff has a fall to act on.
fn releasing_at_rest() -> Sound {
    let mut sound = two_operators_at_rest();
    sound.operators[0].envelope = falling_to(0.0, 50);
    sound
}

/// The three settings that change nothing on one note played at the start of a stream, each moved
/// away from [`releasing_at_rest`], named as a failure prints it.
fn each_setting_that_acts_later() -> Vec<(&'static str, Sound)> {
    let at_rest = releasing_at_rest();
    vec![
        (
            "oscillator key sync",
            Sound {
                osc_key_sync: !at_rest.osc_key_sync,
                ..at_rest
            },
        ),
        (
            "glide",
            Sound {
                glide: Glide {
                    mode: GlideMode::Always,
                    time: GlideTime::new(0.2).expect("a real choice"),
                    glissando: false,
                },
                ..at_rest
            },
        ),
        (
            "note cutoff",
            Sound {
                cutoff: Cutoff {
                    on: !at_rest.cutoff.on,
                    threshold: 20.0,
                    ..at_rest.cutoff
                },
                ..at_rest
            },
        ),
    ]
}

/// Each patch setting in the lists above reaches the signal path: moved away from rest one at a
/// time, each changes the player's output, and so does the oversampling setting. Three settings
/// that change nothing on one note played at the start of a stream are checked where they do act:
/// oscillator key sync on a note played later, glide on a second note, and note cutoff on a
/// released note that falls past its threshold.
///
/// A setting can be built, specified, tested and connected and still reach no output, when the
/// function that turns a loaded patch into what the renderer plays does not copy it across; every
/// test that drives the engine directly stays green. Each setting is moved from its resting value
/// one at a time, everything else held still, and the samples the player renders must differ
/// from the samples at rest. A setting that changes nothing here does not reach the output,
/// whatever else asserts it. A setting not in the lists is not checked.
///
/// What it deliberately does not check is that the change is the right change; that is each
/// component's own tests' job. This asks only whether the setting is connected.
#[test]
fn every_setting_reaches_the_sound_path() {
    let heard = |sound: &Sound| heard_at(sound, Quality::Balanced);
    let rest = heard(&two_operators_at_rest());
    let moved = each_setting_moved();
    for (what, sound) in &moved {
        assert_ne!(
            rest,
            heard(sound),
            "moving {what} away from rest changed not one sample the player produced, so it does \
             not reach the sound"
        );
    }

    // The oversampling setting takes a different route and is checked on it: it is chosen when
    // the player is built rather than carried in the patch, so setting it on a patch would test
    // nothing.
    assert_ne!(
        rest,
        heard_at(&two_operators_at_rest(), Quality::Finest),
        "moving the oversampling setting away from rest changed not one sample the player \
         produced, so it does not reach the sound"
    );

    let later_rest = heard_later(&releasing_at_rest());
    let later = each_setting_that_acts_later();
    for (what, sound) in &later {
        assert_ne!(
            later_rest,
            heard_later(sound),
            "moving {what} away from rest changed not one sample the player produced, so it does \
             not reach the sound"
        );
    }

    println!(
        "{} settings checked through the sound, {} more where they act, plus the oversampling \
         setting through the player's own settings; all of them reach the sound",
        moved.len(),
        later.len()
    );
}
