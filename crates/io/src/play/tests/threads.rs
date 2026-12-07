//! The render threads: held notes shared out across them and summed in order, every voice handed
//! back, and a change of oversampling setting reaching every note whichever thread renders it.

use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use phaisor_engine::graph::Operator;
use phaisor_engine::op::ModulationIndex;
use phaisor_engine::render::{Level, Quality};

use super::{
    BLOCK, UNTOUCHED_BY_THE_LIMITER, built_at, falling_to, larger_or_nan, largest_step, note_off,
    note_on, ordinary_tone, peak, play, player_at, shaped, tolerances,
};
use crate::events::Events;
use crate::notes::{Polyphony, Split};
use crate::play::threads_for;
use crate::sound::{Sound, Volume};

/// One core is always left free of rendering: a machine reporting a number of cores renders on one
/// fewer threads, the calling one included, never fewer than one and at most eight. And the player
/// built here renders across the threads the rule gives for the cores this machine reports.
///
/// The rule is checked at the counts that matter rather than only on the machine running the
/// tests: one and two cores, where the calling thread renders alone; four, where it renders beside
/// two render threads; eight, where one thread per core would take every core; and nine and
/// thirty-two, where the most applies.
#[test]
fn one_core_is_left_free_of_rendering() {
    let wanted = [(1, 1), (2, 1), (4, 3), (8, 7), (9, 8), (32, 8)];
    let given = wanted.map(|(cores, _)| (cores, threads_for(cores)));
    assert_eq!(
        given, wanted,
        "the threads rendering, the calling one included, for each number of cores reported: one \
         core must be left free, with at least one thread and at most eight"
    );

    let cores = thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get);
    let player = player_at(Quality::DEFAULT);
    assert_eq!(
        player.pool.threads(),
        threads_for(cores),
        "this machine reports {cores} cores, and the player renders across {} threads rather \
         than the {} the rule gives",
        player.pool.threads(),
        threads_for(cores)
    );
}

/// Rendering the voices across threads changes no sample: a twelve-note chord over eight blocks is
/// bit for bit the same on several threads as on one.
///
/// The voices of one block are rendered on several threads rather than one after another. Every
/// voice is independent of every other, so the arithmetic is unchanged; what must be preserved is
/// that each voice goes into its own buffer and the buffers are summed in voice order. Bit for bit,
/// not close: any difference would mean the order had moved.
///
/// It plays a chord large enough to be shared out, over several blocks, so that feedback loops and
/// envelopes are well past their starts.
#[test]
fn spreading_the_notes_changes_no_sample() {
    let chord: Vec<u8> = (48..48 + 12).collect();

    let render = |single: bool| -> Vec<f64> {
        let events = Events::new();
        let mut player = player_at(Quality::DEFAULT);
        if single {
            player.one_thread_for_checking();
        }
        for note in &chord {
            events.push(note_on(*note, 100));
        }
        let mut block = vec![0.0; BLOCK];
        let mut all = Vec::with_capacity(BLOCK * 8);
        for index in 0..8u64 {
            player.fill(&mut block, index * BLOCK as u64, &events);
            all.extend_from_slice(&block);
        }
        all
    };

    let spread = render(false);
    let alone = render(true);
    let loudest = peak(&alone);
    assert!(
        loudest > 0.01,
        "the chord produced nothing worth comparing: loudest sample {loudest}. A test that \
         compares silence against silence would pass whatever the threading did."
    );
    for (index, (a, b)) in spread.iter().zip(alone.iter()).enumerate() {
        assert_eq!(
            a.to_bits(),
            b.to_bits(),
            "sample {index} came out {a} with the notes spread across cores and {b} on one. The \
             two are the same arithmetic in a different order of work, so any difference at all \
             means a note's share moved."
        );
    }
}

/// With one or two render threads beside the calling one, a block whose voices outnumber what a
/// thread's return ring holds still finishes, and comes out bit for bit as rendered on one thread.
///
/// The calling thread hands out every voice of a block before it collects any, and renders a voice
/// itself whenever a thread's outgoing ring is full, so one thread can finish more voices in a
/// block than its return ring holds. A machine reporting three or four cores builds this pool; the
/// machine running the tests may build eight, so the pool is built here directly. 128 notes through
/// a change of patch in every block, which renders every note twice: 256 voices a block.
///
/// A block that never finishes is reported after a minute rather than hanging the test run.
#[test]
fn a_few_render_threads_hand_back_every_voice_of_a_full_keyboard() {
    fn render(across: Option<usize>) -> Vec<f64> {
        let mut first = Sound {
            polyphony: Polyphony::new(128).expect("128 is a choice"),
            ..Sound::one_operator(ordinary_tone())
        };
        first.operators[0].level = Level::nearest(0.5);
        let mut second = first;
        second.operators[0].level = Level::nearest(0.25);
        let mut player = built_at(Quality::DEFAULT, &first);
        match across {
            Some(across) => player.threads_for_checking(across),
            None => player.one_thread_for_checking(),
        }
        let events = Events::new();
        for note in 0..=127 {
            events.push(note_on(note, 100));
        }
        let mut block = vec![0.0; BLOCK];
        let mut all = Vec::with_capacity(BLOCK * 8);
        for index in 0..8u64 {
            let at = index * BLOCK as u64;
            if index > 0 {
                player.change_sound(if index % 2 == 0 { &first } else { &second }, at);
            }
            player.fill(&mut block, at, &events);
            all.extend_from_slice(&block);
        }
        assert_eq!(
            player.notes().held().count(),
            128,
            "every note must still be held, or fewer voices were rendered than this test is about"
        );
        all
    }

    let alone = render(None);
    let loudest = peak(&alone);
    assert!(
        loudest > 0.01,
        "the keyboard produced nothing worth comparing: loudest sample {loudest}"
    );
    for across in [2, 3] {
        let (finished, result) = mpsc::channel();
        thread::spawn(move || {
            let _ = finished.send(render(Some(across)));
        });
        let spread = result
            .recv_timeout(Duration::from_mins(1))
            .unwrap_or_else(|_| {
                panic!(
                    "with {across} threads in all, eight blocks of 128 notes did not finish within \
                     a minute: a voice handed to a render thread never came back, and the calling \
                     thread waits for it for ever"
                )
            });
        for (index, (a, b)) in spread.iter().zip(alone.iter()).enumerate() {
            assert_eq!(
                a.to_bits(),
                b.to_bits(),
                "with {across} threads in all, sample {index} came out {a} against {b} on one \
                 thread"
            );
        }
        println!("{across} threads in all: eight blocks of 256 voices, identical to one thread");
    }
}

/// The patch the bit-for-bit test of a change of oversampling setting plays: a carrier and a
/// modulator, bright enough at the upper notes that every pair of settings renders different
/// samples, with a release long enough that a released note is still sounding blocks later.
///
/// No feedback, deliberately. Without it a note's samples at a moment depend on nothing carried
/// over from the blocks before, so a player changed to a setting mid-note can be compared bit for
/// bit with one built at that setting.
fn bright_with_a_release(quality: Quality) -> Sound {
    let mut sound = Sound {
        quality,
        volume: Volume::UNITY,
        ..Sound::two_operators(
            shaped(0.9),
            shaped(0.9),
            1.5,
            ModulationIndex::new(1.0).expect("a real amount"),
        )
    };
    sound.operators[0].envelope = falling_to(0.0, 50);
    sound
}

/// The patch the click test of a change of oversampling setting plays: one plain carrier, with the
/// same release.
///
/// Plain, and played low, because the click measure compares the step at the change with the
/// largest step the sound takes anyway. A bright sound steps by much of its own level from one
/// sample to the next: on [`bright_with_a_release`], even a block of silence after the change
/// measured no more than 0.53 of its largest step.
fn plain_with_a_release(quality: Quality) -> Sound {
    let mut sound = Sound {
        quality,
        volume: Volume::UNITY,
        ..Sound::one_operator(ordinary_tone())
    };
    sound.operators[0].envelope = falling_to(0.0, 50);
    sound
}

/// The chord the bit-for-bit test holds through a change: high enough that the settings differ.
const BRIGHT_CHORD: [u8; 5] = [60, 67, 76, 84, 96];

/// The chord the click test holds through a change: E2, A2 and E3.
const LOW_CHORD: [u8; 3] = [40, 45, 52];

/// The block at whose start the setting changes.
const CHANGED_AT_BLOCK: usize = 3;

/// How many blocks a run through a change lasts.
const BLOCKS_THROUGH_A_CHANGE: usize = 6;

/// Which threads a player renders its held notes on.
#[derive(Debug, Clone, Copy)]
enum Threads {
    /// Every voice on the calling thread.
    One,
    /// This many threads in all, counting the calling one.
    Across(usize),
    /// The pool the player builds for the machine it runs on.
    AsBuilt,
}

/// A chord of `patch` played on a player built at `built` and changed to `changed` at the start of
/// block [`CHANGED_AT_BLOCK`], on the stated threads, with the note-off of `released` one block
/// before the change. Gives back every sample, the output limiter's delay in samples, and how many
/// notes were fading at the change.
fn through_a_change(
    patch: fn(Quality) -> Sound,
    chord: &[u8],
    built: Quality,
    changed: Quality,
    threads: Threads,
    released: Option<u8>,
) -> (Vec<f64>, usize, usize) {
    let mut player = built_at(built, &patch(built));
    match threads {
        Threads::One => player.one_thread_for_checking(),
        Threads::Across(across) => player.threads_for_checking(across),
        Threads::AsBuilt => {}
    }
    for note in chord.iter().copied() {
        player.apply(note_on(note, 100), 0);
    }
    let mut fading = 0;
    let all = play(&mut player, BLOCKS_THROUGH_A_CHANGE, |player, at| {
        if let Some(note) = released
            && at == ((CHANGED_AT_BLOCK - 1) * BLOCK) as u64
        {
            player.apply(note_off(note), at);
        }
        if at == (CHANGED_AT_BLOCK * BLOCK) as u64 {
            player.change_sound(&patch(changed), at);
            fading = player.notes().released().count();
        }
    });
    (all, player.limiter.delay_in_samples(), fading)
}

/// A change of oversampling setting reaches every note from the next block, whichever thread
/// renders it: a chord held through the change, one of its notes released the block before, comes
/// out bit for bit as the same chord on a player built at the new setting, from the first sample
/// rendered after the change. On one thread, on two and three, and on the pool the machine gets, at
/// every change from one setting to the next.
///
/// Criterion 5 of `ST.TONE.02` asks for the change while notes sound. Held notes are rendered on
/// the render threads and released ones on the calling thread, so the chord covers both. The
/// output limiter never acts here, so the comparison starts one limiter delay after the change and
/// holds bit for bit from there.
#[test]
fn a_change_of_oversampling_reaches_every_note_on_every_thread() {
    let released = Some(BRIGHT_CHORD[4]);
    let run = |built, changed, threads| {
        through_a_change(
            bright_with_a_release,
            &BRIGHT_CHORD,
            built,
            changed,
            threads,
            released,
        )
    };
    for (position, from) in Quality::ALL.iter().copied().enumerate() {
        let to = Quality::ALL[(position + 1) % Quality::ALL.len()];
        let (built_at_the_new, delay, _) = run(to, to, Threads::AsBuilt);
        let (left_alone, _, _) = run(from, from, Threads::AsBuilt);
        let start = CHANGED_AT_BLOCK * BLOCK + delay;
        let after = built_at_the_new.len() - start;
        let differing = left_alone[start..]
            .iter()
            .zip(&built_at_the_new[start..])
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count();
        assert!(
            differing > after / 2,
            "{} and {} differ in only {differing} of the {after} samples after the change, so \
             equality with the new setting would show nothing",
            from.name(),
            to.name()
        );
        for threads in [
            Threads::One,
            Threads::Across(2),
            Threads::Across(3),
            Threads::AsBuilt,
        ] {
            let (changed, _, fading) = run(from, to, threads);
            assert_eq!(
                fading, 1,
                "the released note must still be sounding at the change, or the calling thread's \
                 renderer is not part of this test"
            );
            for samples in [&changed, &built_at_the_new, &left_alone] {
                assert!(
                    peak(samples) < UNTOUCHED_BY_THE_LIMITER,
                    "the output limiter acted, so its gain could carry the old setting past the \
                     change and a bit-for-bit comparison would not be fair"
                );
            }
            let differs =
                |index: &usize| changed[*index].to_bits() != built_at_the_new[*index].to_bits();
            if let Some(first) = (start..changed.len()).find(differs) {
                panic!(
                    "changed from {} to {} on {threads:?}, {} of the {after} samples after the \
                     change differ from a player built at {}; the first is sample {first}, {} \
                     against {}",
                    from.name(),
                    to.name(),
                    (start..changed.len()).filter(differs).count(),
                    to.name(),
                    changed[first],
                    built_at_the_new[first]
                );
            }
        }
    }
}

/// Changing the oversampling setting while a chord sounds on the render threads makes no click: at
/// every change from one setting to the next, the step from the last sample before the change to
/// the first after it is within [`tolerances::STEP_AT_A_CHANGE_OF_OVERSAMPLING`] times the largest
/// step in the blocks either side; and the change is heard, so the test is not passed by a change
/// that never arrived.
///
/// Criterion 5 of `ST.TONE.02` through the whole instrument. `CMP.ENGINE.RENDER` guarantees it for
/// one voice on one renderer, by the same measure, in `changing_quality_mid_note_does_not_click`;
/// this holds it where the voices are rendered on two threads beside the calling one.
#[test]
fn changing_oversampling_while_notes_sound_does_not_click_on_the_render_threads() {
    let run = |built, changed| {
        through_a_change(
            plain_with_a_release,
            &LOW_CHORD,
            built,
            changed,
            Threads::Across(3),
            None,
        )
    };
    let mut worst: f64 = 0.0;
    for (position, from) in Quality::ALL.iter().copied().enumerate() {
        let to = Quality::ALL[(position + 1) % Quality::ALL.len()];
        let (changed, delay, _) = run(from, to);
        let (left_alone, _, _) = run(from, from);
        let join = CHANGED_AT_BLOCK * BLOCK + delay;
        let after = changed.len() - join;
        let heard = changed[join..]
            .iter()
            .zip(&left_alone[join..])
            .filter(|(a, b)| a.to_bits() != b.to_bits())
            .count();
        assert!(
            heard > after / 2,
            "changing from {} to {} altered only {heard} of the {after} samples after the change: \
             the change did not reach the notes, and a change that never arrives cannot click",
            from.name(),
            to.name()
        );
        let at_the_change = (changed[join] - changed[join - 1]).abs();
        let ordinary = larger_or_nan(
            largest_step(&changed[join - BLOCK..join]),
            largest_step(&changed[join..join + BLOCK]),
        );
        let ratio = at_the_change / ordinary;
        worst = worst.max(ratio);
        assert!(
            ratio <= tolerances::STEP_AT_A_CHANGE_OF_OVERSAMPLING,
            "changing from {} to {} while a chord sounds stepped by {ratio} times the largest \
             step either side of the change",
            from.name(),
            to.name()
        );
    }
    println!(
        "worst step at a change of oversampling setting on the render threads, as a ratio: {worst}"
    );
}

/// An operator level that is not a number plays as silence on that operator rather than stopping
/// the instrument: bit for bit the patch with that level at 0, whether the patch reaches the player
/// directly or through the handover the running instrument uses, on one thread or several.
///
/// A level arrives as a plain number from a patch file and becomes a `Level` at that boundary,
/// through `Level::nearest`, which takes not-a-number as silence; nothing after it can carry one.
/// Two carriers, so that the output is not silence either way and a comparison means something.
#[test]
fn a_level_that_is_not_a_number_plays_as_silence_rather_than_stopping_the_instrument() {
    use crate::run::handover::carried;

    fn two_carriers(second: Level) -> Sound {
        let mut sound = Sound::one_operator(ordinary_tone());
        let operator = Operator::new(2).expect("operator two exists");
        sound.algorithm = sound.algorithm.set_carrier(operator, true);
        sound.operators[0].level = Level::nearest(0.5);
        sound.operators[1] = sound.operators[0];
        sound.operators[1].level = second;
        sound
    }

    /// Four blocks of a three-note chord, on a thread of its own, so that a panic or a wait that
    /// never ends is reported rather than taking the test run with it.
    fn played(sound: &Sound, one_thread: bool) -> Result<Vec<f64>, String> {
        let sound = *sound;
        let (finished, result) = mpsc::channel();
        thread::spawn(move || {
            let mut player = built_at(Quality::DEFAULT, &sound);
            if one_thread {
                player.one_thread_for_checking();
            }
            let events = Events::new();
            for note in [48, 60, 67] {
                events.push(note_on(note, 100));
            }
            let mut block = vec![0.0; BLOCK];
            let mut all = Vec::with_capacity(BLOCK * 4);
            for index in 0..4u64 {
                player.fill(&mut block, index * BLOCK as u64, &events);
                all.extend_from_slice(&block);
            }
            let _ = finished.send(all);
        });
        result
            .recv_timeout(Duration::from_mins(1))
            .map_err(|why| match why {
                RecvTimeoutError::Disconnected => "panicked".to_owned(),
                RecvTimeoutError::Timeout => "did not finish within a minute".to_owned(),
            })
    }

    let not_a_number = two_carriers(Level::nearest(f64::NAN));
    let carried = carried(&not_a_number, &not_a_number)[Split::Lower];
    for one_thread in [true, false] {
        let silent = played(&two_carriers(Level::SILENT), one_thread)
            .expect("the patch with a level of 0 plays");
        let loudest = peak(&silent);
        assert!(
            loudest > 0.01,
            "the other carrier must sound: loudest {loudest}"
        );
        for (route, sound) in [
            ("directly", not_a_number),
            ("through the handover", carried),
        ] {
            let played = played(&sound, one_thread).unwrap_or_else(|why| {
                panic!(
                    "a patch with a level that is not a number, given to the player {route} on \
                     {}, {why}",
                    if one_thread { "one thread" } else { "several" }
                )
            });
            for (index, (a, b)) in played.iter().zip(silent.iter()).enumerate() {
                assert_eq!(
                    a.to_bits(),
                    b.to_bits(),
                    "given {route}, sample {index} came out {a} against {b} with the level at 0"
                );
            }
        }
    }
}
