//! Render time per block, against the time available.
//!
//! This measures whether the instrument plays in real time on the machine it is played on.
//! Polyphony means calling the renderer once per note and summing the results, so the cost of a
//! block grows with the number of notes, and no polyphony may be promised until there are figures.
//!
//! # Two kinds of figure
//!
//! Work per block is exact. It is a count of operator samples the renderer must produce, and it
//! is the same on every machine that runs this code, so it transfers to another computer.
//!
//! Time per block is a measurement of one machine on one day. Taken on any machine other than the
//! one the instrument is played on, it says nothing reliable about that one, and it is labelled a
//! projection for that reason. This module must keep labelling it so.
//!
//! # What this deliberately does not measure
//!
//! Timing the renderer in isolation gives the dominant cost of filling a block, not the whole
//! cost. Inside the real audio callback there is also note handling, the guard ramp at a note's
//! end, and whatever the operating system does around it. This measures the part that grows with
//! the number of notes; `CMP.IO`'s own tests cover the deadline itself.
//!
//! # What it reads from the system
//!
//! [`Machine::here`] reads `/etc/hostname`, `/proc/cpuinfo` and `/proc/sys/kernel/osrelease`,
//! where Linux keeps the host name, the processor model and the kernel version. Where a file is
//! missing or says nothing, that part of the machine is reported as "unknown".

use std::num::NonZeroUsize;
use std::time::Instant;

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::lfo::LfoClock;
use phaisor_engine::op::Moment;
use phaisor_engine::render::{Quality, Renderer, SampleRate, Voice};

use crate::aliasing::test_waveform;
use crate::convert::count_to_f64;

mod costs;
mod interface;
mod sounds;

#[cfg(test)]
mod tests;

pub use costs::{FeedbackCost, PitchEnvelopeCost};
pub use interface::Interference;
pub use sounds::Sound;

/// Where a figure came from, so that a projection can never be read as a measurement.
///
/// Every figure is labelled either as measured on the machine named in its report or as a
/// projection, and a projection is never reported as a measurement, however confident.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Timed on the machine the instrument is played on, which is named alongside it.
    Measured,
    /// Timed on another machine, so it indicates and does not promise.
    Projected,
}

impl Standing {
    /// The word to print beside a figure.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Projected => "projected",
        }
    }
}

/// The machine a figure was taken on, read from the system rather than typed.
///
/// Every report records the machine, the processor and the kernel, read rather than typed: typing
/// them is how a figure ends up attributed to the wrong computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Machine {
    /// The host name, as the operating system reports it.
    pub host: String,
    /// The processor model, as the operating system reports it.
    pub processor: String,
    /// The kernel version.
    pub kernel: String,
}

impl Machine {
    /// Reads the host from `/etc/hostname`, the processor from the first `model name` in
    /// `/proc/cpuinfo`, and the kernel from `/proc/sys/kernel/osrelease`.
    ///
    /// Every field falls back to "unknown" rather than failing: a benchmark that cannot name its
    /// machine is still worth running, and an unknown machine is visibly unknown.
    #[must_use]
    pub fn here() -> Self {
        let or_unknown = |read: Option<String>| read.unwrap_or_else(|| "unknown".to_owned());
        Self {
            host: or_unknown(read_first_line("/etc/hostname")),
            processor: or_unknown(read_processor()),
            kernel: or_unknown(read_first_line("/proc/sys/kernel/osrelease")),
        }
    }
}

/// The first line of a file, trimmed, where the file can be read and the line is not blank.
fn read_first_line(path: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_owned())
}

/// The first processor model `/proc/cpuinfo` names.
fn read_processor() -> Option<String> {
    let text = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        let value = value.trim();
        (name.trim() == "model name" && !value.is_empty()).then(|| value.to_owned())
    })
}

/// The conditions every figure of one benchmark run is taken under, and the standing they carry.
///
/// Set once for a run, so that every figure in one report is taken at the same block size, sample
/// rate and number of runs, and labelled the same way.
#[derive(Debug, Clone, Copy)]
pub struct Benchmark {
    /// The block size, in samples: [`DEVICE_BLOCK`](crate::DEVICE_BLOCK) for a figure that stands
    /// for the running instrument.
    pub block: NonZeroUsize,
    /// The sample rate, which decides how long a block lasts.
    pub rate: SampleRate,
    /// How many times each figure is timed.
    ///
    /// One run on a shared machine measures the machine's load as much as the code, so each
    /// figure is the fastest or the slowest of several, as its own documentation says.
    pub runs: NonZeroUsize,
    /// Whether the figures are taken on the machine the instrument is played on. Nothing here can
    /// tell, so the person running the benchmark says.
    pub standing: Standing,
}

impl Benchmark {
    /// How long one block lasts at this rate, in seconds.
    #[must_use]
    pub fn block_lasts(&self) -> f64 {
        count_to_f64(self.block.get()) / self.rate.get()
    }

    /// Times the rendering of one block of `notes` notes of `sound`, one note after another on
    /// one core, and keeps the fastest run.
    ///
    /// No notes is taken as one: a benchmark of nothing is not a useful answer.
    ///
    /// implements: CAP.TOOLING.BENCHMARK
    /// uses: CAP.ENGINE.RENDER.BLOCK
    /// uses: CAP.ENGINE.RENDER.SETTINGS
    /// uses: CAP.TOOLING.ANALYSIS.ALIASING
    #[must_use]
    pub fn time_block(&self, notes: usize, sound: Sound, quality: Quality) -> Reading {
        let notes = notes.max(1);
        let block = self.block.get();
        let shape = test_waveform();
        let mut renderer = Renderer::new(quality, block);
        let mut voice_buffer = vec![0.0; block];
        let mut mixed = vec![0.0; block];
        // Feedback state per note, so that the benchmark pays what playing a chord really costs
        // rather than sharing one feedback loop between unrelated notes.
        let mut memories: Vec<FeedbackState> = (0..notes).map(|_| FeedbackState::new()).collect();

        let times = self.timed(|_| {
            mixed.fill(0.0);
            for (note, memory) in memories.iter_mut().enumerate() {
                let voice = sound.voice(&shape, note);
                render_from_the_start(&mut renderer, &voice, self.rate, memory, &mut voice_buffer);
                add_into(&mut mixed, &voice_buffer);
            }
        });
        // Prevents the optimiser from removing the sum as unused, at no measurable cost.
        std::hint::black_box(&mixed);

        self.reading(notes, sound, quality, times)
    }

    /// The same block, with the notes spread across `across` threads, counting the calling one.
    ///
    /// This sits beside [`Benchmark::time_block`] rather than replacing it. That one times the
    /// engine: one note after another on one core. This one times the same work with the notes
    /// distributed across threads, which is what the instrument does. Both are reported because the
    /// difference between them is what distributing the notes is worth, and a single number could
    /// not show that.
    ///
    /// Every note is rendered into its own buffer and the buffers are summed in note order, so this
    /// produces the same samples as [`Benchmark::time_block`], bit for bit. It measures a different
    /// way of producing the same block, not a different block.
    ///
    /// implements: CAP.TOOLING.BENCHMARK
    /// uses: CAP.ENGINE.RENDER.BLOCK
    /// uses: CAP.ENGINE.RENDER.SETTINGS
    /// uses: CAP.TOOLING.ANALYSIS.ALIASING
    #[must_use]
    pub fn time_block_spread(
        &self,
        notes: usize,
        sound: Sound,
        quality: Quality,
        across: NonZeroUsize,
    ) -> Reading {
        let notes = notes.max(1);
        let block = self.block.get();
        let shape = test_waveform();
        let mut own_renderer = Renderer::new(quality, block);
        let mut helpers: Vec<Renderer> = (1..across.get())
            .map(|_| Renderer::new(quality, block))
            .collect();
        let mut buffers = vec![vec![0.0; block]; notes];
        let mut mixed = vec![0.0; block];
        let mut memories: Vec<FeedbackState> = (0..notes).map(|_| FeedbackState::new()).collect();
        let each = notes.div_ceil(across.get());

        let rate = self.rate;
        let render = |renderer: &mut Renderer, part: &mut [NoteWork<'_>]| {
            for (note, memory, buffer) in part.iter_mut() {
                let voice = sound.voice(&shape, *note);
                render_from_the_start(renderer, &voice, rate, memory, buffer);
            }
        };
        let times = self.timed(|_| {
            mixed.fill(0.0);
            {
                let mut work: Vec<NoteWork<'_>> = memories
                    .iter_mut()
                    .zip(buffers.iter_mut())
                    .enumerate()
                    .map(|(note, (memory, buffer))| (note, memory, buffer.as_mut_slice()))
                    .collect();
                // The calling thread takes the first share of the notes, and each helper one of
                // the rest.
                let mut parts = work.chunks_mut(each);
                let own_part = parts.next().unwrap_or_default();
                std::thread::scope(|scope| {
                    for (renderer, part) in helpers.iter_mut().zip(parts) {
                        scope.spawn(move || render(renderer, part));
                    }
                    render(&mut own_renderer, own_part);
                });
            }
            for buffer in &buffers {
                add_into(&mut mixed, buffer);
            }
        });
        std::hint::black_box(&mixed);

        self.reading(notes, sound, quality, times)
    }

    /// A reading of `notes` notes of `sound`, from its times.
    fn reading(&self, notes: usize, sound: Sound, quality: Quality, times: Times) -> Reading {
        let block = self.block.get();
        Reading {
            notes,
            quality,
            block,
            rate: self.rate.get(),
            work_per_block: block * quality.factor() * notes * sound.operators(),
            fastest: times.fastest,
            slowest: times.slowest,
            standing: self.standing,
        }
    }

    /// Times `work` once per run, passing it the run's number, counted from 0.
    fn timed(&self, mut work: impl FnMut(usize)) -> Times {
        let mut times = Times {
            fastest: f64::INFINITY,
            slowest: 0.0,
        };
        for run in 0..self.runs.get() {
            let started = Instant::now();
            work(run);
            let took = started.elapsed().as_secs_f64();
            times.fastest = times.fastest.min(took);
            times.slowest = times.slowest.max(took);
        }
        times
    }
}

/// One note's share of a block spread across threads: its place in the chord, its feedback state,
/// and the buffer it is rendered into.
type NoteWork<'a> = (usize, &'a mut FeedbackState, &'a mut [f64]);

/// The fastest and the slowest of a set of timed runs, in seconds.
#[derive(Debug, Clone, Copy)]
struct Times {
    fastest: f64,
    slowest: f64,
}

/// One reading: the request, its cost, and the figure's standing.
#[derive(Debug, Clone)]
pub struct Reading {
    /// The number of notes sounding together.
    pub notes: usize,
    /// The oversampling setting.
    pub quality: Quality,
    /// The block size, in samples.
    pub block: usize,
    /// The sample rate, which decides how long a block lasts.
    pub rate: f64,
    /// Exact and machine-independent: the operator samples the renderer must produce for one
    /// block, across every sounding note.
    pub work_per_block: usize,
    /// The fastest of the timed runs, in seconds.
    ///
    /// The fastest rather than the mean, deliberately: a slow run means something else on a shared
    /// machine took the processor, which says nothing about this code. The fastest run is the
    /// closest available estimate of the work's own cost.
    pub fastest: f64,
    /// The slowest of the timed runs, in seconds. Kept because the spread indicates how contended
    /// the machine was.
    pub slowest: f64,
    /// Whether the figure was taken on the machine the instrument is played on.
    pub standing: Standing,
}

impl Reading {
    /// The duration of the block this represents, in seconds.
    #[must_use]
    pub fn block_lasts(&self) -> f64 {
        count_to_f64(self.block) / self.rate
    }

    /// The fraction of real time the fastest run took.
    ///
    /// Below 1 means the block was rendered faster than real time, which is the requirement. At
    /// 0.5 the machine does the work in half the time available.
    #[must_use]
    pub fn fraction_of_real_time(&self) -> f64 {
        self.fastest / self.block_lasts()
    }

    /// The polyphony this reading suggests could be sustained, on this machine, at this setting.
    ///
    /// An indication and never a promise, and the type says so: it is only ever read alongside
    /// `standing`. No polyphony may be promised from anything but timing on the machine the
    /// instrument is played on, so a figure from a projected reading only indicates where to look.
    #[must_use]
    pub fn notes_this_suggests(&self) -> f64 {
        if self.fastest <= 0.0 {
            return f64::INFINITY;
        }
        count_to_f64(self.notes) * (self.block_lasts() / self.fastest)
    }
}

/// Renders one block of `voice` from the note's first moment, with the LFO starting there too.
fn render_from_the_start(
    renderer: &mut Renderer,
    voice: &Voice<'_>,
    rate: SampleRate,
    memory: &mut FeedbackState,
    out: &mut [f64],
) {
    renderer.render(
        voice,
        rate,
        Moment::ZERO,
        LfoClock::alone(Moment::ZERO),
        memory,
        out,
    );
}

/// Adds `voice` into `mixed`, sample by sample.
fn add_into(mixed: &mut [f64], voice: &[f64]) {
    for (sum, value) in mixed.iter_mut().zip(voice) {
        *sum += *value;
    }
}
