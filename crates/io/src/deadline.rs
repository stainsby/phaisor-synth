//! Real-time priority for every thread that makes a running stream's blocks.
//!
//! A block reaches the device only once the audio thread has filled it, and the audio thread
//! fills it only once every render thread has handed back the voices it was given. A thread in
//! that chain that another program delays on a busy machine is a late block, heard as a dropout.
//! So each of them asks the system for real-time priority: a render thread as it starts, and the
//! audio thread, which `cpal` starts and this crate does not, on the device's first request for a
//! block.
//!
//! The request goes through `audio_thread_priority` (`X.AUDIO-THREAD-PRIORITY`), with the stream's
//! block size and rate as it takes them. On Linux it sets `SCHED_FIFO` directly, which is granted
//! to a process holding `CAP_SYS_NICE`, or an `RLIMIT_RTPRIO` of at least 10, the priority the
//! crate asks for, such as a member of a group given one in `/etc/security/limits.d`; the block
//! size and rate are used on the crate's other platforms. A refused thread is counted and runs on
//! at ordinary priority. Priority decides when a block is ready, never what it holds, so every
//! sample is the same either way.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use audio_thread_priority::RtPriorityHandle;

/// A running stream's deadline: its block size and sample rate, against which every thread that
/// makes its blocks asks for real-time priority, and the count of threads refused.
///
/// [`crate::audio::open`] makes one for each stream on a device that plays, and gives it to the
/// callback's builder, for a player built with [`crate::Player::for_stream`]. A player built
/// without one asks for nothing. Rendering that is not keeping up with a device, such as a
/// measurement or an export, has no deadline, and neither has a stream on ALSA's null output, which
/// asks for blocks as fast as they are filled: ranking either above every other program would only
/// make the rest of the machine wait.
#[derive(Debug, Clone)]
pub struct Deadline {
    /// The largest block the stream asks for, in frames.
    block: u32,
    /// The stream's sample rate, in samples a second.
    rate: u32,
    /// How many threads have asked and been refused, shared by every clone. Relaxed ordering
    /// suffices: the count is read on its own and publishes nothing else.
    refused: Arc<AtomicU64>,
}

impl Deadline {
    /// The deadline of a stream asking for blocks of at most `block` frames at `rate` samples a
    /// second.
    #[must_use]
    pub fn new(block: u32, rate: u32) -> Self {
        Self {
            block,
            rate,
            refused: Arc::default(),
        }
    }

    /// How many threads have asked for real-time priority against this deadline, or a clone of it,
    /// and been refused. Each of them runs at ordinary priority.
    #[must_use]
    pub fn refused(&self) -> u64 {
        self.refused.load(Ordering::Relaxed)
    }

    /// Asks for real-time priority for the calling thread, counting a refusal.
    ///
    /// Returns the crate's handle where it is granted. The priority belongs to the thread and lasts
    /// until it exits. The handle is needed only to give the priority back, which no thread here
    /// does; each holds it all the same, so that its priority does not depend on what dropping the
    /// handle does.
    pub(crate) fn ask_for_real_time(&self) -> Option<RtPriorityHandle> {
        let asked =
            audio_thread_priority::promote_current_thread_to_real_time(self.block, self.rate);
        if asked.is_err() {
            self.refused.fetch_add(1, Ordering::Relaxed);
        }
        asked.ok()
    }
}

/// A request for real-time priority made on a thread's first turn rather than as it starts: for
/// the audio thread, which this crate does not start, and on which its code first runs when the
/// device asks for the first block.
///
/// Held for as long as the thread's work lasts, which for the audio thread is the stream's life.
pub(crate) struct FirstTurn {
    /// The deadline to ask against until the request is made; `None` after it, and from the start
    /// for a stream that asks for nothing.
    unasked: Option<Deadline>,
    /// The handle, where the request was granted. Held and never read, for the reason
    /// [`Deadline::ask_for_real_time`] gives.
    granted: Option<RtPriorityHandle>,
}

impl FirstTurn {
    /// A request to be made against `deadline` on the first turn, or none where it is `None`.
    pub(crate) const fn new(deadline: Option<Deadline>) -> Self {
        Self {
            unasked: deadline,
            granted: None,
        }
    }

    /// Asks for real-time priority for the calling thread the first time this is called, where
    /// there is a deadline, and does nothing after that but one comparison.
    ///
    /// The deadline let go of here is a clone, so this frees nothing: the count of refusals it
    /// shares is still held by the stream.
    pub(crate) fn ask_once(&mut self) {
        if let Some(deadline) = self.unasked.take() {
            self.granted = deadline.ask_for_real_time();
        }
    }
}
