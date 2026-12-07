//! What the player keeps for each note from block to block: its feedback memory, its phase
//! corrections and its note cutoff readings, found by the note's identity.
//!
//! A note is identified rather than indexed. An operator with feedback steps forward in time and
//! so keeps state, and that state belongs to the note. A note moves: it is held, then released,
//! and while it is in its release it is rendered from a different list. State kept in a slot beside
//! the note would be left behind at that moment, the feedback loop would restart from silence
//! mid-note, and a patch with feedback would click at every note-off.

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::lfo::{ControlDepth, Lfo, LfoClock};
use phaisor_engine::render::{LfoInForce, SampleRate};

use super::cutoff::Ramp;
use super::release::moment_of;
use super::voice::{Carry, PreparedSound};
use crate::convert::position_to_f64;
use crate::notes::{HeldNote, Split};
use crate::perform::Applied;

/// The clocks every note's set-up in one block reads.
#[derive(Debug, Clone, Copy)]
pub(super) struct Clocks {
    /// The stream position the block starts at.
    pub(super) at: u64,
    /// The sample rate.
    pub(super) rate: SampleRate,
    /// Master tuning's running total at the start of the block. See [`Carry`].
    pub(super) tune_drift: f64,
}

/// One note's bookkeeping, and the note it belongs to.
#[derive(Debug, Clone)]
pub(super) struct Remembered {
    /// The note this belongs to, or `None` if this slot is free.
    of: Option<NoteIdentity>,
    /// The split that note is on, so that a change of one split's patch copies only its own
    /// notes' bookkeeping. Not read while the slot is free.
    split: Split,
    /// The stream position this was last used at, so that the slot reassigned is the least
    /// recently used.
    used_at: u64,
    /// Master tuning's running total when this note began. See [`Carry`].
    tune_origin: f64,
    /// The highest peak this note has produced in any block since it began.
    ///
    /// Note cutoff measures a note against its own peak, and a note is at its peak while its key is
    /// still down, so the two halves of that measurement fall on either side of the move from one
    /// list to the other; this is the one place that follows a note across it.
    ///
    /// Not updated while note cutoff is off, so 0 for a note that began while it was off.
    pub(super) peak: f64,
    /// This note's level as note cutoff reads it: its peak, allowed to fall no faster than the hold
    /// time the player has set. See [`super::cutoff::remember_how_loud`].
    pub(super) slow: f64,
    /// The cutoff ramp this note is running, or `None` while it is not being cut off.
    ///
    /// It carries the ramp's length and curve rather than reading them from the setting each
    /// block, so that a ramp always finishes under the setting it began with. Reading them afresh
    /// would let a change to the cutoff ramp length halve a ramp already half done, which sends the
    /// gain to zero between one sample and the next.
    pub(super) closing: Option<Ramp>,
    /// The patch's LFO settings and the mod wheel's LFO depth in this note's last block, or `None`
    /// before its first.
    lfo_was: Option<(Lfo, ControlDepth)>,
    /// The LFO phase offset: the phase correction the LFO's pitch modulation owes this note for
    /// every change to it so far, in seconds. See
    /// [`phaisor_engine::render::Voice::lfo_phase_offset`].
    lfo_phase_offset: f64,
    /// The note's feedback memory.
    pub(super) memory: FeedbackState,
}

/// A note's identity: its serial number, unique for as long as it produces output.
pub(super) type NoteIdentity = u64;

/// The identity of this note.
const fn identity(note: &HeldNote) -> NoteIdentity {
    note.serial
}

impl Remembered {
    /// A free slot: the one list of every field's starting value.
    const FREE: Self = Self {
        of: None,
        split: Split::Lower,
        used_at: 0,
        tune_origin: 0.0,
        peak: 0.0,
        slow: 0.0,
        closing: None,
        lfo_was: None,
        lfo_phase_offset: 0.0,
        memory: FeedbackState::new(),
    };

    /// Takes this slot for a note beginning its bookkeeping: everything starts afresh but the
    /// stream position it was last used at, which the caller sets.
    fn begin(&mut self, note: &HeldNote, tune_drift: f64) {
        *self = Self {
            of: Some(identity(note)),
            split: note.split,
            used_at: self.used_at,
            tune_origin: tune_drift,
            ..Self::FREE
        };
    }

    /// One note's set-up for a block under one split's settings: its LFO phase correction brought
    /// up to date with the mod wheel's depth, then the corrections it carries into the block.
    ///
    /// One body for a sounding note, a released note and the outgoing patch of a crossfade, so the
    /// three cannot come to be set up differently. The LFO comes first because what it owes is
    /// part of what is carried.
    pub(super) fn carried_into_block(
        &mut self,
        prepared: &PreparedSound,
        applied: Applied,
        began_at: u64,
        lfo_clock: LfoClock,
        clocks: Clocks,
    ) -> Carry {
        let since = clocks.at.saturating_sub(began_at);
        self.lfo_carried(
            prepared.lfo,
            applied.lfo_control,
            moment_of(since, clocks.rate),
            lfo_clock,
            moment_of(clocks.at, clocks.rate).get(),
        );
        Carry {
            fixed: (clocks.tune_drift - self.tune_origin
                + position_to_f64(since) * (1.0 - applied.fixed_factor))
                / clocks.rate.get(),
            lfo: self.lfo_phase_offset,
        }
    }

    /// Brings the phase correction the LFO's pitch modulation owes this note up to date with the
    /// LFO in force in this block: the patch's own settings and the mod wheel's depth.
    ///
    /// Where either has changed since the note's last block, the phase the LFO had brought the note
    /// to under the old settings is kept, by owing it the difference; without this the new depth or
    /// rate rescales the note's whole accumulated modulation at the block boundary, audible as
    /// crackling while moving the mod wheel or while changing the LFO's Rate, Pitch depth or Pitch
    /// sens during a note. A note's first block owes nothing, and a note whose LFO and controls are
    /// unchanged owes nothing more, exactly.
    ///
    /// Both settings are evaluated at this block's first moment. Where Key sync is unchanged they
    /// share this block's clock. Where it has changed, the old settings' LFO is read on the clock
    /// it ran on: from the phrase's first note with Key sync on, and from the instrument's start,
    /// `started` seconds before this block, with it off.
    fn lfo_carried(
        &mut self,
        lfo: Lfo,
        now: ControlDepth,
        from: phaisor_engine::op::Moment,
        lfo_clock: LfoClock,
        started: f64,
    ) {
        if let Some((was_lfo, was_controls)) = self.lfo_was
            && (was_lfo, was_controls) != (lfo, now)
        {
            let was_clock = if was_lfo.key_sync == lfo.key_sync {
                lfo_clock
            } else {
                LfoClock {
                    delay: lfo_clock.delay,
                    phase: if was_lfo.key_sync {
                        lfo_clock.delay
                    } else {
                        started
                    },
                }
            };
            self.lfo_phase_offset += phaisor_engine::render::lfo_phase_offset_change(
                LfoInForce {
                    lfo: was_lfo,
                    controls: was_controls,
                    lfo_from: was_clock,
                },
                LfoInForce {
                    lfo,
                    controls: now,
                    lfo_from: lfo_clock,
                },
                from,
            );
        }
        self.lfo_was = Some((lfo, now));
    }
}

/// One place in a store: a note's bookkeeping, and the buffer the note is rendered into.
///
/// The two are held together so that a place reaches both or neither.
#[derive(Debug)]
pub(super) struct Slot {
    /// The note's bookkeeping.
    pub(super) kept: Remembered,
    /// The note's samples for the block being filled. Sized for the largest block when the player
    /// is built; handed to a render thread and handed back, never grown.
    pub(super) buffer: Vec<f64>,
}

/// The bookkeeping of every note that could be producing output, and the buffers those notes are
/// rendered into.
///
/// Every allocation happens when this is built, like everything else on this path.
///
/// Finding a note's slot is a linear search, comparing one number per slot: no map, no hashing,
/// nothing that can allocate or fail. Measured with 128 notes held, on 256 slots: finding every
/// note's slot and setting each up for the block took 10 µs, and freeing the slots of notes that
/// have stopped 7 µs, against a block of 10.7 ms. Not worth a faster structure.
#[derive(Debug)]
pub(super) struct Memories {
    slots: Vec<Slot>,
}

impl Memories {
    /// Room for `count` notes, each with a buffer of `largest_block` samples: `count` is every note
    /// that can be held and every note that can be in its release at once, the most that can be
    /// producing output together.
    pub(super) fn new(count: usize, largest_block: usize) -> Self {
        assert!(count > 0, "a store with no slots cannot hold a note");
        Self {
            slots: (0..count)
                .map(|_| Slot {
                    kept: Remembered::FREE,
                    buffer: vec![0.0; largest_block],
                })
                .collect(),
        }
    }

    /// The place of the slot belonging to a note, starting its bookkeeping in a fresh slot, with
    /// master tuning's running total now, if it has none yet.
    ///
    /// A note that finds no free slot takes the least recently used one. That happens only if more
    /// notes are producing output than this was built for, which the note keeper already
    /// prevents; taking the oldest makes the failure a note whose feedback restarts rather than a
    /// note that will not play.
    pub(super) fn place_for(&mut self, note: &HeldNote, at: u64, tune_drift: f64) -> usize {
        let name = Some(identity(note));
        let place = self
            .slots
            .iter()
            .position(|slot| slot.kept.of == name)
            .unwrap_or_else(|| {
                let place = self
                    .slots
                    .iter()
                    .position(|slot| slot.kept.of.is_none())
                    .or_else(|| {
                        self.slots
                            .iter()
                            .enumerate()
                            .min_by_key(|(_, slot)| slot.kept.used_at)
                            .map(|(place, _)| place)
                    })
                    // Never taken: `new` makes at least one slot, so the search above finds one.
                    .unwrap_or(0);
                if let Some(slot) = self.slots.get_mut(place) {
                    slot.kept.begin(note, tune_drift);
                }
                place
            });
        if let Some(slot) = self.slots.get_mut(place) {
            slot.kept.used_at = at;
        }
        place
    }

    /// The slot at a place another store gave this note, for the outgoing patch of a crossfade:
    /// begun afresh for the note, with master tuning's running total now, where it holds another
    /// note's bookkeeping or none.
    ///
    /// The outgoing patch's store keeps each note at the place the incoming patch's store keeps
    /// it, because [`Memories::copy_into`] copies place by place: a note's bookkeeping then lands
    /// in the slot that note reads, and no other note's. Kept anywhere else, a note begun during
    /// one split's crossfade could sit where the other split's change later copies a different
    /// note.
    pub(super) fn beside(
        &mut self,
        place: usize,
        note: &HeldNote,
        tune_drift: f64,
    ) -> Option<&mut Slot> {
        let slot = self.at_mut(place)?;
        if slot.kept.of != Some(identity(note)) {
            slot.kept.begin(note, tune_drift);
        }
        Some(slot)
    }

    /// The slot at a place [`Memories::place_for`] gave.
    ///
    /// Always `Some` for such a place. A caller that finds `None` has a place from somewhere
    /// else, which is a fault in this module; it asserts that in a debug build and skips the note
    /// in a release build, where a panic would stop the audio.
    pub(super) fn at_mut(&mut self, place: usize) -> Option<&mut Slot> {
        let slot = self.slots.get_mut(place);
        debug_assert!(slot.is_some(), "place {place} was not given by `place_for`");
        slot
    }

    /// The bookkeeping kept for a note, if any.
    ///
    /// `None` where there is none, which deciding whether a note has finished its cutoff ramp
    /// needs: a note with no slot has produced nothing yet and is certainly not being cut off.
    pub(super) fn kept_for(&self, note: &HeldNote) -> Option<&Remembered> {
        let name = Some(identity(note));
        self.slots
            .iter()
            .map(|slot| &slot.kept)
            .find(|kept| kept.of == name)
    }

    /// Frees every slot no note is using any more.
    ///
    /// Without this a slot is reclaimed only by being the least recently used, so a note played an
    /// hour ago would still hold one and a note played now would inherit its feedback state
    /// mid-cycle. Called once per block.
    pub(super) fn release_all_but(&mut self, alive: impl Fn(NoteIdentity) -> bool) {
        for slot in &mut self.slots {
            if slot.kept.of.is_some_and(|of| !alive(of)) {
                slot.kept.of = None;
            }
        }
    }

    /// Copies the bookkeeping of every note on one split into another store, place by place, so
    /// the outgoing patch of that split's crossfade continues from where each note had reached
    /// rather than restarting.
    ///
    /// The other split's notes are left as they are there: a crossfade of their own may still be
    /// running from that store, and copying their incoming bookkeeping over it would continue
    /// their outgoing patch from the wrong state. Slots free here are marked free there. A free
    /// slot's bookkeeping is never read, because a note taking one starts it afresh. The buffers
    /// are not copied either: each store renders into its own. Measured with 128 notes held, on
    /// the audio thread for each change of patch: 5 µs, where copying all 256 slots took 12 µs,
    /// against a block of 10.7 ms.
    pub(super) fn copy_into(&self, other: &mut Self, split: Split) {
        for (from, to) in self.slots.iter().zip(other.slots.iter_mut()) {
            match from.kept.of {
                // Everything in the bookkeeping is inline, so this copies and allocates nothing.
                Some(_) if from.kept.split == split => to.kept.clone_from(&from.kept),
                Some(_) => {}
                None => to.kept.of = None,
            }
        }
    }
}

#[cfg(test)]
impl Memories {
    /// Every note's bookkeeping, for the tests that read it directly.
    pub(super) fn slots(&self) -> impl Iterator<Item = &Remembered> {
        self.slots.iter().map(|slot| &slot.kept)
    }

    /// The capacity of every slot's buffer, added together, so a test can confirm none grew.
    pub(super) fn buffer_capacity(&self) -> usize {
        self.slots.iter().map(|slot| slot.buffer.capacity()).sum()
    }
}

#[cfg(test)]
impl Remembered {
    /// Whether a note holds this slot.
    pub(super) const fn is_taken(&self) -> bool {
        self.of.is_some()
    }

    /// The LFO phase offset this note carries, in seconds.
    pub(super) const fn lfo_phase_offset(&self) -> f64 {
        self.lfo_phase_offset
    }
}

/// Whether a note with this identity is among these.
pub(super) fn is_one_of(
    identity_of: NoteIdentity,
    mut notes: impl Iterator<Item = HeldNote>,
) -> bool {
    notes.any(|note| identity(&note) == identity_of)
}
