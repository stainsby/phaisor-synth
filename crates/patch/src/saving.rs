//! Saving a patch to its file and loading it back: `CAP.PATCH.SAVE` and `CAP.PATCH.LOAD`.

use std::path::Path;

use crate::flushing::{self, When};
use crate::{Error, HANDLES_PER_OPERATOR, Patch, arriving, banks, format};

/// What a write does where a patch file of the name it would write is already there.
///
/// Public as [`crate::importing::Existing`], the choice an import is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    /// Leave it alone. A save is refused with [`Error::AlreadyThere`]; an import writes the
    /// imported patch under the next numbered name, and does not write a patch the same as one
    /// already in the bank at all.
    Kept,
    /// Write over it.
    Replaced,
}

/// Writes a patch as text to a file that does not exist yet.
///
/// It never writes over an existing file: that is refused with [`Error::AlreadyThere`], and only
/// [`save_replacing`] replaces one. Replacing a patch always asks the person first; the screen
/// asks, and this ensures that no route which did not ask can replace a patch.
///
/// The write is atomic against a failed write, a killed instrument and a power cut. It writes a
/// temporary file of its own beside the target, flushes it to the disk, moves it into place in one
/// operation, and flushes the folder, so a save interrupted that way leaves either the previous
/// file or no file, never part of one, and a save that has returned is on the disk. The move
/// refuses an existing file, so of two saves under one name at the same moment, as two instruments
/// open on one patch directory can make, one succeeds and the other is refused.
///
/// implements: CAP.PATCH.SAVE
///
/// # Errors
///
/// [`Error::AlreadyThere`] where a file is already there, [`Error::HomeIsReadOnly`] for a file in
/// HOME, and [`Error::NotWritten`] or [`Error::FolderInTheWay`] if the file cannot be written.
/// Whatever was there before is untouched, unless the disk refuses the last flush, of the folder,
/// when the file is in place and may not survive a power cut.
pub fn save(
    patch: &Patch,
    file: &Path,
    name: Option<&str>,
    handles: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
) -> Result<(), Error> {
    write_patch(patch, file, name, handles, Existing::Kept, When::Now)
}

/// Writes a patch to a file, replacing any file already there.
///
/// For a caller that has asked the person, or that keeps a file of its own which is rewritten by
/// design: the remembered patch of each side of the split, an import asked to replace. It is
/// written and flushed as [`save`] is.
///
/// implements: CAP.PATCH.SAVE
///
/// # Errors
///
/// [`Error::HomeIsReadOnly`] for a file in HOME, and [`Error::NotWritten`] or
/// [`Error::FolderInTheWay`] if the file cannot be written. Whatever was there before is untouched,
/// unless the disk refuses the last flush, as for [`save`].
pub fn save_replacing(
    patch: &Patch,
    file: &Path,
    name: Option<&str>,
    handles: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
) -> Result<(), Error> {
    write_patch(patch, file, name, handles, Existing::Replaced, When::Now)
}

/// What [`save`] and [`save_replacing`] share, and what an import saves each patch with, flushing
/// it [`When::AtTheEnd`] of the import rather than as it is written. A folder made to hold the file
/// is flushed in either case.
pub(crate) fn write_patch(
    patch: &Patch,
    file: &Path,
    name: Option<&str>,
    handles: Option<&[[f64; HANDLES_PER_OPERATOR]]>,
    existing: Existing,
    flushed: When,
) -> Result<(), Error> {
    // HOME is refused here, where every save passes, so that no route through this crate writes
    // into it except `CAP.PATCH.HOME`'s own (`ST.PATCH.12` criterion 2).
    if file
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|bank| bank == banks::HOME)
    {
        return Err(Error::HomeIsReadOnly {
            file: file.to_path_buf(),
        });
    }
    // Anything but a directory counts as an existing file, a symbolic link included. A directory
    // at the target cannot be written over at all. Checked before writing, so that nothing is
    // written in vain, and again when the file is moved into place, which refuses a name already
    // taken: two instruments open on one patch directory can save under one name at the same
    // moment.
    let there = |file: &Path| {
        std::fs::symlink_metadata(file)
            .ok()
            .map(|there| there.is_dir())
    };
    let not_written = |because| Error::NotWritten {
        file: file.to_path_buf(),
        because,
    };
    if existing == Existing::Kept && there(file) == Some(false) {
        return Err(Error::AlreadyThere {
            file: file.to_path_buf(),
        });
    }
    let text = format::text_of(patch, name, handles);
    let folder = flushing::folder_of(file);
    flushing::create_folders(folder).map_err(not_written)?;
    let beside = arriving::write_beside(file, text.as_bytes(), flushed).map_err(not_written)?;
    let placed = match existing {
        Existing::Replaced => std::fs::rename(&beside, file),
        Existing::Kept => arriving::put_own(&beside, file),
    };
    placed.map_err(|because| {
        let _ = std::fs::remove_file(&beside);
        match (because.kind(), there(file)) {
            (std::io::ErrorKind::AlreadyExists, Some(false)) => Error::AlreadyThere {
                file: file.to_path_buf(),
            },
            (std::io::ErrorKind::AlreadyExists, Some(true)) => Error::FolderInTheWay {
                file: file.to_path_buf(),
            },
            _ => not_written(because),
        }
    })?;
    match flushed {
        When::Now => flushing::folder(folder).map_err(not_written),
        When::AtTheEnd => Ok(()),
    }
}

/// A patch file as it was read: what it plays, what it is called and where its waveform dials
/// were left.
///
/// The name and the dial positions are not part of the sound and the engine never sees them, so
/// they travel beside the [`Patch`] rather than inside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// What the file plays.
    pub patch: Patch,
    /// The patch's own name; `None` where the file carries none, and the patch is called by its
    /// file name.
    pub name: Option<String>,
    /// The four waveform dial positions for each operator; `None` where the file carries none, or
    /// a block that is not a list of four numbers for each operator, and the interface works the
    /// dials out from the waveform controls. Nothing is checked about the positions but their
    /// count.
    pub handles: Option<Vec<[f64; HANDLES_PER_OPERATOR]>>,
}

/// Reads a patch file for what it plays.
///
/// implements: CAP.PATCH.LOAD
///
/// # Errors
///
/// One of [`Error`]'s reading variants. A refusal changes nothing: this returns a whole patch or a
/// reason, never anything in between.
pub fn load(file: &Path) -> Result<Patch, Error> {
    load_whole(file).map(|loaded| loaded.patch)
}

/// Reads a patch file whole: what it plays, its own name and its waveform dial positions, from one
/// read of the file, so that all three come from the same save even while another instrument open
/// on the same patch directory saves over it.
///
/// implements: CAP.PATCH.LOAD
///
/// # Errors
///
/// The same as [`load`]: when the file cannot be read, is not a patch, or names a contents version
/// this version does not read.
pub fn load_whole(file: &Path) -> Result<Loaded, Error> {
    let text = std::fs::read_to_string(file).map_err(|because| Error::Unreadable {
        file: file.to_path_buf(),
        because,
    })?;
    loaded_from(&text, file)
}

/// A patch file's text read as [`load_whole`] reads it, with `file` naming it in any refusal.
pub(crate) fn loaded_from(text: &str, file: &Path) -> Result<Loaded, Error> {
    let document = format::parse(text, file)?;
    Ok(Loaded {
        patch: format::patch_of(&document, file)?,
        name: format::name_of(&document, file)?,
        handles: format::handles_of(&document),
    })
}
