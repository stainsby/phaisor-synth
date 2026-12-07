//! Oscillator key sync, `ST.TONE.09`: every operator restarted at each key or left to run on,
//! and a note that runs on still free of clicks as it starts, glides and bends.

use phaisor_engine::graph::Operator;
use phaisor_engine::op::{FrequencyRatio, ModulationIndex, Tuning};

use super::{
    BLOCK, bend_position, blocks_in, larger_or_nan, largest_difference, largest_step, note_off,
    note_on, ordinary_tone, peak, plain_tone, player_for, run_until, tolerances,
};
use crate::convert::position_to_f64;
use crate::events::Events;
use crate::notes::{Glide, GlideMode, GlideTime, Message};
use crate::perform::{BEND_CENTRE, BEND_LARGEST};
use crate::sound::Sound;

/// A second into the stream, in whole blocks, as a stream position.
fn a_second() -> u64 {
    (blocks_in(1.0) * BLOCK) as u64
}

/// A patch for these tests with oscillator key sync on (`restart`) or off.
///
/// Two operators at different frequencies, one modulating the other, because that makes the
/// operators' phases audible: a single sine started at any phase sounds the same, and a patch
/// whose operators are locked together would show nothing either way.
fn with_osc_key_sync(restart: bool) -> Sound {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.osc_key_sync = restart;
    // The modulator is at a ratio that is not a whole multiple of the carrier, so the two drift
    // against each other rather than repeating together.
    sound.operators[1].tuning =
        Tuning::from_ratio(FrequencyRatio::new(1.414).expect("a positive ratio"));
    sound.operators[1].amount = ModulationIndex::new(1.0).expect("a real amount");
    sound.algorithm = sound
        .algorithm
        .connect(
            Operator::new(2).expect("a real operator"),
            Operator::new(1).expect("a real operator"),
        )
        .expect("one connection closes no loop");
    sound
}

/// The first block of a note played after the instrument has been running this long, in samples.
fn note_played_after(sound: &Sound, wait: u64) -> Vec<f64> {
    let mut player = player_for(sound);
    let events = Events::new();
    let at = run_until(&mut player, &events, wait);
    player.apply(note_on(60, 100), at);
    // The note's first block of samples, as they leave the output peak limiter's delay line: the
    // block at the note-on and the one after, from the limiter's delay on.
    let delay = player.limiter.delay_in_samples();
    let mut two = vec![0.0; 2 * BLOCK];
    let (first, second) = two.split_at_mut(BLOCK);
    player.fill(first, at, &events);
    player.fill(second, at + BLOCK as u64, &events);
    assert!(
        two[..delay].iter().all(|s| *s == 0.0),
        "something sounded before the note"
    );
    two[delay..delay + BLOCK].to_vec()
}

/// Oscillator key sync: with it on, a note played a second later is bit for bit the note played
/// at the start; with it off, the two differ by more than 0.01 of the peak; and played at the very
/// start, the two settings are identical.
///
/// Story `ST.TONE.09`, criteria 1, 2 and 3; the screen label is Retrigger. The reference renderer
/// this project measures against does not implement oscillator key sync, so every claim here is
/// this instrument agreeing with itself: the same patch, the same key, played at two moments.
#[test]
fn osc_key_sync_restarts_every_operator_at_each_key_or_lets_them_run_on() {
    let a_second = a_second();

    // Criterion 1: with oscillator key sync on, every note is identical, sample for sample. A
    // tolerance here would hide what this checks, so equality is asserted.
    let restart_early = note_played_after(&with_osc_key_sync(true), 0);
    let restart_late = note_played_after(&with_osc_key_sync(true), a_second);
    assert_eq!(
        restart_early, restart_late,
        "with oscillator key sync on, a note played a second later must be identical to one played \
         at the start"
    );

    // Criterion 2: with it off, a note played later differs.
    let running_early = note_played_after(&with_osc_key_sync(false), 0);
    let running_late = note_played_after(&with_osc_key_sync(false), a_second);
    assert_ne!(
        running_early, running_late,
        "with oscillator key sync off, a note played a second later must not be identical to one \
         played at the start"
    );
    let apart = largest_difference(&running_early, &running_late);
    let loudest = peak(&running_early);
    assert!(
        apart > loudest * 0.01,
        "the two should differ audibly and not by a rounding step: {apart} against a loudest of \
         {loudest}"
    );

    // Criterion 3: played at the start, the setting makes no difference. The operators have not
    // run, so the two agree to the bit, which is also why every closeness measurement this
    // project takes is unaffected by the setting: each renders one note from a cold start.
    assert_eq!(
        restart_early, running_early,
        "played at the very beginning, a note with oscillator key sync off must be identical to \
         one with it on, because nothing has run"
    );

    println!(
        "key sync on: identical. Key sync off: {:.1}% of the loudest apart at a second's delay",
        apart / loudest * 100.0
    );
}

/// With oscillator key sync off, a note still begins without a click: its largest step in its
/// first block is at most one and a half times that of the same note with key sync on, and its
/// first sample is within the click bound.
///
/// Story `ST.TONE.09`, criterion 7. With key sync off a note no longer starts where every
/// prepared waveform is exactly zero, which is what makes a note begin without a step, so the
/// guarantee has to be checked rather than assumed.
///
/// Measured against the signal's own motion, this project's method for a click, for the reason
/// `moving_a_control_quickly_makes_no_click` gives: a bar not relative to how fast the waveform is
/// already moving fails high notes and passes low ones. The reference is the same note with key
/// sync on, which starts at phase zero; a cost of key sync off would show as a larger step at the
/// note's start.
///
/// Several start moments, because with key sync off each catches the operators at a different
/// phase, and one of those is the worst. A single delay could land somewhere favourable.
#[test]
fn a_note_without_osc_key_sync_still_begins_without_a_click() {
    let a_second = a_second();
    let restarting = largest_step(&note_played_after(&with_osc_key_sync(true), 0));
    let mut worst: f64 = 0.0;
    let mut worst_first: f64 = 0.0;
    for delay in [0u64, a_second / 8, a_second / 3, a_second / 2, a_second] {
        let block = note_played_after(&with_osc_key_sync(false), delay);
        worst = larger_or_nan(worst, largest_step(&block));
        // The step out of silence is its own case. Every sample before the note is exactly zero,
        // so the first sample is a step from zero whatever the waveform is doing, and no
        // comparison against the signal's own motion covers it.
        worst_first = larger_or_nan(worst_first, block[0].abs());
    }
    assert!(
        worst <= restarting * 1.5,
        "a note with oscillator key sync off stepped by {worst} at its start, against {restarting} \
         for the same note with it on; free-running operators must not cost the smooth start every \
         note already has"
    );
    assert!(
        worst_first <= tolerances::click_bound(),
        "a note with oscillator key sync off began on a sample of {worst_first}, a step out of \
         silence past the click bound of {}",
        tolerances::click_bound()
    );
    println!(
        "with oscillator key sync off, a note starts on {worst_first:.6} and steps by at most \
         {worst:.6}, against {restarting:.6} with it on"
    );
}

/// A patch with oscillator key sync off still glides without a click: the largest step stays under
/// twice that of the same passage with nothing moving the pitch.
///
/// `a_glide_makes_no_click` plays `Sound::one_operator`, which has oscillator key sync on, so the
/// term this exercises is exactly zero there.
///
/// With oscillator key sync off, each operator is advanced at the note-on by however far it would
/// have turned since the instrument began producing sound. That advance is a frequency times a
/// duration. If the frequency used were the glided one rather than the note's own, the advance
/// would change each block as the glide moved. The instrument has usually been running for a
/// second or more by then, so a change of a few hertz becomes a phase jump of several whole
/// cycles: a click at every block boundary for as long as the glide lasts, heard as crackling.
///
/// Measured as every other click in this project is: the largest sample-to-sample step, against
/// the same passage with nothing moving the pitch.
#[test]
fn a_sound_without_osc_key_sync_glides_without_a_click() {
    let (still, moved) = the_same_passage_without_osc_key_sync(Moving::TheGlide);
    println!(
        "with oscillator key sync off, the output steps by at most {still:.6} with nothing moving \
         the pitch, and {moved:.6} while a note glides"
    );
    assert!(
        moved < still * 2.0,
        "with oscillator key sync off, a glide stepped the output by {moved}, against {still} with \
         nothing moving the pitch; that is a click"
    );
}

/// The same for pitch bend: with oscillator key sync off, a pitch bend sweep steps the output by
/// under twice the same passage with nothing moving the pitch.
///
/// A separate test rather than a case of the one above, because the two reach the advance by
/// different routes, glide per note and pitch bend for the whole instrument, and a fix that mended
/// one and not the other must fail here rather than pass alongside it.
#[test]
fn a_sound_without_osc_key_sync_bends_without_a_click() {
    let (still, moved) = the_same_passage_without_osc_key_sync(Moving::TheWheel);
    println!(
        "with oscillator key sync off, the output steps by at most {still:.6} with nothing moving \
         the pitch, and {moved:.6} while the wheel is swept"
    );
    assert!(
        moved < still * 2.0,
        "with oscillator key sync off, the wheel stepped the output by {moved}, against {still} \
         with nothing moving the pitch; that is a click"
    );
}

/// Which of the two pitch movements of a sounding note is exercised: glide or pitch bend.
#[derive(Clone, Copy)]
enum Moving {
    TheGlide,
    TheWheel,
}

/// Plays one passage twice with oscillator key sync off, once with the pitch moving and once
/// without, and returns the largest step in each.
///
/// The note sounds for a while before anything moves it. The fault grows with how long the
/// instrument has been running, which is what the advance is multiplied by, so a passage that
/// moved the pitch at once would show almost nothing.
fn the_same_passage_without_osc_key_sync(what: Moving) -> (f64, f64) {
    let passage = |moving: bool| {
        let glide = match (what, moving) {
            (Moving::TheGlide, true) => Glide {
                mode: GlideMode::Always,
                time: GlideTime::new(0.2).expect("a real choice"),
                glissando: false,
            },
            _ => Glide::OFF,
        };
        let mut player = player_for(&Sound {
            glide,
            osc_key_sync: false,
            ..Sound::one_operator(plain_tone())
        });
        let mut all = Vec::new();
        let mut block = vec![0.0; BLOCK];
        for index in 0..140u64 {
            let at = index * BLOCK as u64;
            // The first note-on comes well after the stream opens, deliberately. The advance this
            // exercises is how long the instrument had been running when the note began, so a
            // note beginning at the stream's first sample is advanced by nothing and shows
            // nothing.
            if index == 20 {
                player.apply(note_on(48, 100), at);
            }
            // Sixty blocks in, so that the instrument has been running for most of a second and the
            // advance is large.
            if index == 60 {
                match what {
                    Moving::TheGlide => {
                        player.apply(note_off(48), at);
                        player.apply(note_on(60, 100), at);
                    }
                    Moving::TheWheel => {}
                }
            }
            // Pitch bend swept one message a block, faster than a hand moves it.
            if matches!(what, Moving::TheWheel) && moving && (60..90).contains(&index) {
                let part = position_to_f64(index - 60) / 30.0;
                let position = f64::from(BEND_CENTRE)
                    + (f64::from(BEND_LARGEST) - f64::from(BEND_CENTRE)) * part;
                player.apply(
                    Message::Bend {
                        position: bend_position(position.round()),
                    },
                    at,
                );
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        largest_step(&all)
    };
    (passage(false), passage(true))
}
