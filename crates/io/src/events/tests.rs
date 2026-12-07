//! Tests for the ring buffer that carries MIDI messages from the writing threads to the audio
//! thread.

use std::sync::Arc;
use std::thread;

use super::{CAPACITY, Events};
use phaisor_engine::op::Key;

use crate::notes::Message;
use crate::test_support::key;

/// The key of the `serial`th message of a run: every key in turn, so that consecutive messages
/// differ and an order check can tell them apart.
fn nth_key(serial: usize) -> Key {
    key(u8::try_from(serial % 128).expect("a remainder by 128 is a key number"))
}

/// Messages come out unchanged, in the order they went in, and an empty ring returns `None`.
#[test]
fn messages_come_out_in_the_order_they_went_in() {
    let events = Events::new();
    assert!(events.pop().is_none(), "an empty ring gives nothing back");

    let sent = [
        Message::NoteOn {
            note: key(60),
            velocity: 100,
        },
        Message::NoteOff { note: key(60) },
        Message::NoteOn {
            note: key(127),
            velocity: 127,
        },
        Message::NoteOn {
            note: key(0),
            velocity: 1,
        },
        Message::NoteOff { note: key(0) },
    ];
    for message in sent {
        assert!(events.push(message));
    }
    for expected in sent {
        assert_eq!(events.pop(), Some(expected));
    }
    assert!(events.pop().is_none());
    assert_eq!(events.dropped(), 0);
}

/// A message the instrument ignores is accepted but not carried, and is not counted as dropped.
#[test]
fn an_ignored_message_is_not_carried() {
    let events = Events::new();
    assert!(events.push(Message::Ignored));
    assert!(events.pop().is_none());
    assert_eq!(events.dropped(), 0);
}

/// A full ring drops a message and counts it, rather than growing or waiting, and accepts
/// messages again once the reader has taken one.
///
/// Growing would allocate, and waiting would stall the MIDI thread. Both are worse than losing a
/// message at a rate far beyond what anyone can play.
#[test]
fn a_full_ring_counts_what_it_dropped() {
    let events = Events::new();
    for serial in 0..CAPACITY {
        assert!(events.push(Message::NoteOn {
            note: nth_key(serial),
            velocity: 64
        }));
    }
    assert_eq!(events.waiting(), CAPACITY as u64);

    assert!(!events.push(Message::NoteOn {
        note: key(60),
        velocity: 64
    }));
    assert_eq!(events.dropped(), 1);

    // Space is freed as the audio side reads.
    assert!(events.pop().is_some());
    assert!(events.push(Message::NoteOn {
        note: key(60),
        velocity: 64
    }));
    assert_eq!(events.dropped(), 1);
}

/// The ring wraps round five times without losing or altering a message.
#[test]
fn the_ring_wraps_without_losing_anything() {
    let events = Events::new();
    for round in 0..(CAPACITY * 5) {
        let note = nth_key(round);
        assert!(events.push(Message::NoteOn { note, velocity: 64 }));
        assert_eq!(events.pop(), Some(Message::NoteOn { note, velocity: 64 }));
    }
    assert_eq!(events.dropped(), 0);
    assert_eq!(events.waiting(), 0);
}

/// One writing thread and one reading thread lose, reorder and alter no message across 100,000.
///
/// This is the arrangement the component runs in: MIDI input on one thread, the audio callback on
/// another. The test drives it far harder than a keyboard could.
#[test]
fn one_writer_and_one_reader_agree() {
    const SENT: usize = 100_000;
    let events = Arc::new(Events::new());

    let writer = {
        let events = Arc::clone(&events);
        thread::spawn(move || {
            let mut sent = 0;
            while sent < SENT {
                let note = nth_key(sent);
                if events.push(Message::NoteOn { note, velocity: 64 }) {
                    sent += 1;
                }
                // Nothing else: a failed push means the reader is behind, so try again.
            }
        })
    };

    let mut received = 0;
    while received < SENT {
        if let Some(message) = events.pop() {
            assert_eq!(
                message,
                Message::NoteOn {
                    note: nth_key(received),
                    velocity: 64
                },
                "message {received} arrived out of order or altered"
            );
            received += 1;
        }
    }
    writer.join().expect("the writing thread finished");

    assert_eq!(received, SENT);
    assert!(events.pop().is_none());
}

/// Two writers lose no message and keep each writer's own order. The MIDI input and the computer
/// keyboard both write while the audio side reads. One writer sends note-ons and the other
/// note-offs, so the message itself identifies its writer.
#[test]
fn two_writers_and_one_reader_agree() {
    const SENT: usize = 100_000;
    let events = Arc::new(Events::new());

    let writer = |up: bool| {
        let events = Arc::clone(&events);
        thread::spawn(move || {
            let mut sent = 0;
            while sent < SENT {
                let note = nth_key(sent);
                let message = if up {
                    Message::NoteOff { note }
                } else {
                    Message::NoteOn { note, velocity: 64 }
                };
                if events.push(message) {
                    sent += 1;
                }
            }
        })
    };
    let writers = [writer(false), writer(true)];

    let (mut downs, mut ups) = (0, 0);
    while downs + ups < 2 * SENT {
        match events.pop() {
            Some(Message::NoteOn { note, .. }) => {
                assert_eq!(note, nth_key(downs), "key-down {downs} out of order");
                downs += 1;
            }
            Some(Message::NoteOff { note }) => {
                assert_eq!(note, nth_key(ups), "key-up {ups} out of order");
                ups += 1;
            }
            Some(other) => panic!("{other:?} was never sent"),
            None => {}
        }
    }
    for writer in writers {
        writer.join().expect("a writing thread finished");
    }
    assert_eq!((downs, ups), (SENT, SENT));
    assert!(events.pop().is_none());
}

/// Pitch bend, the mod wheel, the sustain pedal and a note-on cross the ring unchanged.
///
/// Pitch bend cannot be packed as note number and velocity are: it needs 14 bits rather than two
/// 7-bit bytes, so it goes in whole. A message packed one way and unpacked another is the class of
/// fault this ring is small enough to rule out by checking every kind.
#[test]
fn the_wheels_and_the_pedal_cross_the_ring_whole() {
    let events = Events::new();
    let sent = [
        Message::Bend { position: 0 },
        Message::Bend { position: 8192 },
        Message::Bend { position: 16383 },
        Message::Modulation { position: 0 },
        Message::Modulation { position: 127 },
        Message::Sustain { down: true },
        Message::Sustain { down: false },
        Message::NoteOn {
            note: key(60),
            velocity: 100,
        },
    ];
    for message in sent {
        assert!(events.push(message), "an empty ring takes every message");
    }
    for message in sent {
        assert_eq!(
            events.pop().expect("what went in comes out"),
            message,
            "every message must arrive exactly as it was sent"
        );
    }
    assert!(events.pop().is_none(), "and nothing else arrives");
}

/// The count of messages waiting never exceeds what the ring holds, read while one thread writes
/// and another reads as fast as each can.
///
/// The count is the number written less the number read. Read in that order, a message written and
/// read between the two loads makes the number read the larger, and the subtraction goes below
/// zero: a panic where overflow is checked, and a count near 2^64 where it is not.
#[test]
fn the_count_waiting_is_never_more_than_the_ring_holds() {
    use std::sync::atomic::{AtomicBool, Ordering};

    let events = Arc::new(Events::new());
    let done = Arc::new(AtomicBool::new(false));
    let busy = |write: bool| {
        let (events, done) = (Arc::clone(&events), Arc::clone(&done));
        thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if write {
                    events.push(Message::NoteOff { note: key(60) });
                } else {
                    events.pop();
                }
            }
        })
    };
    let threads = [busy(true), busy(false)];
    let looked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let started = std::time::Instant::now();
        let mut most = 0;
        let mut reads = 0u64;
        while started.elapsed() < std::time::Duration::from_millis(250) {
            for _ in 0..1000 {
                most = most.max(events.waiting());
            }
            reads += 1000;
        }
        (most, reads)
    }));
    done.store(true, Ordering::Relaxed);
    for thread in threads {
        thread.join().expect("a busy thread finished");
    }
    let (most, reads) = looked.unwrap_or_else(|_| {
        panic!("reading the count while messages were written and read panicked")
    });
    println!("{reads} readings, the largest {most}");
    assert!(
        most <= CAPACITY as u64,
        "the count waiting read {most}, more than the {CAPACITY} the ring holds"
    );
}
