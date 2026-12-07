//! A pool of render threads, started once rather than once a block.
//!
//! Every voice in a block is independent of every other, so voices can be rendered in parallel,
//! which is what lets this instrument sound 128 notes. The threads are started once, when the
//! player is built, because starting a thread allocates, and the audio thread must never
//! allocate: the allocation can take unbounded time, and a late block is an audible dropout.
//!
//! Work crosses between threads without a lock, without allocating and without blocking. Each
//! worker has three ring buffers (`rtrb`): one carrying blocks to it, one carrying voices to it,
//! and one carrying finished voices back. A ring is fixed memory allocated when the pool is built,
//! and a push or pop is a handful of instructions with no waiting; each publishes its slot with a
//! release store of its position and reads the other side's with an acquire load, so what a worker
//! pops was written in full before it could see it.
//!
//! The samples never cross: a buffer is handed over and handed back, which moves a pointer rather
//! than copying. What is copied is one voice's description and its feedback memory, about 2 KB.
//! The block's patches, the settled and the outgoing one on each split, cross once a block rather
//! than once a voice, on a ring of their own so that a voice's slot is not sized for them. The
//! oversampling setting crosses with the patches, so a change of setting reaches every thread's
//! renderer by the same route and at the same block as a change of patch.
//!
//! A block is pushed to a worker immediately before the first voice that needs it, and the voice
//! names its block by number. The two pushes are ordered on this thread, and the worker's acquiring
//! pop of the voice makes every write before it visible, the block's push included, so the block
//! is always there when the worker looks for it. A worker given no voices for a block is sent
//! nothing, so its block ring never fills with blocks nobody will take.
//!
//! The calling thread renders its own share of the voices, after handing out the workers' and
//! before collecting them, rather than only waiting; beside one render thread that halves the
//! block. A pool of one thread, which is what a machine of one or two cores is given, has no
//! workers and renders every voice on the calling thread.
//!
//! The calling thread waits for every voice it handed out before the block can go to the device,
//! so a worker delayed is the block delayed. A pool rendering for a running stream is given its
//! [`Deadline`], and each worker asks for real-time priority as it starts, so that another program
//! on a busy machine cannot take its core while it holds a voice.

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle, Thread};

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::render::{Quality, Renderer, SampleRate};

use super::memories::Slot;
use super::{Leaving, PreparedSound, Share};
use crate::deadline::Deadline;
use crate::notes::BySplit;

#[cfg(test)]
mod tests;

/// Everything about a block that is the same for every voice in it.
///
/// Sent once a block to each worker that is given voices, not once a voice, because it is by far
/// the largest item that crosses and almost none of it changes from one voice to the next.
#[derive(Debug, Clone, Copy)]
pub(super) struct Block {
    /// The block's number, counted by [`Pool::open`], which each voice names.
    number: u64,
    /// The settled patch on each split.
    pub(super) settled: BySplit<PreparedSound>,
    /// The outgoing patch on each split, while a change of patch or setting crossfades.
    pub(super) leaving: BySplit<Option<PreparedSound>>,
    /// The sample rate in use.
    pub(super) rate: SampleRate,
    /// The oversampling setting every voice of the block is rendered at.
    ///
    /// Sent with every block rather than once when it changes. A worker is sent only the blocks it
    /// is given voices for, so a one-off message could reach it blocks late, or never; carried
    /// here, it is in force for the first voice of the first block after the change, on every
    /// thread, as the setting is for the released notes the player renders itself.
    pub(super) quality: Quality,
}

/// One voice's share of a block, with the feedback memory and buffer it needs.
#[derive(Debug)]
pub(super) struct Task {
    /// The number of the block this voice belongs to.
    block: u64,
    /// The voice, and its slot.
    share: Share,
    /// Which patch this task renders: `None` for the settled one, or the outgoing one of a
    /// crossfade.
    old: Option<Leaving>,
    /// The voice's feedback memory, handed over and handed back.
    memory: FeedbackState,
    /// The buffer to render into, handed over and handed back.
    buffer: Vec<f64>,
    /// How many samples of that buffer to fill.
    width: usize,
    /// For the tests: render this voice by panicking, as a fault in the renderer would.
    #[cfg(test)]
    fails: bool,
}

impl Block {
    /// The block for these patches, at this rate and oversampling setting.
    pub(super) const fn new(
        settled: &BySplit<PreparedSound>,
        leaving: &BySplit<Option<PreparedSound>>,
        rate: SampleRate,
        quality: Quality,
    ) -> Self {
        Self {
            number: 0,
            settled: *settled,
            leaving: *leaving,
            rate,
            quality,
        }
    }
}

impl Task {
    /// A task rendering `width` samples of a voice, moving the feedback memory and the buffer out
    /// of the note's slot. [`Done`] carries them back.
    pub(super) fn new(share: &Share, old: Option<Leaving>, slot: &mut Slot, width: usize) -> Self {
        Self {
            block: 0,
            share: *share,
            old,
            memory: std::mem::take(&mut slot.kept.memory),
            buffer: std::mem::take(&mut slot.buffer),
            width,
            #[cfg(test)]
            fails: false,
        }
    }

    /// The memory and buffer handed back as they now are.
    fn done(self) -> Done {
        let Self {
            share,
            old,
            memory,
            buffer,
            ..
        } = self;
        Done {
            place: share.place,
            was_leaving: old.is_some(),
            memory,
            buffer,
        }
    }

    /// Hands the memory and buffer back unrendered, the buffer silent: for a voice that cannot be
    /// rendered, so that the caller still gets its slot back.
    fn silent(mut self) -> Done {
        if let Some(samples) = self.buffer.get_mut(..self.width) {
            samples.fill(0.0);
        }
        self.done()
    }
}

/// A finished task on its way back.
#[derive(Debug)]
pub(super) struct Done {
    /// The slot these belong to, in the store that `was_leaving` selects.
    pub(super) place: usize,
    /// True where this is the outgoing patch of a crossfade rather than the settled one.
    pub(super) was_leaving: bool,
    /// The feedback memory as the voice left it.
    memory: FeedbackState,
    /// The buffer holding the rendered samples.
    pub(super) buffer: Vec<f64>,
}

impl Done {
    /// Moves the feedback memory and the buffer back into the slot they were taken from.
    pub(super) fn put_back(self, slot: &mut Slot) {
        slot.kept.memory = self.memory;
        slot.buffer = self.buffer;
    }
}

/// One worker's ring buffers and thread.
struct Worker {
    /// Whether this worker has already been sent the block being rendered.
    told: bool,
    /// The voices given to this worker and not yet collected from it: waiting in its outgoing
    /// ring, being rendered, or finished and waiting in its return ring.
    ///
    /// Never more than [`RING`], the return ring's length, which is what makes the worker's push
    /// of a finished voice unable to fail. Bounding the outgoing ring alone does not: the calling
    /// thread hands out every voice of a block before it collects any, so a worker that keeps
    /// emptying its outgoing ring can finish more voices than its return ring holds.
    holding: usize,
    /// Blocks going out to it.
    blocks: rtrb::Producer<Block>,
    /// Voices going out to it.
    out: rtrb::Producer<Task>,
    /// Finished work coming back.
    back: rtrb::Consumer<Done>,
    /// Its thread, so it can be unparked.
    thread: Thread,
    /// Its join handle, kept so that dropping the pool waits for it to exit.
    handle: Option<JoinHandle<()>>,
}

/// A pool of render threads, started once when the player is built.
pub(super) struct Pool {
    workers: Vec<Worker>,
    /// The block being rendered, sent to each worker with its first voice of that block.
    block: Option<Block>,
    /// The number the next block opened is given.
    next_block: u64,
    /// The renderer the calling thread uses for its own share.
    mine: Renderer,
    /// The worker the next voice goes to.
    next: usize,
    /// Set when the pool is dropped, so the workers exit.
    stopping: Arc<AtomicBool>,
}

impl std::fmt::Debug for Pool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pool")
            .field("workers", &self.workers.len())
            .finish_non_exhaustive()
    }
}

/// The number of voices one worker's ring holds before the calling thread renders the voice
/// itself, and the most a worker holds uncollected, counting those it has finished.
///
/// Correctness does not depend on this number: a worker whose ring is full, or that holds this
/// many, is passed over for the next, and only where none has room does the calling thread render
/// the voice, which is slower and never wrong. Sized for the worst case with two or more workers:
/// the most voices that can sound, each possibly rendered twice during a crossfade, shared between
/// the threads. A single worker in a full crossfade hands the excess back to the calling thread.
const RING: usize = 96;

/// The number of blocks one worker's block ring holds.
///
/// A worker takes a block when it takes the first voice that names it, and every voice of a block
/// is collected before the next block opens, so at most one block waits in the ring at a time; the
/// rest is margin.
const BLOCKS: usize = 4;

/// How many times a worker polls an empty ring before parking.
///
/// A parked worker costs the calling thread an unpark, which is a system call, but on the calling
/// thread's terms, as each voice is handed over and before it renders its own share, rather than
/// mid-render. A worker that never parks burns a core doing nothing. This is the compromise, and
/// the number is an estimate, not a measurement: some tens of microseconds of polling.
const LOOKS_BEFORE_SLEEPING: u32 = 2_000;

impl Pool {
    /// A pool with `across` threads in all, counting the calling one. The player passes one fewer
    /// than the cores the machine reports, at least one and at most eight (`threads_for`). With a
    /// `deadline`, each worker asks for real-time priority as it starts.
    ///
    /// Every allocation happens here. The ring buffers, the workers' renderers and their threads
    /// are all created now; rendering a block allocates nothing. A thread the system refuses to
    /// start is left out, and the notes are dealt among the threads that did start.
    pub(super) fn new(
        across: usize,
        quality: Quality,
        block: usize,
        deadline: Option<&Deadline>,
    ) -> Self {
        let stopping = Arc::new(AtomicBool::new(false));
        let workers = (1..across.max(1))
            .filter_map(|number| start_worker(number, quality, block, &stopping, deadline))
            .collect();
        Self {
            workers,
            block: None,
            next_block: 0,
            mine: Renderer::new(quality, block),
            next: 0,
            stopping,
        }
    }

    /// The number of threads rendering voices, the calling thread included: one more than the
    /// render threads the system agreed to start.
    pub(super) fn threads(&self) -> usize {
        self.workers.len() + 1
    }

    /// Starts a block.
    ///
    /// Nothing is sent here. Each worker is sent the block the first time it is given one of that
    /// block's voices, so a worker given no voices is sent nothing and its block ring does not
    /// fill with blocks it will never take.
    pub(super) fn open(&mut self, block: &Block) {
        self.block = Some(Block {
            number: self.next_block,
            ..*block
        });
        self.next_block = self.next_block.wrapping_add(1);
        for worker in &mut self.workers {
            worker.told = false;
        }
    }

    /// Hands one voice to a worker, or renders it here where none can take it, or wherever `alone`
    /// asks for this voice to be rendered here, as the player does for the calling thread's own
    /// share.
    ///
    /// Returns the finished voice where it was rendered here, and `None` where a worker has it:
    /// collect it with [`Pool::collect`].
    pub(super) fn hand_over(&mut self, task: Task, alone: bool) -> Option<Done> {
        let task = if alone { task } else { self.give(task)? };
        Some(match &self.block {
            Some(block) => produce(&mut self.mine, block, task),
            None => task.silent(),
        })
    }

    /// Hands one voice to a worker, or returns it where none can take it.
    fn give(&mut self, mut task: Task) -> Option<Task> {
        let Some(block) = self.block else {
            return Some(task);
        };
        task.block = block.number;
        let count = self.workers.len();
        for _ in 0..count {
            let which = self.next % count;
            self.next = self.next.wrapping_add(1);
            let Some(worker) = self.workers.get_mut(which) else {
                continue;
            };
            // A worker holding as many voices as its return ring has room for is given no more
            // until some are collected, so that none it finishes can be turned away.
            if worker.holding >= RING || worker.out.is_full() {
                continue;
            }
            // The block goes ahead of the first voice that needs it. Where there is no room for it,
            // this worker is skipped rather than sent a voice without its block.
            if !worker.told {
                if worker.blocks.push(block).is_err() {
                    continue;
                }
                worker.told = true;
            }
            match worker.out.push(task) {
                Ok(()) => {
                    worker.holding += 1;
                    worker.thread.unpark();
                    return None;
                }
                Err(rtrb::PushError::Full(back)) => task = back,
            }
        }
        Some(task)
    }

    /// Takes one finished voice back, or `None` where none is ready yet.
    pub(super) fn collect(&mut self) -> Option<Done> {
        self.workers.iter_mut().find_map(|worker| {
            let done = worker.back.pop().ok()?;
            worker.holding = worker.holding.saturating_sub(1);
            Some(done)
        })
    }
}

/// Starts one render thread, or `None` where the system refuses one.
fn start_worker(
    number: usize,
    quality: Quality,
    block: usize,
    stopping: &Arc<AtomicBool>,
    deadline: Option<&Deadline>,
) -> Option<Worker> {
    let (blocks, mut arriving) = rtrb::RingBuffer::<Block>::new(BLOCKS);
    let (out, mut jobs) = rtrb::RingBuffer::<Task>::new(RING);
    let (mut finished, back) = rtrb::RingBuffer::<Done>::new(RING);
    let stopping = Arc::clone(stopping);
    let deadline = deadline.cloned();
    let mut renderer = Renderer::new(quality, block);
    let handle = thread::Builder::new()
        .name(format!("render {number}"))
        .spawn(move || {
            // Asked here, by the thread itself, because priority belongs to the calling thread.
            // It is asked once, before the first voice, never on the way to rendering one.
            let _priority = deadline.as_ref().and_then(Deadline::ask_for_real_time);
            let mut block: Option<Block> = None;
            let mut looks = 0_u32;
            loop {
                let Ok(task) = jobs.pop() else {
                    if stopping.load(Ordering::Relaxed) {
                        return;
                    }
                    looks += 1;
                    if looks >= LOOKS_BEFORE_SLEEPING {
                        looks = 0;
                        thread::park();
                    } else {
                        std::hint::spin_loop();
                    }
                    continue;
                };
                looks = 0;
                // The block this voice names, taken from the block ring the first time a voice
                // names it. Blocks are numbered in order, so any older one still waiting was sent
                // for voices this worker never took and is passed over.
                while block.is_none_or(|here| here.number != task.block) {
                    let Ok(next) = arriving.pop() else {
                        break;
                    };
                    block = Some(next);
                }
                // A voice whose block cannot be found is handed back silent rather than dropped,
                // so the calling thread still gets its buffer and slot back.
                let mut task = task;
                let done = match &block {
                    Some(here) if here.number == task.block => {
                        // So is a voice whose rendering panics. The calling thread waits for every
                        // voice it handed out, so a worker that unwound and never handed its voice
                        // back would stop the audio for good; this way the fault costs a silent
                        // voice, and the worker goes on to the next. Where panics abort, as in the
                        // finished program, there is nothing to catch.
                        let rendering = AssertUnwindSafe(|| render(&mut renderer, here, &mut task));
                        match panic::catch_unwind(rendering) {
                            Ok(true) => task.done(),
                            Ok(false) | Err(_) => task.silent(),
                        }
                    }
                    _ => task.silent(),
                };
                let returned = finished.push(done);
                debug_assert!(
                    returned.is_ok(),
                    "`Pool::give` never lets a worker hold more voices than its return ring has \
                     room for (`Worker::holding`)"
                );
            }
        })
        .ok()?;
    Some(Worker {
        told: false,
        holding: 0,
        blocks,
        out,
        back,
        thread: handle.thread().clone(),
        handle: Some(handle),
    })
}

impl Drop for Pool {
    /// Stops every worker and waits for it to exit. The flag is relaxed: each worker reads it only
    /// when its ring is empty, the unpark wakes a parked one, and the join is the synchronisation
    /// that matters.
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::Relaxed);
        for worker in &self.workers {
            worker.thread.unpark();
        }
        for worker in &mut self.workers {
            if let Some(handle) = worker.handle.take() {
                drop(handle.join());
            }
        }
    }
}

/// Renders one voice on the calling thread, and hands it back.
fn produce(renderer: &mut Renderer, block: &Block, mut task: Task) -> Done {
    if render(renderer, block, &mut task) {
        task.done()
    } else {
        task.silent()
    }
}

/// Renders one voice into its buffer, on whichever thread. Returns `false` where the voice names a
/// patch the block does not have, and leaves the buffer untouched.
///
/// The same function on the calling thread and on a worker, so there is one definition of
/// rendering a voice and no second copy to drift.
///
/// The renderer is brought to the block's oversampling setting first, here rather than where the
/// block is received, so that no renderer on any thread can render a voice at another setting.
/// Changing the setting allocates nothing, takes no lock and cannot fail: every renderer's buffers
/// were sized for the highest setting when the pool was built, and only the decimation filter's
/// coefficients are recomputed, once per thread per change.
fn render(renderer: &mut Renderer, block: &Block, task: &mut Task) -> bool {
    #[cfg(test)]
    assert!(!task.fails, "the voice fails, as the test asked");
    if renderer.quality() != block.quality {
        renderer.set_quality(block.quality);
    }
    let share = task.share;
    let (patch, ran_on_for, lfo_clock, acting) = match task.old {
        None => (
            Some(&block.settled[share.split]),
            share.ran_on_for,
            share.lfo_clock,
            share.acting,
        ),
        Some(leaving) => (
            block.leaving[share.split].as_ref(),
            leaving.ran_on_for,
            leaving.lfo_clock,
            leaving.acting,
        ),
    };
    let Some(patch) = patch else {
        return false;
    };
    let voice = patch.voice(share.pitch, share.velocity, None, ran_on_for, acting);
    if let Some(samples) = task.buffer.get_mut(..task.width) {
        renderer.render(
            &voice,
            block.rate,
            share.from,
            lfo_clock,
            &mut task.memory,
            samples,
        );
    }
    true
}
