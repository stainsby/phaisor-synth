//! Filling each block the audio device requests. `CMP.IO`'s `CAP.IO.PLAY`.
//!
//! This is the one place in the project where lateness is audible. Filling a block allocates
//! nothing: every buffer is allocated when the player is built. It takes no lock, and no step on
//! the path can fail. Its system calls are the wake-up of a render thread that has gone to sleep
//! for want of work (`pool`), made as the voice is handed over, and, where the wait for the render
//! threads outlasts its spin, a yield between polls (`block`).
//!
//! It knows nothing about audio devices. It takes a buffer the caller owns and the stream
//! position, so all of it can be tested without hardware.
//!
//! A block is filled in stages, each a method in `block`, in this order: released notes that have
//! fallen silent are dropped; each held note is described for the block; the held notes are
//! rendered across the render threads; they are summed, crossfading any change of setting;
//! released notes are rendered on this thread and added; then the master volume, keyboard
//! spread, the chorus, the reverb and the output peak limiter; and finally the clocks advance.

use phaisor_engine::chorus::{Chorus, ChorusMode};
use phaisor_engine::graph::Algorithm;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::render::{Quality, Renderer, SampleRate};
use phaisor_engine::reverb::{Reverb, ReverbSettings};

use self::block::{Leaving, Share, loudest_of};
use self::limiter::Limiter;
use self::memories::Memories;
use self::release::{fade_samples_for, release_samples_for};
use self::voice::PreparedSound;
use crate::deadline::Deadline;
use crate::events::Events;
use crate::notes::{BySplit, Message, Notes, ROOM_FOR_NOTES, Split};
use crate::perform::{Applied, Wheels};
use crate::sound::{Cutoff, Sound, Volume};

mod block;
mod cutoff;
pub mod limiter;
mod memories;
mod pool;
mod release;
mod voice;

#[cfg(test)]
mod tests;

/// The shortest a note's ending may last, in milliseconds: the guard ramp.
///
/// A note stops at whatever phase it has reached, where the waveform is generally not zero, so the
/// output would step to silence. That step is a click. A note starting needs no ramp, because every
/// prepared waveform is exactly zero at phase zero and a note starts there.
///
/// The envelopes' release owns the shape of a note's ending, and this is a floor under it, because
/// an envelope with a release of zero still ends on a step. Where the release is zero or shorter
/// than this, the ending is exactly a three-millisecond ramp.
///
/// Long enough that the step is gone and short enough that a released key still stops the note
/// when the player expects. The step it achieves is pinned by the tolerance table in this module's
/// tests.
pub const FADE_MILLISECONDS: f64 = 3.0;

/// The gain every note is scaled by so that a full chord does not reach the output peak limiter.
///
/// Measured, not derived, and the difference is about a factor of six in level.
///
/// The obvious factor is one over the number of voices: the arithmetic worst case, where every
/// note peaks at the same instant. It is safe and far too cautious: notes at different pitches
/// drift in and out of phase and largely cancel, so a full chord never comes close to it. Scaling
/// by 1/16 left the loudest 16-note chord at 0.126 of full scale, wasting most of the available
/// range.
///
/// `the_sweep_behind_the_headroom_figure` measures the peak of a full chord at the opening
/// polyphony of 16, across three chord voicings and both extremes of the oversampling range. The
/// largest unscaled peak found was 2.013, on a tight high cluster with no oversampling (measured
/// 2026-08-10). A factor of 0.4 leaves that worst case at 0.805 of full scale, with margin for a
/// voicing the sweep did not try.
///
/// Headroom is chosen over dividing by the number of notes, which would make a chord no louder than
/// one note, at a stated cost: a single note is always quieter than it could be. It covers sixteen
/// notes briefly held; a chord held for seconds, more notes, the top of the Level dial or a large
/// reverb can still go past full scale, and the output peak limiter holds those at it.
const HEADROOM: f64 = 0.4;

/// The block filler's configuration.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// The oversampling setting.
    pub quality: Quality,
    /// The sample rate the device granted.
    pub rate: SampleRate,
    /// The largest block the device will request.
    pub largest_block: usize,
}

/// The number of threads the voices of one block are rendered across on this machine, given by
/// [`threads_for`] from the number of cores the machine reports, taken as one where it cannot say.
/// Read once, when a player is built, because asking is a system call.
fn workers() -> usize {
    threads_for(std::thread::available_parallelism().map_or(1, std::num::NonZeroUsize::get))
}

/// The number of threads the voices of one block are rendered across on a machine reporting
/// `cores` cores: one fewer than the cores, never fewer than one, and at most eight.
///
/// One core is always left free of rendering. Every thread rendering a running stream's notes, the
/// audio thread included, asks for real-time priority, and under a heavy load a block's notes keep
/// every one of them busy, so one per core would leave the interface and the rest of the desktop
/// almost no processor. A machine of four cores renders on the calling thread and two render
/// threads; one of one or two cores renders on the calling thread alone. The calling thread renders
/// its own share of the notes rather than only waiting, so this is the total, not the number of
/// extra threads.
fn threads_for(cores: usize) -> usize {
    /// At the opening polyphony, more threads than this gain nothing. Measured in the runs that
    /// give the figures in [`crate::notes::Polyphony`], on the same machine and with it otherwise
    /// idle, at the default oversampling setting: sixteen notes took 2.7 ms on one thread, 0.68 ms
    /// on four and 0.35 ms on eight, and between 0.32 and 0.35 ms on 12, 16, 24 or 32; 128 notes
    /// took 2.4 ms on sixteen threads against 2.8 ms on eight, within the block's 10.7 ms either
    /// way. At the highest setting sixteen kept 128 notes within the block, at 55% and 75%, where
    /// eight did not, and did so in eight of the nine runs with other work on the machine. Eight
    /// stays the most because 128 notes are not promised (`ST.PLAY.12`), and sixteen threads at
    /// real-time priority would take sixteen cores from everything else the machine is doing.
    const MOST: usize = 8;
    cores.saturating_sub(1).clamp(1, MOST)
}

/// The upper split's patch as the player holds it: its own patch, with the lower patch's
/// performance control settings.
///
/// Pitch bend, the mod wheel and master tuning belong to the instrument, not to a patch, so every
/// note is bent, tuned and given its mod wheel depth alike, whichever split it is on. It also
/// keeps a fixed-frequency operator's phase correction counted against the master tuning that
/// made the running total: the lower patch's (`voice::Carry`).
fn on_the_upper_split(lower: &Sound, upper: &Sound) -> Sound {
    Sound {
        performance: lower.performance,
        ..*upper
    }
}

/// Renders the samples for whatever is sounding.
///
/// Built once, before any audio is produced. Everything it will need is allocated here.
pub struct Player {
    /// Renders released notes, on the calling thread.
    renderer: Renderer,
    /// Renders every voice on the calling thread, for the tests that compare the two paths.
    #[cfg(test)]
    one_at_a_time: bool,
    /// The render threads, started once when the player is built.
    ///
    /// Every voice is independent of every other, so the voices of one block can be rendered in
    /// parallel on different cores. See `pool`.
    pool: pool::Pool,
    /// Each held note's part in the block being filled. Allocated with room for every note that
    /// can be held, so that filling it never allocates.
    shares: Vec<Share>,
    notes: Notes,
    /// The patch in force on each split.
    ///
    /// Every note carries its split, decided at note-on. With no split every new note is on the
    /// lower split, and the upper split's patch serves only notes begun before the split was
    /// turned off.
    patches: BySplit<PreparedSound>,
    /// The outgoing setting, while a change is being crossfaded.
    ///
    /// A change cannot simply be applied. Swapping the waveform between one block and the next
    /// makes the output jump, the same step an abrupt note ending makes, heard as a click. Moving a
    /// control quickly makes many such changes in a row: a burst of clicks.
    leaving: BySplit<Option<PreparedSound>>,
    /// The stream position at which the change began, for each split.
    changing_from: BySplit<u64>,
    rate: SampleRate,
    largest_block: usize,
    /// The positions of pitch bend and the mod wheel. The sustain pedal belongs to the note
    /// keeper, because it decides when a note ends.
    wheels: Wheels,
    /// Master tuning's running total: how far it has stretched or compressed time, in samples.
    ///
    /// One total for the instrument, because master tuning is the same for every note. See
    /// `voice::Carry`.
    tune_drift: f64,
    /// The instrument-wide pitch offset at the end of the last block, in octaves, one for each
    /// split.
    ///
    /// Pitch bend and master tuning, ramped across a block rather than applied whole. A pitch bend
    /// wheel sends a message every few milliseconds and this path reads it once a block, so
    /// applying the new value to the whole block steps the pitch at the block boundary: measured
    /// at six hundred times the signal's own largest step, at the speed a hand really moves the
    /// wheel. Ramping costs one block of latency and removes the step.
    ///
    /// 0 while there is no pitch bend and the instrument is at concert pitch.
    whole_was: BySplit<f64>,
    /// A released note's samples, before its ramps are applied.
    fade_buffer: Vec<f64>,
    /// The master volume at the end of the last block.
    ///
    /// Held so that a change is ramped across a block rather than applied at its boundary.
    /// Dragging the control produces a new value every few milliseconds, and a step between two
    /// samples is a click.
    volume_was: f64,
    /// The master volume setting.
    ///
    /// Held here rather than in the prepared patch, for the reason given for the chorus: it is
    /// applied to the sum of every note, and ramps its own change.
    volume: Volume,
    /// The reverb setting, held here for the same reason as the master volume.
    reverb: ReverbSettings,
    /// The running reverb, sized for the granted sample rate.
    ///
    /// Applied after the whole block is summed and scaled, because it processes the instrument's
    /// output rather than any one note. Stereo: one reverberator per channel, with a width. At the
    /// opening setting it is bypassed entirely, so it costs nothing until turned on.
    reverberation: Reverb,
    /// The reverb settings at the end of the last block, so a change is ramped rather than
    /// stepped.
    reverb_was: ReverbSettings,
    /// The chorus setting.
    ///
    /// Held here rather than in the prepared patch: a change of chorus is not a change of patch,
    /// so it must not make every voice render twice for a few milliseconds while a crossfade runs.
    /// It is applied at once, and the chorus ramps its own change.
    chorus: ChorusMode,
    /// The running chorus.
    ///
    /// One of three stages where the instrument becomes stereo, with keyboard spread before it and
    /// the reverb after it. With all three off the output is mono.
    chorusing: Chorus,
    /// The right channel, filled only while keyboard spread, the chorus or the reverb produces
    /// stereo. Sized for the largest block, so that turning any of them on allocates nothing.
    right: Vec<f64>,
    /// Whether the last block produced a right channel.
    ///
    /// Read by the device callback, so that with keyboard spread, the chorus and the reverb off the
    /// output is written as mono, copied to every device channel.
    has_right: bool,
    /// The keyboard spread setting now. Applied at once and ramped by the spread itself.
    spread: Spread,
    /// The keyboard spread at the end of the last block, so a change is ramped across the block.
    spread_was: Spread,
    /// Every note summed weighted by its key position, beside the mono sum: the second input of
    /// keyboard spread.
    weighted: Vec<f64>,
    /// Each note's bookkeeping, feedback memory included, and the buffer it is rendered into.
    ///
    /// A buffer per note rather than one shared, so that voices can be rendered in parallel. Kept
    /// with the note's slot, because a note holds its slot for as long as it produces output, and
    /// the slot is unique to it.
    remembered: Memories,
    /// The same, for the outgoing patch during a crossfade. A separate set because the same note
    /// is rendered twice during a change, under two settings, and one feedback loop cannot be
    /// stepped forward twice for the same moment.
    remembered_leaving: Memories,
    /// Note cutoff's settings.
    ///
    /// Held here rather than in the prepared patch, for the reason given for the chorus. At
    /// [`Cutoff::OFF`] no level is tracked and no gain applied; what remains is a few comparisons a
    /// block.
    cutoff: Cutoff,
    /// The peak sample of the whole instrument in the previous block, before master volume, the
    /// chorus and the reverb.
    ///
    /// The previous block rather than this one, because a note's ramp has to start before the
    /// block it is in is rendered. That is the one block of latency the masking trigger costs.
    ///
    /// Before master volume, so that it is on the same scale as the notes it is compared against:
    /// comparing a scaled total against an unscaled note would make the threshold move with the
    /// volume control.
    sounding_total: f64,
    /// The output peak limiter, the last stage: nothing the device receives exceeds full scale.
    limiter: Limiter,
}

/// What a reader of a log wants of a player: its rate, its block, its threads and how many notes it
/// is producing, not the megabytes of buffers and memory it holds for them.
impl std::fmt::Debug for Player {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Player")
            .field("rate", &self.rate)
            .field("largest_block", &self.largest_block)
            .field("pool", &self.pool)
            .field("notes_producing_output", &self.notes_producing_output())
            .finish_non_exhaustive()
    }
}

impl Player {
    /// A player for one patch on the whole keyboard.
    ///
    /// Every allocation happens here. The buffers, including the renderer's, are sized for the
    /// largest block the device will request, so that filling a block never allocates.
    #[must_use]
    pub fn new(settings: Settings, sound: &Sound) -> Self {
        Self::with_splits(settings, sound, sound)
    }

    /// A player for a split keyboard, with a patch on each split. Every instrument setting is the
    /// lower patch's, the performance control settings included; of the upper only the patch is
    /// read.
    ///
    /// Both splits are set here rather than one being changed afterwards, because a change is
    /// crossfaded over a few milliseconds, which is right for a player turning a control and wrong
    /// for an instrument that has not produced any output yet.
    ///
    /// Its render threads ask for no priority: this is the player for rendering that is not
    /// keeping up with a device. A player filling a running stream is [`Self::for_stream`].
    #[must_use]
    pub fn with_splits(settings: Settings, lower: &Sound, upper: &Sound) -> Self {
        Self::for_stream(settings, lower, upper, None)
    }

    /// A player for a split keyboard filling a running stream's blocks: as [`Self::with_splits`],
    /// with each render thread asking for real-time priority as it starts, against the stream's
    /// [`Deadline`], and counted there where it is refused. A stream without one, which is what
    /// [`crate::audio::open`] gives for ALSA's null output, asks for nothing.
    #[must_use]
    pub fn for_stream(
        settings: Settings,
        lower: &Sound,
        upper: &Sound,
        deadline: Option<&Deadline>,
    ) -> Self {
        let largest_block = settings.largest_block.max(1);
        let patches = BySplit::new(
            PreparedSound::of(lower),
            PreparedSound::of(&on_the_upper_split(lower, upper)),
        );
        let mut notes = Notes::new(fade_samples_for(settings.rate), settings.rate);
        for split in Split::BOTH {
            notes.set_release(split, release_samples_for(&patches[split], settings.rate));
        }
        notes.split_keyboard_at(lower.split_point);
        notes.choose_how_many(lower.polyphony.get(), 0);
        notes.glide_like(lower.glide);
        Self {
            // Starting at the current volume, not at silence: ramping from zero would fade the
            // instrument in over its first block every time it started. The wheels' effect is part
            // of the current volume, so an instrument with the mod wheel assigned to Volume opens
            // at the wheel's level rather than ramping towards it.
            volume_was: lower.volume.get() * lower.performance.applied(Wheels::AT_REST).gain,
            volume: lower.volume,
            reverb: lower.reverb,
            reverberation: Reverb::new(settings.rate),
            reverb_was: lower.reverb,
            chorus: lower.chorus,
            chorusing: Chorus::new(settings.rate),
            right: vec![0.0; largest_block],
            has_right: false,
            spread: lower.spread,
            spread_was: lower.spread,
            weighted: vec![0.0; largest_block],
            renderer: Renderer::new(settings.quality, largest_block),
            #[cfg(test)]
            one_at_a_time: false,
            pool: pool::Pool::new(workers(), settings.quality, largest_block, deadline),
            shares: Vec::with_capacity(ROOM_FOR_NOTES),
            notes,
            patches,
            leaving: BySplit::both(None),
            changing_from: BySplit::both(0),
            rate: settings.rate,
            largest_block,
            wheels: Wheels::AT_REST,
            tune_drift: 0.0,
            // No pitch bend and concert pitch until a control moves, and log2(1) is 0.
            whole_was: BySplit::both(0.0),
            fade_buffer: vec![0.0; largest_block],
            remembered: Memories::new(ROOM_FOR_NOTES * 2, largest_block),
            remembered_leaving: Memories::new(ROOM_FOR_NOTES * 2, largest_block),
            cutoff: lower.cutoff,
            // Nothing has sounded yet, so nothing is masking anything.
            sounding_total: 0.0,
            limiter: Limiter::new(settings.rate),
        }
    }

    /// Changes the whole instrument to one patch on both splits, as [`Self::new`] builds it:
    /// [`Self::change_sounds`] with the same patch on each.
    ///
    /// implements: CAP.IO.PLAY
    pub fn change_sound(&mut self, sound: &Sound, at: u64) {
        self.change_sounds(sound, sound, at);
    }

    /// Changes each split's patch, and every instrument setting, without a click. Every instrument
    /// setting is the lower patch's, the performance control settings included, as in
    /// [`Self::with_splits`].
    ///
    /// Criterion 4 of `ST.WAVEFORM.01`: moving a control quickly must not produce a click, a thump
    /// or a gap. A change of patch is crossfaded over the same short ramp that guards a note's
    /// ending: the outgoing patch fades out as the incoming one fades in, so the output has no
    /// step. A change arriving while another is still crossfading takes over from where it is,
    /// rather than being queued or refused, because dragging a control produces a stream of
    /// changes.
    ///
    /// The instrument settings that change how a patch is rendered rather than the patch
    /// (oversampling, polyphony, glide, the master volume, the chorus, keyboard spread, the reverb,
    /// note cutoff and the split point) are applied at once, not crossfaded: a change to one is not
    /// a change of patch and must not make every voice render twice for a few milliseconds. Each is
    /// click-free in its own way, said below.
    ///
    /// Each split is given its own patch whether or not the keyboard is split. With no split every
    /// new note is on the lower split, and a note still sounding on the upper split, begun before
    /// the split was turned off, goes on with the patch it began with (`ST.PLAY.15`'s fifth
    /// criterion); giving that split the lower patch would crossfade the note through a patch it
    /// never played.
    ///
    /// implements: CAP.IO.PLAY
    pub fn change_sounds(&mut self, lower: &Sound, upper: &Sound, at: u64) {
        // Oversampling reaches the renderer for released notes here, and the render threads with
        // the next block they are sent. It allocates nothing: every renderer's buffers are sized
        // for the highest setting when it is built.
        if self.renderer.quality() != lower.quality {
            self.renderer.set_quality(lower.quality);
        }
        // Lowered below the number sounding, the note keeper steals the oldest notes through the
        // ordinary release, so nothing clicks.
        if self.notes.limit() != lower.polyphony.get() {
            self.notes.choose_how_many(lower.polyphony.get(), at);
        }
        // Glide decides where the next note begins; a note already sounding is unaffected.
        if self.notes.glide() != lower.glide {
            self.notes.glide_like(lower.glide);
        }
        // The master volume, the chorus, keyboard spread and the reverb process the sum of every
        // note and ramp their own change.
        self.volume = lower.volume;
        self.chorus = lower.chorus;
        self.spread = lower.spread;
        self.reverb = lower.reverb;
        // Note cutoff decides when a note stops rendering, not what the patch is. The instrument's
        // total is reset as it is turned on: it is written only while note cutoff is on, so
        // turning it off and on again would otherwise compare a note against whatever the
        // instrument was producing when it was last on.
        if self.cutoff.changes_nothing() && !lower.cutoff.changes_nothing() {
            self.sounding_total = 0.0;
        }
        self.cutoff = lower.cutoff;
        // Notes already sounding keep the split they began on.
        if self.notes.split_point() != lower.split_point {
            self.notes.split_keyboard_at(lower.split_point);
        }
        self.change_patch(Split::Lower, lower, at);
        self.change_patch(Split::Upper, &on_the_upper_split(lower, upper), at);
    }

    /// Changes one split's patch, crossfading over the same short ramp as any other change.
    fn change_patch(&mut self, split: Split, sound: &Sound, at: u64) {
        let next = PreparedSound::of(sound);
        if next == self.patches[split] {
            return;
        }
        // The outgoing setting is the current one. Mid-change that is the incoming setting of the
        // change in progress; taking that change's outgoing setting instead would step back to
        // where it started.
        //
        // The feedback state of this split's notes is carried across with it. The outgoing patch
        // is rendered for a few more milliseconds, and starting its feedback loops from silence
        // would put a step in the very signal that is there to prevent one. This copies the
        // bookkeeping of each of this split's notes producing output, about 1.6 KB a note, and
        // allocates nothing: the slots were allocated when the player was built. The other
        // split's notes are not touched, because a crossfade of theirs may still be running.
        self.remembered
            .copy_into(&mut self.remembered_leaving, split);
        self.leaving[split] = Some(self.patches[split]);
        self.changing_from[split] = at;
        self.patches[split] = next;
        self.notes
            .set_release(split, release_samples_for(&next, self.rate));
    }

    /// The algorithm in force on the lower split.
    ///
    /// This is what makes `CAP.UI.ALGORITHM.WIRE`'s guarantee, that the algorithm drawn is the one
    /// playing, checkable from outside the interface.
    #[must_use]
    pub fn algorithm(&self) -> Algorithm {
        self.patches[Split::Lower].algorithm
    }

    /// Whether a change of setting is still crossfading. Rendering the outgoing patch as well is
    /// the cost of a smooth change, and it must stop when the change is done.
    #[cfg(test)]
    pub(crate) fn is_easing_a_change(&self) -> bool {
        Split::BOTH
            .into_iter()
            .any(|split| self.leaving[split].is_some())
    }

    /// The note keeper, for the tests that read it directly.
    #[cfg(test)]
    pub(crate) const fn notes(&self) -> &Notes {
        &self.notes
    }

    /// How many notes are producing output: those sounding, and those still in their release.
    ///
    /// What a block costs grows with this number, so it is the one to watch when measuring how
    /// many notes a passage keeps alive.
    #[must_use]
    pub fn notes_producing_output(&self) -> usize {
        self.notes.held().count() + self.notes.released().count()
    }

    /// The delay, in samples, the player adds to every sample whatever is played: the output peak
    /// limiter's lookahead.
    ///
    /// A caller rendering offline drops this many samples from the start of the output when its
    /// first sample must be the moment the note began, as when the render is compared with another
    /// window by window.
    #[must_use]
    pub const fn delay_in_samples(&self) -> usize {
        self.limiter.delay_in_samples()
    }

    /// The largest block the player fills, in samples: the one it was built for, and never less
    /// than one. A longer buffer is filled with silence past it.
    ///
    /// A caller rendering offline fills blocks of this size, as the device requests them.
    #[must_use]
    pub const fn largest_block(&self) -> usize {
        self.largest_block
    }

    /// Renders every voice on the calling thread, however many cores the machine has, so a test
    /// can show that rendering in parallel changes no sample.
    #[cfg(test)]
    pub(crate) const fn one_thread_for_checking(&mut self) {
        self.one_at_a_time = true;
    }

    /// Renders across a stated number of threads, counting the calling one, however many cores
    /// the machine has, for the tests of the one- and two-worker pools a many-core machine never
    /// builds.
    #[cfg(test)]
    pub(crate) fn threads_for_checking(&mut self, across: usize) {
        self.pool = pool::Pool::new(across, self.renderer.quality(), self.largest_block, None);
    }

    /// The capacities of the player's growable buffers: every note's in both stores, added
    /// together, and the released notes'. A test confirms none grew. The renderers' buffers are
    /// boxed slices, which cannot grow.
    #[cfg(test)]
    pub(crate) fn buffer_capacities(&self) -> (usize, usize) {
        (
            self.remembered.buffer_capacity() + self.remembered_leaving.buffer_capacity(),
            self.fade_buffer.capacity(),
        )
    }

    /// The largest latency, in samples, this component adds between a message arriving and the
    /// first sample it affects.
    ///
    /// A message that arrives while a block is being filled waits for the next one, because a
    /// block is never half-changed, and the output peak limiter delays everything by its
    /// lookahead. The device adds its own latency on top, which this number does not include.
    #[cfg(test)]
    pub(crate) const fn worst_delay_in_samples(&self) -> usize {
        self.largest_block + self.limiter.delay_in_samples()
    }

    /// Fills a block.
    ///
    /// Takes the buffer the caller owns and the stream position, in samples since the stream
    /// opened. Every element of the buffer is written.
    ///
    /// All waiting messages are applied first, as at the start of this block. That is what makes
    /// a key press reach a block whole: the block is rendered from one settled state, and a
    /// message that arrives during rendering waits for the next block.
    ///
    /// Allocates nothing, takes no lock, and has no step that can fail.
    ///
    /// implements: CAP.IO.PLAY
    /// uses: CAP.IO.NOTES
    /// uses: CAP.ENGINE.RENDER.BLOCK
    pub fn fill(&mut self, out: &mut [f64], at: u64, events: &Events) {
        while let Some(message) = events.pop() {
            self.apply(message, at);
        }
        self.notes.retire_finished_fades(at);
        self.fill_without_reading_messages(out, at);
    }

    /// Fills a block without reading the queue, for a caller that has already applied the
    /// messages itself.
    ///
    /// Used by the tests that drive the note keeper directly, and by [`Self::fill`].
    ///
    /// Note cutoff runs inside this and is `CAP.IO.CUTOFF`, which its own functions mark; this
    /// function does not also carry that marker, because one `uses:` list above two capabilities
    /// would satisfy both at once, so neither could be checked.
    ///
    /// implements: CAP.IO.PLAY
    /// uses: CAP.IO.CUTOFF
    /// uses: CAP.ENGINE.RENDER.BLOCK
    /// uses: CAP.ENGINE.CHORUS.APPLY
    /// uses: CAP.ENGINE.REVERB.APPLY
    /// uses: CAP.ENGINE.RENDER.SPREAD
    /// uses: CAP.ENGINE.WAVE.PREPARE
    pub fn fill_without_reading_messages(&mut self, out: &mut [f64], at: u64) {
        let samples = out.len().min(self.largest_block);
        let plan = self.plan(samples, at);
        self.retire_silent_notes(at);
        // A block longer than the player was built for is not grown into: the tail is silence,
        // because growing a buffer here would allocate.
        let (out, beyond) = out.split_at_mut(samples);
        beyond.fill(0.0);
        if out.is_empty() {
            return;
        }
        // Every voice is rendered separately and the results are summed. The renderer renders one
        // algorithm per call, so a chord cannot be requested any other way, and the cost of a
        // block grows in proportion to the notes sounding.
        out.fill(0.0);
        if plan.spreading {
            self.weighted[..samples].fill(0.0);
        }
        self.describe_held_notes(&plan);
        self.render_held_notes(&plan);
        self.sum_held_notes(&plan, out);
        self.finish_crossfades(at);
        self.render_released_notes(&plan, out);
        // The instrument's peak, kept for the next block's masking trigger. Taken here, after every
        // note has been summed and before anything is scaled, the one point where the sum is on
        // the same scale as the notes in it.
        if !plan.cutoff.changes_nothing() {
            self.sounding_total = loudest_of(out);
        }
        self.apply_volume(&plan, out);
        self.has_right = self.apply_effects(&plan, out);
        self.advance_clocks(&plan);
    }

    /// The right channel of the last block, or `None` where the output is mono.
    ///
    /// `None` is the ordinary case and means there is no right channel, not that it is silent. The
    /// device callback then copies the mono output to every channel.
    #[must_use]
    pub fn right_side(&self) -> Option<&[f64]> {
        self.has_right.then_some(self.right.as_slice())
    }

    /// The current positions of pitch bend and the mod wheel.
    ///
    /// A control message that arrives with nothing sounding changes no sample and is remembered
    /// for the next note, because the player holds the position rather than any note:
    /// `a_control_with_nothing_sounding_is_remembered`. `ST.PLAY.17` asks for them to be shown.
    #[must_use]
    pub const fn wheels(&self) -> Wheels {
        self.wheels
    }

    /// Applies one message directly, without going through the ring buffer: for a caller not using
    /// a real keyboard, and for tests.
    ///
    /// Each message goes to whichever part owns the state it carries. Pitch bend and the mod wheel
    /// change nothing about which notes exist, so they are held here and read once a block;
    /// everything else changes when a note begins or ends, which belongs to the note keeper.
    ///
    /// implements: CAP.IO.PERFORM
    /// uses: CAP.IO.NOTES
    pub fn apply(&mut self, message: Message, at: u64) {
        match message {
            Message::Bend { position } => self.wheels.bend_to(position),
            Message::Modulation { position } => self.wheels.modulate_to(position),
            other => self.notes.apply(other, at),
        }
    }

    /// The current effect of the performance controls, the same on every note whichever split it
    /// is on: the one place that says whether the controls are changing anything.
    #[must_use]
    pub fn applied(&self) -> Applied {
        self.patches[Split::Lower].performance.applied(self.wheels)
    }
}
