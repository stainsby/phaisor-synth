//! Tests for `CAP.IO.RUN`: the running instrument's devices, and the handover that carries each
//! new setting from the interface to the audio thread.
//!
//! The tests that open a device are `#[ignore]`d with the devices they need named; see
//! `crate::audio::tests`.

use std::sync::Arc;
use std::time::Duration;

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{
    AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity,
};
use phaisor_engine::op::{
    Curve, Detune, Envelope, FrequencyRatio, Key, LevelScaling, ModulationIndex, Rate, RateScaling,
    ScalingDepth, Tuning, VelocitySensitivity,
};
use phaisor_engine::render::spread::Spread;
use phaisor_engine::render::{Level, Quality, SampleRate};
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::{Orientation, Phase, Unit};
use phaisor_test_support::every_sound_device_taken_exclusively;

use super::handover::{SoundReceiver, SoundSender, handover};
use super::{Error, Instrument, Playing, Progress, start};
use crate::audio::tests::{an_output_that_plays, once_free, silence};
use crate::convert::count_to_f64;
use crate::events::Events;
use crate::midi::{Keyboard, keyboards};
use crate::notes::{BySplit, Glide, GlideMode, GlideTime, Message, Polyphony, Split};
use crate::perform::{BendRange, BendStep, ModAssign, ModRange, Performance, Tune};
use crate::play::{Player, Settings};
use crate::sound::{Cutoff, ReleaseCurve, Sound, SoundOperator, Volume, controls};
use crate::test_support::{key, note_off, note_on, semitones};

/// A handover as [`start`] makes one, with both halves held here: the interface's sending half and
/// the audio thread's receiving half.
struct Handover {
    sending: SoundSender,
    receiving: SoundReceiver,
}

impl Handover {
    fn new() -> Self {
        let (sending, receiving) = handover();
        Self { sending, receiving }
    }

    /// Sends a setting, both splits' `Sound`, as the interface does. Returns whether it reached
    /// the ring now.
    fn send(&mut self, sounds: &BySplit<Sound>) -> bool {
        self.sending.send(sounds)
    }

    /// Hands over a setting held back, as the interface's timer does. Returns whether none is
    /// held any more.
    fn flush(&mut self) -> bool {
        self.sending.flush()
    }

    /// What the audio thread takes at the start of its next block: the newest setting waiting.
    fn taken(&mut self) -> Option<BySplit<Sound>> {
        self.receiving.newest()
    }
}

/// A setting whose two splits differ: `lower`, and the same an octave up on the upper split, so
/// that a handover swapping or dropping a split cannot give back what was sent.
fn on_both(lower: &Sound) -> BySplit<Sound> {
    BySplit::new(
        *lower,
        Sound {
            transpose: semitones(lower.transpose.get() + 12),
            ..*lower
        },
    )
}

/// Polls every 10 ms until `done` holds, and fails with `what` and the time waited where it does
/// not hold within `limit`. Returns how long it waited.
fn wait_until(limit: Duration, what: &str, mut done: impl FnMut() -> bool) -> Duration {
    let step = Duration::from_millis(10);
    let mut waited = Duration::ZERO;
    while !done() {
        assert!(waited < limit, "{what} within {waited:?}");
        std::thread::sleep(step);
        waited += step;
    }
    waited
}

/// Stopping releases the audio output and the MIDI input, so another program can use them.
///
/// Criteria 4 and 5 of `ST.PLAY.03`, checked by starting the instrument a second time.
#[test]
#[ignore = "needs an audio output and a MIDI input"]
fn stopping_releases_every_device_it_opened() {
    // Taken for the whole test because this test reopens the same device by name, and another
    // run of this suite could take the device between the stop and the reopening.
    let _devices = every_sound_device_taken_exclusively();
    let output = an_output_that_plays();
    assert!(
        !keyboards().is_empty(),
        "this test needs a MIDI input, and none is listed"
    );

    let sound = Sound::default();
    let first = start(&output, &Keyboard::First, &sound, &sound)
        .unwrap_or_else(|fault| panic!("the instrument would not start even once: {fault}"));
    println!(
        "playing through {} from the keyboard {}",
        first.device(),
        first.port()
    );
    first.stop();

    // Waiting for the operating system to release both devices, which is not instantaneous; see
    // `once_free`.
    match once_free(Duration::from_secs(5), || {
        start(&output, &Keyboard::First, &sound, &sound)
    }) {
        Ok((second, waited)) => {
            second.stop();
            println!("both devices were free again after {waited:?}");
        }
        Err(fault) => panic!(
            "a device was still held 5 s after stopping, so stopping did not release both \
             devices: {fault}"
        ),
    }
}

/// If one half will not open, the other is not left running.
///
/// Criterion 3 of `ST.PLAY.03`. A MIDI input that cannot be found is asked for while the audio
/// output opens; the audio output must be released on the way out, which is checked by opening it
/// again immediately afterwards.
#[test]
#[ignore = "needs an audio output"]
fn a_half_that_fails_does_not_leave_the_other_running() {
    let _devices = every_sound_device_taken_exclusively();
    let output = an_output_that_plays();

    let nowhere = Keyboard::Named("no keyboard has this name".to_owned());
    match start(&output, &nowhere, &Sound::default(), &Sound::default()) {
        Ok(_) => panic!("it started with a keyboard that cannot exist"),
        Err(Error::Audio(fault)) => panic!(
            "the audio output would not open, so the MIDI half was never reached and this test \
             checked nothing: {fault}"
        ),
        Err(Error::Midi(_)) => {}
    }

    // Waiting for the operating system to release the audio output, which is not instantaneous;
    // see `once_free`. What is checked is that it is released at all.
    match once_free(Duration::from_secs(5), || {
        crate::audio::open(&output, |_, _| silence())
    }) {
        Ok((stream, waited)) => {
            stream.close();
            println!("the sound output was free again after {waited:?}");
        }
        Err(fault) => panic!(
            "the sound output was still held 5 s after the MIDI half failed to open, so it was \
             not released: {fault}"
        ),
    }
}

/// A whole setting handed over to the audio thread arrives unchanged, each split's patch on its
/// own split and operator evaluation order included, and asking again without a change returns
/// nothing.
///
/// `CAP.UI.ALGORITHM.WIRE`'s guarantee, that what is drawn is what is playing, relies on this.
/// Asking again matters as much as arriving: a setting taken twice would have the audio thread
/// re-prepare unchanged patches on every block.
#[test]
fn a_setting_handed_over_arrives_whole() {
    let mut setting = Handover::new();
    let sound = a_patch_unlike_the_default();
    let sent = on_both(&sound);

    assert!(
        setting.send(&sent),
        "an empty handover has room for a setting"
    );
    let taken = setting.taken().expect("a setting sent is taken");
    assert_eq!(
        taken, sent,
        "the setting that arrived is not the setting that was sent"
    );
    assert_eq!(
        taken[Split::Lower],
        sound,
        "the lower split's patch did not arrive on the lower split"
    );
    assert_eq!(
        taken[Split::Lower].algorithm.order(),
        sound.algorithm.order(),
        "the order the operators are worked out in did not survive the handover"
    );
    assert!(
        setting.taken().is_none(),
        "a setting that has not changed should not be taken a second time: the audio thread would \
         then rebuild six waveforms on every block for nothing"
    );
}

/// A patch with every setting moved off the default: a chain of three operators, two of them
/// carriers; every operator's settings different from every other's; and every instrument setting
/// moved too.
///
/// Moved off the default so that a handover giving back the default of any one setting, rather
/// than the value sent, cannot pass `a_setting_handed_over_arrives_whole`. Written as literals
/// with no `..`, so that a setting added to [`Sound`] or [`SoundOperator`] does not compile here
/// until it is moved as well.
fn a_patch_unlike_the_default() -> Sound {
    let operators: [SoundOperator; OPERATORS] = std::array::from_fn(an_operator_unlike_the_default);
    let own_pitch_envelopes: [PitchEnvelope; OPERATORS] = std::array::from_fn(|which| {
        let step = u8::try_from(which).expect("six operators") * 7;
        PitchEnvelope::new(
            [90 - step, 60, 40 + step, 70],
            [99 - step, 50, 30 + step, 10 + step],
        )
        .expect("settings within 0 to 99")
    });
    let (one, two, three) = (
        Operator::new(1).expect("operator one exists"),
        Operator::new(2).expect("operator two exists"),
        Operator::new(3).expect("operator three exists"),
    );
    Sound {
        operators,
        algorithm: Algorithm::empty()
            .connect(three, two)
            .expect("a chain closes no loop")
            .connect(two, one)
            .expect("a chain closes no loop")
            .set_carrier(three, true),
        lfo: Lfo {
            rate: LfoRate::new(37).expect("a real rate"),
            delay: LfoDelay::new(20).expect("a real delay"),
            pitch_depth: LfoDepth::new(30).expect("a real depth"),
            amp_depth: LfoDepth::new(40).expect("a real depth"),
            pitch_sensitivity: PitchSensitivity::new(5).expect("a real setting"),
            waveform: LfoWaveform::Sine,
            key_sync: true,
        },
        pitch_envelope: PitchEnvelope::new([70, 40, 60, 80], [80, 30, 60, 45])
            .expect("settings within 0 to 99"),
        own_pitch_envelopes: Some(own_pitch_envelopes),
        // An octave down, which all four factory basses carry.
        transpose: semitones(-12),
        osc_key_sync: false,
        reverb: ReverbSettings::nearest(0.4, 0.7).with_width(0.6),
        volume: Volume::new(0.5).expect("a real volume"),
        quality: Quality::Fine,
        performance: Performance {
            bend_on: false,
            bend_range: BendRange::new(7).expect("at or below 12"),
            bend_step: BendStep::new(1).expect("at or below 12"),
            mod_range: ModRange::new(50).expect("at or below 99"),
            mod_assign: ModAssign {
                pitch: false,
                amp: true,
                volume: true,
            },
            tune: Tune::new(20).expect("within 75 cents"),
        },
        polyphony: Polyphony::new(8).expect("one of the choices"),
        chorus: ChorusMode::Two,
        spread: Spread::nearest(0.8),
        glide: Glide {
            mode: GlideMode::Always,
            time: GlideTime::new(0.25).expect("one of the choices"),
            glissando: true,
        },
        split_point: Some(key(60)),
        cutoff: Cutoff {
            on: true,
            threshold: 45.5,
            mask: true,
            masking_threshold: 35.0,
            release: 33.0,
            curve: ReleaseCurve::RaisedCosine,
            hold: 250.0,
        },
    }
}

/// Operator `which` of [`a_patch_unlike_the_default`]: every setting off the default, and
/// different from every other operator's.
fn an_operator_unlike_the_default(which: usize) -> SoundOperator {
    let step = u8::try_from(which).expect("six operators");
    let along = count_to_f64(which) / 10.0;
    let rate = |setting: u8| Rate::new(setting).expect("a setting at or below 99 is real");
    let level = |value: f64| Unit::new(value).expect("within nothing to full");
    SoundOperator {
        controls: controls(0.1 + along, [0.2 + along, 0.3 + along, 0.4 + along]),
        // At least one switch on at every operator, and no two neighbours alike, so that one
        // operator's switches cannot stand in for the next one's.
        orientation: Orientation {
            inverted: which % 3 != 1,
            reversed: !which.is_multiple_of(3),
        },
        tuning: Tuning::Ratio {
            ratio: FrequencyRatio::new(1.0 + count_to_f64(which))
                .expect("ratios from 1 up are positive"),
            detune: Detune::new([-7, -3, -1, 2, 5, 7][which]).expect("within the range"),
        },
        start: Phase::new(0.1 + along).expect("within a cycle"),
        amount: ModulationIndex::new(0.25 + 0.25 * count_to_f64(which)).expect("a real amount"),
        feedback: ModulationIndex::new(0.1 + along / 2.0).expect("a real amount"),
        level: Level::nearest(1.0 - along),
        velocity: VelocitySensitivity::new(1 + step).expect("at or below 7"),
        level_scaling: LevelScaling {
            break_point: Key::new(40 + step * 5).expect("within the keys there are"),
            left: ScalingDepth::new(20 + step * 7).expect("at or below 99"),
            right: ScalingDepth::new(30 + step * 3).expect("at or below 99"),
            left_curve: Curve::ALL[which % 4],
            right_curve: Curve::ALL[(which + 2) % 4],
            headroom: 10 + step,
        },
        amp_mod_sensitivity: AmpModSensitivity::new(1 + step % 3).expect("at or below 3"),
        envelope: Envelope {
            levels: [
                level(1.0 - along / 20.0),
                level(0.5 + along / 10.0),
                level(0.4 + along / 10.0),
                level(along / 10.0),
            ],
            rates: [
                rate(80 - step),
                rate(60 - step),
                rate(90 - step),
                rate(50 - step),
            ],
            scaling: RateScaling::new(step % 8).expect("a remainder by eight is a setting"),
        },
    }
}

/// Several settings sent before the audio thread takes any arrive as the newest alone, and none of
/// those it superseded arrives afterwards.
///
/// A control dragged faster than blocks are requested sends several settings between two blocks.
/// The audio thread plays where the control is now, not each place it passed through on the way.
#[test]
fn settings_sent_before_any_is_taken_arrive_as_the_newest_only() {
    let mut setting = Handover::new();
    let sent: Vec<BySplit<Sound>> = (-3..=3)
        .map(|transpose| {
            on_both(&Sound {
                transpose: semitones(transpose),
                ..Sound::default()
            })
        })
        .collect();
    for sounds in &sent {
        assert!(
            setting.send(sounds),
            "a handover holds more than seven settings"
        );
    }
    assert_eq!(
        setting.taken(),
        sent.last().copied(),
        "the audio thread must take the newest of the settings waiting"
    );
    assert!(
        setting.taken().is_none(),
        "the settings the newest superseded must never arrive"
    );
}

/// Settings told apart by their volume, in steps fine enough that far more can be sent than any
/// handover of a sensible depth holds.
fn numbered(serial: u16) -> BySplit<Sound> {
    on_both(&Sound {
        volume: Volume::new(f64::from(serial) / 1024.0).expect("within the control's range"),
        ..Sound::default()
    })
}

/// Sends numbered settings into a handover nothing takes from until one finds it full, and returns
/// the number of that one, which is held rather than handed over.
///
/// It fills only while the device has stopped requesting blocks.
fn fill_until_one_is_held(setting: &mut Handover) -> u16 {
    let most = 8 * 1024;
    let held = (0..most).find(|serial| !setting.send(&numbered(*serial)));
    held.unwrap_or_else(|| {
        panic!("the handover took {most} settings with none taken; it must hold a bounded number")
    })
}

/// A setting that finds the handover full is held, not lost: the audio thread first gets the
/// newest setting the ring holds, and then, once the held setting is flushed into the room that
/// made, that one, and nothing after it. Settings sent while one is held replace it, so the one
/// that arrives is the newest sent.
///
/// The case the handover exists to get right: a control moved while the device has stopped must
/// reach the device when it resumes, or the instrument plays a setting older than the screen shows.
#[test]
fn a_setting_sent_to_a_full_handover_is_held_and_arrives_once_there_is_room() {
    let mut setting = Handover::new();
    let first_held = fill_until_one_is_held(&mut setting);
    let newest = first_held + 3;
    for serial in first_held + 1..=newest {
        assert!(
            !setting.send(&numbered(serial)),
            "a handover nothing has taken from stays full"
        );
    }
    assert!(
        !setting.flush(),
        "a held setting cannot be handed over while nothing has been taken"
    );
    println!("the handover was full after {first_held} settings");

    assert_eq!(
        setting.taken(),
        Some(numbered(first_held - 1)),
        "the audio thread first takes the newest setting the ring holds"
    );
    assert!(
        setting.flush(),
        "once the audio thread has taken what was waiting, the held setting must go"
    );
    assert_eq!(
        setting.taken(),
        Some(numbered(newest)),
        "the setting that arrives is the newest sent, not the first one held"
    );
    assert!(
        setting.taken().is_none(),
        "the held settings the newest replaced must never arrive"
    );
    assert!(
        setting.flush(),
        "with nothing held, a flush has nothing to do"
    );
    assert!(
        setting.taken().is_none(),
        "a setting already delivered was sent again by a later flush"
    );
}

/// A setting sent once there is room again goes at once and takes the place of the one held, which
/// never arrives: the audio thread would only have superseded it.
#[test]
fn a_setting_sent_after_one_was_held_takes_its_place() {
    let mut setting = Handover::new();
    let held = fill_until_one_is_held(&mut setting);
    assert!(setting.taken().is_some(), "the full ring holds settings");

    let next = held + 1;
    assert!(
        setting.send(&numbered(next)),
        "once the audio thread has taken what was waiting, a setting sent goes at once"
    );
    assert!(
        setting.flush(),
        "the setting sent took the held one's place"
    );
    assert_eq!(
        setting.taken(),
        Some(numbered(next)),
        "a setting sent after a held one is what arrives"
    );
    assert!(
        setting.taken().is_none(),
        "the setting it replaced must never arrive"
    );
}

/// The pitch bend and mod wheel positions reach the interface unchanged, and survive a patch
/// change on the audio thread.
///
/// `ST.PLAY.17`'s third and fourth criteria. The fourth is the one the story exists for: a mod
/// wheel left part way up stays part way up when the player loads a different patch, and the
/// reading must keep showing it.
///
/// An instrument that has rendered no block reads as both wheels at rest, which is where they are
/// on an instrument nobody has touched, so the first reading is true rather than invented.
#[test]
fn where_the_wheels_are_reaches_whatever_is_watching() {
    use crate::perform::{BEND_CENTRE, Wheels};

    let progress = Progress::default();
    let at_first = progress.wheels();
    assert!(
        at_first.at_rest(),
        "before any block the wheels must read as at rest, and they read {at_first:?}"
    );

    // Each wheel position tried reaches the interface unchanged.
    for bend in [
        0u16,
        1,
        BEND_CENTRE - 1,
        BEND_CENTRE,
        BEND_CENTRE + 1,
        16_383,
    ] {
        for modulation in [0u8, 1, 63, 64, 126, 127] {
            let mut sitting = Wheels::AT_REST;
            sitting.bend_to(bend);
            sitting.modulate_to(modulation);
            progress.record_wheels(sitting);
            assert_eq!(
                progress.wheels(),
                sitting,
                "the wheels at {bend} and {modulation} did not reach the interface unchanged"
            );
        }
    }

    // The audio thread itself keeps them across a patch change, which is what the reading
    // reports. Driven through the player rather than asserted of the store. The sound carries the
    // player's own oversampling setting, as the running instrument's does, so that the change
    // below is a change of patch and nothing else.
    let quality = Quality::Raw;
    let sound = Sound {
        quality,
        ..Sound::default()
    };
    let mut player = Player::new(
        Settings {
            quality,
            rate: SampleRate::new(48_000.0).expect("a real rate"),
            largest_block: 64,
        },
        &sound,
    );
    player.apply(Message::Modulation { position: 96 }, 0);
    player.apply(Message::Bend { position: 12_000 }, 0);
    progress.record_wheels(player.wheels());
    let before = progress.wheels();
    player.change_sound(
        &Sound {
            transpose: semitones(-12),
            ..sound
        },
        0,
    );
    progress.record_wheels(player.wheels());
    assert_eq!(
        progress.wheels(),
        before,
        "loading a different sound must not move the player's hands"
    );
    assert_eq!(
        progress.wheels().modulation(),
        96,
        "a mod wheel left part way up stays part way up, and the reading must keep saying so"
    );
}

/// A handover nothing has been sent through gives the audio thread nothing, so the player keeps
/// the setting it was built with, note cutoff included; a setting sent is taken once, and not
/// again.
#[test]
fn a_handover_with_nothing_sent_changes_nothing() {
    let mut setting = Handover::new();
    assert!(
        setting.taken().is_none(),
        "a handover nothing was sent through must give the audio thread nothing"
    );
    assert!(
        setting.send(&on_both(&Sound::default())),
        "an empty handover has room for a setting"
    );
    assert!(setting.taken().is_some(), "a setting sent must be taken");
    assert!(
        setting.taken().is_none(),
        "a setting already taken must not be taken again: the audio thread would then rebuild \
         six waveforms on every block for nothing"
    );
}

/// A setting the interface hands over is what the audio callback plays: each split its own patch,
/// bit for bit as a player built with those two patches plays them. That holds for a setting held
/// back while the device asked for no blocks, once [`Instrument::flush`] hands it over.
///
/// The running instrument's whole route, from [`Instrument::set_sounds`] through the handover to
/// the callback's block, driven as the device drives it but with no device: the instrument is
/// built here with neither of its devices open.
#[test]
fn a_setting_set_and_flushed_is_what_the_audio_callback_plays() {
    const BLOCK: usize = 512;
    const BLOCKS: u64 = 12;
    const STRUCK: u64 = 3;
    let patch = |transpose: i8| Sound {
        quality: Quality::Raw,
        transpose: semitones(transpose),
        split_point: Some(key(60)),
        ..Sound::default()
    };
    let (lower, upper) = (patch(5), patch(19));
    let settings = Settings {
        quality: Quality::Raw,
        rate: SampleRate::new(48_000.0).expect("a real rate"),
        largest_block: BLOCK,
    };
    let struck = [note_on(48, 100), note_on(72, 100)];

    let events = Arc::new(Events::new());
    let (sender, sounds) = handover();
    let mut instrument = Instrument {
        audio: None,
        midi: None,
        events: Arc::clone(&events),
        progress: Arc::default(),
        sounds: sender,
        device: String::new(),
        port: String::new(),
    };
    let mut playing = Playing {
        player: Player::with_splits(settings, &patch(0), &patch(12)),
        sounds,
        events,
        progress: Arc::default(),
    };

    // The device asks for no blocks while the controls keep moving: the ring fills, and the
    // newest setting is held back.
    assert!(
        (0..10_000).any(|_| !instrument.set_sounds(&patch(-3), &patch(9))),
        "a handover of a sensible depth fills"
    );
    assert!(
        !instrument.set_sounds(&lower, &upper),
        "with the ring full the newest setting must be held"
    );

    let mut out = vec![0.0; BLOCK];
    let mut other = vec![0.0; BLOCK];
    let mut played = Vec::new();
    for index in 0..BLOCKS {
        let at = index * BLOCK as u64;
        if index == 1 {
            // The device has asked for a block, so the ring has room again.
            assert!(
                instrument.flush(),
                "a held setting must be handed over once the ring has room"
            );
        }
        if index == STRUCK {
            for message in struck {
                assert!(instrument.send(message), "the queue has room for two notes");
            }
        }
        playing.block(&mut out, &mut other, at);
        played.extend_from_slice(&out);
    }

    let mut alone = Player::with_splits(settings, &lower, &upper);
    let alone_events = Events::new();
    let mut expected = Vec::new();
    for index in 0..BLOCKS {
        let at = index * BLOCK as u64;
        if index == STRUCK {
            for message in struck {
                assert!(
                    alone_events.push(message),
                    "the queue has room for two notes"
                );
            }
        }
        alone.fill(&mut out, at, &alone_events);
        expected.extend_from_slice(&out);
    }

    let from = usize::try_from(STRUCK).expect("a small number") * BLOCK;
    let (played, expected) = (&played[from..], &expected[from..]);
    let loudest = expected
        .iter()
        .fold(0.0_f64, |most, sample| most.max(sample.abs()));
    assert!(
        loudest > 0.01,
        "the two keys must sound for the comparison to mean anything: loudest {loudest}"
    );
    let first = played
        .iter()
        .zip(expected)
        .position(|(one, other)| one.to_bits() != other.to_bits());
    assert!(
        first.is_none(),
        "the audio callback must play the setting handed over, each split its own patch: first \
         difference at sample {first:?} after the keys were struck"
    );
}

/// A note sent from software is heard with no MIDI input open: the device requests blocks and none
/// carries sound before the note is sent, and one does within 2 s after. This is the computer
/// keyboard's route into the instrument: `CAP.IO.SEND`, with `Keyboard::Nothing` so no controller
/// is needed.
#[test]
#[ignore = "needs an audio output"]
fn a_note_sent_with_no_midi_input_is_heard() {
    /// Blocks seen silent before the note is sent: several of the device's own requests, so the
    /// silence is observed rather than assumed from time passing.
    const SILENT_BLOCKS: u64 = 8;

    let _devices = every_sound_device_taken_exclusively();
    let output = an_output_that_plays();
    let sound = Sound::default();
    let instrument = start(&output, &Keyboard::Nothing, &sound, &sound)
        .expect("with no MIDI input asked for, only the sound output can fail, and it opened");
    assert_eq!(instrument.port(), crate::midi::NO_PORT);
    let progress = instrument.progress();

    wait_until(
        Duration::from_secs(2),
        "the device requested no blocks",
        || progress.blocks() >= SILENT_BLOCKS,
    );
    assert_eq!(
        progress.blocks_with_sound(),
        0,
        "nothing was sent, so nothing should sound"
    );

    assert!(instrument.send(note_on(60, 100)));
    let waited = wait_until(
        Duration::from_secs(2),
        "a note was sent and no block carried sound",
        || progress.blocks_with_sound() > 0,
    );
    println!("the note was heard {waited:?} after it was sent");
    assert!(instrument.send(note_off(60)));
    instrument.stop();
}
