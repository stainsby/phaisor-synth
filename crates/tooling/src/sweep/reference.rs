//! The reference renderer: a separate program, third-party code kept outside this project's tree,
//! that renders one voice of a DX7 bank as the DX7 would play it. Every comparison here measures
//! this instrument against its renders.
//!
//! It is called as
//!
//! ```text
//! <renderer> <bank.syx> <voice 1-32> <note 0-127> <velocity 1-127> <held seconds>
//!     <total seconds> <out.wav>
//! ```
//!
//! and writes the note, released `held` seconds after it starts and `total` seconds long, to
//! `out.wav` as a 32-bit floating-point mono WAV file at 44,100 Hz. It exits with a non-zero
//! status, saying why on its standard error, where it cannot render the voice.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use phaisor_engine::op::Key;

use super::{Timing, VELOCITY};
use crate::bank::Voice;
use crate::soundfile::{self, ReadError};

/// [`super::RATE`] as a WAV file's header states it: the rate a reference render must be at.
pub const REFERENCE_RATE: u32 = 44_100;

/// Why a reference render cannot be measured.
#[derive(Debug)]
pub enum ReferenceError {
    /// It cannot be read as a recording.
    Unreadable(ReadError),
    /// It is recorded at another rate than [`REFERENCE_RATE`], so every figure measured against
    /// it would be off by the ratio of the two.
    OtherRate(u32),
}

impl fmt::Display for ReferenceError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(fault) => fault.fmt(out),
            Self::OtherRate(rate) => write!(
                out,
                "it is recorded at {rate} Hz, and every measurement here is at {REFERENCE_RATE} Hz"
            ),
        }
    }
}

/// A read fault is shown as itself, so its own cause, if it has one, is this one's.
impl std::error::Error for ReferenceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable(fault) => fault.source(),
            Self::OtherRate(_) => None,
        }
    }
}

/// Reads a render by the reference renderer: its first channel, which for the reference renderer
/// is its only one.
///
/// # Errors
///
/// [`ReferenceError::Unreadable`] if it cannot be read as a recording, and
/// [`ReferenceError::OtherRate`] if it is not at [`REFERENCE_RATE`].
pub fn read_reference(path: &Path) -> Result<Vec<f64>, ReferenceError> {
    let recording = soundfile::read(path).map_err(ReferenceError::Unreadable)?;
    if recording.rate != REFERENCE_RATE {
        return Err(ReferenceError::OtherRate(recording.rate));
    }
    Ok(recording.first_channel)
}

/// Why the reference renderer gave no render to measure.
///
/// These are written into a report's list of what could not be measured, one line each, with
/// [`crate::command_line::in_full`]. As for every error in this crate, a cause is given as the
/// error's source and not repeated in its message, so that a line written in full carries each
/// cause once.
#[derive(Debug)]
pub enum RenderError {
    /// The previous render could not be cleared from the file the renderer writes to.
    Scratch {
        /// The file.
        path: PathBuf,
        /// Why it could not be removed: this error's source.
        why: io::Error,
    },
    /// The renderer could not be started. The I/O error is this error's source.
    NotStarted(io::Error),
    /// It ran, and refused.
    Refused {
        /// How it ended: its exit status, or the signal that stopped it.
        status: ExitStatus,
        /// What it said on its standard error, which may be nothing.
        said: String,
    },
    /// It finished without writing a render that can be measured. The fault is this error's
    /// source.
    Render(ReferenceError),
}

impl fmt::Display for RenderError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Scratch { path, .. } => write!(out, "{}", path.display()),
            Self::NotStarted(_) => out.write_str("the reference renderer"),
            Self::Refused { status, said } if said.is_empty() => write!(
                out,
                "the reference renderer refused it ({status}) and said nothing"
            ),
            Self::Refused { status, said } => {
                write!(out, "the reference renderer refused it ({status}): {said}")
            }
            Self::Render(_) => out.write_str("the reference render"),
        }
    }
}

impl std::error::Error for RenderError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Scratch { why, .. } | Self::NotStarted(why) => Some(why),
            Self::Render(fault) => Some(fault),
            Self::Refused { .. } => None,
        }
    }
}

/// Renders one note of one voice through the reference renderer `program`, at [`VELOCITY`], timed
/// by `timing`, into `scratch`, and reads it back.
///
/// `scratch` is removed first, so that a renderer that exits successfully without writing leaves
/// no file to read rather than the last note's. A caller running several renders at once gives
/// each its own `scratch`.
///
/// # Errors
///
/// [`RenderError`], saying which step failed and what its cause said.
pub fn render_reference(
    program: &Path,
    bank: &Path,
    voice: Voice,
    note: Key,
    timing: Timing,
    scratch: &Path,
) -> Result<Vec<f64>, RenderError> {
    match std::fs::remove_file(scratch) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => {
            return Err(RenderError::Scratch {
                path: scratch.to_path_buf(),
                why,
            });
        }
        _ => {}
    }
    // The paths are passed as the operating system holds them, so that one that is not valid
    // Unicode reaches the renderer unaltered.
    let run = Command::new(program)
        .arg(bank)
        .args([
            voice.to_string(),
            note.get().to_string(),
            VELOCITY.get().to_string(),
            timing.held().get().to_string(),
            timing.total().get().to_string(),
        ])
        .arg(scratch)
        .output()
        .map_err(RenderError::NotStarted)?;
    if !run.status.success() {
        return Err(RenderError::Refused {
            status: run.status,
            said: String::from_utf8_lossy(&run.stderr).trim().to_owned(),
        });
    }
    read_reference(scratch).map_err(RenderError::Render)
}
