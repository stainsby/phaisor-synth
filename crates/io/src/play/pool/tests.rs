//! Tests for the render thread pool, driven directly with the number of threads stated, so that a
//! machine with many cores still tests the pool of two threads a machine with three cores builds.

use std::time::{Duration, Instant};

use phaisor_engine::lfo::LfoClock;
use phaisor_engine::op::{Frequency, Moment, Velocity};
use phaisor_engine::render::{PitchGlide, Quality, SampleRate};

use super::{Block, Pool, RING, Task};
use crate::notes::{BySplit, Split};
use crate::perform::Wheels;
use crate::play::memories::Memories;
use crate::play::voice::{Acting, Carry};
use crate::play::{PreparedSound, Share};
use crate::sound::{Sound, controls};

const BLOCK: usize = 512;

/// One voice of a one-operator patch, at the start of its note, in the slot given.
fn task(block: &Block, place: usize) -> Task {
    let share = Share {
        place,
        split: Split::Lower,
        pan: 0.0,
        from: Moment::ZERO,
        pitch: Frequency::A4,
        velocity: Velocity::new(100).expect("a real velocity"),
        ran_on_for: 0.0,
        lfo_clock: LfoClock::AT_THE_BEGINNING,
        acting: Acting {
            applied: block.settled[Split::Lower]
                .performance
                .applied(Wheels::AT_REST),
            carry: Carry::default(),
            glide: PitchGlide::STILL,
        },
        leaving: None,
    };
    let mut store = Memories::new(1, BLOCK);
    let slot = store.at_mut(0).expect("a store of one has slot 0");
    Task::new(&share, None, slot, BLOCK)
}

/// A one-operator patch at half level, for a block every voice in these tests belongs to.
fn a_block() -> Block {
    let mut sound = Sound::one_operator(controls(0.35, [0.8, 0.4, 0.6]));
    sound.operators[0].level = phaisor_engine::render::Level::nearest(0.5);
    Block::new(
        &BySplit::both(PreparedSound::of(&sound)),
        &BySplit::both(None),
        SampleRate::new(48_000.0).expect("a real rate"),
        Quality::DEFAULT,
    )
}

/// Collects one voice from the pool, waiting up to ten seconds for it.
fn collect_one(pool: &mut Pool) -> Option<super::Done> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(done) = pool.collect() {
            return Some(done);
        }
        std::thread::yield_now();
    }
    None
}

/// A voice whose rendering panics on a render thread comes back silent, and the thread goes on
/// rendering the voices after it.
///
/// The calling thread waits for every voice it handed out before the block can go to the device.
/// A render thread that unwound and never handed its voice back would leave that wait spinning for
/// ever, and the instrument silent until it was restarted.
#[test]
fn a_voice_that_fails_on_a_render_thread_comes_back_silent_and_the_thread_goes_on() {
    let block = a_block();
    // One render thread beside the calling one, so that both voices go to the same thread.
    let mut pool = Pool::new(2, Quality::DEFAULT, BLOCK, None);
    pool.open(&block);

    let mut failing = task(&block, 0);
    failing.fails = true;
    failing.buffer.fill(1.0);
    assert!(
        pool.give(failing).is_none(),
        "an idle render thread takes a voice"
    );
    let done = collect_one(&mut pool).expect(
        "the failing voice must come back; without it the player would wait for it for ever",
    );
    assert_eq!(done.place, 0);
    assert!(
        done.buffer.iter().all(|sample| *sample == 0.0),
        "a voice that failed must come back silent, not with whatever its buffer held"
    );

    assert!(pool.give(task(&block, 1)).is_none());
    let done = collect_one(&mut pool).expect("the render thread must go on after a failure");
    assert_eq!(done.place, 1);
    assert!(
        done.buffer.iter().any(|sample| *sample != 0.0),
        "the voice after the failure must be rendered"
    );
}

/// A render thread given more of a block's voices than its return ring holds hands every one of
/// them back.
///
/// The calling thread hands out every voice of a block before it collects any. Here it is slow to
/// do so, as an audio thread descheduled while handing out would be: where the pool refuses a voice
/// it waits 5 ms and tries again, and only where it is refused again renders the voice itself, as
/// the player does. The one render thread then works through more voices than its
/// return ring holds before anything is collected. Every voice given must come back, or the
/// player's wait for it never ends.
#[test]
fn a_thread_given_more_voices_than_it_can_return_at_once_hands_every_one_back() {
    let block = a_block();
    // One render thread beside the calling one: the pool a three-core machine builds.
    let mut pool = Pool::new(2, Quality::DEFAULT, BLOCK, None);
    pool.open(&block);

    let voices = 3 * RING;
    let (mut given, mut here) = (0usize, 0usize);
    for place in 0..voices {
        let mut waiting = task(&block, place);
        let mut waited = false;
        loop {
            match pool.give(waiting) {
                None => {
                    given += 1;
                    break;
                }
                Some(back) if !waited => {
                    waiting = back;
                    waited = true;
                    std::thread::sleep(Duration::from_millis(5));
                }
                Some(back) => {
                    let done = pool
                        .hand_over(back, true)
                        .expect("a voice rendered here comes back at once");
                    assert_eq!(done.place, place);
                    here += 1;
                    break;
                }
            }
        }
    }

    let deadline = Instant::now() + Duration::from_secs(10);
    let mut back = 0usize;
    while back < given && Instant::now() < deadline {
        match pool.collect() {
            Some(done) => {
                assert!(
                    done.buffer.iter().any(|sample| *sample != 0.0),
                    "the voice in slot {} came back silent",
                    done.place
                );
                back += 1;
            }
            None => std::thread::yield_now(),
        }
    }
    println!(
        "{voices} voices: {given} given to the render thread, {here} rendered by the calling \
         thread, {back} handed back"
    );
    assert_eq!(
        back, given,
        "of {given} voices given to the render thread, {back} came back within ten seconds. The \
         rest were lost on the way back, and the player would wait for them for ever."
    );
}
