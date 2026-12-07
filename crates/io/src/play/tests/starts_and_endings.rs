//! How a note starts and ends: at phase zero, and without a step, whether it is released,
//! stolen, joined by another or crossing a block boundary.

use phaisor_engine::op::Rate;
use phaisor_engine::render::{Quality, SampleRate};
use phaisor_engine::wave::Unit;

use super::{
    BLOCK, RATE, built_at, controls, fade_samples, larger_or_nan, largest_step, note_off, note_on,
    ordinary_tone, peak, play, play_in_time, player_at, player_at_volume, tolerances, whole,
};
use crate::convert::count_to_f64;
use crate::notes::{Message, Polyphony};
use crate::play::{FADE_MILLISECONDS, Player, Settings};
use crate::sound::{Sound, Volume};

/// The notes the tests sweep.
///
/// Four rather than all 88, because the wide sweep is
/// [`the_wide_sweep_behind_the_tolerance_table`], and this keeps the whole suite inside its
/// 90-second budget. Note 29 is here because the wide sweep found it to be the worst case; a test
/// that sampled only round numbers would miss it. The other three are the bottom, middle and top
/// of a piano keyboard.
///
/// Seven notes cost about 25 seconds more and found nothing the four do not.
const NOTES: [u8; 4] = [29, 36, 72, 108];

/// As [`player_at_volume`] at unity, with room for one note, so that a second key steals it.
fn one_note_at_a_time(quality: Quality) -> Player {
    built_at(
        quality,
        &Sound {
            volume: Volume::UNITY,
            polyphony: Polyphony::new(1).expect("one is a choice"),
            ..Sound::one_operator(ordinary_tone())
        },
    )
}

/// How much the steps in `region` exceed the signal's own sample-to-sample change, in units of
/// the fade's slope. See [`tolerances::EXCESS_AT_A_NOTE_END`] for why it is measured this way.
///
/// `steady` is the signal's largest step per sample when nothing is starting or stopping.
///
/// Zero for silence, and not-a-number for a signal gone to not-a-number, wholly or within
/// `region`, so that it fails the bound. `peak` passes over a not-a-number, so a signal gone wholly
/// to it has the peak of silence; the step, not the peak, tells the two apart.
fn excess_over_the_sounds_own_motion(
    all: &[f64],
    region: std::ops::Range<usize>,
    steady: f64,
) -> f64 {
    let ramp_slope = peak(all) / count_to_f64(fade_samples());
    larger_or_nan(largest_step(&all[region]) - steady, 0.0) / ramp_slope.max(f64::MIN_POSITIVE)
}

/// The signal's largest step per sample in the middle of a block, away from anything starting or
/// stopping.
fn steady_motion(all: &[f64], block: usize) -> f64 {
    largest_step(&all[block * BLOCK + 64..(block + 1) * BLOCK - 64])
}

/// How many samples a note of the ordinary patch takes to fall silent after its note-off, at the
/// sample rate these tests use.
///
/// Asked of the engine rather than written here: how long a note sounds after its note-off is set
/// by its envelope, not by a fixed fade.
fn ending_samples() -> usize {
    let sound = Sound::one_operator(ordinary_tone());
    let tail = phaisor_engine::op::longest_tail(&sound.operators[0].envelope)
        .max(FADE_MILLISECONDS / 1000.0);
    whole((tail * RATE).ceil())
}

/// A note-on at block 0 and, at `then`, the second message `second`: the run most tests here play.
fn played_then(
    note: u8,
    velocity: u8,
    then: usize,
    second: Message,
) -> impl FnMut(&mut Player, u64) {
    move |player, at| {
        if at == 0 {
            player.apply(note_on(note, velocity), at);
        } else if at == then as u64 {
            player.apply(second, at);
        }
    }
}

/// A note starts at phase zero, where the waveform is zero.
///
/// This is what makes a note begin without a step. Starting is safe by construction; stopping is
/// not, which `a_note_ending_has_no_step` covers.
#[test]
fn a_note_starts_at_the_beginning_of_the_cycle() {
    for quality in Quality::ALL {
        for note in NOTES {
            // At unity volume, for the reason given on `many_notes_together_stay_in_range`: this
            // measures the signal path's own headroom rule, not the master volume.
            let mut player = player_at_volume(quality, Volume::UNITY);
            let mut block = vec![0.0; BLOCK];

            // Silence before the note.
            player.fill_without_reading_messages(&mut block, 0);
            assert!(
                block.iter().all(|s| *s == 0.0),
                "{} sounded before any note was pressed",
                quality.name()
            );

            // The note begins exactly at the start of the second block.
            player.apply(note_on(note, 127), BLOCK as u64);
            player.fill_without_reading_messages(&mut block, BLOCK as u64);
            let loudest = peak(&block);

            assert!(
                loudest > 1e-6,
                "{} at note {note}: it never sounded",
                quality.name()
            );

            // The note's first sample leaves the output peak limiter's delay line this far into
            // the block; everything before it is the silence before the note.
            let delay = player.limiter.delay_in_samples();
            assert!(
                block[..delay].iter().all(|s| *s == 0.0),
                "{} at note {note}: something sounded before the note",
                quality.name()
            );
            let first = block[delay];

            // At the raw setting this is exact, and it shows the start directly. Nothing is
            // filtered there, so the first sample is the waveform read at the note's start phase,
            // and it is zero exactly when that phase is zero.
            if quality == Quality::Raw {
                assert!(
                    first == 0.0,
                    "{} at note {note}: the first sample was {first} rather than exactly zero, so \
                     the note did not start at the beginning of the cycle",
                    quality.name(),
                );
            }

            // At the oversampled settings the decimation filter reads a window either side of each
            // output sample, so the first sample carries a little of the note's start. It is
            // small, and the rise it begins is smooth.
            assert!(
                first.abs() / loudest <= tolerances::FIRST_SAMPLE_OF_A_NOTE,
                "{} at note {note}: the note's first sample was {:.5} of the peak, over the \
                 bound of {}",
                quality.name(),
                first.abs() / loudest,
                tolerances::FIRST_SAMPLE_OF_A_NOTE
            );
        }
    }
}

/// A note stolen for another ends with no step beyond what a fade adds: with room for one note, a
/// second key played while the first sounds stops the first through the same fade as a note-off,
/// at the four test notes and every oversampling setting, within the tolerance table's bound on
/// what an ending may add.
///
/// `CMP.IO`'s constraint on note endings covers voice stealing; `a_note_ending_has_no_step` plays
/// only releases, and `running_out_of_room_stops_a_note_cleanly` checks the note keeper's fade
/// rather than the samples.
#[test]
fn a_stolen_note_ends_without_a_step() {
    let fade = fade_samples();
    let taken_at = 3 * BLOCK;
    for quality in Quality::ALL {
        for note in NOTES {
            let mut player = one_note_at_a_time(quality);
            let second = if note > 100 { note - 7 } else { note + 7 };
            let taken = play_in_time(
                &mut player,
                8,
                played_then(note, 110, taken_at, note_on(second, 110)),
            );
            assert_eq!(
                player.notes().held().count(),
                1,
                "{} at note {note}: the first note was not stolen",
                quality.name()
            );
            let steady = steady_motion(&taken, 1) + steady_motion(&taken, 5);
            let region = (taken_at - 8)..(taken_at + fade + 64);
            let excess = excess_over_the_sounds_own_motion(&taken, region, steady);
            assert!(
                excess <= tolerances::EXCESS_AT_A_NOTE_END,
                "{} at note {note}: stealing it for {second} stepped by {excess:.4} fade slopes, \
                 over the bound of {}",
                quality.name(),
                tolerances::EXCESS_AT_A_NOTE_END
            );
        }
    }
}

/// A released note ends with no step beyond the click bound, over and above the signal's own
/// sample-to-sample change, and is exactly zero once its envelope's release has run out.
///
/// This is the step `CMP.IO`'s constraint on note endings forbids: without the fade the output
/// would step from the waveform's value at the note-off straight to silence.
#[test]
fn a_note_ending_has_no_step() {
    for quality in Quality::ALL {
        for note in NOTES {
            // At unity volume, for the reason given on `many_notes_together_stay_in_range`: this
            // measures the signal path's own headroom rule, not the master volume.
            let mut player = player_at_volume(quality, Volume::UNITY);
            let release_at = 3 * BLOCK;
            let samples = play_in_time(
                &mut player,
                8,
                played_then(note, 127, release_at, note_off(note)),
            );

            // Asserted against the click bound rather than against the fade's slope. The release
            // is exponential, which covers most of its distance early and so steps harder than a
            // straight ramp of the same length, so "no worse than the ramp" is no proxy for "no
            // step".
            let region = (release_at - 8)..(release_at + ending_samples() + 64);
            let step = larger_or_nan(
                largest_step(&samples[region]) - steady_motion(&samples, 1),
                0.0,
            );
            let excess = step / peak(&samples);
            assert!(
                excess <= tolerances::click_bound(),
                "{} at note {note}: ending the note stepped by {excess:.5} of the tone's level, \
                 over the click bound of {}",
                quality.name(),
                tolerances::click_bound()
            );

            // And the note is exactly zero once its envelope's release has run out.
            let after = &samples[(release_at + ending_samples() + 2).min(samples.len())..];
            assert!(
                after.iter().all(|s| *s == 0.0),
                "{} at note {note}: the note was still sounding a block after it was released",
                quality.name()
            );
        }
    }
}

/// A released note stops dead only at or below the ending bound: the last nonzero sample the
/// player renders for it is at most [`tolerances::ENDING_BOUND`] of the note's peak, a bound set
/// by ear.
///
/// The player stops rendering a released note once its release length has elapsed, with no ramp
/// of its own. What makes that stop inaudible is the engine's guarantee that the envelope has
/// already reached exactly zero, plus one further sample of margin. This holds that arrangement
/// to the bound through the real block path: if the sample count between the note-off and the
/// stop is broken, by dropping the extra sample or converting units wrongly, the stop lands while
/// the envelope is still audible and this fails.
///
/// Swept across pitches and two release rates, the fastest, which the 3 ms floor governs, and an
/// ordinary one, because a single case could land its stop on a quiet part of the waveform's
/// cycle and pass by chance.
#[test]
fn a_note_stops_only_at_or_below_the_ending_bound() {
    let mut worst = 0.0_f64;
    // The DX7's fastest release rate, where the engine's floors apply hardest, and an ordinary
    // one.
    for release_speed in [99u8, 90] {
        for note in NOTES {
            let mut sound = Sound::one_operator(ordinary_tone());
            sound.operators[0].envelope.rates[3] =
                Rate::new(release_speed).expect("a setting at or below 99 is real");
            let mut player = built_at(Quality::DEFAULT, &sound);

            let samples = play(
                &mut player,
                16,
                played_then(note, 127, 3 * BLOCK, note_off(note)),
            );

            let last = samples
                .iter()
                .rposition(|s| *s != 0.0)
                .expect("the note never sounded");
            assert!(
                last < samples.len() - 1,
                "note {note} with a release of {release_speed}s never finished within the \
                 run, so there is no cutoff to judge"
            );
            let loudest = peak(&samples);
            let at_the_cut = samples[last].abs() / loudest;
            worst = worst.max(at_the_cut);
            assert!(
                at_the_cut <= tolerances::ENDING_BOUND,
                "note {note} with a release rate of {release_speed} was stopped dead at \
                 {at_the_cut:.5} of its own full level, above the ending bound of {}",
                tolerances::ENDING_BOUND
            );
        }
    }
    println!("the last sample of a released note is at most {worst:.2e} of its peak");
}

/// A patch change is crossfaded in steps within the click bound, [`tolerances::click_bound()`].
///
/// Every patch change, and the guard under every note's last few milliseconds, is spread over
/// the guard ramp, whose length comes from [`FADE_MILLISECONDS`]. The crossfade is linear, so the
/// most it can move any sample of a full-level signal from one sample to the next is one part in
/// the ramp's length. This pins that arithmetic to the bound: at 3 ms and 48 kHz the step is
/// about 0.007 of full per sample, inside the bound, and a ramp shorter than about 1.35 ms would
/// fail here. The steps of actual changes are measured against the signal's own by
/// `moving_a_control_quickly_makes_no_click`; this test holds the ramp's slope itself to the
/// click bound.
#[test]
fn the_easing_ramp_steps_within_the_click_bound() {
    let player = player_at(Quality::DEFAULT);
    let ramp_length = player.notes().guard_length();
    let largest_step_per_sample = 1.0 / f64::from(ramp_length);
    assert!(
        largest_step_per_sample <= tolerances::click_bound(),
        "the easing ramp crosses full level in {ramp_length} samples, a step of \
         {largest_step_per_sample:.5} of full per sample, above the click bound of {}",
        tolerances::click_bound()
    );
}

/// Without the fade, a note's ending would step by more than half its peak, so the note-ending
/// tests can fail.
///
/// A test of an ending's step would also pass on a note that never ended. This shows the step
/// an ending would make without the fade, from the waveform's value at the note-off straight to
/// zero, and asserts that it exceeds 0.5 of the peak.
#[test]
fn without_the_ramp_a_note_ending_would_step_by_nearly_its_whole_loudness() {
    let mut worst = 0.0f64;
    for note in NOTES {
        // The same note, never released, so the sample where the note-off would fall is the
        // value the output would have stepped from.
        let mut player = player_at(Quality::DEFAULT);
        player.apply(note_on(note, 127), 0);
        let samples = play(&mut player, 8, |_, _| {});
        worst = worst.max(samples[3 * BLOCK].abs() / peak(&samples));
    }
    println!("without the ramp, a release would jump by up to {worst:.4} of the peak");
    assert!(
        worst > 0.5,
        "the unramped jump was only {worst:.4} of the peak, so the test above is not proving \
         what it claims to prove"
    );
}

/// A second note played while the first sounds adds no step beyond the two notes' own motion,
/// in units of the fade's slope.
///
/// A player does this constantly: a new key before the old one is released. At the opening
/// polyphony of 16 the first note is not stopped; voice stealing is asserted by
/// `running_out_of_room_stops_a_note_cleanly` in the note keeper's tests.
#[test]
fn one_note_taking_over_another_has_no_step() {
    for quality in Quality::ALL {
        for note in NOTES {
            let taken_over_at = 3 * BLOCK;
            // At unity volume, for the reason given on `many_notes_together_stay_in_range`: this
            // measures the signal path's own headroom rule, not the master volume.
            let mut player = player_at_volume(quality, Volume::UNITY);
            let second = note_on(note.saturating_add(7).min(127), 110);
            let samples = play(
                &mut player,
                8,
                played_then(note, 110, taken_over_at, second),
            );

            // Both notes sound during the overlap, so the output legitimately moves by both their
            // motions, and the reference is their sum. That is not fitted: for notes A and B, the
            // sample-to-sample change of `gain * A + B` is at most A's own change plus B's own
            // change plus the ramp's slope, and that third term is the bound. Taking the larger
            // of the two motions instead reports an excess of forty times the bound at high
            // notes, only because the second note exists.
            let region = (taken_over_at - 8)..(taken_over_at + fade_samples() + 64);
            let steady = steady_motion(&samples, 1) + steady_motion(&samples, 5);
            let excess = excess_over_the_sounds_own_motion(&samples, region, steady);
            assert!(
                excess <= tolerances::EXCESS_AT_A_NOTE_END,
                "{} at note {note}: taking the note over added {excess:.4} of the ramp's own \
                 slope to what the sound was already doing",
                quality.name()
            );
        }
    }
}

/// Consecutive blocks join exactly: four blocks rendered one at a time are bit for bit the same
/// as the same span rendered in half-blocks.
///
/// Bit for bit, because the specification says "identical"; a tolerance here would hide the fault
/// this checks for.
#[test]
fn consecutive_blocks_join_without_a_seam() {
    for quality in Quality::ALL {
        // Four blocks, one at a time.
        let mut in_pieces = player_at(quality);
        in_pieces.apply(note_on(64, 100), 0);
        let piecewise = play(&mut in_pieces, 4, |_, _| {});

        // The same four, rendered as separate calls at a different block length, as an audio
        // device does when it changes the block size it requests.
        let mut in_halves = player_at(quality);
        in_halves.apply(note_on(64, 100), 0);
        let mut joined = Vec::with_capacity(4 * BLOCK);
        let mut half = vec![0.0; BLOCK / 2];
        for index in 0..8u64 {
            in_halves.fill_without_reading_messages(&mut half, index * (BLOCK as u64 / 2));
            joined.extend_from_slice(&half);
        }

        assert_eq!(piecewise.len(), joined.len());
        for (index, (one, other)) in piecewise.iter().zip(joined.iter()).enumerate() {
            assert_eq!(
                one.to_bits(),
                other.to_bits(),
                "{}: sample {index} differs between one block length and another — {one} \
                 against {other}",
                quality.name()
            );
        }
    }
}

/// A released note's fade lasts the same time, to within 0.05 ms, at every sample rate from
/// 44.1 kHz to 192 kHz.
///
/// The expected length is asked of the engine, the envelope's longest release tail floored at
/// [`FADE_MILLISECONDS`], rather than written here, so the two cannot drift. What this asserts is
/// that the fade is a duration, not a sample count.
#[test]
fn the_ramp_is_the_same_length_in_time_at_any_rate() {
    for rate in [44_100.0, 48_000.0, 96_000.0, 192_000.0] {
        let settings = Settings {
            quality: Quality::DEFAULT,
            rate: SampleRate::new(rate).expect("a real rate"),
            largest_block: BLOCK,
        };
        let controls = controls(0.5, [0.5; 3]);
        let mut player = Player::new(settings, &Sound::one_operator(controls));
        player.apply(note_on(60, 100), 0);
        player.apply(note_off(60), 1_000);
        let fade = player.notes().released().next().expect("it is fading");
        let milliseconds = f64::from(fade.over) / rate * 1000.0;
        let expected =
            phaisor_engine::op::longest_tail(&Sound::one_operator(controls).operators[0].envelope)
                .max(FADE_MILLISECONDS / 1000.0)
                * 1000.0;
        println!("at {rate} samples per second the fade was {milliseconds:.3} ms");
        assert!(
            (milliseconds - expected).abs() < 0.05,
            "at {rate} samples per second the fade was {milliseconds:.3} ms, where the engine's \
             own answer is {expected:.3} ms"
        );
    }
}

/// Where the wide sweep sends its second message: the note-off, or the note that steals it.
const SWEPT_AT: usize = 3 * BLOCK;

/// The samples the wide sweep judges an ending over: from just before [`SWEPT_AT`] to past the
/// guard ramp.
fn swept_region() -> std::ops::Range<usize> {
    (SWEPT_AT - 8)..(SWEPT_AT + fade_samples() + 64)
}

/// A note released at [`SWEPT_AT`], at unity volume: the step its ending adds beyond its own
/// motion, as a share of its peak, and its first sample as a share of its peak.
///
/// At unity volume, for the reason given on `many_notes_together_stay_in_range`: this measures
/// the signal path's own headroom rule, not the master volume.
///
/// A release is the envelope's own fall, floored by the guard ramp, and an exponential fall steps
/// harder at its start than a straight ramp of the same length, so it is held to the click bound
/// as `a_note_ending_has_no_step` holds it, not to the ramp's slope.
fn released_at_unity(quality: Quality, note: u8) -> (f64, f64) {
    let mut player = player_at_volume(quality, Volume::UNITY);
    let off = note_off(note);
    let released = play_in_time(&mut player, 8, played_then(note, 127, SWEPT_AT, off));
    let loudest = peak(&released).max(f64::MIN_POSITIVE);
    let excess = larger_or_nan(
        largest_step(&released[swept_region()]) - steady_motion(&released, 1),
        0.0,
    ) / loudest;
    if quality == Quality::Raw {
        assert!(
            released[0] == 0.0,
            "{} note {note}: a note did not start at the beginning of its cycle",
            quality.name()
        );
    }
    (excess, released[0].abs() / loudest)
}

/// What a note held at unity volume would step by at [`SWEPT_AT`] if it stopped there with no
/// fade, as a share of its peak: the sample where the note-off would fall.
fn unramped_jump(quality: Quality, note: u8) -> f64 {
    let mut player = player_at_volume(quality, Volume::UNITY);
    player.apply(note_on(note, 127), 0);
    let held = play_in_time(&mut player, 8, |_, _| {});
    held[SWEPT_AT].abs() / peak(&held).max(f64::MIN_POSITIVE)
}

/// What a note adds, in fade slopes, when a note seven semitones up is played at [`SWEPT_AT`] with
/// room for one note only, so that the first is stolen rather than joined.
fn stolen_excess(quality: Quality, note: u8) -> f64 {
    let mut player = one_note_at_a_time(quality);
    let taken = play_in_time(
        &mut player,
        8,
        played_then(note, 110, SWEPT_AT, note_on(note + 7, 110)),
    );
    let steady = steady_motion(&taken, 1) + steady_motion(&taken, 5);
    excess_over_the_sounds_own_motion(&taken, swept_region(), steady)
}

/// The wide sweep the tolerance table's figures came from.
///
/// It covers all 88 notes of a piano keyboard at each of the five oversampling settings,
/// released, held and stolen by a second note with room for one. The tests above sample four
/// notes from it. It takes about two seconds, so it runs with the rest of the suite.
///
/// It prints its figures and asserts the tolerance table's bounds across the whole range, so it is
/// a check and not only a report. Each of the three figures held to those bounds is kept as the
/// worst where it is not a number, so that a render gone to not-a-number fails its bound.
#[test]
fn the_wide_sweep_behind_the_tolerance_table() {
    let mut worst_release = (0.0_f64, String::new());
    let mut worst_take_over = (0.0_f64, String::new());
    let mut worst_first = 0.0_f64;
    let mut worst_unramped = 0.0_f64;

    for quality in Quality::ALL {
        for note in 21u8..=108 {
            let (excess, first) = released_at_unity(quality, note);
            if excess.is_nan() || excess > worst_release.0 {
                worst_release = (excess, format!("{} note {note}", quality.name()));
            }
            worst_first = larger_or_nan(worst_first, first);
            worst_unramped = worst_unramped.max(unramped_jump(quality, note));
            if note <= 101 {
                let excess = stolen_excess(quality, note);
                if excess.is_nan() || excess > worst_take_over.0 {
                    let place = format!("{} notes {note} to {}", quality.name(), note + 7);
                    worst_take_over = (excess, place);
                }
            }
        }
    }

    println!(
        "ramp: {FADE_MILLISECONDS} ms = {} samples at {RATE} samples per second",
        fade_samples()
    );
    let (release, at) = &worst_release;
    println!("worst step a release adds, of the peak:  {release:.4} at {at}");
    let (take_over, at) = &worst_take_over;
    println!("worst excess when a note is stolen:     {take_over:.4} at {at}");
    println!("a note's loudest first sample:          {worst_first:.6} of the peak");
    println!("without the ramp, a release would jump: {worst_unramped:.4} of the peak");

    assert!(*release <= tolerances::click_bound());
    assert!(*take_over <= tolerances::EXCESS_AT_A_NOTE_END);
    assert!(worst_first <= tolerances::FIRST_SAMPLE_OF_A_NOTE);
    assert!(
        worst_unramped > 0.5,
        "without the ramp the jump was only {worst_unramped:.4} of the peak, so the bounds \
         above are not proving what they claim to prove"
    );
}

/// The DX7 release rate whose fall from full level to silence lasts nearest `wanted` seconds:
/// an envelope is set by rates, not times.
fn release_rate_lasting(wanted: f64) -> Rate {
    let level = |value: f64| Unit::new(value).expect("a real level");
    let lasting = |rate: &Rate| {
        (phaisor_engine::op::seconds_between(level(1.0), level(0.0), *rate) - wanted).abs()
    };
    (0..=99u8)
        .map(|setting| Rate::new(setting).expect("a real setting"))
        .min_by(|one, other| lasting(one).total_cmp(&lasting(other)))
        .expect("a hundred settings to choose from")
}

/// A note released with a long envelope release sounds for that release and then stops.
///
/// Both halves are asserted: a release of about a quarter of a second is heard well past the
/// guard ramp and falls, and the note is exactly zero once the release has run out rather than
/// running on.
#[test]
fn a_long_release_is_heard_and_then_stops() {
    let mut sound = Sound::one_operator(ordinary_tone());
    let setting = release_rate_lasting(0.25);
    for operator in &mut sound.operators {
        operator.envelope.rates[3] = setting;
    }
    // What the engine will play, from which the moments below are computed.
    let release_seconds = phaisor_engine::op::seconds_between(
        sound.operators[0].envelope.levels[2],
        sound.operators[0].envelope.levels[3],
        setting,
    );

    let mut player = built_at(Quality::DEFAULT, &sound);
    let release_at = BLOCK;
    let off = note_off(69);
    let samples = play_in_time(&mut player, 32, played_then(69, 127, release_at, off));

    // Well past where the 3 ms guard ramp ends, and still sounding.
    let old_ramp_ends = release_at + fade_samples() + 8;
    let loudest_after_the_old_ramp = peak(&samples[old_ramp_ends..(old_ramp_ends + BLOCK)]);
    assert!(
        loudest_after_the_old_ramp > 0.01,
        "the note was already silent {} samples after release, so the envelope's release of \
         {release_seconds} seconds was not heard: the loudest sample there was \
         {loudest_after_the_old_ramp}",
        old_ramp_ends - release_at
    );

    // Two thirds of the way through the release the note is quieter than at its start, because
    // the release falls rather than holding.
    let two_thirds = release_at + whole(release_seconds * RATE * 2.0 / 3.0);
    let later = peak(&samples[two_thirds..(two_thirds + 256)]);
    assert!(
        later < loudest_after_the_old_ramp,
        "the note was no quieter two thirds of the way through its release ({later}) than at the \
         start of it ({loudest_after_the_old_ramp}), so nothing is falling away"
    );

    // And it is exactly zero once the release has run out.
    let ended = release_at + whole((release_seconds * RATE).ceil()) + 2;
    assert!(
        samples[ended..].iter().all(|sample| *sample == 0.0),
        "the note was still sounding after its release had run out"
    );
}
