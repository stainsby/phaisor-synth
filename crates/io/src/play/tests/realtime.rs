//! What filling a block owes the audio thread: no memory asked for, every message read whole,
//! a stated delay, and time to spare.

use std::time::Instant;

use phaisor_engine::render::Quality;

use super::{
    A_BLOCK_LASTS, BLOCK, RATE, built_at, note_off, note_on, ordinary_tone, player_at, seconds_of,
    tolerances,
};
use crate::convert::position_to_f64;
use crate::events::Events;
use crate::sound::Sound;

/// No buffer a voice is rendered into grows while blocks are filled.
///
/// The crate's counting test, `a_block_filled_through_every_change_asks_for_no_memory`, counts
/// every allocation on the thread that fills the block, and cannot see the render threads. A
/// buffer handed to a render thread and grown there would allocate on that thread and come back
/// with a larger capacity, which this test sees: no buffer this component owns changes capacity
/// across two hundred busy blocks, with the voices spread across the render threads.
#[test]
fn no_buffer_grows_while_blocks_are_filled() {
    let mut player = player_at(Quality::DEFAULT);
    player.apply(note_on(60, 100), 0);
    let before = player.buffer_capacities();

    let mut block = vec![0.0; BLOCK];
    // Two hundred blocks. A note starts every seven blocks, so this fills all sixteen voices,
    // steals a voice, and leaves fades overlapping blocks, which is everything this test needs.
    // A buffer that would grow grows on the first block that needs it, not the nine-hundredth.
    // A thousand blocks at sixteen voices cost 185 s alone, against the 90 s the whole suite is
    // allowed.
    for index in 0..200u64 {
        // Keep it busy: note-ons, note-offs, fades overlapping blocks.
        if index % 7 == 0 {
            player.apply(note_on(48 + (index % 40) as u8, 90), index * BLOCK as u64);
        }
        if index % 11 == 0 {
            player.apply(note_off(48 + (index % 40) as u8), index * BLOCK as u64);
        }
        player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
    }

    assert_eq!(
        before,
        player.buffer_capacities(),
        "a buffer grew while sound was being produced"
    );
}

/// Memory does not grow over a long session.
///
/// The audio thread allocates nothing, which covers the path that matters most; this covers the
/// note keeper and the message ring as well, across five thousand messages and two and a half
/// thousand blocks, and requires every message read and none dropped.
#[test]
fn a_long_run_does_not_grow() {
    let events = Events::new();
    let mut player = player_at(Quality::DEFAULT);
    let mut block = vec![0.0; BLOCK];
    player.fill(&mut block, 0, &events);
    let before = player.buffer_capacities();

    for index in 1..2_500u64 {
        let note = 40 + (index % 48) as u8;
        // Two messages for every block, so the ring is drained as fast as it is filled and
        // nothing is lost. Pushing far faster than the audio thread drains would test the ring's
        // overflow, which `a_full_ring_counts_what_it_dropped` already does.
        events.push(note_on(note, 64));
        events.push(note_off(note));
        player.fill(&mut block, index * BLOCK as u64, &events);
    }

    let after = player.buffer_capacities();
    let growth = (after.0 - before.0) + (after.1 - before.1);
    assert_eq!(
        growth * size_of::<f64>(),
        tolerances::GROWTH_OVER_A_LONG_RUN,
        "five thousand messages across two and a half thousand blocks grew the buffers"
    );
    assert_eq!(events.waiting(), 0, "messages were left unread");
    assert_eq!(events.dropped(), 0, "messages were lost");
}

/// A note-on waiting when a block begins reaches that block whole: the block is bit for bit the
/// one rendered with the note applied directly at its start.
///
/// The guarantee the two-clock arrangement exists for. Messages are read only between blocks, so
/// no block contains a mixture of the state before a message and the state after it.
#[test]
fn a_key_press_reaches_the_next_block_whole() {
    let events = Events::new();
    let mut player = player_at(Quality::DEFAULT);
    let mut block = vec![0.0; BLOCK];

    // Nothing sounding: the first block is all zero.
    player.fill(&mut block, 0, &events);
    assert!(block.iter().all(|s| *s == 0.0));

    // The note-on arrives between blocks. The next block is the note from its first sample, not
    // silence for part of it and the note for the rest.
    events.push(note_on(69, 127));
    player.fill(&mut block, BLOCK as u64, &events);

    // Render the same block from a player given the note directly, with no ring involved. If the
    // note-on reached the block whole, the two are identical bit for bit.
    let mut reference = player_at(Quality::DEFAULT);
    reference.apply(note_on(69, 127), BLOCK as u64);
    let mut expected = vec![0.0; BLOCK];
    reference.fill_without_reading_messages(&mut expected, BLOCK as u64);

    for (index, (one, other)) in block.iter().zip(expected.iter()).enumerate() {
        assert_eq!(
            one.to_bits(),
            other.to_bits(),
            "sample {index}: the block was not produced from one settled state"
        );
    }

    // A message pushed after the block was filled stays on the ring until the next block reads
    // it.
    events.push(note_off(69));
    assert_eq!(events.waiting(), 1, "the message should still be waiting");
}

/// The latency this component adds between a message arriving and the output is measured and
/// printed.
///
/// It sets no latency bar, because an acceptable latency is judged by playing the instrument, as
/// the aliasing bar was judged by ear; it prints the figure so that a change shows in it. It
/// asserts only what holds by construction: the worst case is one block and the output peak
/// limiter's lookahead, and a message waiting when a block begins reaches that block as soon as
/// the lookahead has passed.
#[test]
fn the_delay_from_message_to_sound_is_measured() {
    let events = Events::new();
    let mut player = player_at(Quality::DEFAULT);
    let mut block = vec![0.0; BLOCK];
    let lookahead = player.limiter.delay_in_samples();

    // Worst case by construction: a message arriving just after a block began waits for the
    // next one, and everything waits for the limiter's lookahead.
    let worst = player.worst_delay_in_samples();
    let milliseconds = seconds_of(worst) * 1000.0;
    println!(
        "this component adds at most {worst} samples ({milliseconds:.2} ms) at a block of \
         {BLOCK} and {RATE} samples per second; the sound device adds its own on top"
    );
    assert_eq!(worst, BLOCK + lookahead);

    // And measured rather than only reasoned: push, fill, find the first nonzero sample.
    events.push(note_on(69, 127));
    player.fill(&mut block, 0, &events);
    let first = block
        .iter()
        .position(|s| s.abs() > 1e-12)
        .expect("the note sounded somewhere in the block");
    println!("a message waiting when a block began reached sample {first} of that block");
    assert!(
        first <= lookahead + 1,
        "a message already waiting when the block began should reach that block's first \
         sample after the lookahead of {lookahead}, not sample {first}"
    );
}

/// Rendering one block for a single note takes less than half the block's duration.
///
/// This catches a build without optimisation. In such a build one block for a single note took
/// 22.35 ms against a deadline of 10.67 ms, 209% of real time, so the audio device is starved on
/// every block and what is heard is not the instrument; with optimisation the same block took
/// 0.124 ms, 1.2% of real time.
///
/// The bound is deliberately loose. Half of real time for one note leaves a factor of forty
/// against the optimised measurement, so a busy machine does not fail it, while a slowdown of a
/// factor of 180, as without optimisation, cannot pass.
///
/// This is not the performance benchmark, which measures how many notes the machine can carry
/// and lives in `CMP.TOOLING`. This asserts only that the signal path is not grossly slow, a
/// different and much cruder question.
#[test]
fn one_block_is_well_inside_the_deadline() {
    const MOST_OF_REAL_TIME: f64 = 0.5;
    let mut player = built_at(Quality::DEFAULT, &Sound::one_operator(ordinary_tone()));
    player.apply(note_on(57, 127), 0);

    let mut out = vec![0.0; BLOCK];
    // A few blocks first, so that nothing computed once is charged to the measurement.
    for run in 0..5u64 {
        player.fill_without_reading_messages(&mut out, run * BLOCK as u64);
    }

    let runs = 20u64;
    let started = Instant::now();
    for run in 0..runs {
        player.fill_without_reading_messages(&mut out, (5 + run) * BLOCK as u64);
    }
    let each = started.elapsed().as_secs_f64() / position_to_f64(runs);
    let deadline = A_BLOCK_LASTS;
    let fraction = each / deadline;

    assert!(
        fraction < MOST_OF_REAL_TIME,
        "one block for a single note took {:.3} ms against a deadline of {:.3} ms, which is \
         {:.0}% of real time. The sound device will be starved on every block and the instrument \
         will not sound like itself. Check that the build carries optimisation.",
        each * 1000.0,
        deadline * 1000.0,
        fraction * 100.0
    );
}
