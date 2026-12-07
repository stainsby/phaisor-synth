//! Opening and closing an audio output. `CMP.IO`'s `CAP.IO.AUDIO.OPEN`.
//!
//! Uses `cpal` 0.18.1 (`X.CPAL`).
//!
//! This module makes no decision about the signal. It opens a device, reports the settings the
//! device granted, hands each block request to the callback it was given, and releases the device
//! when dropped.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SizedSample};
use phaisor_engine::render::SampleRate;

use crate::deadline::{Deadline, FirstTurn};

/// A device's sample format, named here so that a caller asking what a device does to a sample
/// need not depend on `cpal` itself.
pub use cpal::SampleFormat;

/// Which output to use.
#[derive(Debug, Clone, Default)]
pub enum Output {
    /// The system's default output.
    #[default]
    SystemDefault,
    /// A device whose name contains this text, case-insensitively.
    ///
    /// A whole name is not required: audio systems report outputs with names such as
    /// "Scarlett Solo USB, USB Audio", which nobody would type. The first match wins; the audio
    /// system lists the same device several times over, so which entry matches does not matter.
    Named(String),
}

/// Why an audio output could not be opened or started.
///
/// None of these is a fault in this crate. No audio device, a device another program is holding,
/// and a sample rate the device will not accept are ordinary outcomes on a machine whose hardware
/// comes and goes.
#[derive(Debug)]
pub enum Error {
    /// No device to play through.
    NoDevice {
        /// The device asked for.
        wanted: String,
    },
    /// The device is present but would not report what it supports.
    NoConfiguration {
        /// The device's name.
        device: String,
        /// The audio system's error.
        because: cpal::Error,
    },
    /// The device is present and would not open.
    WouldNotOpen {
        /// The device's name.
        device: String,
        /// The audio system's error.
        because: cpal::Error,
    },
    /// The device requires a sample format this crate does not produce.
    UnsupportedFormat {
        /// The device's name.
        device: String,
        /// The format it requires.
        format: SampleFormat,
    },
    /// The stream opened and would not start.
    WouldNotStart {
        /// The device's name.
        device: String,
        /// The audio system's error.
        because: cpal::Error,
    },
    /// The device reports a sample rate the engine will not render at.
    ///
    /// The engine renders at whatever rate the device grants, so the two cannot disagree unless
    /// the granted rate is one the engine rejects. The only alternative to refusing is to render at
    /// another rate into a device running at this one, which puts every note at the wrong pitch
    /// with nothing to show why.
    ImpossibleRate {
        /// The device's name.
        device: String,
        /// The rate it reported, in samples per second.
        rate: f64,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice { wanted } => write!(
                out,
                "Audio output {wanted} not found. Check it is connected and switched on."
            ),
            Self::NoConfiguration { device, because } => write!(
                out,
                "Audio output {device} did not report its supported formats: {because}"
            ),
            Self::WouldNotOpen { device, because } => write!(
                out,
                "Audio output {device} could not be opened: {because}. It may be in use by \
                 another program."
            ),
            Self::UnsupportedFormat { device, format } => write!(
                out,
                "Audio output {device} uses an unsupported sample format ({format})."
            ),
            Self::ImpossibleRate { device, rate } => write!(
                out,
                "Audio output {device} runs at an unsupported sample rate ({rate} Hz)."
            ),
            Self::WouldNotStart { device, because } => write!(
                out,
                "Audio output {device} opened but could not start: {because}"
            ),
        }
    }
}

/// The audio system's error is in the message and is not also given as the source, so that a
/// report walking the chain of causes prints it once; see the crate's documentation.
impl std::error::Error for Error {}

/// The settings a device granted, which may differ from those requested.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Granted {
    /// The sample rate. Always one the engine renders at: [`open`] refuses any other.
    pub rate: SampleRate,
    /// The device's channel count. The output is mono, copied to every channel, unless keyboard
    /// spread, the chorus or the reverb produces a right channel; see [`open`].
    pub channels: usize,
    /// The sample format the device requires. Asked of the device, never assumed: many
    /// interfaces take integer samples, not the 32-bit float most examples use.
    pub format: SampleFormat,
    /// The largest block the callback is asked to fill. A device that requests more at once is
    /// filled in blocks of this size.
    pub largest_block: usize,
}

/// The faults reported on a stream since it started: the audio system's, and the refusals of
/// real-time priority to the threads that make its blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OutputFaults {
    /// Buffer underruns: a block that reached the device late. Each is heard as a dropout.
    pub underruns: u64,
    /// Every other fault, such as the device being disconnected. After one of these the stream
    /// may have stopped, and the output must be opened again.
    pub failures: u64,
    /// Threads making the stream's blocks that asked for real-time priority and were refused
    /// ([`Deadline`]): the audio thread, on its first call, and each render thread, as it starts.
    /// Each runs on at ordinary priority: what it produces is unchanged, and on a busy machine
    /// another program can delay it, and the block with it.
    pub refused_priority: u64,
}

/// The audio system's counts behind [`OutputFaults`], written by the stream's error callback.
#[derive(Debug, Default)]
struct FaultCounts {
    underruns: AtomicU64,
    failures: AtomicU64,
}

impl FaultCounts {
    /// Counts one fault. An atomic addition: the error callback may run on the audio thread, so it
    /// neither waits nor allocates. Relaxed ordering suffices, because each count is read on its
    /// own and publishes nothing else.
    fn record(&self, error: &cpal::Error) {
        let count = if error.kind() == ErrorKind::Xrun {
            &self.underruns
        } else {
            &self.failures
        };
        count.fetch_add(1, Ordering::Relaxed);
    }
}

/// An open audio output.
///
/// Dropping this closes the stream and releases the device, so there is no way to leave the device
/// open by forgetting a call.
pub struct Open {
    /// Held and never read. Holding it keeps the device open; dropping it releases the device.
    _stream: cpal::Stream,
    granted: Granted,
    device: String,
    faults: Arc<FaultCounts>,
    /// The stream's deadline, which counts the threads refused real-time priority; `None` on an
    /// output whose threads ask for none.
    deadline: Option<Deadline>,
}

impl fmt::Debug for Open {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.debug_struct("Open")
            .field("device", &self.device)
            .field("granted", &self.granted)
            .finish_non_exhaustive()
    }
}

impl Open {
    /// The settings in force, which a caller must use rather than those it requested.
    #[must_use]
    pub const fn granted(&self) -> Granted {
        self.granted
    }

    /// The device's name, for telling the player which output is in use.
    #[must_use]
    pub fn device(&self) -> &str {
        &self.device
    }

    /// The faults reported on this stream since it started.
    #[must_use]
    pub fn faults(&self) -> OutputFaults {
        OutputFaults {
            underruns: self.faults.underruns.load(Ordering::Relaxed),
            failures: self.faults.failures.load(Ordering::Relaxed),
            refused_priority: self.deadline.as_ref().map_or(0, Deadline::refused),
        }
    }

    /// Stops the stream and releases the device now. The same as dropping it, named for a caller
    /// that wants the release to be visible.
    ///
    /// implements: CAP.IO.AUDIO.OPEN
    pub fn close(self) {
        drop(self);
    }
}

/// The value a device of the given sample format receives for one engine sample, scaled back to
/// full scale 1.
///
/// The conversion and its inverse, so a measurement can see what is lost. The audio thread hands
/// the device `T::from_sample(value)`, `cpal`'s own conversion, and nothing else; this applies
/// exactly that step and reads the result back with `cpal`'s inverse, so a measurement of the
/// output is taken through the real conversion rather than a second copy of its arithmetic.
///
/// The conversion saturates: a value outside the format's range becomes its largest or smallest
/// value, a hard clip, audible as distortion. It does not wrap.
///
/// A format [`open`] refuses is returned unchanged, because nothing is ever sent to it.
#[must_use]
pub fn as_the_device_receives_it(value: f64, format: SampleFormat) -> f64 {
    /// Into the format and back.
    fn through<T: FromSample<f64>>(value: f64) -> f64
    where
        f64: FromSample<T>,
    {
        f64::from_sample_(T::from_sample_(value))
    }
    match format {
        SampleFormat::F32 => through::<f32>(value),
        SampleFormat::F64 => through::<f64>(value),
        SampleFormat::I8 => through::<i8>(value),
        SampleFormat::I16 => through::<i16>(value),
        SampleFormat::I32 => through::<i32>(value),
        SampleFormat::I64 => through::<i64>(value),
        SampleFormat::U8 => through::<u8>(value),
        SampleFormat::U16 => through::<u16>(value),
        SampleFormat::U32 => through::<u32>(value),
        SampleFormat::U64 => through::<u64>(value),
        _ => value,
    }
}

/// The largest block to request from a device, in samples.
///
/// The block size decides whether the instrument feels playable. A key pressed just after a block
/// was handed over cannot be heard until the following one, so the latency from key to sound is at
/// least one block and at most two, plus the output limiter's lookahead and whatever the audio
/// system adds. At 48 kHz, 512 samples is
/// about 11 ms.
///
/// Chosen, not measured. The latency is measured by `the_delay_from_message_to_sound_is_measured`;
/// the acceptable figure is a matter of playing the instrument.
pub const BLOCK: u32 = 512;

/// [`BLOCK`] as a buffer length.
const BLOCK_LENGTH: usize = BLOCK as usize;

/// Lists every audio output on this machine, so the player can choose one.
///
/// An empty list is an answer, not a failure. A machine with no audio device, or whose audio
/// system cannot be reached, returns an empty list rather than an error: no equipment attached is
/// ordinary, and a failure to open surfaces from [`open`] instead. The cost is that a broken audio
/// system looks the same here as an absent one, and `CMP.IO`'s specification states it.
///
/// Each entry is one output the player can choose, labelled with what it will run at. Two things
/// are done to the raw list from the audio system:
///
/// - Outputs that cannot report what they support are left out. They cannot be opened either, so
///   offering them offers a choice that fails when taken. On one Linux machine with ALSA, 21 of 62
///   entries were of this kind.
/// - Entries that would behave identically are shown once. ALSA lists the same physical output
///   once for every sample format it accepts (one USB interface appeared fifteen times), and the
///   format is not the player's choice, because whatever the device requires is produced for it.
///   Two entries are the same when their name, sample rate and channel count all match.
///
/// The label is the name, the sample rate and the channel count. The label is also the name to
/// pass back in [`Output::Named`], and matching tolerates the extra detail, so a caller may pass
/// either the label it was shown or the bare device name.
///
/// implements: CAP.IO.DEVICES
#[must_use]
pub fn outputs() -> Vec<String> {
    outputs_offered().labels
}

/// Every audio output on this machine, as [`outputs`] lists them, and the one to start on where the
/// player has chosen none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offered {
    /// Every output, labelled and in the order [`outputs`] gives.
    pub labels: Vec<String>,
    /// The place in `labels` of the output to start on where none was chosen, or `None` for an
    /// empty list: the system's default output where the list holds it, otherwise the first entry
    /// that is not ALSA's null output, otherwise the first entry.
    ///
    /// The null output plays nothing, and ALSA lists it first, so a new instrument starting on the
    /// first entry would play into nothing.
    pub start: Option<usize>,
}

/// Lists every audio output, as [`outputs`] does, and says which to start on where the player has
/// chosen none.
///
/// The one rule for choosing an output on the player's behalf, as [`crate::midi::first_keyboard`]
/// is for a MIDI input. The system's default output is recognised by the audio system's own
/// identifier for it, not by its name, which differs from one machine's audio setup to another's;
/// the null output likewise.
///
/// implements: CAP.IO.DEVICES
#[must_use]
pub fn outputs_offered() -> Offered {
    let host = cpal::default_host();
    let Ok(devices) = host.output_devices() else {
        return Offered::default();
    };
    let system_default = host
        .default_output_device()
        .and_then(|device| device.id().ok());
    let mut labels: Vec<String> = Vec::new();
    let mut kinds: Vec<Kind> = Vec::new();
    for device in devices {
        let Some(label) = label_for(&device) else {
            continue;
        };
        let id = device.id().ok();
        let kind = if id.is_some() && id == system_default {
            Kind::SystemDefault
        } else if id.as_ref().is_some_and(|id| id.id() == NULL_OUTPUT) {
            Kind::Null
        } else {
            Kind::Other
        };
        match labels.iter().position(|listed| *listed == label) {
            // Two devices that behave identically are one entry, and that entry is the system's
            // default output where either of them is.
            Some(at) if kind == Kind::SystemDefault => kinds[at] = kind,
            Some(_) => {}
            None => {
                labels.push(label);
                kinds.push(kind);
            }
        }
    }
    let start = start_among(&kinds);
    Offered { labels, start }
}

/// ALSA's identifier for its null output, which discards everything it is given.
const NULL_OUTPUT: &str = "null";

/// The deadline for a stream at `rate` on the output with the audio system's identifier `output`:
/// none for ALSA's null output, so that no thread making its blocks asks for real-time priority.
///
/// The null output has no clock. It asks for the next block as soon as the last is filled, so a
/// thread keeping up with it never waits, and under `SCHED_FIFO` the audio thread, and every render
/// thread while notes sound, would hold their cores until the kernel's throttle stops them, by
/// default for 95% of every second, to play nothing. On a machine with few cores that starves
/// everything else. `cpal` leaves its own thread at ordinary priority on that output for the same
/// reason. An output whose identifier cannot be read is given a deadline.
fn deadline_for(output: Option<&str>, rate: u32) -> Option<Deadline> {
    (output != Some(NULL_OUTPUT)).then(|| Deadline::new(BLOCK, rate))
}

/// What one listed output is, as far as choosing one on the player's behalf goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The system's default output.
    SystemDefault,
    /// ALSA's null output, which plays nothing.
    Null,
    /// Any other output.
    Other,
}

/// The place to start on among outputs of these kinds, in list order: the system's default, then
/// the first that is not the null output, then the first; `None` where there are none.
fn start_among(kinds: &[Kind]) -> Option<usize> {
    kinds
        .iter()
        .position(|kind| *kind == Kind::SystemDefault)
        .or_else(|| kinds.iter().position(|kind| *kind != Kind::Null))
        .or_else(|| (!kinds.is_empty()).then_some(0))
}

/// The index of a remembered output in a list from [`outputs`], or `None` where it is absent.
///
/// The whole label first, then the device's name alone. A saved label still names the same
/// device after its sample rate or channel count has changed, and a bare name is accepted too.
/// Nothing short of an equal name is accepted: part of a name does not say which device was meant.
///
/// implements: CAP.IO.DEVICES
#[must_use]
pub fn place_in(listed: &[String], remembered: &str) -> Option<usize> {
    listed
        .iter()
        .position(|label| label == remembered)
        .or_else(|| {
            let wanted = bare_name_of(remembered);
            listed
                .iter()
                .position(|label| bare_name_of(label) == wanted)
        })
}

/// The device name inside a label, or the whole string if it is already a bare name.
///
/// A label is the device's name, then [`LABEL_SEPARATOR`], then what it will run at. Taking the
/// part before the separator lets [`open`] accept either form without querying any device.
fn bare_name_of(label: &str) -> &str {
    label
        .split_once(LABEL_SEPARATOR)
        .map_or(label, |(name, _what_it_runs_at)| name)
}

/// The separator between a device's name and what it will run at, in a label.
///
/// One constant rather than two copies, because [`label_for`] writing it and [`bare_name_of`]
/// reading it must never disagree: if they did, choosing an output from the list would silently
/// open a different one.
const LABEL_SEPARATOR: &str = " — ";

/// One output's label: its name, its sample rate and its channel count.
///
/// `None` when the device will not report what it supports, which is how the entries that cannot
/// be opened are dropped from [`outputs`]. This is the only place the label's form is decided, so
/// the list the player sees and the name [`open`] matches against cannot drift apart.
fn label_for(device: &cpal::Device) -> Option<String> {
    // A device's name is its `Display` form in this version of `cpal`, not a method that can
    // fail.
    let name = device.to_string();
    let supported = device.default_output_config().ok()?;
    let rate = supported.sample_rate();
    let channels = supported.channels();
    Some(format!("{name}{LABEL_SEPARATOR}{rate} Hz, {channels} ch"))
}

/// Opens an audio output and has it call the block callback for every block.
///
/// `build` is given the settings the device granted and returns the callback. It works that way
/// round because the callback must be built for the sample rate and block size in force, which
/// are known only once the device has been asked. Building it beforehand from the requested
/// settings would play at the wrong pitch, silently, whenever a device granted something else.
/// It is also given the stream's [`Deadline`], for a player whose render threads are to ask for
/// real-time priority. The audio thread asks against the same deadline before it fills its first
/// block, whatever the callback; every thread refused is counted in [`Open::faults`]. On ALSA's
/// null output there is no deadline and no thread asks, because that output asks for blocks as
/// fast as they are filled.
///
/// The callback receives a left-channel buffer, a right-channel buffer, both of the same length
/// and never longer than [`Granted::largest_block`], and the stream position in samples since it
/// opened; it returns whether it wrote the right channel. With `false` the left channel is copied
/// to every device channel; with `true` even-numbered channels take the left and odd-numbered the
/// right. It is called on the audio system's thread, under a deadline, so it must not allocate or
/// fail, and may wait only for work it has handed to its own real-time threads; see
/// [`crate::play::Player::fill`].
///
/// # Errors
///
/// If there is no such device, if it will not report what it supports, if its sample rate or
/// sample format is unsupported, or if it will not open or start. Each is an ordinary outcome,
/// not a fault in this crate.
///
/// implements: CAP.IO.AUDIO.OPEN
pub fn open<F, B>(output: &Output, build: B) -> Result<Open, Error>
where
    B: FnOnce(Granted, Option<&Deadline>) -> F,
    F: FnMut(&mut [f64], &mut [f64], u64) -> bool + Send + 'static,
{
    let host = cpal::default_host();
    let (device, wanted) = match output {
        Output::SystemDefault => (
            host.default_output_device(),
            "the system default".to_owned(),
        ),
        Output::Named(name) => (
            host.output_devices().ok().and_then(|devices| {
                // The caller may pass either the label it was shown by `outputs` or the bare
                // device name. No device is queried here: a label carries the device's name before
                // the separator, so taking that part turns a label back into a name and the match
                // is a string comparison either way. Querying every device would be correct and
                // too slow: a device another program holds open answers slowly, and asking 62
                // entries took 36 seconds.
                let asked = name.to_lowercase();
                let wanted = bare_name_of(&asked);
                devices
                    .into_iter()
                    .find(|device| device.to_string().to_lowercase().contains(wanted))
            }),
            name.clone(),
        ),
    };
    let device = device.ok_or(Error::NoDevice { wanted })?;
    let name = device.to_string();

    let supported = device
        .default_output_config()
        .map_err(|because| Error::NoConfiguration {
            device: name.clone(),
            because,
        })?;
    let channels = usize::from(supported.channels());
    // The engine renders at the rate the device grants, so the two cannot disagree, except where
    // the engine will not accept the rate. That is refused here, before anything opens, rather than
    // silently substituted downstream.
    let reported = f64::from(supported.sample_rate());
    let rate = SampleRate::new(reported).ok_or_else(|| Error::ImpossibleRate {
        device: name.clone(),
        rate: reported,
    })?;
    let config = cpal::StreamConfig {
        channels: supported.channels(),
        sample_rate: supported.sample_rate(),
        buffer_size: cpal::BufferSize::Fixed(BLOCK),
    };

    let granted = Granted {
        rate,
        channels,
        format: supported.sample_format(),
        largest_block: BLOCK_LENGTH,
    };
    let identifier = device.id().ok();
    let deadline = deadline_for(
        identifier.as_ref().map(cpal::DeviceId::id),
        supported.sample_rate(),
    );
    let mut fill = build(granted, deadline.as_ref());
    // The audio thread asks for real-time priority, against the same deadline as the render
    // threads and counted with them where refused. `cpal` starts that thread, so this crate's
    // first moment on it is the device's first request for a block, and the request is made
    // there. It is a few system calls, and a refusal allocates the error it is reported with, both
    // once and before the first block is filled; every later call costs one comparison. The
    // answer is held by the callback, so for the stream's life.
    let fill = {
        let mut first_turn = FirstTurn::new(deadline.clone());
        move |left: &mut [f64], right: &mut [f64], at: u64| {
            first_turn.ask_once();
            fill(left, right, at)
        }
    };
    let faults = Arc::new(FaultCounts::default());

    // The device decides the sample format, and this asks it rather than imposing one.
    let reporting = Arc::clone(&faults);
    let stream = match granted.format {
        SampleFormat::F32 => stream_of::<f32, _>(&device, config, channels, fill, reporting),
        SampleFormat::F64 => stream_of::<f64, _>(&device, config, channels, fill, reporting),
        SampleFormat::I8 => stream_of::<i8, _>(&device, config, channels, fill, reporting),
        SampleFormat::I16 => stream_of::<i16, _>(&device, config, channels, fill, reporting),
        SampleFormat::I32 => stream_of::<i32, _>(&device, config, channels, fill, reporting),
        SampleFormat::I64 => stream_of::<i64, _>(&device, config, channels, fill, reporting),
        SampleFormat::U8 => stream_of::<u8, _>(&device, config, channels, fill, reporting),
        SampleFormat::U16 => stream_of::<u16, _>(&device, config, channels, fill, reporting),
        SampleFormat::U32 => stream_of::<u32, _>(&device, config, channels, fill, reporting),
        SampleFormat::U64 => stream_of::<u64, _>(&device, config, channels, fill, reporting),
        format => {
            return Err(Error::UnsupportedFormat {
                device: name,
                format,
            });
        }
    }
    .map_err(|because| Error::WouldNotOpen {
        device: name.clone(),
        because,
    })?;

    stream.play().map_err(|because| Error::WouldNotStart {
        device: name.clone(),
        because,
    })?;

    Ok(Open {
        _stream: stream,
        granted,
        device: name,
        faults,
        deadline,
    })
}

/// Builds the stream for one sample format.
///
/// The engine works in 64-bit float throughout, and each sample is converted from that to the
/// device's format at the last moment, by `cpal`'s own conversion, so the scaling for each integer
/// width is `cpal`'s, not this crate's, and a 32-bit integer or 64-bit float device receives every
/// bit its format holds.
fn stream_of<T, F>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    mut fill: F,
    faults: Arc<FaultCounts>,
) -> Result<cpal::Stream, cpal::Error>
where
    T: SizedSample + FromSample<f64> + Send + 'static,
    F: FnMut(&mut [f64], &mut [f64], u64) -> bool + Send + 'static,
{
    let channels = channels.max(1);
    // Allocated here, before any audio is produced, so that the callback allocates nothing. The
    // right channel is allocated with the left and never grown, so that switching on keyboard
    // spread, the chorus or the reverb allocates nothing either.
    let mut left_buffer = vec![0.0_f64; BLOCK_LENGTH];
    let mut right_buffer = vec![0.0_f64; BLOCK_LENGTH];
    let mut position = 0_u64;
    let silence = T::from_sample(0.0_f64);

    device.build_output_stream(
        config,
        move |samples: &mut [T], _| {
            // The stream asks for `BLOCK` frames, and a host may still deliver a larger buffer.
            // It is filled a block at a time, so every frame it holds carries signal.
            for chunk in samples.chunks_mut(BLOCK_LENGTH * channels) {
                let frames = (chunk.len() / channels).min(left_buffer.len());
                let (left, right) = (&mut left_buffer[..frames], &mut right_buffer[..frames]);
                let two_sides = fill(left, right, position);
                position += frames as u64;
                let mut device_frames = chunk.chunks_exact_mut(channels);
                if two_sides {
                    // Even-numbered channels take the left channel and odd-numbered the right,
                    // which on a two-channel device is left and right. A mono device receives
                    // the left channel only: summing the two would cancel the chorus.
                    for (frame, (left, right)) in
                        device_frames.by_ref().zip(left.iter().zip(right.iter()))
                    {
                        let (left, right) = (T::from_sample(*left), T::from_sample(*right));
                        for (channel, slot) in frame.iter_mut().enumerate() {
                            *slot = if channel % 2 == 0 { left } else { right };
                        }
                    }
                } else {
                    // Mono, copied to every channel: with keyboard spread, the chorus and the
                    // reverb off, the device receives exactly the mono samples.
                    for (frame, value) in device_frames.by_ref().zip(left.iter()) {
                        frame.fill(T::from_sample(*value));
                    }
                }
                // A buffer whose length is not a whole number of frames ends in silence rather
                // than whatever it held before.
                device_frames.into_remainder().fill(silence);
            }
        },
        // The audio system reporting a fault on the running stream. Counted for the instrument to
        // read; this may run on the audio thread, so nothing here prints, waits or allocates.
        move |error| faults.record(&error),
        Some(Duration::from_secs(2)),
    )
}

#[cfg(test)]
pub(crate) mod tests;
