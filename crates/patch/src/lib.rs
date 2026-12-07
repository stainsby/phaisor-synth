//! Patches saved and loaded, kept in banks, and imported from DX7 banks. `CMP.PATCH`.
//!
//! Component: `CMP.PATCH`, specified in `docs/specifications/CMP.PATCH.md`.
//!
//! A patch is everything that decides what the instrument sounds like: each of the six operators'
//! waveform, frequency, envelope and level; the algorithm, which says which operators modulate
//! which and which are carriers; and the patch-wide settings such as the LFO, the pitch envelope
//! and transpose. It is the whole setting: loading a patch leaves nothing over from the one before.
//!
//! A patch is a YAML file, so that it can be read and repaired by hand ([`mod@format`] describes
//! it), and a bank is a directory of them ([`banks`]). HOME, the bank built into the program, is
//! kept by [`home`]; patches are copied, moved, removed and renamed by [`arranging`]; DX7 32-voice
//! banks are read by [`dx7`] and imported by [`importing`]. A save, a rename or a removal reaches
//! the disk before it returns, so that it survives a power cut; an import does once it has
//! finished. With the `testing` feature nothing is flushed, and the module `testing` offers a patch
//! with every setting moved. The feature is for the tests of the crates that use this one, so that
//! their hundreds of saves do not each wait for the disk, and the instrument is never built with it.
//!
//! Every error this crate returns words itself in one form: a clause in lower case, unless it
//! begins with a name such as HOME or a file's path, with no closing full stop, that says what
//! failed and includes its cause, such as what the operating system said. A caller shows it as it
//! is, after a file name or a colon, or makes it a sentence. Because the cause is in the words,
//! no error here gives it again as its [`source`](std::error::Error::source), so that a reporter
//! that walks the chain of causes does not print it twice.
//!
//! This crate is for Unix. A file arrives in a bank by hard link and rename, so that two
//! instruments open on one patch directory never lose each other's patches, and
//! HOME's files are marked read-only by their permission bits; both use `std::os::unix`.

#[cfg(not(unix))]
compile_error!(
    "phaisor-patch needs Unix: it moves files into place by hard link and sets Unix permission bits"
);

pub mod arranging;
mod arriving;
pub mod banks;
pub mod dx7;
mod flushing;
pub mod format;
pub mod gathering;
pub mod home;
pub mod importing;
mod listing;
pub mod naming;
pub mod places;
pub mod reading;
mod saving;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

#[cfg(test)]
mod tests;

use std::borrow::Borrow;
use std::fmt;
use std::io;
use std::path::PathBuf;

use phaisor_engine::graph::{Algorithm, OPERATORS, WouldLoop};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo};
use phaisor_engine::op::{
    Envelope, FrequencyRatio, LevelScaling, ModulationIndex, Rate, RateScaling, Tuning, Velocity,
    VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, Orientation, Phase, Unit};

pub use format::{CONTENTS_VERSION, HANDLES_PER_OPERATOR};
pub use listing::{Bank, NamedFile, NamedPatch, Names, NamesWork, bank, named_files_in};
pub use saving::{Loaded, load, load_whole, save, save_replacing};

/// The engine's type, re-exported here because a [`Patch`] holds one: callers reach it with the
/// patch, as `phaisor_patch::Transpose`.
pub use phaisor_engine::op::Transpose;

/// One operator's settings, as a patch holds them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OperatorSetting {
    /// The four controls that set its waveform.
    pub controls: Controls,
    /// The Invert and Reverse switches: whether the waveform is inverted, reversed, or both.
    pub orientation: Orientation,
    /// Its frequency: a ratio to the note's frequency or a fixed frequency, each with its detune.
    pub tuning: Tuning,
    /// Its start phase.
    pub start: Phase,
    /// Its Modulation: the scale of its output into the operators it modulates.
    pub amount: ModulationIndex,
    /// Its feedback amount: how much of its output is fed back into its own phase. 0 for an
    /// operator without feedback, and the default for a file that does not name it.
    pub feedback: ModulationIndex,
    /// Its output level at maximum velocity, from silence to [`Level::LOUDEST`]. This is the
    /// operator's maximum level, because Vel sens only reduces level.
    pub level: Level,
    /// Velocity sensitivity, 0 to 7: how much a lower velocity reduces the operator's output
    /// level, Modulation and feedback. At 0 the operator ignores velocity.
    pub velocity: VelocitySensitivity,
    /// Keyboard level scaling. At [`LevelScaling::NONE`] the level is the same across the
    /// keyboard.
    pub level_scaling: LevelScaling,
    /// Amplitude modulation sensitivity: how far the LFO modulates this operator's level. At
    /// [`AmpModSensitivity::NONE`] the LFO does not affect this operator.
    pub amp_mod_sensitivity: AmpModSensitivity,
    /// Its envelope generator.
    pub envelope: Envelope,
}

/// A whole instrument setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Patch {
    /// The algorithm: which operators modulate which, and which are carriers.
    pub algorithm: Algorithm,
    /// Every operator's own settings.
    pub operators: [OperatorSetting; OPERATORS],
    /// The LFO, one for the whole patch, modulating pitch and amplitude. At [`Lfo::STILL`] it
    /// changes nothing.
    pub lfo: Lfo,
    /// The pitch envelope.
    ///
    /// Shared by all six operators unless [`Self::own_pitch_envelopes`] gives each its own; a
    /// fixed-frequency operator is not moved by the shared one, as on the DX7. At
    /// [`PitchEnvelope::FLAT`] it changes nothing.
    pub pitch_envelope: PitchEnvelope,
    /// Which operators the patch uses.
    ///
    /// Presence is a matter for the editor, not the engine. The engine always has six operators;
    /// one that is not present is silent and connected to nothing. Presence decides what the screen
    /// shows and what a file holds: a file holds only the operators present.
    pub present: [bool; OPERATORS],
    /// Transpose: how far every note of the patch sits from the key played.
    ///
    /// A property of the patch, not of the keyboard. It moves only ratio operators: a
    /// fixed-frequency operator ignores the note, so it ignores transpose too, as on the DX7. This
    /// follows from transposing the note before each operator applies its own tuning, not from a
    /// separate rule.
    pub transpose: Transpose,
    /// Oscillator key sync: whether every operator's phase restarts at each note-on.
    ///
    /// On, every note of the patch is identical, which a bell or tuned percussion wants. Off, each
    /// note-on finds the operators at different phases, so a patch built on beating between
    /// operators varies from note to note, as a patch imitating a plucked or struck instrument
    /// often wants.
    ///
    /// On is the DX7's default.
    ///
    /// The reference renderer this project measures against does not implement oscillator key
    /// sync, so this setting is checked only against this instrument's own behaviour.
    pub osc_key_sync: bool,
    /// One pitch envelope per operator, where the patch gives each operator its own: the pitch
    /// envelope's All Ops switch off.
    ///
    /// `None` means the operators share [`Self::pitch_envelope`] (All Ops on, as on the DX7). An
    /// operator's own pitch envelope moves it even at a fixed frequency.
    pub own_pitch_envelopes: Option<[PitchEnvelope; OPERATORS]>,
    /// Whether the six operators' envelopes are linked: the Envelope group's All Ops switch.
    ///
    /// Editor state, not part of the sound: while it is on, an edit to one operator's envelope is
    /// made to all six, so they hold the same envelope. The engine never reads it.
    pub envelopes_linked: bool,
    /// Whether the six operators' keyboard scaling and Vel sens are linked: the Keyboard scaling
    /// group's All Ops switch.
    ///
    /// Editor state, not part of the sound, as [`Self::envelopes_linked`] is.
    pub keyboard_scaling_linked: bool,
}

impl Patch {
    /// Transpose as a frequency multiplier: 1 is no transpose, 2 an octave up.
    ///
    /// Computed here rather than where it is used, because the audio thread needs it once per patch
    /// rather than once per note and the interface needs the same value.
    #[must_use]
    pub fn pitch_factor(&self) -> f64 {
        2.0_f64.powf(f64::from(self.transpose.get()) / 12.0)
    }
}

impl OperatorSetting {
    /// This operator, stored under the DX7's velocity rule, converted to this instrument's form:
    /// its Level, Modulation and Feedback multiplied by exactly the gain its Vel sens adds at
    /// maximum velocity under that rule, so that it plays at every velocity as the DX7's rule would
    /// have it play.
    ///
    /// Under the DX7's rule, a velocity above about four fifths of the range raises an operator
    /// above its stored level. Here Vel sens only reduces level, so that raise becomes part of the
    /// stored values. The Level is first clamped to the DX7's full output level, the highest a DX7
    /// operator reaches before velocity raises it, and nothing else moves: the keyboard level
    /// scaling headroom stays the DX7's, computed before velocity is applied. An operator at Vel
    /// sens 0 is returned unchanged, to the bit.
    ///
    /// implements: CAP.PATCH.IMPORT
    #[must_use]
    pub fn velocity_folded_in(self) -> Self {
        if self.velocity == VelocitySensitivity::NONE {
            return self;
        }
        let by = self.velocity.dx7_gain_at(Velocity::MAX);
        let raised =
            |amount: ModulationIndex| ModulationIndex::new(amount.get() * by).unwrap_or(amount);
        Self {
            level: Level::nearest(self.level.get().min(Level::DX7_FULL.get()) * by),
            amount: raised(self.amount),
            feedback: raised(self.feedback),
            ..self
        }
    }

    /// What an operator holds when it is not present in the patch.
    ///
    /// Deliberately not the settings of a newly added operator. An operator that is not present is
    /// never heard or drawn, so what it holds cannot be observed; this exists only so that a slot
    /// the file did not describe holds valid values. A newly added operator's settings belong to
    /// the interface, the one place they are defined.
    #[must_use]
    #[expect(
        clippy::missing_panics_doc,
        reason = "every value given to a checked constructor here is a literal within its range"
    )]
    pub fn unused() -> Self {
        let unit = |value| Unit::new(value).expect("every value written here is within 0 to 1");
        let rate = |value| Rate::new(value).expect("every rate written here is within 0 to 99");
        Self {
            controls: Controls {
                interior: unit(0.5),
                shape: [unit(0.5); 3],
            },
            orientation: Orientation::AS_IS,
            tuning: Tuning::from_ratio(FrequencyRatio::ONE),
            start: Phase::ZERO,
            amount: ModulationIndex::new(1.0).expect("one is a modulation index"),
            feedback: ModulationIndex::NONE,
            level: Level::new(0.7).expect("0.7 is a level"),
            velocity: VelocitySensitivity::NONE,
            level_scaling: LevelScaling::NONE,
            amp_mod_sensitivity: AmpModSensitivity::NONE,
            envelope: Envelope {
                levels: [unit(1.0), unit(0.7), unit(0.7), unit(0.0)],
                rates: [rate(90), rate(60), rate(99), rate(60)],
                scaling: RateScaling::NONE,
            },
        }
    }
}

/// Why a patch could not be read or written.
///
/// Every variant names the file and says what is wrong with it. None is a fault in this program: a
/// damaged file, a file that is not a patch and a file in a format this version does not read are
/// all ordinary inputs, and the person needs to know which file failed and why. Where the cause is
/// another error, it is kept in the variant and given in the words.
#[derive(Debug)]
pub enum Error {
    /// The file could not be read at all.
    Unreadable {
        /// Which file.
        file: PathBuf,
        /// What the operating system said.
        because: io::Error,
    },
    /// The file is not YAML, the format a patch is written in.
    NotTheFormat {
        /// Which file.
        file: PathBuf,
        /// What the YAML reader said about it.
        because: yaml_rust2::ScanError,
    },
    /// The file is YAML but does not describe a patch.
    NotAPatch {
        /// Which file.
        file: PathBuf,
        /// What is missing or wrong, in words.
        because: String,
    },
    /// The file's routing has a loop in it, which no algorithm can have.
    Loops {
        /// Which file.
        file: PathBuf,
        /// The connection that closes the loop.
        because: WouldLoop,
    },
    /// The file names a contents version this version does not read, whatever the number. The
    /// refusal names both versions and never calls the file newer.
    FormatNotRead {
        /// Which file.
        file: PathBuf,
        /// What it says it is. This version reads [`CONTENTS_VERSION`].
        found: u32,
    },
    /// The file could not be written.
    NotWritten {
        /// Which file.
        file: PathBuf,
        /// What the operating system said.
        because: io::Error,
    },
    /// A folder is where the file would go.
    FolderInTheWay {
        /// Which file.
        file: PathBuf,
    },
    /// The file would go into HOME, which only the program's own presets are written into.
    HomeIsReadOnly {
        /// Which file.
        file: PathBuf,
    },
    /// A patch is already there, and replacing it was not asked for.
    AlreadyThere {
        /// Which file.
        file: PathBuf,
    },
}

impl Error {
    /// The file this is about.
    #[must_use]
    pub fn file(&self) -> &std::path::Path {
        match self {
            Self::Unreadable { file, .. }
            | Self::NotTheFormat { file, .. }
            | Self::NotAPatch { file, .. }
            | Self::Loops { file, .. }
            | Self::FormatNotRead { file, .. }
            | Self::NotWritten { file, .. }
            | Self::FolderInTheWay { file }
            | Self::HomeIsReadOnly { file }
            | Self::AlreadyThere { file } => file,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let file = self.file().display();
        match self {
            Self::Unreadable { because, .. } => write!(out, "{file} could not be read: {because}"),
            Self::NotTheFormat { because, .. } => {
                write!(out, "{file} is not a valid patch file: {because}")
            }
            Self::NotAPatch { because, .. } => {
                write!(out, "{file} is not a valid patch: {because}")
            }
            Self::Loops { because, .. } => write!(out, "{file} is not a valid patch: {because}"),
            Self::FormatNotRead { found, .. } => write!(
                out,
                "{file} is in patch format {found}, and this version of phaisor-synth reads format \
                 {CONTENTS_VERSION}; it was not loaded"
            ),
            // Nothing is said of what was there before: this is also the refusal of a flush the
            // disk refused once the file was in place, by then replacing whatever was there.
            Self::NotWritten { because, .. } => write!(out, "{file} could not be saved: {because}"),
            Self::FolderInTheWay { .. } => write!(
                out,
                "{file} could not be saved: a folder of that name is in its place"
            ),
            Self::HomeIsReadOnly { .. } => write!(
                out,
                "{file} could not be saved: {}",
                banks::Error::HomeIsReadOnly
            ),
            Self::AlreadyThere { .. } => {
                write!(out, "{file} is already there and was not replaced")
            }
        }
    }
}

/// The cause is in the words, so it is not given again as the source.
impl std::error::Error for Error {}

/// The default patch directory: `patches` in the XDG data folder, [`places::Places::patches`].
///
/// A directory in the user's home, not inside the project: patches found by experiment belong to
/// the user, and are not under version control.
#[must_use]
pub fn default_patch_directory() -> PathBuf {
    places::Places::here().patches()
}

/// Items joined as a sentence lists them: "A", "A and B", "A, B and C"; an empty string for none.
///
/// The form a list of names takes in this crate's words, such as the refusal to delete a bank and
/// the bank names in the import program's report. Where a long list is cut short is each caller's
/// own choice.
///
/// ```
/// assert_eq!(phaisor_patch::in_a_list(&["A", "B", "C"]), "A, B and C");
/// ```
#[must_use]
pub fn in_a_list<Item: Borrow<str>>(items: &[Item]) -> String {
    match items {
        [] => String::new(),
        [one] => one.borrow().to_owned(),
        [most @ .., last] => format!("{} and {}", most.join(", "), last.borrow()),
    }
}
