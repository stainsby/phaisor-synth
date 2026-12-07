//! Changing the patch while notes sound: no click, the change heard, a finished crossfade
//! costing nothing, and a chord still the sum of its notes under every kind of change.

use phaisor_engine::lfo::{Lfo, LfoRate, PitchSensitivity};
use phaisor_engine::op::{Envelope, ModulationIndex, Rate, RateScaling};
use phaisor_engine::render::Quality;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::Unit;

use super::{
    BLOCK, built_at, largest_difference, largest_step, note_off, note_on, peak, plain_tone, play,
    player_for, shaped, sum_of,
};
use crate::notes::Message;
use crate::perform::{BendRange, Performance};
use crate::play::Player;
use crate::sound::{Sound, Volume};
use crate::test_support::semitones;

/// The bright one-operator patch whose first shape control is `first`, at the raw setting
/// `player_for` builds at.
///
/// Raw because a change of sound carries its oversampling setting with it: at the default it
/// would move the notes to a filtered setting at the change. And raw deliberately: oversampling
/// runs a decimation filter across each block, which smooths a change whether or not anything
/// else does, so a filtered setting would report a click absent because the filter hid it, not
/// because it was prevented. Raw has no filter, so the change itself is measured.
fn shaped_at_raw(first: f64) -> Sound {
    Sound {
        quality: Quality::Raw,
        ..Sound::one_operator(shaped(first))
    }
}

/// Plays a player whose notes are already sounding: `settle` blocks for them to settle, then `then`
/// blocks more, with `during` given the player, the block's number counted from the end of
/// settling, and its stream position, before each of those.
///
/// Gives back the largest step while the notes simply sound, over the last four settling blocks,
/// and the largest step from the last settled sample on. The join is what matters: a change landing
/// at a block boundary steps, if it steps at all, between the last sample rendered before it and
/// the first after, and a measure taken only within the following blocks misses that pair and
/// passes with the crossfade disabled.
fn steps_either_side(
    player: &mut Player,
    settle: usize,
    then: usize,
    mut during: impl FnMut(&mut Player, usize, u64),
) -> (f64, f64) {
    let settled = play(player, settle, |_, _| {});
    let ordinary = largest_step(&settled[settled.len() - 4 * BLOCK..]);
    let mut across_the_join = settled[settled.len() - 1..].to_vec();
    let mut block = vec![0.0; BLOCK];
    for index in 0..then {
        let at = ((settle + index) * BLOCK) as u64;
        during(player, index, at);
        player.fill_without_reading_messages(&mut block, at);
        across_the_join.extend_from_slice(&block);
    }
    (ordinary, largest_step(&across_the_join))
}

/// A chord on `sound` against its notes each played alone on it and added, over `blocks` blocks,
/// with `doing` done to every player at the start of the fifth block: the largest difference
/// between the two, and the chord's peak.
fn chord_against_its_notes(
    sound: &Sound,
    chord: &[u8],
    blocks: usize,
    doing: impl Fn(&mut Player, u64),
) -> (f64, f64) {
    let played = |notes: &[u8]| {
        let mut player = player_for(sound);
        for &note in notes {
            player.apply(note_on(note, 100), 0);
        }
        play(&mut player, blocks, |player, at| {
            if at == (4 * BLOCK) as u64 {
                doing(player, at);
            }
        })
    };
    let together = played(chord);
    let alone: Vec<Vec<f64>> = chord.iter().map(|&note| played(&[note])).collect();
    (
        largest_difference(&together, &sum_of(&alone)),
        peak(&together),
    )
}

/// Moving a control quickly makes no click, thump or gap: a waveform change at its largest, and
/// pitch bend swept and thrown across its widest range, step the output by no more than a stated
/// multiple of the signal's own step.
///
/// Criterion 4 of `ST.WAVEFORM.01`. Changing the waveform between one block and the next steps
/// the output, the same step an abrupt note ending makes, which this project measures as a
/// click. Dragging a control is many such changes in a row.
///
/// The measure is the largest sample-to-sample step against the step the signal takes anyway
/// while sounding. Pitch bend is measured the same way by
/// [`throwing_the_pitch_wheel_makes_no_click`].
#[test]
fn moving_a_control_quickly_makes_no_click() {
    // At the raw setting, for the reason `shaped_at_raw` gives.
    let mut player = player_for(&shaped_at_raw(0.9));
    player.apply(note_on(69, 100), 0);

    // Settle first, and measure the signal's own largest step with nothing being moved. Then change
    // the waveform as far as it can go, in one step, at a block boundary. A large change,
    // deliberately: with a small one the step the change causes is smaller than the step the
    // waveform itself takes once per cycle, and the test passes with the crossfade disabled.
    let (ordinary, while_moving) = steps_either_side(&mut player, 4, 8, |player, index, at| {
        if index == 0 {
            player.change_sound(&shaped_at_raw(0.05), at);
        }
    });

    println!(
        "the sound steps by at most {ordinary:.6} while simply sounding, and {while_moving:.6} \
         while a control is dragged as fast as it can be moved"
    );
    // The bar is one and a half times the signal's own step, because that discriminates: with
    // the crossfade removed the step measures about 0.069 against 0.024 while sounding, a click
    // that a bar of three times would pass. With the crossfade in place the step is smaller than
    // the signal's own.
    assert!(
        while_moving < ordinary * 1.5,
        "dragging a control made the sound step by {while_moving}, against {ordinary} while it \
         was left alone; that is the click criterion 4 forbids"
    );

    throwing_the_pitch_wheel_makes_no_click();
}

/// Pitch bend, measured as [`moving_a_control_quickly_makes_no_click`] measures a waveform change,
/// for which `CAP.IO.PERFORM` names that test.
///
/// Pitch bend is the demanding control: an operator's phase is its frequency times the note's
/// elapsed time, so changing the frequency without correcting the phase jumps it by the change
/// times the note's whole duration. A second into a note that is the difference between a bend
/// and a burst of clicks; the player carries each operator's phase across the change, and this
/// measures that it does.
fn throwing_the_pitch_wheel_makes_no_click() {
    for (name, drag) in [
        (
            "the pitch wheel",
            [0_u16, 3000, 6000, 8000, 8192, 10_000, 14_000, 16_383],
        ),
        (
            "the pitch wheel, thrown",
            [0, 16_383, 0, 16_383, 0, 16_383, 0, 16_383],
        ),
    ] {
        let mut player = player_for(&Sound {
            performance: Performance {
                bend_range: BendRange::WIDEST,
                ..Performance::OPENS_AT
            },
            ..shaped_at_raw(0.9)
        });
        player.apply(note_on(69, 100), 0);
        // Let the note run first: the fault this looks for grows with how long the note has been
        // sounding, so measuring at its start would find nothing.
        let (ordinary, while_moving) =
            steps_either_side(&mut player, 40, drag.len(), |player, step, at| {
                player.apply(
                    Message::Bend {
                        position: drag[step],
                    },
                    at,
                );
            });

        println!(
            "{name}: the sound steps by at most {ordinary:.6} while sounding, and \
             {while_moving:.6} while the wheel is thrown about"
        );
        // A bend raises the frequency, so the signal moves further per sample while bent up, and
        // the bar allows for that: an octave up is twice the motion per sample, and this bends an
        // octave each way. Two and a half times the unbent note's step covers that and no more; a
        // phase jump rather than a pitch change measures many times larger, as removing the
        // correction shows.
        assert!(
            while_moving < ordinary * 2.5,
            "throwing {name} about made the sound step by {while_moving}, against {ordinary} \
             while it was left alone; that is a click"
        );
    }
}

/// Changing an envelope while a note sounds makes no click: a change from sustain level 0.70 to
/// 0.05 under a held key steps the output by less than one and a half times the signal's own
/// step.
///
/// `CAP.UI.OPERATOR.ENVELOPE`'s guarantee, for which `CMP.UI` names this test. It lives here
/// rather than in `crates/ui` for the same reason `moving_a_control_quickly_makes_no_click` does:
/// the interface only requests the change, and whether the change clicks is decided in the signal
/// path.
///
/// The method is that test's: the largest sample-to-sample step against the step the signal
/// takes anyway while sounding, because a click is a step, and a bar not relative to the note's
/// own motion fails high notes and passes low ones.
#[test]
fn changing_an_envelope_while_sounding_does_not_click() {
    let with_envelope = |settled: f64, release_speed: u8| {
        let mut sound = Sound::default();
        let level = |value: f64| Unit::new(value).expect("within range");
        let speed = |setting: u8| Rate::new(setting).expect("a setting at or below 99 is real");
        for operator in &mut sound.operators {
            operator.envelope = Envelope {
                levels: [level(1.0), level(settled), level(settled), level(0.0)],
                rates: [speed(83), speed(38), Rate::FASTEST, speed(release_speed)],
                scaling: RateScaling::NONE,
            };
        }
        sound.quality = Quality::Raw;
        sound
    };

    // Raw, deliberately, for the reason `shaped_at_raw` gives: the decimation filter would smooth
    // a step whether or not anything prevented it.
    let mut player = player_for(&with_envelope(0.70, 70));
    player.apply(note_on(69, 100), 0);

    // Let the envelope pass its attack and decay and settle at its sustain level, then make a
    // large change at a block boundary. A gentle change steps less than the waveform itself does
    // once per cycle, and the test would pass whether or not the change were crossfaded.
    let (ordinary, while_changing) = steps_either_side(&mut player, 40, 8, |player, index, at| {
        if index == 0 {
            player.change_sound(&with_envelope(0.05, 99), at);
        }
    });

    println!(
        "the sound steps by at most {ordinary:.6} while simply sounding, and {while_changing:.6} \
         while its envelope is changed from sustain 0.70 to 0.05 under a held key"
    );
    assert!(
        while_changing < ordinary * 1.5,
        "changing the envelope made the sound step by {while_changing}, against {ordinary} while \
         it was left alone; that is a click"
    );
}

/// A saved patch for [`loading_while_playing_does_not_click`]: the bright waveform at `first` on
/// every operator, with a decay to `sustain`, at the raw setting.
fn a_saved_sound(first: f64, sustain: f64) -> Sound {
    let unit = |v: f64| Unit::new(v).expect("within range");
    let rate = |setting: u8| Rate::new(setting).expect("a real setting");
    let mut sound = Sound::default();
    for operator in &mut sound.operators {
        operator.controls = shaped(first);
        operator.envelope = Envelope {
            levels: [unit(1.0), unit(sustain), unit(sustain), unit(0.0)],
            rates: [rate(83), rate(38), Rate::FASTEST, rate(70)],
            scaling: RateScaling::NONE,
        };
    }
    sound.quality = Quality::Raw;
    sound
}

/// Loading a different patch while a chord is held makes no click, and once every key is
/// released no note is left sounding.
///
/// `CAP.UI.LIBRARY.PATCHES`' guarantee, and criterion 6 of `ST.PATCH.01`; `CMP.UI` names this
/// test for it. Two things are asserted, because the guarantee has two halves: that the change
/// does not click, measured as elsewhere in this module; and that no note is left sounding
/// afterwards, the fault that makes an instrument unusable rather than rough.
#[test]
fn loading_while_playing_does_not_click() {
    let mut player = player_for(&a_saved_sound(0.9, 0.70));
    // A chord, not one note: loading while several keys are down is the case that leaves a note
    // behind, and one note would not exercise it.
    for note in [60u8, 64, 67] {
        player.apply(note_on(note, 100), 0);
    }

    let (ordinary, while_loading) = steps_either_side(&mut player, 40, 8, |player, index, at| {
        if index == 0 {
            player.change_sound(&a_saved_sound(0.05, 0.10), at);
        }
    });
    println!(
        "the sound steps by at most {ordinary:.6} while three keys are held, and \
         {while_loading:.6} while a different saved sound is loaded under them"
    );
    assert!(
        while_loading < ordinary * 1.5,
        "loading a sound made the output step by {while_loading}, against {ordinary} while it was \
         left alone; that is the click criterion 6 of ST.PATCH.01 forbids"
    );

    // The second half: release every key, render past the longest release, and require the last
    // block to be exactly zero. A note left sounding after its key is up would not show in the
    // step measurement above. The keys come up where the stream has reached, as a keyboard's
    // would, rather than at position 0, where a release would end at once, and the release is
    // heard before the end.
    for note in [60u8, 64, 67] {
        player.apply(note_off(note), 48 * BLOCK as u64);
    }
    let mut after = Vec::new();
    let mut block = vec![0.0; BLOCK];
    for index in 48..80u64 {
        player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
        after.extend_from_slice(&block);
    }
    // Heard past the guard fade and the limiter's delay, which sound whatever the release does:
    // the release from the loaded sound's sustain lasts several blocks.
    let release_heard_until = after.iter().rposition(|sample| *sample != 0.0).unwrap_or(0);
    println!("the release was heard for {release_heard_until} samples after the keys came up");
    assert!(
        release_heard_until > 3 * BLOCK,
        "the chord fell silent {release_heard_until} samples after its keys came up, so its \
         release was not played"
    );
    let loudest_at_the_end = peak(&after[after.len() - BLOCK..]);
    println!(
        "the loudest sample in the last block after every key was let go is {loudest_at_the_end:.9}"
    );
    assert!(
        loudest_at_the_end == 0.0,
        "a note was still sounding {} blocks after every key came up, at {loudest_at_the_end}",
        (80 - 48)
    );
}

/// Changing the waveform changes the output: once the crossfade has finished, the note differs
/// from the same note with the waveform unchanged.
///
/// The click test cannot tell whether the crossfade does anything if the change never reaches
/// the output, so this rules that out first.
#[test]
fn changing_the_shape_changes_the_sound() {
    let shape_at = |first: f64| Sound::one_operator(shaped(first));
    let mut player = built_at(Quality::DEFAULT, &shape_at(0.9));
    player.apply(note_on(69, 100), 0);

    let mut before = vec![0.0; BLOCK];
    player.fill_without_reading_messages(&mut before, 0);

    player.change_sound(&shape_at(0.05), BLOCK as u64);
    let mut after = vec![0.0; BLOCK];
    player.fill_without_reading_messages(&mut after, BLOCK as u64);

    // Well past the crossfade, so the new waveform is fully in force.
    let mut settled = vec![0.0; BLOCK];
    player.fill_without_reading_messages(&mut settled, 20 * BLOCK as u64);

    let mut unchanged = built_at(Quality::DEFAULT, &shape_at(0.9));
    unchanged.apply(note_on(69, 100), 0);
    let mut same_shape = vec![0.0; BLOCK];
    unchanged.fill_without_reading_messages(&mut same_shape, 0);
    unchanged.fill_without_reading_messages(&mut same_shape, 20 * BLOCK as u64);

    let differs = largest_difference(&settled, &same_shape);
    println!("after the change the sound differs from the unchanged one by up to {differs:.6}");
    assert!(
        differs > 1e-6,
        "changing the shape left the sound identical, so nothing about a change of shape is \
         actually reaching what is heard"
    );
}

/// A finished crossfade stops costing anything: the player is crossfading during the block a
/// waveform change starts in, and no longer twenty blocks later.
///
/// Crossfading a change means rendering the outgoing patch as well as the new one for the few
/// milliseconds the ramp lasts. If the outgoing patch were never released, one movement of one
/// control would double the work of every block for the rest of the session.
#[test]
fn a_finished_change_of_shape_stops_costing_anything() {
    let shape_at = |first: f64| Sound::one_operator(shaped(first));
    let mut player = built_at(Quality::DEFAULT, &shape_at(0.9));
    player.apply(note_on(69, 100), 0);

    let mut block = vec![0.0; BLOCK];
    player.change_sound(&shape_at(0.2), 0);
    player.fill_without_reading_messages(&mut block, 0);
    assert!(
        player.is_easing_a_change(),
        "the change should still be easing in during the block it started"
    );

    // Well past the crossfade, which lasts a few milliseconds.
    player.fill_without_reading_messages(&mut block, 20 * BLOCK as u64);
    assert!(
        !player.is_easing_a_change(),
        "the shape being left behind was still held long after its ramp ran out, so every block \
         from here on would produce every note twice for nothing"
    );
}

/// A change of the master volume or of the reverb with notes held starts no crossfade, so no voice
/// is rendered twice for it, and the change is heard.
///
/// Both are instrument settings applied after every note is summed, and each ramps its own change
/// across a block, so neither is a change of patch. Crossfading one would render every held voice
/// twice for the length of the ramp, every few milliseconds while the control is dragged, to blend
/// two identical renders.
#[test]
fn a_change_of_volume_or_reverb_renders_no_voice_twice() {
    let sound = Sound::one_operator(shaped(0.4));
    let mut crossfaded = Vec::new();
    for (what, changed) in [
        (
            "master volume",
            Sound {
                volume: Volume::new(0.5).expect("a real volume"),
                ..sound
            },
        ),
        (
            "reverb",
            Sound {
                reverb: ReverbSettings::nearest(0.8, 0.6),
                ..sound
            },
        ),
    ] {
        let run = |change: bool| {
            let mut player = built_at(Quality::DEFAULT, &sound);
            player.apply(note_on(60, 100), 0);
            player.apply(note_on(67, 100), 0);
            let mut eased = false;
            let all = play(&mut player, 12, |player, at| {
                if change && at == 4 * BLOCK as u64 {
                    player.change_sound(&changed, at);
                    eased = player.is_easing_a_change();
                }
            });
            (all, eased)
        };
        let (with_change, eased) = run(true);
        let (without, _) = run(false);
        if eased {
            crossfaded.push(what);
        }
        let differs = largest_difference(&with_change, &without);
        assert!(
            differs > 1e-6,
            "a change of {what} was not heard: the output moved by {differs}"
        );
    }
    assert!(
        crossfaded.is_empty(),
        "a change of each of these started a crossfade, which renders every held voice twice: \
         {crossfaded:?}"
    );
}

/// A note struck in the block a patch change begins starts the outgoing patch's half of its
/// crossfade afresh, and inherits nothing from a note that played earlier in the same slot.
///
/// A held note with feedback has its bookkeeping copied into the outgoing patch's store by a
/// change of patch, and is then released and plays out. A later change, with a key struck in the
/// same block, finds that bookkeeping still in the slot the new note is given. The output from
/// that block on must be bit for bit what a player that played nothing before produces.
#[test]
fn a_note_struck_during_a_crossfade_starts_its_outgoing_half_afresh() {
    const STRUCK: usize = 200;
    let with_feedback = |transpose: i8| {
        let mut sound = Sound {
            quality: Quality::Raw,
            transpose: semitones(transpose),
            ..Sound::one_operator(plain_tone())
        };
        sound.operators[0].feedback = ModulationIndex::new(0.6).expect("a real amount");
        sound
    };
    let (first, second, third) = (with_feedback(0), with_feedback(5), with_feedback(-7));
    let run = |history: bool| {
        let mut player = player_for(if history { &first } else { &second });
        let mut finished_before = false;
        let mut all = play(&mut player, STRUCK + 6, |player, at| {
            let block = usize::try_from(at).expect("a short passage") / BLOCK;
            if history && block == 0 {
                player.apply(note_on(48, 100), at);
            }
            if history && block == 4 {
                player.change_sound(&second, at);
            }
            if history && block == 6 {
                player.apply(note_off(48), at);
            }
            if block == STRUCK {
                finished_before = player.notes_producing_output() == 0;
                player.change_sound(&third, at);
                player.apply(note_on(48, 100), at);
            }
        });
        (all.split_off(STRUCK * BLOCK), finished_before)
    };
    let (after_history, finished) = run(true);
    let (fresh, _) = run(false);
    assert!(
        finished,
        "the earlier note must have finished before the second change"
    );
    assert!(
        peak(&fresh) > 0.01,
        "the struck note must sound for the comparison to mean anything"
    );
    assert!(
        after_history == fresh,
        "a note struck during a crossfade must not inherit an earlier note's bookkeeping: largest \
         difference {}",
        largest_difference(&after_history, &fresh)
    );
}

/// A patch change under a chord crossfades each note against its own samples: the chord is the sum
/// of its notes each crossfaded alone, to within 1e-12.
///
/// What the instrument produces is the sum of what each note produces, and crossfading a patch
/// change must not break that. A step-based measure cannot see this error: a wrong crossfade makes
/// a smooth difference across a ramp of a few milliseconds, not a step, so the click tests in this
/// module pass with it present, and most of them hold a single note, where the fault cannot arise.
#[test]
fn changing_the_sound_under_a_chord_crosses_each_note_against_its_own_samples() {
    // The change lands four blocks in, so the ramp sits inside the fifth.
    let (worst, loudest) =
        chord_against_its_notes(&shaped_at_raw(0.9), &[60, 64, 67, 71], 8, |player, at| {
            player.change_sound(&shaped_at_raw(0.05), at);
        });
    println!(
        "a chord crossing over differs from its notes crossing over one at a time by at most \
         {worst:e}, against a loudest sample of {loudest:.4}"
    );
    assert!(
        worst < 1e-12,
        "a chord easing through a change of sound must be the sum of its notes doing the same, and \
         they differ by {worst}"
    );
}

/// The chord [`the_instrument_is_the_sum_of_its_notes_under_every_kind_of_change`] plays.
const CHORD: [u8; 4] = [55, 60, 64, 67];

/// Something that can be done to a sounding chord: what it does to a player part way through the
/// run, at a stream position.
type Doing = fn(&mut Player, u64);

/// The instrument's output is the sum of its notes' outputs under change, not only at rest: in six
/// cases, a four-note chord equals its notes played one at a time and summed, to within 1e-12.
///
/// The general form of the property the test above checks for one case. Everything this component
/// does to a chord is done to each note and summed: the headroom, the master volume, the reverb,
/// the global LFO, and the crossfade of a patch change. So a chord must equal its own notes played
/// alone and summed, whatever is being done to it. The cases are no change, a patch change, pitch
/// bend, the mod wheel, note-offs with the sustain pedal down, and note-offs; the reverb is off
/// throughout.
///
/// Two cases where it would not hold are excluded on purpose: a chord large enough to steal a
/// voice, which is replacement rather than addition; and notes that do not all begin together,
/// because the LFO restarts at the first note of a phrase and would restart at a different moment.
#[test]
fn the_instrument_is_the_sum_of_its_notes_under_every_kind_of_change() {
    let cases: [(&str, Sound, Doing); 6] = [
        ("nothing at all", shaped_at_raw(0.9), |_, _| {}),
        ("a change of sound", shaped_at_raw(0.9), |player, at| {
            player.change_sound(&shaped_at_raw(0.05), at);
        }),
        (
            "the pitch wheel thrown",
            Sound {
                performance: Performance {
                    bend_range: BendRange::WIDEST,
                    ..Performance::OPENS_AT
                },
                ..shaped_at_raw(0.9)
            },
            |player, at| player.apply(Message::Bend { position: 0 }, at),
        ),
        (
            "the mod wheel raised",
            Sound {
                lfo: Lfo {
                    rate: LfoRate::new(40).expect("a real speed"),
                    pitch_sensitivity: PitchSensitivity::new(5).expect("a real sensitivity"),
                    ..Lfo::STILL
                },
                ..shaped_at_raw(0.9)
            },
            |player, at| player.apply(Message::Modulation { position: 120 }, at),
        ),
        (
            "the keys let go with the pedal down",
            shaped_at_raw(0.9),
            |player, at| {
                player.apply(Message::Sustain { down: true }, at);
                for note in CHORD {
                    player.apply(note_off(note), at);
                }
            },
        ),
        ("the keys let go", shaped_at_raw(0.9), |player, at| {
            for note in CHORD {
                player.apply(note_off(note), at);
            }
        }),
    ];

    for (what, sound, doing) in cases {
        let (worst, loudest) = chord_against_its_notes(&sound, &CHORD, 12, doing);
        println!(
            "with {what}: a chord differs from its notes added together by at most {worst:e}, \
             against a loudest sample of {loudest:.4}"
        );
        assert!(
            worst < 1e-12,
            "with {what}, a chord must be the sum of its notes and it differs by {worst}"
        );
    }
}
