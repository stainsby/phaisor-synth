//! The queue that carries MIDI messages from the MIDI thread to the audio thread.
//!
//! The audio thread may not take a lock the MIDI side could be holding, because waiting on the
//! audio thread is an audible dropout. Messages therefore cross on a fixed-size ring buffer that
//! both sides reach with atomic loads and stores, and the reader never waits on a writer.
//!
//! There is one reader. A writer only advances the write position, the reader only advances the
//! read position, and neither modifies the other's position.
//!
//! There can be two writers: the MIDI input's thread, and the interface playing notes from the
//! computer keyboard. They serialise through a mutex that only writers take. The reader never
//! takes it, so the audio thread never waits; a writer may wait briefly for the other writer.
//!
//! There is no `unsafe` code here. The workspace denies it, and this needs none.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};

use phaisor_engine::op::Key;

use crate::notes::Message;

/// The number of messages the ring buffer holds.
///
/// A power of two, so that wrapping is a mask rather than a division. Twelve hundred messages a
/// second is very dense playing; 1,024 slots hold about a second of it, and the audio thread
/// empties the ring every block, every few milliseconds.
const CAPACITY: usize = 1024;

/// Message kinds in the packed encoding. Zero is reserved so that an unwritten slot never reads as
/// a message.
const KIND_ON: u32 = 1;
const KIND_OFF: u32 = 2;
const KIND_BEND: u32 = 3;
const KIND_MODULATION: u32 = 4;
const KIND_SUSTAIN: u32 = 5;

/// Packs a message into one `u32`, so that a slot is written in a single atomic store.
///
/// The low 16 bits are the payload. Pitch bend needs 14 of them: its value goes in whole,
/// rather than split into two bytes as note number and velocity are.
fn encode(message: Message) -> Option<u32> {
    match message {
        Message::NoteOn { note, velocity } => {
            Some((KIND_ON << 16) | (u32::from(note.get()) << 8) | u32::from(velocity))
        }
        Message::NoteOff { note } => Some((KIND_OFF << 16) | (u32::from(note.get()) << 8)),
        Message::Bend { position } => Some((KIND_BEND << 16) | u32::from(position)),
        Message::Modulation { position } => Some((KIND_MODULATION << 16) | u32::from(position)),
        Message::Sustain { down } => Some((KIND_SUSTAIN << 16) | u32::from(down)),
        Message::Ignored => None,
    }
}

/// The slot the message at this position in the stream of messages occupies.
fn slot_of(position: u64) -> usize {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the remainder is below `CAPACITY`, which is a `usize`"
    )]
    let slot = (position % CAPACITY as u64) as usize;
    slot
}

/// Unpacks a message packed by [`encode`].
fn decode(packed: u32) -> Message {
    // Packed from a key, so always one; a slot that held anything else would read as ignored.
    let note = Key::new(((packed >> 8) & 0xFF) as u8);
    let velocity = (packed & 0xFF) as u8;
    let carried = (packed & 0xFFFF) as u16;
    match (packed >> 16, note) {
        (KIND_ON, Some(note)) => Message::NoteOn { note, velocity },
        (KIND_OFF, Some(note)) => Message::NoteOff { note },
        (KIND_BEND, _) => Message::Bend { position: carried },
        (KIND_MODULATION, _) => Message::Modulation { position: velocity },
        (KIND_SUSTAIN, _) => Message::Sustain { down: carried != 0 },
        _ => Message::Ignored,
    }
}

/// The ring buffer of MIDI messages.
///
/// Shared between the threads by reference. Nothing here allocates after construction.
#[derive(Debug)]
pub struct Events {
    slots: [AtomicU32; CAPACITY],
    /// The number of messages ever written. The next one goes at `written % CAPACITY`.
    written: AtomicU64,
    /// The number of messages ever read.
    read: AtomicU64,
    /// The number of messages discarded because the ring was full. Counted rather than assumed
    /// never to happen: a non-zero count is the only sign of an overflow.
    dropped: AtomicU64,
    /// Held by a writer for the duration of one push, so two writers never claim the same slot.
    writing: Mutex<()>,
}

impl Default for Events {
    fn default() -> Self {
        Self::new()
    }
}

impl Events {
    /// An empty ring buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            slots: [const { AtomicU32::new(0) }; CAPACITY],
            written: AtomicU64::new(0),
            read: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            writing: Mutex::new(()),
        }
    }

    /// Queues a message, from the MIDI thread or the interface's.
    ///
    /// Returns whether it fitted. A message this component does not use is not queued and counts
    /// as having fitted, because nothing is lost by leaving it out.
    ///
    /// implements: CAP.IO.MIDI.LISTEN
    pub fn push(&self, message: Message) -> bool {
        let Some(packed) = encode(message) else {
            return true;
        };
        // A writer that panicked while holding the lock left nothing half done: the slot is written
        // before the position advances, so a poisoned lock is still safe to take.
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        // Relaxed: only a writer stores this position, and the lock orders the writers.
        let written = self.written.load(Ordering::Relaxed);
        // Acquire: pairs with the release store in `pop`, so the reader has finished loading every
        // slot it has moved past before this writer stores into one of them again.
        let read = self.read.load(Ordering::Acquire);
        if written - read >= CAPACITY as u64 {
            self.dropped.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        self.slots[slot_of(written)].store(packed, Ordering::Relaxed);
        // Release: the slot written above is visible to any reader that sees the new position.
        self.written.store(written + 1, Ordering::Release);
        true
    }

    /// Takes the next message, on the audio thread.
    ///
    /// Returns `None` when the ring is empty. Never waits, never allocates and cannot panic, so it
    /// is safe on the audio thread.
    ///
    /// implements: CAP.IO.PLAY
    pub fn pop(&self) -> Option<Message> {
        // Relaxed: only the reader stores this position.
        let read = self.read.load(Ordering::Relaxed);
        // Acquire: pairs with the release store in `push`, so the slot's contents are visible.
        let written = self.written.load(Ordering::Acquire);
        if read == written {
            return None;
        }
        let packed = self.slots[slot_of(read)].load(Ordering::Relaxed);
        // Release: the slot is loaded before a writer can see it free.
        self.read.store(read + 1, Ordering::Release);
        Some(decode(packed))
    }

    /// The number of messages discarded because the ring was full.
    #[must_use]
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// The number of messages waiting to be read, as it was at one moment while this ran.
    ///
    /// The number read is loaded before the number written. The other way round, a message written
    /// and read between the two loads makes the number read the larger, and the subtraction goes
    /// below zero. This way the number written is at least the number read: the reader advanced it
    /// only past messages it had seen written, and the acquiring load makes those writes visible
    /// here before the second load.
    ///
    /// The number read is then loaded again, and the count taken only where it has not moved. A
    /// number read that has gone stale while messages are written and read makes the count larger
    /// than the ring holds; one that has not moved was still true when the number written was
    /// loaded, so the count is exact for that moment. It loads again only where the reader has
    /// moved on, so it never waits on a lock.
    #[cfg(test)]
    pub(crate) fn waiting(&self) -> u64 {
        loop {
            let read = self.read.load(Ordering::Acquire);
            let written = self.written.load(Ordering::Acquire);
            if self.read.load(Ordering::Acquire) == read {
                return written - read;
            }
        }
    }
}

#[cfg(test)]
mod tests;
