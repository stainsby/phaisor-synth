//! What the instrument was left set to, written when it closes and read when it opens.
//!
//! `ST.PLAY.19`: the current settings are saved when the program exits and restored, best effort,
//! at start-up. They include the audio output and MIDI input, which are reconnected at start-up,
//! the oversampling, the global and performance settings, and the patches being edited.
//!
//! Controller positions are not remembered: the settings that say what the two wheels do come
//! back, where a wheel was left does not. An instrument that opened with the mod wheel up would
//! open already under LFO modulation.
//!
//! The patches being edited are kept in patch files of their own, written and read by the patch
//! crate like every other patch, so they carry the same version, refusals and repairs. Only the
//! instrument's own settings and the device names need a format of their own (`file`).
//!
//! Nothing here may stop the instrument opening. A file that is missing, from a version this does
//! not understand, or damaged, leaves the instrument as it opens with nothing remembered, and says
//! so, rather than opening in a state nobody chose.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::op::Key;
use phaisor_engine::render::Quality;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_io::notes::{Glide, Polyphony};
use phaisor_io::perform::Performance;
use phaisor_io::sound::{Cutoff, Volume};
use phaisor_patch::places::Places;
use phaisor_patch::{HANDLES_PER_OPERATOR, Patch};

use crate::scaling::Scale;
use crate::side::{BySide, Side};

mod file;

/// The version of this file's contents: the only one read.
///
/// Raised whenever the shape of what is written changes. A file carrying any other number is left
/// alone rather than guessed at, and the instrument opens with nothing remembered. Within this
/// version, whatever a file does not carry is left at what the instrument opens with, and is
/// counted as not read; the one exception is Computer keys, which the file says reads as off where
/// it is absent.
const CONTENTS: u32 = 1;

/// What `split point` holds when the keyboard has no split.
const NO_SPLIT: i64 = -1;

/// What the instrument was left set to.
///
/// Every field is an instrument setting rather than a patch parameter, except the patches
/// themselves, which are carried beside this in files of their own.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Remembered {
    /// Volume.
    pub(crate) volume: Volume,
    /// The reverb.
    pub(crate) reverb: ReverbSettings,
    /// The chorus.
    pub(crate) chorus: ChorusMode,
    /// Spread: how far notes are panned across the stereo field by key.
    pub(crate) spread: Spread,
    /// The oversampling setting.
    pub(crate) quality: Quality,
    /// The performance settings for the wheels, the pedal and tuning: their settings, not where the
    /// controllers were left.
    pub(crate) performance: Performance,
    /// Polyphony.
    pub(crate) polyphony: Polyphony,
    /// Glide.
    pub(crate) glide: Glide,
    /// The split point, or `None` where the keyboard has no split.
    pub(crate) split_point: Option<Key>,
    /// Note cutoff: when a released note that has become inaudible is ended.
    pub(crate) cutoff: Cutoff,
    /// The scaling factor the whole screen was drawn at (`ST.SCREEN.02`).
    pub(crate) scale: Scale,
    /// The audio output in use, by the name it was chosen under.
    pub(crate) output: Option<String>,
    /// The MIDI input in use, by the name it was chosen under.
    pub(crate) keyboard: Option<String>,
    /// Whether the computer keyboard plays notes.
    pub(crate) computer_keys: bool,
    /// What each split was left holding.
    pub(crate) splits: BySide<RememberedSplit>,
    /// The split the panels were showing when the instrument closed.
    pub(crate) editing: Side,
}

/// What one split was left holding.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RememberedSplit {
    /// The saved patch the split was playing, by its file, or `None` where it was not a saved
    /// patch.
    pub(crate) named: Option<String>,
    /// The bank its patch list showed. `ST.PATCH.11` criterion 5.
    pub(crate) bank: Option<String>,
    /// Its own patch, carried in a file of its own beside the settings, or `None` where it has no
    /// such file or the file cannot be read.
    pub(crate) patch: Option<Patch>,
    /// Where its four waveform dials were left, for each operator in turn, carried in its patch's
    /// file.
    ///
    /// Carried because they cannot always be worked out from the patch: at a pure sine there is no
    /// direction of departure, so the reverse conversion hands back wherever the dials happened to
    /// open. `None` where the patch file does not carry them, and the dials are then worked out
    /// from the patch.
    pub(crate) handles: Option<Vec<[f64; HANDLES_PER_OPERATOR]>>,
}

/// Where the instrument's own files live: the settings in one folder, the patches being edited in
/// another.
///
/// Apart from the saved patches, so none of them appears in a patch list. The settings are
/// configuration and go in the standard configuration folder; the patches being edited are state
/// and go in the standard state folder. A test names one directory and gets both in it, through
/// [`Folders::one`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Folders {
    /// Where the settings file is.
    pub(crate) settings: PathBuf,
    /// Where each split's patch file is.
    pub(crate) patches: PathBuf,
}

impl Folders {
    /// Both in one directory.
    #[must_use]
    pub(crate) fn one(directory: &Path) -> Self {
        Self {
            settings: directory.to_path_buf(),
            patches: directory.to_path_buf(),
        }
    }

    /// The standard folders: the configuration folder for the settings, the state folder for the
    /// patches being edited.
    #[must_use]
    pub(crate) fn of(places: &Places) -> Self {
        Self {
            settings: places.config.clone(),
            patches: places.state.clone(),
        }
    }
}

/// Where the instrument's own files live for this run.
///
/// A different directory can be named in the environment (`PHAISOR_SETTINGS_HOME`), and anything
/// that starts this instrument without a person present must name one: the screen tests start the
/// real program, which writes these files when it closes, and would otherwise overwrite what the
/// player was last doing.
#[must_use]
pub(crate) fn default_folders() -> Folders {
    if let Ok(named) = std::env::var("PHAISOR_SETTINGS_HOME")
        && !named.is_empty()
    {
        return Folders::one(Path::new(&named));
    }
    Folders::of(&Places::here())
}

/// The file holding the instrument's settings.
#[must_use]
pub(crate) fn settings_file(directory: &Path) -> PathBuf {
    directory.join("settings.yaml")
}

/// The file holding one split's own patch.
///
/// Remembering a split only by the name of the file it came from would lose an unsaved edit to its
/// patch when the instrument closed, and a patch never saved could not come back at all.
#[must_use]
pub(crate) fn patch_file(directory: &Path, side: Side) -> PathBuf {
    directory.join(match side {
        Side::Lower => "current-lower.phaisor",
        Side::Upper => "current-upper.phaisor",
    })
}

/// Write what the instrument was left set to.
///
/// Nothing here may stop the instrument closing, so a failure is returned for the caller to
/// report. Each split's patch is written by `CMP.PATCH`'s own saving.
///
/// implements: CAP.UI.REMEMBER
/// uses: CAP.PATCH.SAVE
///
/// # Errors
///
/// The first file that could not be written.
pub(crate) fn save_in(remembered: &Remembered, folders: &Folders) -> Result<(), NotSaved> {
    std::fs::create_dir_all(&folders.settings)?;
    std::fs::create_dir_all(&folders.patches)?;
    std::fs::write(settings_file(&folders.settings), file::text_of(remembered))?;

    // Overwritten each time: these two files are the instrument's own record of the patches being
    // edited, in no bank. The waveform dials' handle positions go in with each patch. One split at
    // a time, the lower first, so that a failure on the upper cannot cost the lower's patch.
    for side in Side::BOTH {
        let split = &remembered.splits[side];
        let file = patch_file(&folders.patches, side);
        match &split.patch {
            Some(patch) => {
                phaisor_patch::save_replacing(patch, &file, None, split.handles.as_deref())?;
            }
            // A split with no patch of its own leaves no file behind, or the next opening would
            // give it back a patch it had been told to give up. One already gone is what was
            // wanted.
            None => match std::fs::remove_file(&file) {
                Err(fault) if fault.kind() != io::ErrorKind::NotFound => {
                    return Err(NotSaved::LeftBehind { file, fault });
                }
                _ => {}
            },
        }
    }
    Ok(())
}

/// Why what the instrument was left set to could not be written. Its [`Display`](fmt::Display) is
/// what the system or the patch writer said, after the file's path where a file could not be
/// removed.
#[derive(Debug)]
pub(crate) enum NotSaved {
    /// A folder or the settings file could not be written.
    Settings(io::Error),
    /// A split's patch could not be written.
    Patch(phaisor_patch::Error),
    /// The patch file of a split that no longer has a patch of its own could not be removed, so
    /// the next opening would give that split it back.
    LeftBehind {
        /// The file.
        file: PathBuf,
        /// What the system said.
        fault: io::Error,
    },
}

impl fmt::Display for NotSaved {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Settings(fault) => fault.fmt(out),
            Self::Patch(fault) => fault.fmt(out),
            Self::LeftBehind { file, fault } => {
                write!(out, "{} could not be removed: {fault}", file.display())
            }
        }
    }
}

/// The cause is in the words, so it is not given again as the source.
impl std::error::Error for NotSaved {}

impl From<io::Error> for NotSaved {
    fn from(fault: io::Error) -> Self {
        Self::Settings(fault)
    }
}

impl From<phaisor_patch::Error> for NotSaved {
    fn from(fault: phaisor_patch::Error) -> Self {
        Self::Patch(fault)
    }
}

/// What came of reading what the instrument was left set to.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// There was no settings file, the ordinary case on first use.
    NoFile,
    /// There was a settings file and none of it could be used.
    Unusable(Unusable),
    /// It was read. `lost` of its values, the lower split's patch among them, were absent or could
    /// not be read, and were left at what the instrument opens with.
    Read {
        /// How many values were not read.
        lost: usize,
    },
}

/// Why a settings file could not be used at all. Its [`Display`](fmt::Display) is the reason the
/// player reads.
#[derive(Debug)]
pub(crate) enum Unusable {
    /// The file is there and could not be read as text.
    Unreadable(io::Error),
    /// Its text is not YAML.
    NotYaml(yaml_rust2::ScanError),
    /// It does not say which version of the file it is.
    NoVersion,
    /// It is a version of the file this instrument does not read: any but [`CONTENTS`].
    FormatNotRead(u32),
}

impl fmt::Display for Unusable {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(fault) => write!(out, "it could not be read: {fault}"),
            Self::NotYaml(why) => write!(out, "it is not YAML: {why}"),
            Self::NoVersion => out.write_str("it does not say what version it is"),
            Self::FormatNotRead(contents) => write!(
                out,
                "it is in settings format {contents}, and this version of phaisor-synth reads \
                 format {CONTENTS}"
            ),
        }
    }
}

/// The cause is in the words, so it is not given again as the source.
impl std::error::Error for Unusable {}

/// Read what the instrument was left set to, falling back to the opening values wherever anything
/// cannot be read.
///
/// `opening` is what the instrument opens with, and every value that cannot be read is left at it,
/// so one damaged line loses one setting, not all of them. Each split's patch is read by
/// `CMP.PATCH`'s own loading.
///
/// implements: CAP.UI.REMEMBER
/// uses: CAP.PATCH.LOAD
#[must_use]
pub(crate) fn load_from(folders: &Folders, opening: &Remembered) -> (Remembered, Outcome) {
    let read = match std::fs::read_to_string(settings_file(&folders.settings)) {
        Ok(text) => file::read(&text, opening),
        Err(fault) if fault.kind() == io::ErrorKind::NotFound => {
            return (opening.clone(), Outcome::NoFile);
        }
        Err(fault) => Err(Unusable::Unreadable(fault)),
    };
    let (mut remembered, mut lost) = match read {
        Ok(read) => read,
        Err(why) => return (opening.clone(), Outcome::Unusable(why)),
    };

    // Each split's waveform dial positions come back with its patch, from the same read, where its
    // file carries them, and are otherwise worked out from the patch.
    for side in Side::BOTH {
        let whole = phaisor_patch::load_whole(&patch_file(&folders.patches, side)).ok();
        let split = &mut remembered.splits[side];
        (split.patch, split.handles) =
            whole.map_or((None, None), |whole| (Some(whole.patch), whole.handles));
    }
    // A lower patch that cannot be read leaves the instrument on its opening patch; the upper split
    // has no file where it has no patch of its own, so its absence is not a loss.
    if remembered.splits.lower.patch.is_none() {
        lost += 1;
    }
    (remembered, Outcome::Read { lost })
}

#[cfg(test)]
pub(crate) mod tests;
