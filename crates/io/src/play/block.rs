//! The stages that fill one block, in the order [`Player::fill_without_reading_messages`] runs
//! them, and what they pass between them.

use phaisor_engine::lfo::LfoClock;
use phaisor_engine::op::{Frequency, Moment, Velocity};
use phaisor_engine::render::spread;

use super::cutoff::{
    Ramp, cutoff_release_samples, hold_decay_over, remember_how_loud, starts_its_cutoff,
};
use super::memories::{Clocks, Memories, NoteIdentity, Remembered, is_one_of};
use super::release::{crossed_by, has_fallen_silent, moment_of};
use super::voice::{Acting, PreparedSound};
use super::{HEADROOM, Player, pool};
use crate::convert::count_to_f64;
use crate::notes::{BySplit, HeldNote, Notes, PitchOffset, Split};
use crate::perform::Applied;
use crate::sound::Cutoff;

/// How many times the audio thread polls for a finished voice, spinning, before it starts to give
/// up its core between polls.
///
/// An estimate, not a measurement: a pause instruction takes some tens of nanoseconds, so this is
/// some tens of microseconds, longer than most waits for the last voice of a block and short
/// against the block. Neither path changes a sample, only when the block is ready.
const SPINS_BEFORE_YIELDING: u32 = 1_000;

/// One held note's part in a block: the small `Copy` description a thread needs to render it.
///
/// It holds no borrow of the instrument, so it can cross to another thread. What it does not
/// carry, and what the thread rebuilds from it, is the voice itself: a few dozen numbers copied
/// from the settled patch, which is cheaper than holding one per note.
#[derive(Debug, Clone, Copy)]
pub(super) struct Share {
    /// The memory slot this note holds, which is also the output buffer it is rendered into: the
    /// same place in the incoming patch's store and, during a crossfade, in the outgoing one's.
    pub(super) place: usize,
    /// The split the note is on.
    pub(super) split: Split,
    /// Where keyboard spread places the note, from its key.
    pub(super) pan: f64,
    /// The moment in the note's life at which this block starts.
    pub(super) from: Moment,
    /// The note's pitch, before the patch's transpose.
    pub(super) pitch: Frequency,
    /// The note's velocity.
    pub(super) velocity: Velocity,
    /// With oscillator key sync off, how long the instrument had been running when the note
    /// began, under the settled patch.
    pub(super) ran_on_for: f64,
    /// The LFO's elapsed time for this note.
    ///
    /// Per note rather than per block, because a released note from an earlier phrase keeps that
    /// phrase's LFO restart. Every note of one phrase carries the same value, so they read the same
    /// LFO phase at the same moment.
    pub(super) lfo_clock: LfoClock,
    /// The pitch factors acting on the note and its phase corrections.
    pub(super) acting: Acting,
    /// The same again for the outgoing patch, while a change of setting crossfades.
    ///
    /// `None` while no setting is changing, which is almost always. During a change the outgoing
    /// patch is rendered too so the two can be crossfaded, on the same threads as the rest rather
    /// than serially on the calling thread, which keeps a block rendered while a control moves
    /// close in cost to an undisturbed one.
    pub(super) leaving: Option<Leaving>,
}

/// One held note's part in the outgoing patch, while a change of setting crossfades.
#[derive(Debug, Clone, Copy)]
pub(super) struct Leaving {
    /// How many samples of this block the crossfade covers.
    pub(super) within: usize,
    /// With oscillator key sync off, how long the instrument had been running when the note
    /// began, under the outgoing patch.
    pub(super) ran_on_for: f64,
    /// The LFO's elapsed time for this note under the outgoing patch: its own, because LFO key
    /// sync is a patch setting, and the outgoing patch may differ from the incoming one.
    pub(super) lfo_clock: LfoClock,
    /// The pitch factors and phase corrections under the outgoing setting.
    pub(super) acting: Acting,
}

/// What every stage of one block reads, worked out once at its start.
#[derive(Debug, Clone, Copy)]
pub(super) struct Plan {
    /// The block's clocks.
    pub(super) clocks: Clocks,
    /// The number of samples the block carries.
    pub(super) samples: usize,
    /// The block's length in seconds.
    pub(super) over: f64,
    /// The effect of the performance controls on each split. Every sounding note is bent by the
    /// same interval and tuned by the same amount, so a chord keeps its voicing.
    pub(super) applied: BySplit<Applied>,
    /// The same for each split's outgoing patch, while a change crossfades.
    pub(super) applied_leaving: BySplit<Option<Applied>>,
    /// The instrument-wide pitch offset at the start and end of the block, in octaves, so it adds
    /// to a note's glide offset, which is counted the same way.
    pub(super) whole: BySplit<PitchOffset>,
    /// Whether glides step through the semitones.
    pub(super) glissando: bool,
    /// The patch in force on each split.
    pub(super) settled: BySplit<PreparedSound>,
    /// Note cutoff's settings.
    pub(super) cutoff: Cutoff,
    /// The instrument's peak in the previous block, which the masking trigger measures against.
    pub(super) sounding_total: f64,
    /// The cutoff ramp's length in samples. Never 0.
    pub(super) release_over: u32,
    /// How far note cutoff's reading of a note's level may fall across the block. 0 means it
    /// follows the note down exactly, as a hold time of zero requires.
    pub(super) hold_settles: f64,
    /// Whether keyboard spread is active: on now, or on in the last block and ramping back to the
    /// centre.
    pub(super) spreading: bool,
}

impl Plan {
    /// One note's set-up for this block, given its LFO clock: its LFO phase correction brought up
    /// to date, the corrections it carries into the block, and its glide. One body for a held note
    /// and a released one, so the two cannot come to be set up differently.
    pub(super) fn acting_on(
        &self,
        slot: &mut Remembered,
        note: &HeldNote,
        lfo_clock: LfoClock,
    ) -> Acting {
        let rate = self.clocks.rate;
        let split = note.split;
        let carry = slot.carried_into_block(
            &self.settled[split],
            self.applied[split],
            note.began_at,
            lfo_clock,
            self.clocks,
        );
        // How the note sees the instrument-wide pitch offset. The rule is `PitchOffset`'s own, so
        // that this and the running total each note carries cannot apply it differently.
        let whole = self.whole[split].as_one_note_sees_it(note.began_at, self.clocks.at);
        Acting {
            applied: self.applied[split],
            carry,
            glide: note.as_glide(rate, self.glissando, whole, self.over),
        }
    }

    /// The LFO's elapsed time for a note on one split.
    ///
    /// The LFO is global and every note of one phrase reads the same phase, but a released note
    /// from an earlier phrase keeps that phrase's restart, because a restart may not move the LFO
    /// phase under a note that is still audible. See `HeldNote::lfo_from`.
    pub(super) fn lfo_clock(&self, note: &HeldNote) -> LfoClock {
        self.settled[note.split].lfo_clock_at(self.clocks.at, note.lfo_from, self.clocks.rate)
    }
}

impl Player {
    /// What every stage of this block reads.
    pub(super) fn plan(&self, samples: usize, at: u64) -> Plan {
        let applied = self
            .patches
            .map(|patch| patch.performance.applied(self.wheels));
        Plan {
            clocks: Clocks {
                at,
                rate: self.rate,
                tune_drift: self.tune_drift,
            },
            samples,
            over: count_to_f64(samples) / self.rate.get(),
            applied,
            applied_leaving: self
                .leaving
                .map(|old| old.map(|old| old.performance.applied(self.wheels))),
            whole: BySplit::from_fn(|split| PitchOffset {
                from: self.whole_was[split],
                to: applied[split].note_factor.log2(),
            }),
            glissando: self.notes.glide().glissando,
            settled: self.patches,
            cutoff: self.cutoff,
            sounding_total: self.sounding_total,
            release_over: cutoff_release_samples(self.cutoff, self.rate),
            hold_settles: hold_decay_over(self.cutoff, samples, self.rate),
            spreading: !(self.spread_was.changes_nothing() && self.spread.changes_nothing()),
        }
    }

    /// Drops every released note that is silent, and frees the slots of notes that have stopped.
    ///
    /// A released note whose envelopes have reached silence is dropped before anything else reads
    /// it, so that neither a slot nor a block's work is spent on it. The note keeper holds the
    /// longest release the patch can have; `has_fallen_silent` asks how long the note's release
    /// actually was, at the key it sounds at and from the level it had reached at note-off.
    /// This keeps `CMP.IO`'s guarantee that a released note is rendered until its carriers are
    /// silent, and then stops.
    ///
    /// A note whose cutoff ramp has finished is dropped by the same route: its ramp has reached
    /// exactly zero, so every sample it would produce from here is 0.
    ///
    /// Slots belonging to notes that have stopped are freed here too. A slot is otherwise
    /// reclaimed only by being the least recently used, so a note played long ago would keep one
    /// and a new note could inherit its feedback state mid-cycle.
    pub(super) fn retire_silent_notes(&mut self, at: u64) {
        self.notes.retire_fades(|fade| {
            self.remembered
                .kept_for(&fade.note)
                .and_then(|kept| kept.closing)
                .is_some_and(|ramp| ramp.finished_by(at))
                || has_fallen_silent(&self.patches[fade.note.split], fade, at, self.rate)
        });
        let notes = &self.notes;
        let alive =
            |of: NoteIdentity| is_one_of(of, notes.held()) || is_one_of(of, released_of(notes));
        self.remembered.release_all_but(alive);
        self.remembered_leaving.release_all_but(alive);
    }

    /// Describes each held note's part in the block, into [`Player::shares`].
    ///
    /// The bookkeeping here (which slot a note holds, its phase corrections, what it is owed for
    /// this block) reads and writes one shared store and stays on this thread. Its output is a
    /// list of small descriptions holding no borrow, which is what lets the voices be rendered in
    /// parallel.
    pub(super) fn describe_held_notes(&mut self, plan: &Plan) {
        let at = plan.clocks.at;
        let rate = plan.clocks.rate;
        let tune_drift = plan.clocks.tune_drift;
        self.shares.clear();
        for note in self.notes.held() {
            // Room for every note that can be held was reserved, so this never stops early; it is
            // here so that a push can never allocate.
            if self.shares.len() == self.shares.capacity() {
                break;
            }
            let split = note.split;
            let place = self.remembered.place_for(&note, at, tune_drift);
            let Some(slot) = self.remembered.at_mut(place) else {
                continue;
            };
            let lfo_clock = plan.lfo_clock(&note);
            let acting = plan.acting_on(&mut slot.kept, &note, lfo_clock);
            // The outgoing patch, while a change crossfades: every voice is rendered twice, once
            // under the new setting and once under the old, and both go through the threads.
            let leaving = self.leaving[split]
                .zip(plan.applied_leaving[split])
                .and_then(|(old, applied_old)| {
                    let ramp_ends = self.changing_from[split]
                        .saturating_add(u64::from(self.notes.guard_length()));
                    let within = usize::try_from(ramp_ends.saturating_sub(at))
                        .unwrap_or(usize::MAX)
                        .min(plan.samples);
                    if within == 0 {
                        return None;
                    }
                    let slot = self.remembered_leaving.beside(place, &note, tune_drift)?;
                    let lfo_clock = old.lfo_clock_at(at, note.lfo_from, rate);
                    let carry = slot.kept.carried_into_block(
                        &old,
                        applied_old,
                        note.began_at,
                        lfo_clock,
                        plan.clocks,
                    );
                    Some(Leaving {
                        within,
                        ran_on_for: old.ran_on_for(note.began_at, rate),
                        lfo_clock,
                        acting: Acting {
                            applied: applied_old,
                            carry,
                            glide: acting.glide,
                        },
                    })
                });
            self.shares.push(Share {
                place,
                split,
                pan: spread::place_of(note.note),
                from: moment_of(at.saturating_sub(note.began_at), rate),
                pitch: note.pitch,
                velocity: note.velocity,
                ran_on_for: plan.settled[split].ran_on_for(note.began_at, rate),
                lfo_clock,
                acting,
                leaving,
            });
        }
    }

    /// Renders every held note in [`Player::shares`] across the render threads.
    ///
    /// Every voice is independent of every other (each is rendered alone and the results are
    /// summed), so this is the one place in the instrument where more cores can be used without
    /// changing the output. It changes no sample, and that is a constraint on how it is written:
    /// each voice is rendered into its own buffer and the buffers are summed afterwards in the
    /// order the notes come in, the same order as a serial render.
    /// `spreading_the_notes_changes_no_sample` asserts it.
    ///
    /// The notes are dealt out in turn, one to each thread, the calling thread included. Every
    /// note for a render thread is handed out before the calling thread renders its own, so the
    /// render threads have work while it does; a note no render thread has room for is rendered
    /// here at once, which is slower and never wrong. Both halves of a note being crossfaded are
    /// rendered on the calling thread where it keeps the note; a note handed to the render threads
    /// has its two halves dealt out separately, usually to different threads.
    pub(super) fn render_held_notes(&mut self, plan: &Plan) {
        // The player's own renderer holds the oversampling setting in force: `change_sounds` sets
        // it.
        let block = pool::Block::new(
            &plan.settled,
            &self.leaving,
            plan.clocks.rate,
            self.renderer.quality(),
        );
        self.pool.open(&block);
        // Every voice on this thread only in the tests that compare the two paths.
        #[cfg(test)]
        let alone = self.one_at_a_time;
        #[cfg(not(test))]
        let alone = false;
        let threads = self.pool.threads();
        let is_mine = |index: usize| alone || index % threads == threads - 1;
        let mut outstanding = 0_usize;
        for here in [false, true] {
            for (index, share) in self.shares.iter().enumerate() {
                if is_mine(index) != here {
                    continue;
                }
                let mut hand_over = |store: &mut Memories, old: Option<Leaving>, width: usize| {
                    let place = share.place;
                    let Some(slot) = store.at_mut(place) else {
                        return;
                    };
                    // The memory and the buffer are moved out and moved back, not copied.
                    // `FeedbackState` is deliberately not `Copy`, because it is about 1.5 KB and
                    // an accidental copy on this path would cost something with no sign of it in
                    // the code; a move is visible.
                    let task = pool::Task::new(share, old, slot, width);
                    match self.pool.hand_over(task, here) {
                        None => outstanding += 1,
                        Some(done) => {
                            debug_assert!(done.place == place && done.was_leaving == old.is_some());
                            done.put_back(slot);
                        }
                    }
                };
                hand_over(&mut self.remembered, None, plan.samples);
                if let Some(old) = share.leaving {
                    hand_over(&mut self.remembered_leaving, Some(old), old.within);
                }
            }
        }
        // What remains is to collect the voices as they finish. Every voice handed out comes back,
        // because no worker is given more than its return ring holds, and a worker whose voice
        // fails hands it back silent. The wait is as long as the slowest worker takes over its
        // share.
        //
        // It spins rather than sleeps, because a sleep would return later than the work does. A
        // worker for a running stream asks for the same real-time priority as this thread, and
        // where it is given it, a worker woken onto this thread's core would wait behind this
        // spin for as long as it lasted. So after a short spin the wait gives up its core between
        // polls, a system call made only on this slow path.
        let mut polls = 0_u32;
        while outstanding > 0 {
            if let Some(done) = self.pool.collect() {
                outstanding -= 1;
                self.put_back(done);
            } else if polls < SPINS_BEFORE_YIELDING {
                polls += 1;
                std::hint::spin_loop();
            } else {
                std::thread::yield_now();
            }
        }
    }

    /// Returns a rendered voice's feedback memory and buffer to the slot they came from.
    fn put_back(&mut self, done: pool::Done) {
        let store = if done.was_leaving {
            &mut self.remembered_leaving
        } else {
            &mut self.remembered
        };
        if let Some(slot) = store.at_mut(done.place) {
            done.put_back(slot);
        }
    }

    /// Sums the held notes into the block, with their key-weighted sum beside it, records each
    /// note's level for note cutoff, and crossfades any change of setting note by note.
    pub(super) fn sum_held_notes(&mut self, plan: &Plan, out: &mut [f64]) {
        let at = plan.clocks.at;
        let guard = self.notes.guard_length();
        let weighted = &mut self.weighted[..out.len()];
        for share in &self.shares {
            let Some(slot) = self.remembered.at_mut(share.place) else {
                continue;
            };
            let incoming = slot.buffer.as_slice();
            for (sample, value) in out.iter_mut().zip(incoming) {
                *sample += *value;
            }
            if plan.spreading {
                for (sample, value) in weighted.iter_mut().zip(incoming) {
                    *sample += *value * share.pan;
                }
            }
            // This note's peak, taken while its samples are at hand. Note cutoff measures a note
            // against its own peak, and a note is at its peak while its key is still down, so it
            // is taken here as well as where a released note is rendered.
            if !plan.cutoff.changes_nothing() {
                let loudest = loudest_of(incoming.get(..out.len()).unwrap_or(incoming));
                remember_how_loud(&mut slot.kept, loudest, plan.hold_settles);
            }
            // A change of setting is crossfaded here, note by note, while this note's samples are
            // at hand: the share of the incoming patch not yet faded in is taken back and the
            // outgoing patch's share added in its place, so there is no step where the setting
            // changed.
            let Some(old) = share.leaving else {
                continue;
            };
            let Some(outgoing) = self.remembered_leaving.at_mut(share.place) else {
                continue;
            };
            let outgoing = outgoing.buffer.as_slice();
            let from = self.changing_from[share.split];
            let crossing = out
                .iter_mut()
                .zip(weighted.iter_mut())
                .zip(incoming.iter().zip(outgoing))
                .take(old.within);
            for (index, ((sample, spread_sample), (new, was))) in crossing.enumerate() {
                let across = crossed_by(from, guard, at + index as u64);
                *sample -= new * (1.0 - across);
                *sample += was * (1.0 - across);
                if plan.spreading {
                    *spread_sample += (was - new) * (1.0 - across) * share.pan;
                }
            }
        }
    }

    /// Ends each split's crossfade once its ramp has run out. Without this a single movement of
    /// a control would have every voice rendered twice for the rest of the session.
    pub(super) fn finish_crossfades(&mut self, at: u64) {
        let guard = self.notes.guard_length();
        for split in Split::BOTH {
            if self.leaving[split].is_some()
                && crossed_by(self.changing_from[split], guard, at) >= 1.0
            {
                self.leaving[split] = None;
            }
        }
    }

    /// Renders the released notes on this thread and adds them to the block.
    ///
    /// A released note is the same note, rendered on with the key up. Its envelopes are given the
    /// note-off time, so the release does the shaping, and the engine's floor under an envelope
    /// segment keeps a short release from ending on a step. The note is rendered for at least the
    /// guard's length after its key comes up.
    pub(super) fn render_released_notes(&mut self, plan: &Plan, out: &mut [f64]) {
        let at = plan.clocks.at;
        let rate = plan.clocks.rate;
        let weighted = &mut self.weighted[..out.len()];
        let fade_buffer = &mut self.fade_buffer[..out.len()];
        for fade in self.notes.released() {
            let note = fade.note;
            let place = self.remembered.place_for(&note, at, plan.clocks.tune_drift);
            let Some(slot) = self.remembered.at_mut(place).map(|slot| &mut slot.kept) else {
                continue;
            };
            // Whether this note's cutoff starts, decided before it is rendered.
            if slot.closing.is_none() && starts_its_cutoff(slot, plan.cutoff, plan.sounding_total) {
                slot.closing = Some(Ramp {
                    from: at,
                    over: plan.release_over,
                    curve: plan.cutoff.curve,
                });
            }
            let shortening = slot.closing;
            let lfo_clock = plan.lfo_clock(&note);
            let acting = plan.acting_on(slot, &note, lfo_clock);
            let settled = &plan.settled[note.split];
            let voice = settled.voice(
                note.pitch,
                note.velocity,
                Some(moment_of(fade.from.saturating_sub(note.began_at), rate)),
                settled.ran_on_for(note.began_at, rate),
                acting,
            );
            self.renderer.render(
                &voice,
                rate,
                moment_of(at.saturating_sub(note.began_at), rate),
                lfo_clock,
                &mut slot.memory,
                fade_buffer,
            );
            // The cutoff ramp multiplies the release rather than replacing it: a note being cut
            // off is still a released note and still stops when its own release has run out.
            let stereo_place = spread::place_of(note.note);
            let mut loudest = 0.0_f64;
            let added = out
                .iter_mut()
                .zip(weighted.iter_mut())
                .zip(fade_buffer.iter());
            for (index, ((sample, spread_sample), rendered)) in added.enumerate() {
                let position = at + index as u64;
                let mut gain = fade.gain_at(position);
                if let Some(ramp) = shortening {
                    gain *= ramp.gain_at(position);
                }
                let value = rendered * gain;
                loudest = loudest.max(value.abs());
                *sample += value;
                if plan.spreading {
                    *spread_sample += value * stereo_place;
                }
            }
            if !plan.cutoff.changes_nothing() {
                remember_how_loud(slot, loudest, plan.hold_settles);
            }
        }
    }

    /// Applies the headroom and the master volume.
    ///
    /// Every note is scaled by [`HEADROOM`] so that a full chord fits within full scale without the
    /// output peak limiter acting. The master volume rides on the same multiplication, ramped
    /// across the block from its value at the end of the last one; at unity it is a multiplication
    /// by 1, which changes no bit. The mod wheel's Volume destination rides on it too: it is a
    /// level control and nothing else, and where Volume is not assigned it is exactly 1.
    ///
    /// The mod wheel's assignment belongs to the instrument, not to a split, so the lower split's
    /// performance settings, which carry the instrument's, are used.
    pub(super) fn apply_volume(&mut self, plan: &Plan, out: &mut [f64]) {
        let wanted = self.volume.get() * plan.applied[Split::Lower].gain;
        let from = self.volume_was;
        scale_by_volume(out, from, wanted);
        if plan.spreading {
            scale_by_volume(&mut self.weighted[..out.len()], from, wanted);
        }
        self.volume_was = wanted;
    }

    /// Keyboard spread, the chorus, the reverb and the output peak limiter, in that order. Returns
    /// whether the block has a right channel.
    pub(super) fn apply_effects(&mut self, plan: &Plan, out: &mut [f64]) -> bool {
        let samples = out.len();
        let right = &mut self.right[..samples];
        // Keyboard spread makes the two channels from the mono sum and the position-weighted sum,
        // before the chorus, so that each channel is chorused from its own input. Off and settled,
        // nothing here runs and there is no right channel.
        if plan.spreading {
            spread::apply(
                out,
                right,
                &self.weighted[..samples],
                self.spread_was,
                self.spread,
            );
        }
        self.spread_was = self.spread;

        // The chorus comes before the reverb: the chorus is part of the instrument's sound, and
        // the reverb is the space it is heard in. With keyboard spread active it processes both
        // channels; otherwise, at the opening setting, it touches nothing and there is no right
        // channel.
        let mut two_sides = if plan.spreading {
            self.chorusing.apply_to_both(out, right, self.chorus);
            true
        } else {
            self.chorusing.apply(out, right, self.chorus)
        };

        // The reverb comes after the master volume and the chorus and before the limiter, over the
        // whole instrument: the one place it can be applied once rather than per note. A reverb
        // that is on makes a right channel even when nothing above did, starting as a copy of the
        // left, and its width decides how far the right channel's tail differs from the left's.
        // Where there is no right channel the reverb is off, and its buffers are cleared, so a
        // reverb turned on later does not start with the last one's reflections.
        let reverb = self.reverb;
        let room_on = !(self.reverb_was.changes_nothing() && reverb.changes_nothing());
        if room_on && !two_sides {
            right.copy_from_slice(out);
            two_sides = true;
        }
        if two_sides {
            self.reverberation
                .apply(out, right, &self.reverb_was, &reverb);
        } else {
            self.reverberation.silence();
        }
        self.reverb_was = reverb;

        // The output peak limiter is the last stage, so that nothing the device receives exceeds
        // full scale whatever the controls are set to. Below full scale it changes nothing but the
        // timing: the output is its input delayed by the lookahead. Where the output has just
        // returned to mono, the right channel is carried for one more block, so the samples still
        // in the limiter's right delay line are played rather than dropped.
        if !two_sides && self.limiter.right_differs() {
            right.copy_from_slice(out);
            two_sides = true;
        }
        if two_sides {
            self.limiter.apply_to_both(out, right);
        } else {
            self.limiter.apply(out);
        }
        two_sides
    }

    /// Advances the clocks by what this block was rendered under.
    ///
    /// Master tuning's total grows by its factor minus one, which is exactly 0 while it is at
    /// concert pitch, so an untouched instrument accumulates exactly nothing. Every gliding note
    /// advances once for the block, after everything that read its current offset.
    pub(super) fn advance_clocks(&mut self, plan: &Plan) {
        self.tune_drift +=
            (plan.applied[Split::Lower].fixed_factor - 1.0) * count_to_f64(plan.samples);
        self.notes.travel(plan.samples, plan.whole, plan.clocks.at);
        self.whole_was = plan.whole.map(|whole| whole.to);
    }
}

/// The released notes, as the notes they were while held.
fn released_of(notes: &Notes) -> impl Iterator<Item = HeldNote> + '_ {
    notes.released().map(|fade| fade.note)
}

/// The peak absolute sample value in a buffer.
pub(super) fn loudest_of(samples: &[f64]) -> f64 {
    samples
        .iter()
        .fold(0.0_f64, |loudest, sample| loudest.max(sample.abs()))
}

/// Scales a block by the headroom and a master volume ramped from `from` to `to` across it.
///
/// An unchanged volume is one multiplication by a constant; a changed one is ramped linearly, so
/// that dragging the control is not heard as a step.
fn scale_by_volume(samples: &mut [f64], from: f64, to: f64) {
    #[expect(
        clippy::float_cmp,
        reason = "an unchanged volume is exactly the value it was; any change, however small, ramps"
    )]
    if from == to {
        let gain = HEADROOM * to;
        for sample in samples {
            *sample *= gain;
        }
    } else {
        let step = (to - from) / count_to_f64(samples.len());
        for (index, sample) in samples.iter_mut().enumerate() {
            *sample *= HEADROOM * (from + step * count_to_f64(index));
        }
    }
}
