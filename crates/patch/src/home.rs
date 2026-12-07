//! The bank that is always there: `CAP.PATCH.HOME`.
//!
//! HOME's patches are built into the program, so a deleted or damaged HOME folder is written out
//! again exactly as shipped (`ST.PATCH.12` criterion 3). Nothing a person put there is lost: a
//! patch put into HOME by hand, or a HOME file edited by hand, is moved into MY SOUNDS first. This
//! is the one place that writes into HOME; every other write path refuses it, in the capability
//! that does the writing.
//!
//! HOME holds the maintainer's presets (`ST.PATCH.12`), each a file in `crates/patch/home/` as it
//! was saved from the instrument. The files are not edited or generated here. The initial patch the
//! New button gives is not among them; it belongs to the interface.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use crate::banks::{HOME, MY_SOUNDS, entries_in, stem_of};
use crate::flushing;

#[cfg(test)]
mod tests;

/// One patch built into the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltIn {
    /// The file's name in HOME.
    pub name: &'static str,
    /// The file's bytes.
    pub bytes: &'static [u8],
}

/// One built-in patch, as a function so that the table below reads as a list.
const fn sound(name: &'static str, bytes: &'static [u8]) -> BuiltIn {
    BuiltIn { name, bytes }
}

/// Every patch HOME holds: the maintainer's presets, in name order.
const BUILT_IN: &[BuiltIn] = &[
    sound("Bass.phaisor", include_bytes!("../home/Bass.phaisor")),
    sound(
        "Distorted Piano.phaisor",
        include_bytes!("../home/Distorted Piano.phaisor"),
    ),
    sound(
        "Electric Piano.phaisor",
        include_bytes!("../home/Electric Piano.phaisor"),
    ),
    sound("Flute.phaisor", include_bytes!("../home/Flute.phaisor")),
    sound("Horn.phaisor", include_bytes!("../home/Horn.phaisor")),
    sound("Koto.phaisor", include_bytes!("../home/Koto.phaisor")),
    sound("Marimba.phaisor", include_bytes!("../home/Marimba.phaisor")),
    sound("Organ.phaisor", include_bytes!("../home/Organ.phaisor")),
    sound("Piano.phaisor", include_bytes!("../home/Piano.phaisor")),
    sound(
        "Pipe Organ.phaisor",
        include_bytes!("../home/Pipe Organ.phaisor"),
    ),
    sound("Strings.phaisor", include_bytes!("../home/Strings.phaisor")),
    sound(
        "Syn Clav.phaisor",
        include_bytes!("../home/Syn Clav.phaisor"),
    ),
    sound(
        "Tubular Bells.phaisor",
        include_bytes!("../home/Tubular Bells.phaisor"),
    ),
    sound(
        "Warm Lead.phaisor",
        include_bytes!("../home/Warm Lead.phaisor"),
    ),
];

/// Every file HOME holds, by name with its bytes.
fn every_file() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    BUILT_IN.iter().map(|sound| (sound.name, sound.bytes))
}

/// The patches built into the program, each with its file name in HOME and its bytes.
///
/// implements: CAP.PATCH.HOME
#[must_use]
pub fn built_in() -> &'static [BuiltIn] {
    BUILT_IN
}

/// Why HOME could not be kept as shipped.
///
/// Each variant's [`Display`](fmt::Display) is the sentence the person reads.
#[derive(Debug)]
pub enum Error {
    /// A step of keeping HOME failed.
    NotKept {
        /// What HOME could not be.
        step: Step,
        /// What the operating system said.
        because: io::Error,
    },
    /// Something found in HOME that is not HOME's could not be moved into MY SOUNDS.
    NotSetAside {
        /// Its name in HOME.
        name: String,
        /// What the operating system said.
        because: io::Error,
    },
    /// Something found in HOME was moved into MY SOUNDS and could not be made writable there.
    NotWritable {
        /// Its name.
        name: String,
        /// What the operating system said.
        because: io::Error,
    },
}

/// The step of keeping HOME that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Making the patch directory or HOME.
    Making,
    /// Reading HOME or one of its files.
    Reading,
    /// Locking the patch directory, or removing a file a write was cut short in, to write it again.
    PuttingRight,
    /// Writing one of HOME's files.
    Writing,
    /// Marking one of HOME's files read-only.
    MarkingReadOnly,
}

impl fmt::Display for Error {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotKept { step, because } => {
                let done = match step {
                    Step::Making => "made",
                    Step::Reading => "read",
                    Step::PuttingRight => "put right",
                    Step::Writing => "written",
                    Step::MarkingReadOnly => "marked read-only",
                };
                write!(out, "HOME could not be {done}: {because}")
            }
            Self::NotSetAside { name, because } => write!(
                out,
                "HOME could not be put right, because {name} could not be moved into {MY_SOUNDS}: \
                 {because}"
            ),
            Self::NotWritable { name, because } => write!(
                out,
                "HOME could not be put right, because {name} was moved into {MY_SOUNDS} but could \
                 not be made writable there: {because}"
            ),
        }
    }
}

/// The cause is in the words, so it is not given again as the source, as the crate's
/// documentation says of every error here.
impl std::error::Error for Error {}

/// [`Error::NotKept`] at `step`, as a function to hand to `map_err`.
fn cannot(step: Step) -> impl FnOnce(io::Error) -> Error {
    move |because| Error::NotKept { step, because }
}

/// Makes HOME hold exactly the patches built into the program, byte for byte, and marks them
/// read-only, losing nothing a person put there and asking nothing (`ST.PATCH.12` criterion 3).
///
/// A missing file is written and an altered one rewritten. Anything else in HOME is moved into MY
/// SOUNDS unchanged: a patch put there by hand, and anything else that is not HOME's. A file edited
/// by hand is moved into MY SOUNDS before HOME's own is written again, which leaves the edit in MY
/// SOUNDS and HOME as shipped. A file holding only the start of HOME's own, as a write of it cut
/// short leaves, is HOME's and is written again without being moved. Each arrival is numbered
/// where MY SOUNDS already has its name, or something arrives under it at the same moment, as a
/// loose patch is, and never replaces anything there; MY SOUNDS is created where it does not exist.
///
/// It runs when the instrument opens and when the bank list is read. A file already correct is
/// left untouched, so an intact HOME costs one read of each file. If another call is keeping the
/// same patch directory, in this program or another instrument, this waits for it.
///
/// A file is replaced by moving it into MY SOUNDS, or removing it where it was cut short, and
/// writing HOME's own again, which needs only the directory to be writable, even where the file is
/// read-only; nothing here makes a file in HOME writable again. A file moved into MY SOUNDS is made
/// readable and writable by its owner, since there it is the person's.
///
/// Returns the number of HOME's files written and of other things moved into MY SOUNDS, which is 0
/// for an intact HOME.
///
/// implements: CAP.PATCH.HOME
/// uses: CAP.PATCH.NAME
///
/// # Errors
///
/// Where the patch directory cannot be written, or something a person put in HOME cannot be moved
/// into MY SOUNDS. HOME is then as it was, apart from whatever had already been corrected, and what
/// could not be moved stays where it was.
pub fn keep(directory: &Path) -> Result<usize, Error> {
    let home = directory.join(HOME);
    // One call at a time for each patch directory, whether the others are in this program or in
    // another instrument open on the same directory. Otherwise one call reads a file another is
    // part-way through writing and keeps it in MY SOUNDS as a person's edit. The lock is the
    // operating system's advisory lock on the patch directory itself, so no lock file is left
    // behind, and it is released when `waited` is dropped, however this returns.
    std::fs::create_dir_all(directory).map_err(cannot(Step::Making))?;
    let waited = std::fs::File::open(directory).map_err(cannot(Step::Making))?;
    waited.lock().map_err(cannot(Step::PuttingRight))?;
    let mut changed = 0;
    if !home.is_dir() {
        if std::fs::symlink_metadata(&home).is_ok() {
            set_aside(directory, &home)?;
            changed += 1;
        }
        std::fs::create_dir_all(&home).map_err(cannot(Step::Making))?;
    }
    for found in entries_in(&home).map_err(cannot(Step::Reading))? {
        let named = found.file_name().and_then(OsStr::to_str);
        if every_file().any(|(name, _)| named == Some(name)) {
            continue;
        }
        set_aside(directory, &found)?;
        changed += 1;
    }
    for (name, bytes) in every_file() {
        let file = home.join(name);
        let held = found_at(&file, bytes);
        match held {
            Found::Shipped | Found::Nothing => {}
            Found::CutShort => std::fs::remove_file(&file).map_err(cannot(Step::PuttingRight))?,
            Found::Other => set_aside(directory, &file)?,
        }
        if held != Found::Shipped {
            // Written in place rather than beside and moved, as every other write is, and not
            // flushed. Only this function writes into HOME, under the lock above, and it checks
            // every file byte for byte each time it runs, so a write cut short by a killed start
            // or a power cut is found at the next start and written again. A file written beside
            // would be left in HOME instead, under a name that is not HOME's, and moved into MY
            // SOUNDS as a person's.
            std::fs::write(&file, bytes).map_err(cannot(Step::Writing))?;
            changed += 1;
        }
        let mut permissions = std::fs::metadata(&file)
            .map_err(cannot(Step::Reading))?
            .permissions();
        if !permissions.readonly() {
            permissions.set_readonly(true);
            std::fs::set_permissions(&file, permissions).map_err(cannot(Step::MarkingReadOnly))?;
        }
    }
    Ok(changed)
}

/// What HOME holds under the name of one of its own files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// HOME's own file, byte for byte.
    Shipped,
    /// A file holding the start of HOME's own and nothing more, the empty file included: what a
    /// write of HOME's own leaves when it is cut short.
    CutShort,
    /// Anything else: a person's edit, a link, a folder, or a file that cannot be read.
    Other,
    /// Nothing.
    Nothing,
}

/// What `file` holds, against `shipped`, the bytes of HOME's own file of that name.
///
/// Only a regular file is read, and one that cannot be read is [`Found::Other`]. Anything else
/// under the name is [`Found::Other`] without being opened: a link, whatever it points to, so that
/// it is set aside rather than kept in HOME and its target marked read-only; and a named pipe,
/// whose read would wait for a writer.
///
/// A write cut short by a killed start or a power cut leaves the start of the file: ext4, XFS and
/// Btrfs, in their default modes, put a file's new length on the disk only with the data under
/// it, so the file is empty or holds its first part. The read-only mark can reach the disk without
/// the data, so such a file is removed rather than written over. A person's edit that left only
/// the start of HOME's file cannot be told from one, and loses nothing: every byte of it is in
/// HOME's own.
fn found_at(file: &Path, shipped: &[u8]) -> Found {
    match std::fs::symlink_metadata(file) {
        Err(_) => Found::Nothing,
        Ok(there) if !there.is_file() => Found::Other,
        Ok(_) => match std::fs::read(file) {
            Ok(held) if held == shipped => Found::Shipped,
            Ok(held) if shipped.starts_with(&held) => Found::CutShort,
            _ => Found::Other,
        },
    }
}

/// Moves something found in HOME, or in HOME's place, into MY SOUNDS unchanged, numbered where MY
/// SOUNDS already has its name or something arrives under it at the same moment.
///
/// The numbering is `CAP.PATCH.NAME`'s, the one a loose patch gets: `Mine (2).phaisor` beside
/// `Mine.phaisor`. Names are compared among what MY SOUNDS holds with the same extension, so a
/// patch is numbered against patches and any other file against files with its extension.
///
/// An arriving file is made readable and writable by its owner: in MY SOUNDS it is the person's,
/// and a HOME file edited by hand can arrive marked read-only, as HOME's files are. Its contents,
/// and a folder or symbolic link, are not touched.
///
/// It is flushed to the disk in MY SOUNDS before it leaves HOME, and HOME once it has, so that a
/// power cut neither loses it nor brings it back to be set aside twice.
fn set_aside(directory: &Path, found: &Path) -> Result<(), Error> {
    let into = directory.join(MY_SOUNDS);
    let shown = found.file_name().map_or_else(
        || found.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let failed = |because| Error::NotSetAside {
        name: shown.clone(),
        because,
    };
    flushing::create_folders(&into).map_err(failed)?;
    let as_named = Path::new(&shown);
    let ending = as_named.extension();
    let stem = stem_of(as_named);
    let mut taken: BTreeSet<String> = entries_in(&into)
        .map_err(failed)?
        .iter()
        .filter(|there| there.extension() == ending)
        .map(|there| stem_of(there))
        .collect();
    let ending = ending.map(|ending| ending.to_string_lossy().into_owned());
    let arrived = crate::arriving::move_into(found, &into, &stem, ending.as_deref(), &mut taken)
        .and_then(|arrived| flushing::folder(flushing::folder_of(found)).map(|()| arrived))
        .map_err(failed)?;
    let arrived = into.join(match &ending {
        Some(ending) => format!("{arrived}.{ending}"),
        None => arrived,
    });
    if let Ok(there) = std::fs::symlink_metadata(&arrived)
        && there.is_file()
    {
        let mut permissions = there.permissions();
        permissions.set_mode(permissions.mode() | 0o600);
        std::fs::set_permissions(&arrived, permissions).map_err(|because| Error::NotWritable {
            name: shown.clone(),
            because,
        })?;
    }
    Ok(())
}
