//! One voice of a DX7 bank file, read the one way every program here reads it: the file's bytes,
//! the voice unpacked, its name as the DX7 shows it, and the patch it imports as; and the number
//! that picks a voice out of a bank, [`Voice`].
//!
//! It carries no `uses:` marker: it implements no capability of its own, and each capability that
//! reads a voice through it declares its use of the importer where that capability is implemented.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use phaisor_patch::{Patch, dx7};

#[cfg(test)]
pub(crate) mod tests;

/// The number of a voice in a DX7 bank, 1 to 32.
///
/// Read from a command line as text, and taken by everything that reads, renders or measures one
/// voice of a bank, so that none of them has a voice number out of range to handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Voice(usize);

impl Voice {
    /// The voice numbered `number`, or `None` unless it is 1 to 32.
    #[must_use]
    pub const fn new(number: usize) -> Option<Self> {
        if number >= 1 && number <= dx7::VOICES {
            Some(Self(number))
        } else {
            None
        }
    }

    /// Every voice of a bank, in order.
    pub fn every() -> impl Iterator<Item = Self> {
        (1..=dx7::VOICES).map(Self)
    }

    /// The voice number, counted from 1.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }
}

impl FromStr for Voice {
    type Err = NotAVoice;

    fn from_str(text: &str) -> Result<Self, NotAVoice> {
        text.parse().ok().and_then(Self::new).ok_or(NotAVoice)
    }
}

impl fmt::Display for Voice {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(out)
    }
}

/// Why text was not read as a [`Voice`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotAVoice;

impl fmt::Display for NotAVoice {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "a voice is a whole number, 1 to {}", dx7::VOICES)
    }
}

impl std::error::Error for NotAVoice {}

/// One voice of a DX7 bank.
#[derive(Debug, Clone)]
pub struct BankVoice {
    /// Its name, as the DX7's display shows it.
    pub name: String,
    /// The voice as the bank holds it, before import.
    pub unpacked: dx7::Unpacked,
    /// The patch it imports as.
    pub patch: Patch,
}

impl BankVoice {
    /// One voice of a bank whose bytes are already read.
    ///
    /// # Errors
    ///
    /// [`VoiceError::NotRead`] where the bytes are not a bank, and [`VoiceError::Refused`],
    /// naming the voice, where the importer refuses it.
    pub fn of(bank: &[u8], voice: Voice) -> Result<Self, VoiceError> {
        let unpacked = dx7::unpack(bank, voice.get()).map_err(VoiceError::NotRead)?;
        let name = dx7::name_of(&unpacked);
        let patch = dx7::into_patch(&unpacked).map_err(|why| VoiceError::Refused {
            name: name.clone(),
            why,
        })?;
        Ok(Self {
            name,
            unpacked,
            patch,
        })
    }

    /// One voice of the bank in the file at `path`.
    ///
    /// # Errors
    ///
    /// [`BankError`], naming the file, where it cannot be read or the voice cannot be taken from
    /// it.
    pub fn read(path: &Path, voice: Voice) -> Result<Self, BankError> {
        let bank = std::fs::read(path).map_err(|why| BankError {
            path: path.to_path_buf(),
            why: VoiceError::Unreadable(why),
        })?;
        Self::of(&bank, voice).map_err(|why| BankError {
            path: path.to_path_buf(),
            why,
        })
    }
}

/// Why a voice could not be taken from a bank.
#[derive(Debug)]
pub enum VoiceError {
    /// The file could not be read. The I/O error is this one's source, and is not repeated in its
    /// message.
    Unreadable(io::Error),
    /// The bytes are not a DX7 bank. The unpacker's reason is this one's source.
    NotRead(dx7::Error),
    /// The importer refused the voice. Its reason is this one's source.
    Refused {
        /// The voice's name.
        name: String,
        /// The importer's reason.
        why: dx7::Error,
    },
}

impl fmt::Display for VoiceError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(_) => write!(out, "it cannot be read"),
            Self::NotRead(_) => write!(out, "its bytes cannot be unpacked"),
            Self::Refused { name, .. } => write!(out, "the importer refused {name}"),
        }
    }
}

impl std::error::Error for VoiceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable(why) => Some(why),
            Self::NotRead(why) | Self::Refused { why, .. } => Some(why),
        }
    }
}

/// Why a voice could not be taken from a bank file, naming the file.
#[derive(Debug)]
pub struct BankError {
    /// The bank file.
    pub path: PathBuf,
    /// What went wrong. It is this error's source.
    pub why: VoiceError,
}

impl fmt::Display for BankError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.path.display())
    }
}

impl std::error::Error for BankError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.why)
    }
}
