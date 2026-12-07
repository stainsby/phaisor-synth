//! Glide, `ST.PLAY.13` and `ST.PLAY.14`: portamento and glissando, how they travel and arrive,
//! which note they start from, and that they move nothing else and click nowhere.

use phaisor_engine::op::{Frequency, Tuning};
use phaisor_engine::render::Quality;

use super::{
    BLOCK, RATE, cycles_per_second, irregularity_at_block_boundaries, largest_step, note_off,
    note_on, plain_tone, play, player_for, samples_in, seconds_of, tone_of,
};
use crate::notes::{Glide, GlideMode, GlideTime};
use crate::play::Player;
use crate::sound::Sound;

/// A player with glide set, on the near-sine the pitch tests use.
fn gliding_player(when: GlideMode, travel: f64, glissando: bool) -> Player {
    player_for(&Sound {
        glide: Glide {
            mode: when,
            time: GlideTime::new(travel).expect("a real choice"),
            glissando,
        },
        ..Sound::one_operator(plain_tone())
    })
}

/// Plays one note, then at block `apart` its note-off and a second note's note-on, and returns
/// every sample.
fn two_notes(player: &mut Player, first: u8, second: u8, apart: usize, blocks: usize) -> Vec<f64> {
    player.apply(note_on(first, 100), 0);
    play(player, blocks, |player, at| {
        if at == (apart * BLOCK) as u64 {
            player.apply(note_off(first), at);
            player.apply(note_on(second, 100), at);
        }
    })
}

/// A glide time of 0 is bit for bit the same as glide off, in either glide mode, and with glide
/// off neither the time nor glissando changes anything.
///
/// `ST.PLAY.13`'s first and eighth criteria. The comparison is against glide off, not against a
/// build from before glide existed. The eighth matters: the shortest setting is not merely nearly
/// instant but the same as off.
#[test]
fn glide_off_or_at_nought_changes_nothing() {
    let off = two_notes(
        &mut gliding_player(GlideMode::Never, 0.0, false),
        60,
        67,
        4,
        12,
    );
    for when in [GlideMode::Always, GlideMode::WhenOverlapping] {
        let at_nought = two_notes(&mut gliding_player(when, 0.0, false), 60, 67, 4, 12);
        assert!(
            at_nought == off,
            "a glide time of nought must be the same thing as glide being off, and for {when:?} \
             it is not"
        );
    }
    let stepping = two_notes(
        &mut gliding_player(GlideMode::Never, 0.5, true),
        60,
        67,
        4,
        12,
    );
    assert!(
        stepping == off,
        "with glide off, neither the time nor glissando may change anything"
    );
}

/// A glide travels from the previous note's pitch to the note played and arrives after its set
/// time.
///
/// `ST.PLAY.13`'s second and third criteria. Measured from the rendered samples by counting zero
/// crossings at the start of the glide, half way through, and after it has arrived. An octave, so
/// the time set is the time taken: the setting is a time per octave.
#[test]
fn a_glide_travels_to_the_note_and_arrives_when_it_should() {
    // Half a second, long enough to measure in the middle of.
    let seconds = 0.5;
    let mut player = gliding_player(GlideMode::Always, seconds, false);
    // The first note sounds for four blocks, then the second starts and glides up an octave.
    let apart = 4;
    let samples = two_notes(&mut player, 60, 72, apart, 120);
    let started = apart * BLOCK;
    let at = |seconds: f64| started + samples_in(seconds);

    // The starting pitch is the first note's own steady pitch, measured before the second
    // note-on: the first fiftieth of a second of the glide would already have moved.
    let from = cycles_per_second(&samples[BLOCK..3 * BLOCK]);
    let arrived = cycles_per_second(&samples[at(seconds + 0.1)..at(seconds + 0.2)]);
    // Centred on the half-way moment, because an octave glide moves fast enough that a reading
    // starting there would measure a later pitch.
    let middle = cycles_per_second(&samples[at(seconds / 2.0 - 0.025)..at(seconds / 2.0 + 0.025)]);
    println!(
        "a glide of {seconds:.3} s from note 60 to note 72: {from:.1} at the start, {middle:.1} \
         half way, {arrived:.1} once arrived"
    );

    // It spans the octave from the previous note to the note played.
    assert!(
        (arrived / from - 2.0).abs() < 0.02,
        "the travel must span the octave between the two notes, and it spans {}",
        arrived / from
    );
    // And at half the time it is half way in pitch, that is, in frequency ratio.
    let half = (arrived / from).sqrt();
    assert!(
        (middle / from - half).abs() < 0.05,
        "half way through the time the pitch must be half way in ratio — {half} — and it is {}",
        middle / from
    );
}

/// A wider interval takes longer, in proportion, as on the DX7: an
/// octave takes the set time and a semitone a twelfth of it, each to within 0.06 s.
///
/// `ST.PLAY.13`'s second criterion. Measured as the moment the pitch arrives within a hundredth of
/// a semitone of the note played, read from the rendered samples.
#[test]
fn an_octave_glide_takes_twelve_times_as_long_as_a_semitone() {
    let seconds = 1.2;
    let arrives = |to: u8| {
        let mut player = gliding_player(GlideMode::Always, seconds, false);
        let samples = two_notes(&mut player, 60, to, 4, 160);
        let started = 4 * BLOCK;
        let target = 440.0 * 2.0_f64.powf((f64::from(to) - 69.0) / 12.0);
        let step = samples_in(0.01);
        let span = samples_in(0.05);
        let mut window = started;
        while window + span < samples.len() {
            let pitch = cycles_per_second(&samples[window..window + span]);
            if (pitch / target).log2().abs() * 1200.0 < 1.0 {
                return seconds_of(window - started);
            }
            window += step;
        }
        panic!("a glide to note {to} never arrived");
    };
    let semitone = arrives(61);
    let octave = arrives(72);
    println!(
        "at {seconds} s an octave: a semitone arrives after {semitone:.3} s, an octave after \
         {octave:.3} s"
    );
    // The reading lags the pitch by up to the span it is taken over, so the two are compared
    // allowing for that, and against the setting itself rather than only against each other.
    assert!(
        (octave - seconds).abs() < 0.06,
        "an octave must take the time set, {seconds} s, and took {octave:.3} s"
    );
    assert!(
        (semitone - seconds / 12.0).abs() < 0.06,
        "a semitone must take a twelfth of it, {:.3} s, and took {semitone:.3} s",
        seconds / 12.0
    );
    assert!(
        octave > 8.0 * semitone,
        "an octave must take far longer than a semitone: {octave:.3} s against {semitone:.3} s"
    );
}

/// A glide too short to take one sample is no glide: the note starts on its own key, bit for bit
/// as with glide off.
///
/// `ST.PLAY.13`'s second criterion at its shortest: a glide arrives at the note played however
/// short it is. A semitone glide from 60 to 61 at 3 s per octave is a little short of 61 when the
/// glide time is turned down to 5 ms per octave and 61 is struck again; at that setting what is
/// left of the glide takes less than one sample. The reference is the same passage with glide
/// turned off at that moment instead.
#[test]
fn a_glide_shorter_than_one_sample_starts_the_note_on_its_key() {
    let slow = Sound {
        quality: Quality::Raw,
        glide: Glide {
            mode: GlideMode::Always,
            time: GlideTime::new(3.0).expect("a real choice"),
            glissando: false,
        },
        ..Sound::one_operator(plain_tone())
    };
    let shortest = GlideTime::new(0.005).expect("a real choice");
    // The glide takes 12,000 samples from block 4; at block 27, 224 of them are left.
    let (glide_begins, struck_again) = (4, 27);
    let passage = |then: Glide| {
        let changed = Sound {
            glide: then,
            ..slow
        };
        let mut player = player_for(&slow);
        let mut short_of_the_key = None;
        player.apply(note_on(60, 100), 0);
        let samples = play(&mut player, 60, |player, at| {
            if at == (glide_begins * BLOCK) as u64 {
                player.apply(note_off(60), at);
                player.apply(note_on(61, 100), at);
            }
            if at == (struck_again * BLOCK) as u64 {
                short_of_the_key = player.notes().held().next().map(|note| note.offset_now());
                player.change_sound(&changed, at);
                player.apply(note_on(61, 100), at);
            }
        });
        (samples, short_of_the_key.expect("key 61 was sounding"))
    };
    let (gliding, short_of_the_key) = passage(Glide {
        time: shortest,
        ..slow.glide
    });
    let (off, _) = passage(Glide::OFF);

    // The fixture tests something only if the glide had not arrived when 61 was struck again, and
    // what was left of it takes less than one sample at the shortest glide time.
    let left = short_of_the_key.abs() * shortest.seconds() * RATE;
    assert!(
        short_of_the_key != 0.0 && left < 1.0,
        "the fixture is not testing anything: the glide was {:.3} cents from its key, {left} \
         samples at the shortest glide time",
        short_of_the_key * 1200.0
    );
    // Read after the note it displaced has ended.
    let key = 440.0 * 2.0_f64.powf((61.0 - 69.0) / 12.0);
    let cents = |samples: &[f64]| {
        1200.0 * (cycles_per_second(&samples[(struck_again + 4) * BLOCK..]) / key).log2()
    };
    println!(
        "61 struck again with the glide {:.3} cents from its key, {left:.3} samples of glide at \
         5 ms per octave: it then sounds {:.4} cents from its key, and {:.4} with glide off",
        short_of_the_key * 1200.0,
        cents(&gliding),
        cents(&off)
    );
    assert!(
        gliding == off,
        "a glide too short to take one sample must start the note on its key, as glide off does; \
         it sounds {:.4} cents from its key, where glide off sounds {:.4}",
        cents(&gliding),
        cents(&off)
    );
}

/// Glissando steps through the semitones between; portamento passes through the pitches between:
/// over the same octave, glissando visits fewer distinct pitches than portamento, and at least
/// three.
///
/// `ST.PLAY.14` against `ST.PLAY.13`. What tells them apart is how many distinct pitches the glide
/// visits: portamento reaches a new one at every reading, and glissando holds each semitone and
/// jumps.
#[test]
fn running_steps_through_the_notes_and_gliding_does_not() {
    // A slow glide, deliberately. At a quick one each semitone is held for less time than a pitch
    // can be measured over, and the two cannot be told apart by this measurement, a limit of the
    // measurement rather than of the instrument.
    let seconds = 1.5;
    let distinct = |glissando: bool| {
        let mut player = gliding_player(GlideMode::Always, seconds, glissando);
        let samples = two_notes(&mut player, 48, 60, 4, 240);
        let started = 4 * BLOCK;
        // The pitch in each twentieth of a second of the glide, rounded to a tenth of a semitone
        // so that two readings of the same held pitch count as one.
        let step = samples_in(0.05);
        let mut seen: Vec<f64> = Vec::new();
        let mut window = started;
        while window + step < samples.len().min(started + samples_in(2.0)) {
            let pitch = cycles_per_second(&samples[window..window + step]);
            let tenths = (pitch.log2() * 120.0).round();
            if !seen.contains(&tenths) {
                seen.push(tenths);
            }
            window += step;
        }
        seen.len()
    };
    let gliding = distinct(false);
    let running = distinct(true);
    println!("a glide visits {gliding} pitches where a run visits {running}");
    assert!(
        running < gliding,
        "running through the notes between must visit fewer pitches than gliding through them, \
         and it visited {running} against {gliding}"
    );
    assert!(
        running >= 3,
        "and it must still travel: {running} pitches is not a journey"
    );
}

/// A third key turns the glide towards it from wherever it had reached.
///
/// `ST.PLAY.13`'s fourth criterion, the one a careless implementation gets wrong by sending the
/// glide back to the note it started from.
#[test]
fn a_third_key_turns_the_glide_from_where_it_had_reached() {
    let mut player = gliding_player(GlideMode::Always, 1.0, false);
    player.apply(note_on(48, 100), 0);
    let mut block = vec![0.0; BLOCK];
    let mut all = Vec::new();
    for index in 0..120u64 {
        let at = index * BLOCK as u64;
        // A second key, and a third while the glide to the second is still going.
        if index == 4 {
            player.apply(note_off(48), at);
            player.apply(note_on(72, 100), at);
        }
        if index == 20 {
            player.apply(note_off(72), at);
            player.apply(note_on(48, 100), at);
        }
        player.fill_without_reading_messages(&mut block, at);
        all.extend_from_slice(&block);
    }
    // Every window ends before, or begins after, the note-on it measures around. A window running
    // through a note-on, or through the outgoing note's fade, holds two notes a few cycles apart,
    // and a zero-crossing count over that is a reading of neither.
    let at = |block: usize| block * BLOCK;
    let span = 3 * BLOCK;
    let bottom = cycles_per_second(&all[0..span]);
    // The last three blocks before the third note-on, at block 20.
    let before_the_third = cycles_per_second(&all[at(17)..at(17) + span]);
    // Two blocks after it, by which time the note it displaced has finished its fade.
    let just_after = cycles_per_second(&all[at(22)..at(22) + span]);
    // And well afterwards, where the direction of the glide is not a matter of a fraction of a
    // cycle.
    let later = cycles_per_second(&all[at(60)..at(60) + span]);
    println!(
        "note 48 sounds at {bottom:.1}; the travel had reached {before_the_third:.1} when the \
         third key went down, just after it is at {just_after:.1}, and later at {later:.1}"
    );
    assert!(
        before_the_third > bottom * 1.05,
        "the travel must have left the first note before the third key: {before_the_third} \
         against {bottom}"
    );
    assert!(
        just_after > before_the_third * 0.9,
        "the travel must turn from where it had reached rather than jumping back to the note it \
         started from: {just_after} against {before_the_third}, where the note it started from \
         sounds at {bottom}"
    );
    assert!(
        later < before_the_third * 0.98,
        "the third key is below where the travel had reached, so the pitch must be coming down: \
         {later} against {before_the_third}"
    );
    assert!(
        later > bottom,
        "and it must still be above the note it is travelling to: {later} against {bottom}"
    );
}

/// With two notes held, a third glides from the more recently pressed of them.
///
/// `ST.PLAY.13`'s seventh criterion, a rule of this instrument's own. Note 48 is held, then note
/// 72, and once 72 has arrived at its own pitch note 60 is pressed. The two held notes lie an
/// octave either side of it, so the direction it glides in shows which it started from: down from
/// 72 is the rule, up from 48 would be the oldest note instead. The held keys are released at the
/// moment 60 is pressed, after it has chosen where to start, so that 60 is the only note left to
/// measure. Both glide modes are tested, since they choose from different sets.
#[test]
fn a_new_note_glides_from_the_newest_of_several_held() {
    for when in [GlideMode::WhenOverlapping, GlideMode::Always] {
        // Half a second per octave: 72 arrives a second after it is pressed, and 60 half a second.
        let mut player = gliding_player(when, 0.5, false);
        let on = |note: u8| note_on(note, 100);
        player.apply(on(48), 0);
        let mut block = vec![0.0; BLOCK];
        let mut all = Vec::new();
        for index in 0..200u64 {
            let at = index * BLOCK as u64;
            if index == 4 {
                player.apply(on(72), at);
            }
            if index == 120 {
                player.apply(on(60), at);
                player.apply(note_off(48), at);
                player.apply(note_off(72), at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        let at = |block: usize| block * BLOCK;
        let span = 3 * BLOCK;
        let note = |key: f64| 440.0 * 2.0_f64.powf((key - 69.0) / 12.0);
        // Three blocks after the note-on, once the released notes have faded and well before 60
        // has glided half way to its own pitch from either side.
        let early = cycles_per_second(&all[at(123)..at(123) + span]);
        let arrived = cycles_per_second(&all[at(190)..at(190) + span]);
        println!(
            "{when:?}: note 60 pressed with 48 and 72 held is at {early:.1} just after, and \
             {arrived:.1} once arrived; note 60 is {:.1}",
            note(60.0)
        );
        assert!(
            early > note(66.0),
            "{when:?}: the new note must start from 72, the newer of the two held, and so be \
             coming down from above a fifth over its own pitch: it is at {early:.1}, where 60 is \
             {:.1} and 48 is {:.1}",
            note(60.0),
            note(48.0)
        );
        assert!(
            (arrived / note(60.0)).log2().abs() * 1200.0 < 10.0,
            "{when:?}: and it must arrive at its own pitch, {:.1}, and is at {arrived:.1}",
            note(60.0)
        );
    }
}

/// Fingered portamento, glide only where notes overlap, starts a note that does not overlap the
/// previous one at its own pitch, while glide set to always still glides into it.
///
/// `ST.PLAY.13`'s fifth criterion, its unwanted case, and what makes the effect controllable from
/// the keyboard rather than from a control.
#[test]
fn legato_glide_leaves_separated_notes_alone() {
    let separated = |when: GlideMode| {
        let mut player = gliding_player(when, 1.0, false);
        player.apply(note_on(48, 100), 0);
        let mut block = vec![0.0; BLOCK];
        let mut all = Vec::new();
        for index in 0..40u64 {
            let at = index * BLOCK as u64;
            // The first note-off comes well before the second note-on, so they never overlap.
            if index == 4 {
                player.apply(note_off(48), at);
            }
            if index == 20 {
                player.apply(note_on(72, 100), at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        let short = samples_in(0.05);
        let started = 20 * BLOCK;
        cycles_per_second(&all[started..started + short])
    };
    let overlapping = separated(GlideMode::WhenOverlapping);
    let always = separated(GlideMode::Always);
    let plain = cycles_per_second(&tone_of(&Sound::one_operator(plain_tone()), 72, 0, 2));
    println!(
        "with separated keys: {overlapping:.1} when gliding only on legato notes, {always:.1} \
         when gliding always, against {plain:.1} for the note itself"
    );
    assert!(
        (overlapping / plain - 1.0).abs() < 0.02,
        "gliding only on legato notes must leave a separated note at its own pitch, and it \
         began at {overlapping} against {plain}"
    );
    assert!(
        always < plain * 0.8,
        "gliding on every note must glide even where the keys do not overlap, and it began at \
         {always} against {plain}"
    );
}

/// A glide leaves a fixed-frequency operator alone: its output is bit for bit the same with glide
/// on and off.
///
/// `ST.PLAY.13`'s sixth criterion, the same rule transpose and pitch bend obey, following from the
/// same place: a fixed-frequency operator ignores the note.
#[test]
fn a_glide_leaves_a_fixed_frequency_operator_alone() {
    let fixed = |when: GlideMode| {
        let mut sound = Sound {
            glide: Glide {
                mode: when,
                time: GlideTime::new(1.0).expect("a real choice"),
                glissando: false,
            },
            ..Sound::one_operator(plain_tone())
        };
        sound.operators[0].tuning = Tuning::fixed(Frequency::new(440.0).expect("a real pitch"));
        two_notes(&mut player_for(&sound), 48, 72, 4, 40)
    };
    assert!(
        fixed(GlideMode::Always) == fixed(GlideMode::Never),
        "an operator set to a fixed pitch must be untouched by a glide"
    );
}

/// A glide makes no click at any point, as portamento or as glissando, at 1 s and at 50 ms per
/// octave: gliding an octave, the largest step stays under twice that of the same passage with
/// glide off.
///
/// `ST.PLAY.13`'s third criterion, and for glissando `ST.PLAY.14`'s third. The demanding case of
/// the feature: a glide changes the pitch of a note already sounding, for as long as the glide
/// lasts, and an operator's phase is its frequency times the note's elapsed time, so changing the
/// frequency without correcting the phase jumps it by the difference times the note's whole
/// duration. With glissando the phase the player carries from block to block must be the integral
/// of the semitones held, as the renderer's is within the block; carried as portamento's, it jumps
/// at every block boundary. At 50 ms per octave a glissando steps two or three times within each
/// block, where a step the renderer places wrongly jumps the phase inside the block.
///
/// The bar is the same passage with glide off, note for note and second for second, because a note
/// gliding up an octave moves further between samples than one that is not.
#[test]
fn a_glide_makes_no_click() {
    for glissando in [false, true] {
        for seconds_per_octave in [1.0, 0.05] {
            a_glide_makes_no_click_with(glissando, seconds_per_octave);
        }
    }
}

/// [`a_glide_makes_no_click`] as portamento or as glissando, at one glide time.
fn a_glide_makes_no_click_with(glissando: bool, seconds_per_octave: f64) {
    let travel = |when: GlideMode| {
        let mut player = gliding_player(when, seconds_per_octave, glissando);
        let mut all = Vec::new();
        let mut block = vec![0.0; BLOCK];
        player.apply(note_on(48, 100), 0);
        for index in 0..140u64 {
            let at = index * BLOCK as u64;
            // Let the first note run first, so that the fault this looks for has grown, then glide
            // an octave up.
            if index == 40 {
                player.apply(note_off(48), at);
                player.apply(note_on(60, 100), at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        all
    };
    let gliding = travel(GlideMode::Always);
    let plain = travel(GlideMode::Never);
    let steady = largest_step(&plain);
    let while_gliding = largest_step(&gliding);
    println!(
        "glissando {glissando}, {seconds_per_octave} s per octave: the sound steps by at most \
         {steady:.6} with glide off, and {while_gliding:.6} while a note travels an octave"
    );
    assert!(
        while_gliding < steady * 2.0,
        "a glide, glissando {glissando} at {seconds_per_octave} s per octave, made the sound step \
         by {while_gliding}, against {steady} with glide off; that is a click"
    );
}

/// A gliding note's block boundaries are no more irregular than any other sample: the worst
/// departure at a block boundary, against the median departure elsewhere, stays under ten times
/// what it is with glide off.
///
/// `a_glide_makes_no_click` and its neighbours measure the largest step between neighbouring
/// samples over a whole passage. That shows a discontinuity exists, but not how large it is against
/// the signal's own motion at that instant, and a bright patch hides one easily: a glide that
/// crackled audibly passed it with its worst step reduced ninefold.
///
/// The measure here is how far a sample sits from where the four before it were heading. A cubic
/// through four points predicts the fifth closely for a smooth signal and badly at a
/// discontinuity, and needs to know nothing about the patch. Taken at block boundaries and away
/// from them, the ratio between the two shows whether the boundaries are special. A block is an
/// arrangement for the audio device, not a property of the signal, so they must not be.
#[test]
fn a_gliding_note_does_not_step_at_a_block_boundary() {
    let travel = |gliding: bool| {
        let mut player = player_for(&Sound {
            glide: if gliding {
                Glide {
                    mode: GlideMode::Always,
                    time: GlideTime::new(0.2).expect("a real choice"),
                    glissando: false,
                }
            } else {
                Glide::OFF
            },
            // Oscillator key sync off, the harder case: each operator is then advanced at the
            // note-on, and everything that moves the note's pitch has to leave that advance alone.
            osc_key_sync: false,
            ..Sound::one_operator(plain_tone())
        });
        player.apply(note_on(48, 100), 0);
        let mut all = Vec::new();
        let mut block = vec![0.0; BLOCK];
        for index in 0..80u64 {
            let at = index * BLOCK as u64;
            if index == 20 {
                player.apply(note_off(48), at);
                player.apply(note_on(60, 100), at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        all
    };

    // Over the span of the glide.
    let how_special = |all: &[f64]| irregularity_at_block_boundaries(all, 21 * BLOCK..40 * BLOCK);

    let still = how_special(&travel(false));
    let moving = how_special(&travel(true));
    println!(
        "with nothing gliding a block boundary departs {still:.1} times as far from the wave's own \
         course as an ordinary sample does, and while a note glides, {moving:.1} times"
    );
    // The bound is a multiple of what the same patch does with glide off, not a figure of its own,
    // so it cannot go stale as the engine changes. Ten times is generous: the fault this catches
    // measures 22,000.
    assert!(
        moving < still * 10.0,
        "a gliding note's block boundaries depart {moving} times as far from the wave's own course \
         as an ordinary sample, against {still} with nothing gliding; the pitch is stepping at the \
         block's edge instead of moving within it"
    );
}

/// Glide works when it is turned on after the instrument opens, which is the only way a player
/// turns it on.
///
/// The instrument opens with glide off and the interface hands over a whole new patch whenever a
/// control moves, so every glide a player hears arrives through [`Player::change_sound`] and never
/// through the constructor. Every other glide test builds the player with the setting already in
/// place, a path the running instrument never takes.
#[test]
fn a_glide_turned_on_after_the_instrument_opened_still_glides() {
    let seconds = 0.5;
    // At the raw setting `player_for` builds at, so that turning glide on changes nothing else.
    let gliding = Sound {
        quality: Quality::Raw,
        glide: Glide {
            mode: GlideMode::Always,
            time: GlideTime::new(seconds).expect("a real choice"),
            glissando: false,
        },
        ..Sound::one_operator(plain_tone())
    };
    // The instrument as it opens: glide off.
    let mut player = player_for(&Sound {
        glide: Glide::OFF,
        ..gliding
    });
    // And the player turns glide on, which reaches the audio thread as a whole new patch.
    player.change_sound(&gliding, 0);

    let apart = 4;
    let samples = two_notes(&mut player, 60, 67, apart, 120);
    let started = apart * BLOCK;
    let at = |seconds: f64| started + samples_in(seconds);
    // The setting is a time per octave, so a fifth takes seven twelfths of it.
    let travel = seconds * 7.0 / 12.0;
    let from = cycles_per_second(&samples[BLOCK..3 * BLOCK]);
    let middle = cycles_per_second(&samples[at(travel / 2.0 - 0.025)..at(travel / 2.0 + 0.025)]);
    let arrived = cycles_per_second(&samples[at(travel + 0.1)..at(travel + 0.2)]);
    println!(
        "glide turned on after the instrument opened: {from:.1} at the start, {middle:.1} half \
         way, {arrived:.1} once arrived"
    );
    let a_fifth = 2.0_f64.powf(7.0 / 12.0);
    let half = a_fifth.sqrt();
    assert!(
        (middle / from - half).abs() < 0.05,
        "half way through the travel the pitch must be half way in ratio — {half} — and it is {}",
        middle / from
    );
    assert!(
        (arrived / from - a_fifth).abs() < 0.01,
        "the travel must arrive at the fifth, and it arrives at {}",
        arrived / from
    );
}
