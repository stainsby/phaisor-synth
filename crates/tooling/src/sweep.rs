//! Every patch in a library measured against the reference renderer:
//! `CAP.TOOLING.REFERENCE.SWEEP`.
//!
//! A comparison of a handful of patches chosen by hand says little about the library. The aim is
//! confidence that this instrument can produce every DX7 sound, and confidence across a library is
//! a distribution, which needs every patch in it.
//!
//! It does not decide whether a patch is good, nor whether a listener would call two renders the
//! same. It reports how far apart they are by a measure whose limits are stated wherever its
//! figures are, and ranks patches by that distance so that work goes where the error is largest.
//!
//! What it adds beyond running the comparison many times is the ranking. How many patches use a
//! parameter says nothing about how far wrong ignoring that parameter makes a patch; this ranks by
//! the error itself.
//!
//! The figures a sweep reports about the whole library, and the guard that holds a later sweep to
//! them, are in [`Figures`].
//!
//! implements: CAP.TOOLING.REFERENCE.SWEEP
//! uses: CAP.TOOLING.REFERENCE.CHARACTER
//! uses: CAP.PATCH.IMPORT
//! uses: CAP.PATCH.GATHER
//! uses: CAP.IO.PLAY
//! uses: CAP.TOOLING.ANALYSIS.SPECTRUM

use std::error::Error;
use std::fmt;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::lfo::LfoClock;
use phaisor_engine::op::{Key, Moment, Span, Velocity};
use phaisor_engine::render::{Quality, Renderer, SampleRate, Voice};
use phaisor_io::notes::Message;
use phaisor_io::sound::{InstrumentSettings, Sound};
use phaisor_patch::gathering::{self, PassedOver};
use phaisor_patch::{Patch, dx7};

use crate::DEVICE_BLOCK;
use crate::bank::{self, BankVoice, VoiceError};
use crate::character::{Character, CharacterError, character};
use crate::command_line::{self, CommandLine, in_full};
use crate::convert::{count_to_f64, length_of, samples_in, to_count};
use crate::offline;

mod figures;
mod reference;

pub use figures::{
    BaselineError, Figures, Movement, QUANTILE_ALLOWANCE_DB, SHARE_ALLOWANCE_POINTS, Unmeasured,
    cell, sound_number, write_unmeasured,
};
pub use reference::{
    REFERENCE_RATE, ReferenceError, RenderError, read_reference, render_reference,
};

#[cfg(test)]
mod tests;

/// The sample rate of every measurement here, in Hz.
///
/// The reference renderer's rate, not the DX7's. The DX7 ran at 49,096 Hz and the renderer runs
/// at 44,100 Hz. Whether that difference matters is an open question; what matters here is that
/// both sides of every comparison use the same rate, which they do.
pub const RATE: f64 = 44_100.0;

/// [`RATE`] as the engine takes it.
///
/// # Panics
///
/// Never: [`RATE`] is a finite rate above zero.
#[must_use]
pub fn sample_rate() -> SampleRate {
    SampleRate::new(RATE).expect("44,100 Hz is a sample rate")
}

/// The velocity every compared note is struck at, given to the reference renderer and to this
/// instrument alike.
///
/// On the MIDI scale of 1 to 127, and not the maximum: what matters is that both sides are struck
/// the same. An operator's output level follows velocity through its velocity sensitivity, so two
/// renders struck differently would differ by that alone, and the difference would read as a fault
/// in the engine. Every figure a sweep reports, and every baseline a sweep is held to, is measured
/// at this velocity, so changing it moves them all.
pub const VELOCITY: Velocity = Velocity::new(99).expect("99 is a velocity, 1 to 127");

/// When a compared note is released unless another time is asked for, in seconds from note-on.
pub const HELD: f64 = 1.0;

/// The length of a compared render unless another is asked for, in seconds.
pub const TOTAL: f64 = 2.0;

/// The notes a sweep measures each sound at unless others are asked for.
///
/// Three, two octaves apart, because one note is not enough: everything that varies across the
/// keyboard, keyboard level scaling above all, is invisible at a single note. 36 is two octaves
/// below middle C, 60 is middle C, 84 is two octaves above.
pub const NOTES: [Key; 3] = [
    Key::new(36).expect("36 is a MIDI key"),
    Key::MIDDLE_C,
    Key::new(84).expect("84 is a MIDI key"),
];

/// How many sounds are measured at once unless another number is asked for.
///
/// Deliberately well under a typical machine's core count, so that a sweep does not take over a
/// machine shared with other work.
pub const THREADS: NonZeroUsize = NonZeroUsize::new(8).expect("eight is not zero");

/// The block size this instrument renders in: the audio thread's. Any block size gives the same
/// samples.
const BLOCK: usize = DEVICE_BLOCK.get();

/// One patch's result at one note.
#[derive(Debug, Clone)]
pub struct Reading {
    /// The bank file it came from, by file name alone.
    pub bank: String,
    /// The voice in that bank.
    pub voice: bank::Voice,
    /// The voice name stored in the patch.
    pub name: String,
    /// The note it was measured at.
    pub note: Key,
    /// The timbre distance between the two renders, in dB. Zero would be identical.
    pub tone_db: f64,
    /// The amplitude-envelope distance between them, in dB.
    pub shape_db: f64,
}

/// What could not be measured, and why. Counted and named rather than dropped.
#[derive(Debug, Clone)]
pub struct Refusal {
    /// The bank file it came from, by file name alone; or, where a folder of the library could not
    /// be read, that folder's path.
    pub bank: String,
    /// The voice, or `None` where a whole file or folder could not be read.
    pub voice: Option<bank::Voice>,
    /// The reason, in plain English.
    pub because: String,
}

/// Which of a reading's two distances a distribution is taken over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aspect {
    /// The timbre distance, [`Reading::tone_db`].
    Tone,
    /// The amplitude-envelope distance, [`Reading::shape_db`].
    ///
    /// A sound can have the right timbre and the wrong envelope: `WATER GDN`, sound 25 of the DX7's
    /// `ROM2B.syx`, measured 0.5 dB in timbre and 5.4 dB in envelope at note 84, on 2026-12-05,
    /// with `sweep-corpus <reference renderer> <DX7 collection> --worst=1312`. Without this
    /// distribution, a library-wide drift in envelopes could not be seen, and the regression guard
    /// could not catch it.
    Shape,
}

impl Aspect {
    /// This aspect's distance in one reading.
    const fn of(self, reading: &Reading) -> f64 {
        match self {
            Self::Tone => reading.tone_db,
            Self::Shape => reading.shape_db,
        }
    }
}

/// The settings every figure of a sweep is measured at: the notes, when each note is released, how
/// long each render lasts, and the velocity each note is struck at.
///
/// A report states them, and a baseline taken at others is refused before anything is measured,
/// because each moves every figure in the library at once: a comparison across them would report a
/// change in what was measured as a change in the instrument.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredAt {
    /// The notes, lowest first, each once.
    notes: Vec<Key>,
    /// When each note is released, and how long its render lasts.
    timing: Timing,
    /// The velocity each note is struck at.
    velocity: Velocity,
}

impl MeasuredAt {
    /// A sweep's settings: each sound at each of `notes`, timed by `timing`, and struck at
    /// [`VELOCITY`].
    ///
    /// The notes are a set: given in any order, and a note given twice is measured once. Measured
    /// twice, its readings would count twice in every distribution and every share.
    #[must_use]
    pub fn new(mut notes: Vec<Key>, timing: Timing) -> Self {
        notes.sort_unstable();
        notes.dedup();
        Self {
            notes,
            timing,
            velocity: VELOCITY,
        }
    }

    /// The notes, lowest first, each once.
    #[must_use]
    pub fn notes(&self) -> &[Key] {
        &self.notes
    }

    /// When each note is released, and how long its render lasts.
    #[must_use]
    pub const fn timing(&self) -> Timing {
        self.timing
    }

    /// The velocity each note is struck at.
    #[must_use]
    pub const fn velocity(&self) -> Velocity {
        self.velocity
    }
}

/// A sweep's own settings: [`NOTES`], [`Timing::default`] and [`VELOCITY`].
impl Default for MeasuredAt {
    fn default() -> Self {
        Self::new(NOTES.to_vec(), Timing::default())
    }
}

/// Everything one sweep found.
#[derive(Debug, Default)]
pub struct Sweep {
    /// The settings every reading was measured at.
    pub measured_at: MeasuredAt,
    /// How many bank files were swept. Each holds [`dx7::VOICES`] sounds, measured or refused.
    pub banks: usize,
    /// Every reading, one per patch per note.
    pub readings: Vec<Reading>,
    /// Everything that could not be measured.
    pub refusals: Vec<Refusal>,
}

impl Sweep {
    /// How many sounds were swept, measured or not: every voice of every bank.
    #[must_use]
    pub const fn sounds(&self) -> usize {
        self.banks * dx7::VOICES
    }

    /// One aspect's figures, sorted, so that the distribution can be read off.
    ///
    /// Sorted rather than averaged, deliberately. A mean over a library where most patches are
    /// close and a few are far off says nothing useful about either group, and it is exactly the
    /// kind of single number that makes a result look better than it is.
    #[must_use]
    pub fn distribution(&self, aspect: Aspect) -> Vec<f64> {
        let mut all: Vec<f64> = self.readings.iter().map(|r| aspect.of(r)).collect();
        all.sort_by(f64::total_cmp);
        all
    }

    /// The number of readings at or below a given distance in one aspect, in dB.
    #[must_use]
    pub fn within(&self, aspect: Aspect, decibels: f64) -> usize {
        self.readings
            .iter()
            .filter(|r| aspect.of(r) <= decibels)
            .count()
    }

    /// The worst patches by timbre, worst first, one entry per patch rather than per note.
    ///
    /// A patch is as bad as its worst note. Averaging its notes would hide a fault that appears
    /// only at one end of the keyboard, which is why a sweep measures at more than one note.
    #[must_use]
    pub fn worst_sounds(&self, how_many: usize) -> Vec<&Reading> {
        let mut worst: Vec<&Reading> = Vec::new();
        for reading in &self.readings {
            match worst
                .iter_mut()
                .find(|held| held.bank == reading.bank && held.voice == reading.voice)
            {
                Some(held) if held.tone_db < reading.tone_db => *held = reading,
                Some(_) => {}
                None => worst.push(reading),
            }
        }
        worst.sort_by(|a, b| b.tone_db.total_cmp(&a.tone_db));
        worst.truncate(how_many);
        worst
    }
}

/// The quantile at `share`, from 0 to 1, of a sorted list: the element nearest to the place
/// `share × (len − 1)`, counting from 0, with a place halfway between two elements taking the
/// later.
///
/// Not interpolated, so every quantile is one of the measurements. Of ten values, a share of 0.25
/// is the place 2.25 and reads the third value, and a share of 0.30 is the place 2.7 and reads the
/// fourth.
///
/// `None` if the list is empty.
fn at_share(sorted: &[f64], share: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let at = to_count((count_to_f64(sorted.len() - 1) * share).round());
    sorted.get(at).copied()
}

/// How one note of an imported patch is rendered: the settings in which the commands that render
/// imported patches differ, in one place.
///
/// The fields exist because the callers genuinely differ, and in nothing else: a spectrum may be
/// measured on a held note, while a sweep releases it; one comparison strikes harder than another,
/// or renders at another oversampling setting. The sample rate is the caller's too, as it is for
/// [`render_voice`]: the engine plays at any rate, and a caller wanting a patch at a rate other
/// than [`RATE`] would otherwise have to copy this conversion to get it. Every comparison with the
/// reference is at [`RATE`]. Anything not named here is not the caller's choice: the transpose,
/// keyboard level scaling and each operator's amplitude modulation sensitivity are read from the
/// patch itself, every time, and a caller cannot switch them off.
///
/// Each field is of a type that holds only a value of its kind: a length of time, a moment in the
/// note, a velocity, a sample rate and an oversampling setting. The length is any finite span, and
/// the render is held in memory whole, so a length the machine cannot hold fails when the render is
/// allocated; a length read from a command line is bounded first, by [`Timing::LONGEST`].
#[derive(Debug, Clone, Copy)]
pub struct How {
    /// The render length.
    pub length: Span,
    /// The note-off time, measured from note-on, or `None` to hold the note throughout.
    pub held: Option<Moment>,
    /// The velocity.
    pub velocity: Velocity,
    /// The sample rate.
    pub rate: SampleRate,
    /// The oversampling setting.
    pub quality: Quality,
}

impl How {
    /// The standard render for comparison with the reference: `length` long, released at `held`,
    /// at the velocity and sample rate the reference renders use, at the default oversampling
    /// setting.
    #[must_use]
    pub fn compared(length: Span, held: Moment) -> Self {
        Self {
            length,
            held: Some(held),
            velocity: VELOCITY,
            rate: sample_rate(),
            quality: Quality::DEFAULT,
        }
    }
}

/// Renders one note of an imported patch through this instrument: the instrument's own conversion
/// from a patch, [`Sound::of`], played by its own player, block by block as the audio thread plays
/// it, with the release on its own sample ([`offline::play`]). What is measured is the route that
/// plays, not a copy of it.
///
/// Every program in this crate that renders an imported patch calls this rather than rendering it
/// another way, deliberately: a route of its own would measure something other than what the
/// figures describe. `only_one_place_turns_an_imported_sound_into_audio` holds the crate to it.
///
/// So the patch's settings are not parameters. A caller sets the length, release, velocity, sample
/// rate and oversampling; it cannot choose whether to honour what the patch specifies. Every other
/// instrument setting is at its default: no effects, unity volume, the performance controls at
/// rest, no glide or split, and note cutoff off, so that each note ends through its own release.
///
/// The player's fixed delay, the output peak limiter's lookahead, is dropped from the start, so
/// that the first sample is the note-on, as it is in the reference renderer's render. The two are
/// compared window by window, so a render that started late would set each window against an
/// earlier part of the reference's note; left in, the delay moves eight of a whole-library sweep's
/// figures beyond their allowance.
#[must_use]
pub fn render_ours_how(patch: &Patch, note: Key, how: How) -> Vec<f64> {
    let sound = Sound::of(
        patch,
        &InstrumentSettings {
            quality: how.quality,
            ..InstrumentSettings::default()
        },
    );
    let mut player = offline::player(&sound, how.rate, DEVICE_BLOCK);
    let late = player.delay_in_samples();
    let mut cues = vec![(
        0,
        Message::NoteOn {
            note,
            velocity: how.velocity.get(),
        },
    )];
    if let Some(held) = how.held {
        cues.push((
            samples_in(held.get(), how.rate.get()),
            Message::NoteOff { note },
        ));
    }
    let mut out = offline::play(
        &mut player,
        &cues,
        samples_in(how.length.get(), how.rate.get()) + late,
    );
    out.drain(..late);
    out
}

/// Renders one voice from note-on, block by block as the audio thread does, for `samples` samples.
///
/// For a program that builds a voice from nothing to measure one setting alone, with no patch to
/// be faithful to. An imported patch is rendered by [`render_ours_how`].
///
/// # Panics
///
/// Never: a count of samples over a [`SampleRate`], finite and above zero, is a moment in the note.
#[must_use]
pub fn render_voice(
    voice: &Voice<'_>,
    quality: Quality,
    per_second: SampleRate,
    samples: usize,
) -> Vec<f64> {
    let rate = per_second.get();
    let mut out = vec![0.0; samples];
    let mut renderer = Renderer::new(quality, BLOCK);
    let mut remembered = FeedbackState::new();
    let mut at = 0;
    while at < samples {
        let end = (at + BLOCK).min(samples);
        let from = Moment::new(count_to_f64(at) / rate)
            .expect("a place in the note at a positive rate is a moment after its start");
        renderer.render(
            voice,
            per_second,
            from,
            LfoClock::alone(from),
            &mut remembered,
            &mut out[at..end],
        );
        at = end;
    }
    out
}

/// Renders one note the standard way: [`How::compared`], `length` long and released at `held`.
#[must_use]
pub fn render_ours(patch: &Patch, note: Key, length: Span, held: Moment) -> Vec<f64> {
    render_ours_how(patch, note, How::compared(length, held))
}

/// Why one patch could not be measured.
#[derive(Debug)]
pub enum MeasureError {
    /// The reference renderer's render held no samples.
    EmptyRender,
    /// The voice could not be read from the bank or turned into a patch.
    Import(VoiceError),
    /// The two renders could not be compared.
    Character(CharacterError),
}

impl fmt::Display for MeasureError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRender => out.write_str("the reference rendering held no samples"),
            Self::Import(fault) => fault.fmt(out),
            Self::Character(fault) => fault.fmt(out),
        }
    }
}

/// An import fault, and a comparison refused, are each shown as itself, so its own cause, if it
/// has one, is this one's.
impl Error for MeasureError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::EmptyRender => None,
            Self::Import(fault) => fault.source(),
            Self::Character(fault) => fault.source(),
        }
    }
}

impl From<VoiceError> for MeasureError {
    fn from(fault: VoiceError) -> Self {
        Self::Import(fault)
    }
}

impl From<CharacterError> for MeasureError {
    fn from(fault: CharacterError) -> Self {
        Self::Character(fault)
    }
}

/// Measures one job, given the bytes of its bank and the reference renderer's render of it, with
/// the note released at `held`.
///
/// # Errors
///
/// [`MeasureError::EmptyRender`] if the reference render is empty, [`MeasureError::Import`] if the
/// voice cannot be imported, and [`MeasureError::Character`] if the two renders cannot be
/// compared.
pub fn measure(
    job: &Job,
    bank: &[u8],
    theirs: &[f64],
    held: Moment,
) -> Result<Reading, MeasureError> {
    measure_and_render(job, bank, theirs, held).map(|(reading, _)| reading)
}

/// [`measure`], giving back this instrument's render beside the reading, for a caller that
/// measures the same two renders in other ways as well.
///
/// # Errors
///
/// As [`measure`].
pub fn measure_and_render(
    job: &Job,
    bank: &[u8],
    theirs: &[f64],
    held: Moment,
) -> Result<(Reading, Vec<f64>), MeasureError> {
    if theirs.is_empty() {
        return Err(MeasureError::EmptyRender);
    }
    let BankVoice { name, patch, .. } = BankVoice::of(bank, job.voice)?;

    let ours = render_ours(
        &patch,
        job.note,
        length_of(theirs.len(), sample_rate()),
        held,
    );
    let Character {
        tone_db, shape_db, ..
    } = character(theirs, &ours, RATE)?;

    let reading = Reading {
        bank: job.bank_name(),
        voice: job.voice,
        name,
        note: job.note,
        tone_db,
        shape_db,
    };
    Ok((reading, ours))
}

/// When a compared note is released, and how long each render of it lasts: a render that lasts
/// some time, no longer than [`Timing::LONGEST`], and a release within it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Timing {
    /// The note-off time, measured from note-on.
    held: Moment,
    /// The render length: above zero, at most [`Timing::LONGEST`], and not before `held`.
    total: Span,
}

impl Timing {
    /// The longest render a timing allows, in seconds: ten minutes.
    ///
    /// Reasoned, not measured. A render is held in memory whole, as 8-byte samples: ten minutes at
    /// [`RATE`] is 212 MB, and a sweep holds at least two renders on each of its threads. That is
    /// far longer than any comparison here needs, a sweep's own renders being [`TOTAL`] long, and a
    /// mistyped length past it is refused when it is read rather than failing when its first render
    /// is allocated.
    pub const LONGEST: f64 = 600.0;

    /// A note released `held` seconds after it starts, in a render `total` seconds long, or `None`
    /// unless the render lasts some time, no longer than [`Timing::LONGEST`], and the release falls
    /// within it.
    #[must_use]
    pub fn new(held: f64, total: f64) -> Option<Self> {
        let total =
            Span::new(total).filter(|total| total.get() > 0.0 && total.get() <= Self::LONGEST)?;
        Moment::new(held)
            .filter(|held| held.get() <= total.get())
            .map(|held| Self { held, total })
    }

    /// The note-off time, measured from note-on.
    #[must_use]
    pub const fn held(self) -> Moment {
        self.held
    }

    /// The render length.
    #[must_use]
    pub const fn total(self) -> Span {
        self.total
    }

    /// Reads `--held=<seconds>` and `--total=<seconds>`, each taking the default given where it is
    /// absent.
    ///
    /// # Errors
    ///
    /// [`command_line::Error::Invalid`] where either does not parse, the render lasts no time or
    /// longer than [`Timing::LONGEST`], or the release falls outside it, naming the option and the
    /// value.
    pub fn read(line: &CommandLine, held: f64, total: f64) -> Result<Self, command_line::Error> {
        let total: f64 = line.value_or("total", total)?;
        let held: f64 = line.value_or("held", held)?;
        if Self::new(0.0, total).is_none() {
            return Err(command_line::Error::invalid(
                "total",
                &total.to_string(),
                format!(
                    "a render must last some time, and at most {} s",
                    Self::LONGEST
                ),
            ));
        }
        Self::new(held, total).ok_or_else(|| {
            command_line::Error::invalid(
                "held",
                &held.to_string(),
                format!(
                    "a note is released between its start and the end of the render, {total} s"
                ),
            )
        })
    }
}

/// A sweep's own timing: released at [`HELD`], [`TOTAL`] long.
impl Default for Timing {
    fn default() -> Self {
        Self::new(HELD, TOTAL).expect("the sweep's own timing is a timing")
    }
}

/// One unit of a sweep: one voice of one bank, at one note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    /// The bank file.
    pub bank: PathBuf,
    /// The voice in it.
    pub voice: bank::Voice,
    /// The note.
    pub note: Key,
}

impl Job {
    /// The bank's file name alone, as a report names it.
    #[must_use]
    pub fn bank_name(&self) -> String {
        self.bank
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    }
}

/// Every voice of every bank at every note: the banks in the order given, each bank's voices in
/// order, and each voice's notes in the order given.
#[must_use]
pub fn jobs(banks: &[PathBuf], notes: &[Key]) -> Vec<Job> {
    banks
        .iter()
        .flat_map(|bank| {
            bank::Voice::every().flat_map(move |voice| {
                notes.iter().map(move |&note| Job {
                    bank: bank.clone(),
                    voice,
                    note,
                })
            })
        })
        .collect()
}

/// Measures every job, `threads` at a time, and gives back what each measured and what each could
/// not, both in the order of the jobs, whatever order the threads finish them in.
///
/// No more threads are started than there are jobs. Each thread is given a file of its own for the
/// reference renderer to write into, named for this process and the thread, so that neither two
/// threads nor two sweeps running at once can read each other's render; it is removed when the
/// thread's work is done. A job `measure` fails is a [`Refusal`], with the failure and each of its
/// causes as its reason. `measured` is told how many jobs are finished after each one, for a caller
/// that reports progress.
///
/// # Panics
///
/// If `measure` or `measured` panics, the panic is carried to the caller; and if the system
/// refuses to start a thread, as it may when asked for more than it can run.
pub fn measure_all<T: Send>(
    jobs: &[Job],
    threads: NonZeroUsize,
    measure: impl Fn(&Job, &Path) -> Result<T, Box<dyn Error>> + Sync,
    measured: impl Fn(usize) + Sync,
) -> (Vec<T>, Vec<Refusal>) {
    let next = AtomicUsize::new(0);
    let finished = AtomicUsize::new(0);
    let outcomes = Mutex::new(Vec::with_capacity(jobs.len()));
    std::thread::scope(|scope| {
        for which in 0..workers(threads, jobs.len()) {
            let (next, finished, outcomes) = (&next, &finished, &outcomes);
            let (measure, measured) = (&measure, &measured);
            scope.spawn(move || {
                let scratch = std::env::temp_dir()
                    .join(format!("phaisor-sweep-{}-{which}.wav", std::process::id()));
                loop {
                    let place = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(place) else {
                        break;
                    };
                    let outcome = measure(job, &scratch).map_err(|why| Refusal {
                        bank: job.bank_name(),
                        voice: Some(job.voice),
                        because: in_full(why.as_ref()),
                    });
                    outcomes
                        .lock()
                        .expect("no thread panics while holding the outcomes")
                        .push((place, outcome));
                    measured(finished.fetch_add(1, Ordering::Relaxed) + 1);
                }
                // The file is gone already where the last job's render could not be written.
                let _ = std::fs::remove_file(&scratch);
            });
        }
    });
    let mut outcomes = outcomes
        .into_inner()
        .expect("no thread panics while holding the outcomes");
    outcomes.sort_by_key(|(place, _)| *place);
    let mut done = Vec::new();
    let mut refused = Vec::new();
    for (_, outcome) in outcomes {
        match outcome {
            Ok(result) => done.push(result),
            Err(refusal) => refused.push(refusal),
        }
    }
    (done, refused)
}

/// How many threads [`measure_all`] starts for `jobs` jobs, asked for `threads`: no more than there
/// are jobs, since a thread with none to take does nothing but cost the system a thread it may
/// refuse to start.
fn workers(threads: NonZeroUsize, jobs: usize) -> usize {
    threads.get().min(jobs)
}

/// Every bank file in a directory and the directories under it, or the file itself if a file is
/// given, in the patch importer's order; and every folder that could not be read, or path with
/// nothing at it, as a refusal.
///
/// The walk is the importer's own, `phaisor_patch::gathering::banks_under`, so that a sweep
/// measures the banks an import of the same library would read: in a fixed order, sorted at every
/// level, each file once however many routes reach it, and without following a folder link into a
/// loop. A folder that cannot be read is named rather than skipped, so that a library partly
/// unreadable is not reported as a smaller library.
///
/// # Errors
///
/// [`NoBanks`], with every folder that could not be read, where no bank file was found: there is
/// nothing to sweep.
pub fn banks_under(path: &Path) -> Result<(Vec<PathBuf>, Vec<Refusal>), NoBanks> {
    let gathered = gathering::banks_under(&[path.to_path_buf()]);
    let refused = gathered
        .passed_over
        .into_iter()
        .filter(|(_, why)| !matches!(why, PassedOver::NoBanksUnder))
        .map(|(at, why)| Refusal {
            bank: at.display().to_string(),
            voice: None,
            because: why.to_string(),
        })
        .collect();
    let banks: Vec<PathBuf> = gathered.banks.into_iter().map(|bank| bank.file).collect();
    if banks.is_empty() {
        return Err(NoBanks {
            library: path.to_path_buf(),
            unreadable: refused,
        });
    }
    Ok((banks, refused))
}

/// A library with no bank file in it, and every folder of it that could not be read.
#[derive(Debug)]
pub struct NoBanks {
    /// The bank file or directory given.
    pub library: PathBuf,
    /// Every folder under it that could not be read, and every path with nothing at it.
    pub unreadable: Vec<Refusal>,
}

impl fmt::Display for NoBanks {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}: no bank files here", self.library.display())?;
        for refusal in &self.unreadable {
            write!(out, "; {}: {}", refusal.bank, refusal.because)?;
        }
        Ok(())
    }
}

impl Error for NoBanks {}
