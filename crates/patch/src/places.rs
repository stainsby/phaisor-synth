//! Where the instrument keeps its files: the standard Linux folders.
//!
//! Settings in the configuration folder, the banks in the data folder, and the patches last
//! loaded in the state folder, each in a folder named for the program, as the XDG Base Directory
//! specification lays out.
//!
//! The interface's settings and state folders are worked out here beside the patch directory,
//! because all three follow one rule and the patch directory is this crate's
//! ([`crate::default_patch_directory`]); the interface delivers `CAP.UI.REMEMBER` through them.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The folder inside each of the three standard folders that holds this program's files.
pub const FOLDER: &str = "phaisor-synth";

/// The three folders where files are kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The instrument's settings.
    pub config: PathBuf,
    /// The person's patches, in banks.
    pub data: PathBuf,
    /// The instrument's last state: the patch on each side of the split.
    pub state: PathBuf,
}

impl Places {
    /// The folders for this home folder, reading each XDG variable through `variable`.
    ///
    /// A variable that is empty or names a relative path is ignored, as the XDG specification says,
    /// and its default under the home folder is used.
    pub fn under(home: &Path, variable: impl Fn(&str) -> Option<OsString>) -> Self {
        let base = |name: &str, default: &str| {
            variable(name)
                .map(PathBuf::from)
                .filter(|named| named.is_absolute())
                .unwrap_or_else(|| home.join(default))
                .join(FOLDER)
        };
        Self {
            config: base("XDG_CONFIG_HOME", ".config"),
            data: base("XDG_DATA_HOME", ".local/share"),
            state: base("XDG_STATE_HOME", ".local/state"),
        }
    }

    /// The folders for the user running this program, from its environment.
    ///
    /// Read from the environment rather than fixed in the code, so that where files are kept is
    /// the machine's configuration, not the program's. Where `HOME` is not set, which a login
    /// session always sets, the folders are under the current directory.
    ///
    /// implements: CAP.PATCH.COLLECT
    #[must_use]
    pub fn here() -> Self {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from);
        Self::under(&home, |name| std::env::var_os(name))
    }

    /// The patch directory, which holds the banks.
    #[must_use]
    pub fn patches(&self) -> PathBuf {
        self.data.join("patches")
    }
}
