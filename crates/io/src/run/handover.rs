//! The handover of a setting, both splits' [`Sound`] together, from the thread that changes it to
//! the audio thread.
//!
//! A single-producer, single-consumer ring of whole settings (`rtrb`). The audio thread may not
//! wait, so a lock shared with the interface is ruled out; `Sound` is `Copy` and holds no pointer,
//! so a setting can cross whole, and nothing is flattened, encoded or decoded on the way. The ring
//! is allocated when the instrument starts. A push and a pop each copy one value and touch two
//! atomic positions: no allocation, no lock, no system call, and no step that can fail on the
//! audio thread.
//!
//! Both splits travel in one value, so the audio thread takes them together: no block plays one
//! split's new setting beside the other split's old one.
//!
//! The rule that there is one writer is the type's: [`SoundSender::send`] takes `&mut self`, and
//! the sender is neither `Clone` nor shared, so two threads cannot interleave their writes.
//!
//! The newest setting sent always arrives. The ring fills only while the device has stopped
//! requesting blocks, and a setting that finds it full is held by the sender rather than dropped,
//! replacing any setting held before it, which the audio thread would only have superseded. It is
//! pushed when there is room: by the next setting sent, which takes its place, or by
//! [`SoundSender::flush`], which the interface calls on a timer, so that the last setting sent
//! before the controls stopped moving reaches a device that resumes.

use crate::notes::BySplit;
use crate::sound::Sound;

/// How many settings the ring holds before the audio thread has taken any.
///
/// The audio thread takes every waiting setting at the start of each block and keeps the newest,
/// so the ring is empty again every few milliseconds while the device is requesting blocks. It
/// fills only when the device has stopped requesting them for this many changes in a row. 64 is
/// far beyond what a hand on a control produces in one block, and costs 64 settings of two
/// `Sound`s each, about 140 KB, allocated once.
const DEPTH: usize = 64;

/// A connected sender and receiver.
pub(crate) fn handover() -> (SoundSender, SoundReceiver) {
    let (ring, taking) = rtrb::RingBuffer::new(DEPTH);
    (
        SoundSender { ring, held: None },
        SoundReceiver { ring: taking },
    )
}

/// The sending half, held by whatever changes the setting.
#[derive(Debug)]
pub(crate) struct SoundSender {
    ring: rtrb::Producer<BySplit<Sound>>,
    /// The newest setting sent, where it found the ring full and has not reached it since.
    held: Option<BySplit<Sound>>,
}

impl SoundSender {
    /// Sends a whole new setting: each split's `Sound`. Returns whether it reached the ring now.
    ///
    /// Where it did not, the ring is full, which means the device has stopped requesting blocks;
    /// the setting is held, in place of any held before it, and [`Self::flush`] or the next send
    /// delivers it.
    #[must_use = "a setting that did not reach the ring is held until `flush` or the next send"]
    pub(crate) fn send(&mut self, sounds: &BySplit<Sound>) -> bool {
        self.held = Some(*sounds);
        self.flush()
    }

    /// Pushes the held setting, if there is one and the ring now has room. Returns whether no
    /// setting is held any more.
    #[must_use = "a setting still held needs another `flush`"]
    pub(crate) fn flush(&mut self) -> bool {
        let Some(sounds) = self.held else {
            return true;
        };
        let delivered = self.ring.push(sounds).is_ok();
        if delivered {
            self.held = None;
        }
        delivered
    }
}

/// The receiving half, held by the audio thread.
#[derive(Debug)]
pub(crate) struct SoundReceiver {
    ring: rtrb::Consumer<BySplit<Sound>>,
}

impl SoundReceiver {
    /// The newest setting sent since this was last asked, or `None` where nothing new has been
    /// sent.
    ///
    /// Takes every waiting setting and keeps the last: a setting superseded before the audio
    /// thread reached it is never played, which is what a control moved quickly asks for.
    pub(crate) fn newest(&mut self) -> Option<BySplit<Sound>> {
        let mut newest = None;
        while let Ok(sounds) = self.ring.pop() {
            newest = Some(sounds);
        }
        newest
    }
}

/// A setting sent through a fresh handover and taken as the audio thread takes it, for the tests
/// that hand the player its patches the way the running instrument does.
#[cfg(test)]
pub(crate) fn carried(lower: &Sound, upper: &Sound) -> BySplit<Sound> {
    let (mut sending, mut receiving) = handover();
    assert!(
        sending.send(&BySplit::new(*lower, *upper)),
        "an empty handover has room"
    );
    receiving.newest().expect("a setting sent is taken")
}
