//! The performance controls through the signal path: pitch bend, the mod wheel, master tuning
//! and the sustain pedal.

use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate};
use phaisor_engine::lfo::{LfoWaveform, PitchSensitivity};
use phaisor_engine::op::{Frequency, Tuning};
use phaisor_engine::render::Quality;

use super::{
    BLOCK, bend_position, blocks_in, cycles_per_second, irregularity_at_block_boundaries,
    largest_difference, largest_step, note_off, note_on, peak, plain_tone, play, player_for,
    samples_in, tone_of,
};
use crate::convert::count_to_f64;
use crate::notes::Message;
use crate::perform::{BEND_CENTRE, BEND_LARGEST, BendRange, ModAssign, Performance, Tune};
use crate::play::Player;
use crate::sound::Sound;
use crate::test_support::semitones;

/// Pitch bend moves every sounding note by the same interval, so a chord keeps its voicing: at a
/// bend range of 12, pitch bend fully down halves the frequency of notes 48, 60 and 72 to within
/// one part in a thousand, and the three ratios agree to one part in ten thousand.
///
/// One of the tests `CAP.IO.PERFORM` names, and `ST.PLAY.08`'s second and fifth criteria. Pitch
/// bend is set before the note-on, which bears on its ninth criterion, a note played with the
/// wheel already held sounding at the bent pitch; the pitch is measured from the note's second
/// block, not its first sample.
///
/// Fully down at a range of twelve is exactly an octave, so the interval sought is exactly a
/// halving, the interval an ear checks hardest and one at which this arithmetic is exact.
#[test]
fn the_wheel_bends_every_note_by_the_same_interval() {
    let sound = Sound {
        performance: Performance {
            bend_range: BendRange::WIDEST,
            ..Performance::OPENS_AT
        },
        ..Sound::one_operator(plain_tone())
    };

    let mut ratios = Vec::new();
    for note in [48_u8, 60, 72] {
        let plain = cycles_per_second(&tone_of(&sound, note, 1, 4));

        let mut player = player_for(&sound);
        player.apply(Message::Bend { position: 0 }, 0);
        player.apply(note_on(note, 100), 0);
        let mut bent = Vec::new();
        let mut block = vec![0.0; BLOCK];
        // Twelve blocks, because the lowest note here is halved to 65 Hz and the frequency is
        // counted from upward zero crossings. Four blocks hold 2.8 cycles of it, two crossings or
        // three depending on where the waveform starts, and the measure refuses fewer than three.
        for index in 0..13u64 {
            player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
            if index >= 1 {
                bent.extend_from_slice(&block);
            }
        }
        let bent = cycles_per_second(&bent);
        let ratio = bent / plain;
        println!("note {note}: {plain:.3} unbent, {bent:.3} bent, a ratio of {ratio:.6}");
        assert!(
            (ratio - 0.5).abs() < 1e-3,
            "the wheel fully down at a range of twelve semitones must halve the pitch, and at \
             note {note} it moved it by {ratio}"
        );
        ratios.push(ratio);
    }

    let spread = ratios
        .iter()
        .fold(0.0f64, |worst, here| worst.max((here - ratios[0]).abs()));
    assert!(
        spread < 1e-4,
        "every note must bend by the same interval or a chord spreads; these differ by {spread}"
    );
}

/// A fixed-frequency operator is not bent: at three pitch bend positions its output is bit for
/// bit its output with pitch bend at rest.
///
/// One of the tests `CAP.IO.PERFORM` names, and `ST.PLAY.08`'s seventh criterion, its unwanted
/// case: bending a fixed-frequency operator would change the timbre rather than the pitch. It
/// follows from where the bend is applied, to the note's pitch, which a fixed-frequency operator
/// ignores.
///
/// Asserted bit for bit rather than by measurement, because the guarantee is that nothing
/// changes, not that little does.
///
/// The DX7 does bend a fixed-frequency operator: in `msfa/dx7note.cc` in the reference renderer,
/// at the Dexed commit `docs/reference/dx7-reference-renderer.md` pins, a fixed operator takes
/// pitch bend and master tuning together. This instrument departs from it deliberately, because it
/// plays the DX7's sounds as an instrument in its own right rather than copying the DX7, and the
/// difference is recorded here.
#[test]
fn the_wheel_leaves_a_fixed_part_alone() {
    let mut sound = Sound {
        performance: Performance {
            bend_range: BendRange::WIDEST,
            ..Performance::OPENS_AT
        },
        ..Sound::one_operator(plain_tone())
    };
    sound.operators[0].tuning = Tuning::fixed(Frequency::new(440.0).expect("a real pitch"));

    let plain = tone_of(&sound, 60, 0, 4);
    for position in [0_u16, 2000, BEND_LARGEST] {
        let mut player = player_for(&sound);
        player.apply(Message::Bend { position }, 0);
        player.apply(note_on(60, 100), 0);
        let mut bent = Vec::new();
        let mut block = vec![0.0; BLOCK];
        for index in 0..4u64 {
            player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
            bent.extend_from_slice(&block);
        }
        assert!(
            bent == plain,
            "the wheel at {position} moved an operator set to a fixed pitch, and it must not"
        );
    }
}

/// Master tuning moves a fixed-frequency operator as well, by the set number of cents to within
/// one part in ten thousand, while transpose leaves it unchanged.
///
/// One of the tests `CAP.IO.PERFORM` names, and `ST.PLAY.11`'s fourth criterion. This is the
/// opposite rule to the one above, and the two are asserted separately for that reason: tuning the
/// instrument to other instruments has to move all of it, or a patch's fixed-frequency operators
/// would be out of tune with the rest, while transpose and pitch bend both leave a
/// fixed-frequency operator alone because it ignores the note.
#[test]
fn tuning_moves_a_fixed_part_as_well() {
    let at_pitch = |cents: i16| {
        let mut sound = Sound {
            performance: Performance {
                tune: Tune::new(cents).expect("a real tuning"),
                ..Performance::OPENS_AT
            },
            ..Sound::one_operator(plain_tone())
        };
        sound.operators[0].tuning = Tuning::fixed(Frequency::new(440.0).expect("a real pitch"));
        cycles_per_second(&tone_of(&sound, 60, 1, 4))
    };

    let concert = at_pitch(0);
    for cents in [-75_i16, -25, 25, 75] {
        let moved = at_pitch(cents);
        let wanted = (f64::from(cents) / 1200.0).exp2();
        let got = moved / concert;
        println!("a fixed part at {concert:.3} moved to {moved:.3} at {cents} cents");
        assert!(
            (got - wanted).abs() < 1e-4,
            "tuning by {cents} cents must move a fixed part by {wanted}, and it moved it by {got}"
        );
    }

    // And transpose, in the same place, still leaves it alone: the other half of the pair, so that
    // neither rule can be mistaken for the other.
    let mut shifted = Sound {
        transpose: semitones(12),
        ..Sound::one_operator(plain_tone())
    };
    shifted.operators[0].tuning = Tuning::fixed(Frequency::new(440.0).expect("a real pitch"));
    let mut plain = Sound::one_operator(plain_tone());
    plain.operators[0].tuning = Tuning::fixed(Frequency::new(440.0).expect("a real pitch"));
    assert!(
        tone_of(&shifted, 60, 0, 4) == tone_of(&plain, 60, 0, 4),
        "transposing must leave an operator at a fixed pitch alone, which is the opposite of what \
         tuning does"
    );
}

/// A note held by the sustain pedal is bit for bit a note whose key is still down, and lifting the
/// pedal releases it.
///
/// One of the tests `CAP.IO.PERFORM` names, and `ST.PLAY.10`'s first criterion. Compared bit for
/// bit: not a faster fade, not a quieter one, nothing.
#[test]
fn a_note_held_by_the_pedal_matches_a_note_held_by_the_key() {
    let sound = Sound::one_operator(plain_tone());

    let run = |pedal: bool| {
        let mut player = player_for(&sound);
        if pedal {
            player.apply(Message::Sustain { down: true }, 0);
        }
        player.apply(note_on(60, 100), 0);
        let mut all = Vec::new();
        let mut block = vec![0.0; BLOCK];
        for index in 0..12u64 {
            let at = index * BLOCK as u64;
            // The note-off comes part way through, and with the pedal down it changes nothing.
            if index == 4 && pedal {
                player.apply(note_off(60), at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        all
    };

    let held_by_key = run(false);
    let held_by_pedal = run(true);
    assert!(
        held_by_key == held_by_pedal,
        "a note the pedal is holding must produce exactly what a note whose key is down produces"
    );

    // And when the pedal comes up, the note it was holding is released.
    let mut player = player_for(&sound);
    player.apply(Message::Sustain { down: true }, 0);
    player.apply(note_on(60, 100), 0);
    let mut block = vec![0.0; BLOCK];
    for index in 0..6u64 {
        let at = index * BLOCK as u64;
        if index == 2 {
            player.apply(note_off(60), at);
        }
        if index == 4 {
            player.apply(Message::Sustain { down: false }, at);
        }
        player.fill_without_reading_messages(&mut block, at);
    }
    assert!(
        player.notes().how_many_held() == 0,
        "lifting the pedal must release what it was holding"
    );
}

/// Pitch bend and mod wheel messages arriving with nothing sounding change no sample and are
/// remembered: the next note is bit for bit the note with the same messages sent at its note-on.
///
/// One of the tests `CAP.IO.PERFORM` names, and `ST.PLAY.08`'s tenth criterion.
#[test]
fn a_control_with_nothing_sounding_is_remembered() {
    let sound = Sound {
        performance: Performance {
            bend_range: BendRange::WIDEST,
            ..Performance::OPENS_AT
        },
        ..Sound::one_operator(plain_tone())
    };

    // Moved first, with nothing sounding.
    let mut early = player_for(&sound);
    early.apply(Message::Bend { position: 0 }, 0);
    early.apply(Message::Modulation { position: 90 }, 0);
    let mut block = vec![0.0; BLOCK];
    early.fill_without_reading_messages(&mut block, 0);
    assert!(
        block.iter().all(|sample| *sample == 0.0),
        "a control moved with nothing sounding must produce no sound at all"
    );
    assert!(
        early.wheels().bend() == 0 && early.wheels().modulation() == 90,
        "and where it was moved to must be remembered"
    );

    // Moved at the note-on instead.
    let mut late = player_for(&sound);
    late.fill_without_reading_messages(&mut block, 0);

    let mut from_early = Vec::new();
    let mut from_late = Vec::new();
    for index in 1..6u64 {
        let at = index * BLOCK as u64;
        if index == 1 {
            for player in [&mut early, &mut late] {
                player.apply(note_on(60, 100), at);
            }
            late.apply(Message::Bend { position: 0 }, at);
            late.apply(Message::Modulation { position: 90 }, at);
        }
        early.fill_without_reading_messages(&mut block, at);
        from_early.extend_from_slice(&block);
        late.fill_without_reading_messages(&mut block, at);
        from_late.extend_from_slice(&block);
    }
    assert!(
        from_early == from_late,
        "a control remembered from before the note must give exactly what the same control moved \
         at the note's own moment gives"
    );
}

/// A note played after pitch bend has returned to centre is bit for bit what it would have been
/// had pitch bend never moved.
///
/// `ST.PLAY.08`'s fourth criterion, in the form a machine can settle. A note that was sounding
/// while pitch bend moved is deliberately not compared: it has spent time at another pitch, so
/// its phase has moved on, and keeping it continuous through the bend is the purpose of
/// [`crate::play::voice::Carry`]. What must be identical is the pitch it returns to, and
/// everything about a note begun afterwards; this test asserts the second.
#[test]
fn a_note_played_after_the_wheel_returns_is_what_it_would_have_been() {
    let sound = Sound {
        performance: Performance {
            bend_range: BendRange::WIDEST,
            ..Performance::OPENS_AT
        },
        ..Sound::one_operator(plain_tone())
    };

    let mut moved = player_for(&sound);
    let mut block = vec![0.0; BLOCK];
    // Pitch bend is moved about and returned to centre with a note sounding throughout, and that
    // note is then released so nothing is left over.
    moved.apply(note_on(72, 100), 0);
    for index in 0..8u64 {
        let at = index * BLOCK as u64;
        match index {
            1 => moved.apply(Message::Bend { position: 0 }, at),
            2 => moved.apply(Message::Bend { position: 16000 }, at),
            3 => moved.apply(
                Message::Bend {
                    position: BEND_CENTRE,
                },
                at,
            ),
            4 => moved.apply(note_off(72), at),
            _ => {}
        }
        moved.fill_without_reading_messages(&mut block, at);
    }
    assert!(
        moved.wheels().at_rest(),
        "the wheel is back where it started"
    );

    let mut untouched = player_for(&sound);
    for index in 0..8u64 {
        untouched.fill_without_reading_messages(&mut block, index * BLOCK as u64);
    }

    let mut after_moving = Vec::new();
    let mut after_nothing = Vec::new();
    for index in 8..14u64 {
        let at = index * BLOCK as u64;
        if index == 8 {
            for player in [&mut moved, &mut untouched] {
                player.apply(note_on(60, 100), at);
            }
        }
        moved.fill_without_reading_messages(&mut block, at);
        after_moving.extend_from_slice(&block);
        untouched.fill_without_reading_messages(&mut block, at);
        after_nothing.extend_from_slice(&block);
    }
    assert!(
        after_moving == after_nothing,
        "a note played after the wheel came back to the middle must be bit for bit what it would \
         have been if the wheel had never moved"
    );
}

/// The mod wheel pointed at pitch only.
const TO_PITCH: ModAssign = ModAssign {
    pitch: true,
    amp: false,
    volume: false,
};

/// The mod wheel pointed at amplitude only.
const TO_AMPLITUDE: ModAssign = ModAssign {
    pitch: false,
    amp: true,
    volume: false,
};

/// The mod wheel pointed at the whole instrument's volume only.
const TO_VOLUME: ModAssign = ModAssign {
    pitch: false,
    amp: false,
    volume: true,
};

/// The near-sine with the mod wheel pointed as `assign`, the patch's LFO, and the operator's
/// amplitude modulation sensitivity.
fn with_the_wheel_on(assign: ModAssign, lfo: Lfo, amp_mod_sensitivity: AmpModSensitivity) -> Sound {
    let mut sound = Sound {
        performance: Performance {
            mod_assign: assign,
            ..Performance::OPENS_AT
        },
        lfo,
        ..Sound::one_operator(plain_tone())
    };
    sound.operators[0].amp_mod_sensitivity = amp_mod_sensitivity;
    sound
}

/// Eight blocks of middle C on `sound`, played with the mod wheel already at `wheel`, driven by a
/// message into the player as from a keyboard.
fn with_the_wheel_at(sound: &Sound, wheel: u8) -> Vec<f64> {
    let mut player = player_for(sound);
    player.apply(Message::Modulation { position: wheel }, 0);
    player.apply(note_on(60, 100), 0);
    play(&mut player, 8, |_, _| {})
}

/// The mod wheel reaches the signal path on each of its three destinations, pitch, amplitude and
/// volume: driven by a message into the player, as from a keyboard, each changes the samples.
///
/// A setting can be built, connected and tested and still change nothing on the path to the
/// output, which is why a test of this shape exists for each such setting.
///
/// `ST.PLAY.09`'s first, second and third criteria, in the form a machine can settle: whether the
/// note gains vibrato, tremolo or a swell in level is a matter for the ear, but whether the wheel
/// reaches it at all is not.
#[test]
fn the_mod_wheel_reaches_the_sound_path() {
    let moved_by_the_wheel =
        |sound: &Sound| with_the_wheel_at(sound, 0) != with_the_wheel_at(sound, 127);

    // A patch with no LFO pitch modulation depth of its own, but with pitch modulation
    // sensitivity. The mod wheel adds LFO depth, so this is the case it has to reach: depth 0,
    // sensitivity set.
    let moving_lfo = Lfo {
        rate: LfoRate::new(50).expect("a real speed"),
        pitch_depth: LfoDepth::NONE,
        pitch_sensitivity: PitchSensitivity::new(6).expect("a real sensitivity"),
        ..Lfo::STILL
    };
    assert!(
        moved_by_the_wheel(&with_the_wheel_on(
            TO_PITCH,
            moving_lfo,
            AmpModSensitivity::NONE
        )),
        "a wheel pointed at movement in pitch must reach the sound"
    );

    // The same for amplitude, which needs an operator with amplitude modulation sensitivity.
    let pulsing = Lfo {
        rate: LfoRate::new(50).expect("a real speed"),
        amp_depth: LfoDepth::NONE,
        ..Lfo::STILL
    };
    let sensitive = AmpModSensitivity::new(3).expect("a real sensitivity");
    assert!(
        moved_by_the_wheel(&with_the_wheel_on(TO_AMPLITUDE, pulsing, sensitive)),
        "a wheel pointed at movement in loudness must reach the sound"
    );

    // And volume, which acts directly and works on a patch with no LFO modulation at all, as
    // `ST.PLAY.09`'s third criterion states.
    let overall = with_the_wheel_on(TO_VOLUME, Lfo::STILL, AmpModSensitivity::NONE);
    let quiet = peak(&with_the_wheel_at(&overall, 0));
    let loud = peak(&with_the_wheel_at(&overall, 127));
    println!("pointed at how loud it is: {quiet:.6} at the bottom, {loud:.6} at the top");
    assert!(
        quiet == 0.0,
        "pointed at how loud it is and pushed all the way down, the instrument is silent"
    );
    assert!(loud > 0.0, "and pushed all the way up it sounds");

    // A patch with no LFO pitch modulation sensitivity, with the mod wheel assigned to pitch, is
    // unchanged: `ST.PLAY.09`'s fifth criterion, its unwanted case, and what stops the wheel
    // meaning something different on every patch.
    let unpointed = Lfo {
        rate: LfoRate::new(50).expect("a real speed"),
        pitch_sensitivity: PitchSensitivity::new(0).expect("a real sensitivity"),
        ..Lfo::STILL
    };
    assert!(
        !moved_by_the_wheel(&with_the_wheel_on(
            TO_PITCH,
            unpointed,
            AmpModSensitivity::NONE
        )),
        "a sound whose oscillator is not pointed at the pitch must be unmoved by the wheel, \
         however far it is pushed"
    );
}

/// An LFO at rate 70 that restarts with each note, with the delay given, moving the pitch by the
/// depth given at a pitch modulation sensitivity of 6.
fn pitch_lfo(delay: LfoDelay, depth: LfoDepth) -> Lfo {
    Lfo {
        rate: LfoRate::new(70).expect("a real speed"),
        delay,
        pitch_depth: depth,
        pitch_sensitivity: PitchSensitivity::new(6).expect("a real sensitivity"),
        key_sync: true,
        ..Lfo::STILL
    }
}

/// The same LFO moving the amplitude by the depth given.
fn amp_lfo(delay: LfoDelay, depth: LfoDepth) -> Lfo {
    Lfo {
        rate: LfoRate::new(70).expect("a real speed"),
        delay,
        amp_depth: depth,
        key_sync: true,
        ..Lfo::STILL
    }
}

/// The mod wheel's LFO depth is heard from the first moment a note sounds, whatever the patch's
/// LFO delay; the patch's own LFO depth still waits out the delay.
///
/// The DX7's arrangement, read from `Dx7Note::compute` in `msfa/dx7note.cc` in the reference
/// renderer, at the Dexed commit `docs/reference/dx7-reference-renderer.md` pins: the patch's own
/// depth is multiplied by the delay ramp and the wheel's is not, and the larger of the two is
/// used. This instrument does the same.
///
/// Rendered by the route the running instrument uses, at the longest delay, over the first 85 ms,
/// well inside a delay of more than two seconds, for pitch and for amplitude:
///
/// - with the wheel up and no LFO depth of the patch's own, the note is modulated by the LFO, bit
///   for bit as it is with no delay, because nothing of the wheel's depth passes through the delay;
/// - with the wheel down and a full LFO depth of the patch's own, the note is bit for bit the note
///   at the smallest depth, so the patch's depth is not yet heard; with no delay, the same full
///   depth changes the note.
#[test]
fn the_mod_wheels_lfo_depth_is_heard_before_the_delay_ends() {
    let longest = LfoDelay::new(99).expect("a real delay");
    let full = LfoDepth::new(99).expect("a real depth");
    let follows = AmpModSensitivity::new(3).expect("a real sensitivity");
    let pitch: fn(LfoDelay, LfoDepth) -> Lfo = pitch_lfo;
    for (what, assign, lfo, sensitivity) in [
        ("pitch", TO_PITCH, pitch, AmpModSensitivity::NONE),
        ("loudness", TO_AMPLITUDE, amp_lfo, follows),
    ] {
        let sound_with = |delay, depth| with_the_wheel_on(assign, lfo(delay, depth), sensitivity);
        let waiting = sound_with(longest, LfoDepth::NONE);
        let at_once = sound_with(LfoDelay::NONE, LfoDepth::NONE);
        let still = with_the_wheel_at(&waiting, 0);
        let wheel_up = with_the_wheel_at(&waiting, 127);
        let largest_difference = largest_difference(&still, &wheel_up);
        println!(
            "{what}: the wheel up moves the note by {largest_difference:.6} at most inside the \
             delay"
        );
        assert!(
            largest_difference > 1e-3,
            "with the wheel pointed at movement in {what} and pushed up, the note must move under \
             the LFO before the sound's own delay has ended"
        );
        assert!(
            wheel_up == with_the_wheel_at(&at_once, 127),
            "the wheel's movement in {what} must be bit for bit what it is with no delay at all, \
             because nothing of it passes through the delay"
        );

        // The patch's own depth still waits. A full depth of its own, the wheel down, inside the
        // delay: the same samples as the smallest depth there is. Not the same as no depth,
        // because an LFO with no depth is skipped entirely, and an operator with amplitude
        // modulation sensitivity is a fraction of a decibel quieter even before the LFO has come
        // in, the DX7's own curve, described at `PreparedLfo::amp_attenuation`.
        let own_inside = with_the_wheel_at(&sound_with(longest, full), 0);
        let least = sound_with(longest, LfoDepth::new(1).expect("a real depth"));
        assert!(
            own_inside == with_the_wheel_at(&least, 0),
            "the sound's own LFO depth in {what} must still wait out its delay"
        );
        // And with no delay it is heard, so the assertion above does not pass merely because a
        // full depth does nothing.
        assert!(
            own_inside != with_the_wheel_at(&sound_with(LfoDelay::NONE, full), 0),
            "with no delay a full depth of its own in {what} must move the note"
        );
    }
}

/// A held note's block boundaries are no more irregular than any other sample while the mod wheel
/// moves: the boundary-to-elsewhere ratio stays under ten times what it is with the wheel still.
///
/// The mod wheel's LFO depth changes once a block, and the LFO's pitch modulation reaches the phase
/// as the integral of the modulation since the note began, at the current depth, so without a
/// correction a change of depth rescales that whole integral at the boundary. On `< Pan  2 >`,
/// with a note held and the wheel moved slowly, that put the worst departure at a block's first
/// samples at 82 to 441 times the worst anywhere else, against under one with the wheel still,
/// heard as crackling.
///
/// The measure is the one `a_gliding_note_does_not_step_at_a_block_boundary` uses, for the same
/// reason: it needs to know nothing about the patch. The wheel moves one step a block, about a
/// slow sweep by hand, starting two seconds into the note so that the integral is large.
#[test]
fn a_moving_mod_wheel_does_not_step_at_a_block_boundary() {
    let sound = Sound {
        lfo: Lfo {
            rate: LfoRate::new(46).expect("a real speed"),
            pitch_depth: LfoDepth::NONE,
            pitch_sensitivity: PitchSensitivity::new(2).expect("a real sensitivity"),
            key_sync: true,
            ..Lfo::STILL
        },
        ..Sound::one_operator(plain_tone())
    };
    let starts = blocks_in(2.0);
    let played = |moving: bool| {
        let mut player = player_for(&sound);
        player.apply(Message::Modulation { position: 64 }, 0);
        player.apply(note_on(60, 100), 0);
        let mut block = 0;
        play(&mut player, starts + 70, |player, at| {
            if moving && block >= starts {
                let position = 64 + u8::try_from(block - starts).expect("under 70");
                player.apply(Message::Modulation { position }, at);
            }
            block += 1;
        })
    };
    let how_special = |all: &[f64]| {
        irregularity_at_block_boundaries(all, (starts + 1) * BLOCK..(starts + 69) * BLOCK)
    };

    let still = how_special(&played(false));
    let moving = how_special(&played(true));
    println!(
        "with the wheel still a block boundary departs {still:.1} times as far from the wave's \
         own course as an ordinary sample does, and while the wheel moves, {moving:.1} times"
    );
    assert!(
        moving < still * 10.0,
        "while the mod wheel moves, a block boundary departs {moving} times as far from the wave's \
         own course as an ordinary sample, against {still} with the wheel still; the LFO's pitch \
         movement is stepping at the block's edge"
    );
}

/// The mod wheel adds LFO pitch modulation to a patch with no LFO depth of its own, and keeps it
/// across a patch change: with the wheel up the pitch moves by more than 50 cents, before and after
/// the patch is changed, and with the wheel down it holds.
///
/// The mod wheel is assigned to pitch as the instrument opens, and where the wheel sits belongs to
/// the player's hands rather than to any patch, so a patch change does not reset it. A patch with
/// LFO pitch modulation sensitivity but no depth of its own therefore gains vibrato from the wheel
/// alone, which can sound like an LFO the patch does not have.
///
/// The engine reports that this patch's LFO modulates nothing, which is what the screen shows the
/// player meanwhile.
#[test]
fn the_mod_wheel_moves_a_sound_whose_oscillator_moves_nothing() {
    // The LFO settings of a real cartridge patch with no LFO modulation of its own: no depth, but
    // a pitch modulation sensitivity that takes effect if anything adds depth.
    let quiet = Lfo {
        rate: LfoRate::new(35).expect("a real speed"),
        delay: LfoDelay::new(0).expect("a real delay"),
        pitch_depth: LfoDepth::NONE,
        amp_depth: LfoDepth::NONE,
        pitch_sensitivity: PitchSensitivity::new(3).expect("a real sensitivity"),
        waveform: LfoWaveform::Sine,
        key_sync: false,
    };
    assert!(
        quiet.moves_nothing(),
        "this sound's own oscillator must move nothing, or the test proves something else"
    );
    // At the raw setting `player_for` builds at, so that the change of patch below changes the
    // oversampling setting along with it.
    let sound = Sound {
        lfo: quiet,
        quality: Quality::Raw,
        ..Sound::one_operator(plain_tone())
    };
    let mut player = player_for(&sound);

    // The lowest and highest pitch over 120 blocks of middle C, read every twentieth of a second.
    let measure = |player: &mut Player| -> (f64, f64) {
        player.apply(note_on(60, 100), 0);
        let all = play(player, 120, |_, _| {});
        let mut lowest = f64::MAX;
        let mut highest: f64 = 0.0;
        for stretch in all.chunks_exact(samples_in(0.05)) {
            let pitch = cycles_per_second(stretch);
            lowest = lowest.min(pitch);
            highest = highest.max(pitch);
        }
        player.apply(note_off(60), 120 * BLOCK as u64);
        (lowest, highest)
    };

    // With every control at rest the pitch does not move.
    let (low, high) = measure(&mut player);
    println!("at rest: {low:.2} to {high:.2} cycles a second");
    assert!(
        (high / low - 1.0) < 0.001,
        "with the wheel down this sound must hold its pitch, and it moved from {low} to {high}"
    );

    // The mod wheel fully up.
    player.apply(Message::Modulation { position: 127 }, 0);
    let (low, high) = measure(&mut player);
    let cents = 1200.0 * (high / low).log2();
    println!("wheel up: {low:.2} to {high:.2} cycles a second, {cents:.0} cents of movement");
    assert!(
        cents > 50.0,
        "the wheel must open a plain vibrato on this sound, and it moved the pitch by {cents} cents"
    );

    // And a different patch is loaded, which does not reset the mod wheel.
    let other = Sound {
        transpose: semitones(-12),
        ..sound
    };
    player.change_sound(&other, 0);
    let (low, high) = measure(&mut player);
    let cents = 1200.0 * (high / low).log2();
    println!("after changing the sound: {cents:.0} cents of movement");
    assert!(
        cents > 50.0,
        "changing the sound does not move the wheel, and the movement fell to {cents} cents"
    );
}

/// Pitch bend swept as a hand sweeps it does not crackle: the largest step stays within twice that
/// of the same note with pitch bend at rest.
///
/// Measured as every other click in this project is, the largest sample-to-sample step, with pitch
/// bend swept rather than jumped, against the same note with pitch bend left at centre.
#[test]
fn bending_a_note_does_not_crackle() {
    let sound = Sound::one_operator(plain_tone());
    let mut still = player_for(&sound);
    let mut bent = player_for(&sound);
    for player in [&mut still, &mut bent] {
        player.apply(note_on(60, 100), 0);
    }
    let blocks = 90;
    let undisturbed = play(&mut still, blocks, |_, _| {});
    // Pitch bend swept from centre to the top, down to the bottom and back to centre over about a
    // second, a brisk but ordinary hand movement.
    let mut index = 0;
    let swept = play(&mut bent, blocks, |player, at| {
        let part = (count_to_f64(index) / count_to_f64(blocks)) * std::f64::consts::TAU;
        let position = bend_position(8192.0 + 8191.0 * part.sin());
        player.apply(Message::Bend { position }, at);
        index += 1;
    });
    let still_worst = largest_step(&undisturbed);
    let bent_worst = largest_step(&swept);
    println!(
        "left alone the sound steps by up to {still_worst:.4}; while the wheel is swept, \
         {bent_worst:.4}"
    );
    // At the opening bend range pitch bend raises the pitch by up to a whole tone, so the signal
    // itself steps more while bent up. Twice the step at rest covers that and nothing else.
    assert!(
        bent_worst <= still_worst * 2.0,
        "bending must not crackle: the sound steps by {bent_worst} while the wheel is swept, \
         against {still_worst} left alone"
    );
}
