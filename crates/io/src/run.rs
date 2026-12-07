//! The running instrument. `CMP.IO`'s `CAP.IO.RUN`.
//!
//! Opens the audio output and the MIDI input, connects them to the player, and shuts both down
//! on any exit, normal or by error. It never leaves one half running, which is why it is a
//! capability rather than two calls a caller makes in order.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use phaisor_engine::render::SampleRate;

use crate::audio::{self, Open, Output, OutputFaults};
use crate::events::Events;
use crate::midi::{self, Keyboard, Listening};
use crate::notes::{BySplit, Message, Split};
use crate::perform::Wheels;
use crate::play::{Player, Settings};
use crate::sound::Sound;

use self::handover::{SoundReceiver, SoundSender, handover};

pub(crate) mod handover;

/// Why the instrument could not start: whichever half failed, and nothing of its own.
///
/// Transparent: its message and its source are the inner error's, because each inner message
/// already names its half ("Audio output …", "MIDI input …"), so a wrapper's own words would only
/// repeat them.
#[derive(Debug)]
pub enum Error {
    /// The audio output.
    Audio(audio::Error),
    /// The MIDI input.
    Midi(midi::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Audio(error) => fmt::Display::fmt(error, out),
            Self::Midi(error) => fmt::Display::fmt(error, out),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Audio(error) => error.source(),
            Self::Midi(error) => error.source(),
        }
    }
}

/// The running instrument.
///
/// Dropping this releases both devices. So does [`Self::stop`], and so does returning early from
/// [`start`] with an error: the audio output is a local value there, dropped on the way out, so
/// there is no path that leaves one half running.
#[derive(Debug)]
pub struct Instrument {
    audio: Option<Open>,
    midi: Option<Listening>,
    events: Arc<Events>,
    progress: Arc<Progress>,
    /// The handover of the whole setting: each split's patch, and the instrument settings.
    sounds: SoundSender,
    device: String,
    port: String,
}

/// What the running instrument has done since it started.
///
/// When nothing can be heard there are three different causes (the audio device is not requesting
/// blocks, it is requesting them but they are silent, or it is receiving audio and the monitoring
/// is at fault), and without these counts they look identical.
#[derive(Debug, Default)]
pub struct Progress {
    blocks: AtomicU64,
    blocks_with_sound: AtomicU64,
    /// The wheel positions at the end of the last block, packed by [`Progress::record_wheels`].
    wheels: AtomicU32,
}

impl Progress {
    /// The number of blocks the audio device has requested. Zero means it is not running.
    #[must_use]
    pub fn blocks(&self) -> u64 {
        self.blocks.load(Ordering::Relaxed)
    }

    /// The number of those blocks that were not silent. Zero, with blocks above zero, means the
    /// audio thread is running and no note has reached it.
    #[must_use]
    pub fn blocks_with_sound(&self) -> u64 {
        self.blocks_with_sound.load(Ordering::Relaxed)
    }

    /// The positions of pitch bend and the mod wheel at the end of the last block.
    ///
    /// The interface's only route to them: the audio thread drains the keyboard's messages, as the
    /// queue's one reader, so nothing else knows a wheel's position. `ST.PLAY.17` asks for it.
    ///
    /// Before the first block both read as at rest, pitch bend centred and the mod wheel at 0,
    /// which is where they are on an untouched instrument.
    #[must_use]
    pub fn wheels(&self) -> Wheels {
        let [bend_low, bend_high, modulation, recorded] =
            self.wheels.load(Ordering::Relaxed).to_le_bytes();
        let mut wheels = Wheels::AT_REST;
        if recorded != 0 {
            wheels.bend_to(u16::from_le_bytes([bend_low, bend_high]));
            wheels.modulate_to(modulation);
        }
        wheels
    }

    /// Records one block. Two atomic additions, no allocation and no waiting.
    fn record(&self, samples: &[f64]) {
        self.blocks.fetch_add(1, Ordering::Relaxed);
        if samples.iter().any(|sample| *sample != 0.0) {
            self.blocks_with_sound.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Records the wheel positions, once a block.
    ///
    /// One word rather than two, so that a reader never sees one wheel from this block and the
    /// other from the last. The top byte is set so that a recorded pair of positions, both at rest
    /// included, is told apart from nothing recorded. Relaxed ordering suffices: the word is read
    /// whole and nothing else is published with it.
    fn record_wheels(&self, wheels: Wheels) {
        let [bend_low, bend_high] = wheels.bend().to_le_bytes();
        let packed = u32::from_le_bytes([bend_low, bend_high, wheels.modulation(), 1]);
        self.wheels.store(packed, Ordering::Relaxed);
    }
}

impl Instrument {
    /// The audio output in use, for telling the player which one.
    #[must_use]
    pub fn device(&self) -> &str {
        &self.device
    }

    /// The MIDI input being read.
    #[must_use]
    pub fn port(&self) -> &str {
        &self.port
    }

    /// The sample rate the audio device granted.
    ///
    /// The rate in force, never the rate requested, which `CAP.IO.AUDIO.OPEN` guarantees the
    /// stream reports. `None` if the audio output has already been released.
    ///
    /// implements: CAP.IO.RUN
    /// uses: CAP.IO.AUDIO.OPEN
    #[must_use]
    pub fn granted_rate(&self) -> Option<SampleRate> {
        self.audio.as_ref().map(|open| open.granted().rate)
    }

    /// What the instrument has done since it started: blocks requested, and how many were not
    /// silent.
    #[must_use]
    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// The faults the audio system has reported on the running stream, or `None` if the audio
    /// output has already been released.
    ///
    /// A stream can fail after it opened: the device unplugged, or an underrun. Nothing else tells
    /// the interface that its output has gone.
    #[must_use]
    pub fn output_faults(&self) -> Option<OutputFaults> {
        self.audio.as_ref().map(Open::faults)
    }

    /// The number of messages discarded because the ring buffer was full. Zero unless something
    /// is sending far faster than a keyboard can be played.
    #[must_use]
    pub fn dropped_messages(&self) -> u64 {
        self.events.dropped()
    }

    /// Plays a message as if the MIDI input had sent it: a note-on or note-off from the computer
    /// keyboard. It joins the queue the MIDI input writes to, so it is heard in the next block and
    /// in the order it was sent.
    ///
    /// Returns whether it fitted, which it does unless something is sending far faster than
    /// anybody can type.
    ///
    /// implements: CAP.IO.SEND
    /// uses: CAP.IO.MIDI.LISTEN
    pub fn send(&self, message: Message) -> bool {
        self.events.push(message)
    }

    /// Hands the audio thread a whole new setting: each split's patch, and every instrument
    /// setting, which are read from `lower`, the performance control settings included, as
    /// [`start`] reads them. Of `upper` only the patch is read.
    ///
    /// Both splits go together, whether or not the keyboard is split, and reach the same block,
    /// crossfaded so that nothing clicks ([`Player::change_sounds`]). Returns whether the setting
    /// was handed over now, which it is unless the audio device has stopped requesting blocks;
    /// then it is held, and [`Self::flush`] or the next setting delivers it.
    ///
    /// implements: CAP.IO.RUN
    #[must_use = "a setting not handed over is held until `flush` or the next setting"]
    pub fn set_sounds(&mut self, lower: &Sound, upper: &Sound) -> bool {
        self.sounds.send(&BySplit::new(*lower, *upper))
    }

    /// Hands over any setting held back because the audio device had stopped requesting blocks,
    /// where there is now room. Returns whether nothing is held back any more.
    ///
    /// The caller calls it on a timer while something is held, so that the last setting sent
    /// before the controls stopped moving reaches a device that resumes, and the instrument does
    /// not go on playing an older one while the screen shows the newest.
    ///
    /// implements: CAP.IO.RUN
    #[must_use = "a setting still held back needs another `flush`"]
    pub fn flush(&mut self) -> bool {
        self.sounds.flush()
    }

    /// Stops, releasing both devices now rather than on drop.
    ///
    /// implements: CAP.IO.RUN
    pub fn stop(mut self) {
        self.release();
    }

    /// Closes whichever halves are still open. Safe to call twice.
    fn release(&mut self) {
        // The MIDI input first, so that no message arrives for an output already gone.
        drop(self.midi.take());
        drop(self.audio.take());
    }
}

impl Drop for Instrument {
    fn drop(&mut self) {
        self.release();
    }
}

/// Starts the instrument: audio out, MIDI in, playing `lower` on the lower split and `upper` on
/// the upper one.
///
/// Every instrument setting, the performance control settings included, is read from `lower`; of
/// `upper` only the patch is read, as in [`Player::with_splits`].
///
/// # Errors
///
/// If either half will not open. If the audio output opened and the MIDI input did not, the
/// audio output is released before this returns: it is a local value, so the error path drops
/// it. A half-started instrument holding a device while doing nothing would be worse than one
/// that did not start.
///
/// implements: CAP.IO.RUN
/// uses: CAP.ENGINE.RENDER.SETTINGS
/// uses: CAP.IO.AUDIO.OPEN
/// uses: CAP.IO.MIDI.LISTEN
pub fn start(
    output: &Output,
    keyboard: &Keyboard,
    lower: &Sound,
    upper: &Sound,
) -> Result<Instrument, Error> {
    let events = Arc::new(Events::new());
    let progress = Arc::new(Progress::default());
    let (sender, sounds) = handover();

    let audio = {
        let events = Arc::clone(&events);
        let progress = Arc::clone(&progress);
        let (lower, upper) = (*lower, *upper);
        audio::open(output, move |granted, deadline| {
            let player = Player::for_stream(
                Settings {
                    quality: lower.quality,
                    rate: granted.rate,
                    largest_block: granted.largest_block,
                },
                &lower,
                &upper,
                deadline,
            );
            let mut playing = Playing {
                player,
                sounds,
                events,
                progress,
            };
            move |out: &mut [f64], other: &mut [f64], at: u64| playing.block(out, other, at)
        })
        .map_err(Error::Audio)?
    };

    // If this fails, `audio` is dropped on the way out and the audio device is released.
    let midi = midi::listen(keyboard, Arc::clone(&events)).map_err(Error::Midi)?;

    let device = audio.device().to_owned();
    let port = midi.port().to_owned();
    Ok(Instrument {
        audio: Some(audio),
        midi: Some(midi),
        events,
        progress,
        sounds: sender,
        device,
        port,
    })
}

/// What the audio device's callback holds, and what it does with each block it is asked for.
///
/// Apart from the callback so that a test can ask for blocks as the device does, with no device.
struct Playing {
    player: Player,
    /// The audio thread's half of the handover from [`Instrument::set_sounds`].
    sounds: SoundReceiver,
    events: Arc<Events>,
    progress: Arc<Progress>,
}

impl Playing {
    /// Fills one block, `out`, and the right channel, `other`, where there is one. Returns whether
    /// there is: with none the device receives `out` on each of its channels.
    fn block(&mut self, out: &mut [f64], other: &mut [f64], at: u64) -> bool {
        // A new setting is taken before the block is filled, so a control movement reaches the
        // next block. Both splits arrive together. Each split's six waveforms are prepared on the
        // stack, allocating nothing, and only in a block that takes a new setting.
        if let Some(sounds) = self.sounds.newest() {
            self.player
                .change_sounds(&sounds[Split::Lower], &sounds[Split::Upper], at);
        }
        self.player.fill(out, at, &self.events);
        // The right channel, where keyboard spread, the chorus or the reverb made one, or for one
        // block after they stop while the limiter's right delay line empties.
        let has_right = if let Some(right) = self.player.right_side() {
            for (to, from) in other.iter_mut().zip(right) {
                *to = *from;
            }
            true
        } else {
            false
        };
        self.progress.record(out);
        // The wheel positions at the end of this block, for the screen: this is the only route to
        // them, because the keyboard's messages are drained here and nowhere else.
        self.progress.record_wheels(self.player.wheels());
        has_right
    }
}

#[cfg(test)]
mod tests;
