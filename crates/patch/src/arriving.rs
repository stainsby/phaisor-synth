//! How a file arrives in a bank: never in place of anything already there, even something that
//! arrives under the same name at the same moment.
//!
//! Every route into a bank comes through here: a patch saved, a patch copied or moved by the bank
//! manager, a loose patch gathered into MY SOUNDS, and whatever HOME holds that is not HOME's. A
//! rename replaces whatever is at its destination, so a name found free and then renamed onto can
//! be taken in between by another instrument open on the same patch directory, and one of the two
//! files is silently lost: 390 of 800 were lost that way, measured on 2026-11-14.
//!
//! A file is first hard-linked under its new name. Creating a link is refused where the name is
//! taken, at the moment it is taken, so the file stays where it was and takes the next number.
//!
//! It then leaves its old name, in a way that depends on who else can write that name:
//! - A file of this writer's own, which a save or a copy writes beside its destination
//!   ([`write_beside`]), has its old name removed. Nothing else writes that name, so the removal
//!   cannot take anything else.
//! - A file other instruments can save over, a patch moved, gathered or set aside, is never removed
//!   by its old name: a save over it between the link and the removal would be removed with it,
//!   10 to 12 times in 3,000, measured on 2026-11-14. Instead it is taken by renaming it onto a
//!   name of the mover's own beside it, which takes whatever is there in one step, and that name is
//!   then removed. Where what was taken is not what is at the new name, a save landed on one of the
//!   two in between, and what was taken goes back where it came from, so nothing ends in neither
//!   place. Renaming it onto a claim of its new name instead would let it replace a save that lands
//!   on that name between the claim and the rename: 149 to 225 rounds of 1,000, against none with
//!   linking, measured in November 2026.
//!
//! A folder cannot be hard-linked, nor can a file on a file system without hard links, such as FAT,
//! or one the system will not let this user link. The name is then claimed by creating an empty
//! folder or empty file under it, which is refused where the name is taken, and the arriving item
//! is renamed onto its own claim. A rename replaces a folder only when that folder is empty, so a
//! folder can replace nothing but the empty one just created. A file renamed onto its claim
//! replaces whatever is there at that instant: a replacing save that lands on the name in that
//! instant is replaced by the arriving file. With links refused, this was measured in 29 of 3,000
//! rounds of a new save and a replacing save of one name started together, on 2026-11-14.
//!
//! What an arrival interrupted by a failed step, a killed instrument or a power cut leaves, with
//! nothing lost in any case: a file interrupted between the link and leaving its old name is under
//! both names, and an empty file ending `.moving` may be left beside its old name; a moved patch
//! interrupted between being taken and its mover's name being removed is under its new name and
//! that `.moving` name; a save or a copy leaves its `.writing` file the same way. A folder, or a
//! file on a file system without hard links, interrupted between the claim and the rename leaves
//! the empty claim behind.
//!
//! That holds across a power cut because of two flushes made here, which `flushing` describes: a
//! file written beside its destination has its data flushed before it is put in place, except in an
//! import, which flushes everything it wrote at its end; and a file moved is flushed under its new
//! name before it leaves its old one. The caller flushes the folders it changed once it has
//! finished.
//!
//! Several files moved into one folder together ([`Moving`]) share that second flush. Every one is
//! linked under its new name first, the folder is flushed once, and only then does each leave its
//! old name, so that the folder is flushed once for all of them rather than once for each, and a
//! power cut at any moment still leaves each file under its old name, its new name or both.

use std::collections::BTreeSet;
use std::io::{self, Write as _};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use crate::flushing::{self, When};
use crate::naming::made_unique;

#[cfg(test)]
mod tests;

/// Moves `from`, a file or folder that other instruments may also move or save over, into `bank` as
/// `stem`, followed by a full stop and `ending` where there is one, numbered as `CAP.PATCH.NAME`
/// numbers a repeat where the name is taken: in `taken`, or by anything found there as it arrives.
/// Returns the stem it arrived under, which is added to `taken`. Moved by [`put`].
///
/// # Errors
///
/// What stopped it arriving, with `from` left where it was; `NotFound` where something else moved
/// or removed it first.
pub(crate) fn move_into(
    from: &Path,
    bank: &Path,
    stem: &str,
    ending: Option<&str>,
    taken: &mut BTreeSet<String>,
) -> io::Result<String> {
    arrive(from, bank, stem, ending, taken, put)
}

/// The same for a file of this caller's own in `bank`, whose name nothing else writes to: one
/// written by [`write_beside`], as a copy is, or one a move has taken and is putting back. Moved
/// into place by [`put_own`].
///
/// # Errors
///
/// What stopped it arriving, with `own` left where it was.
pub(crate) fn move_own_into(
    own: &Path,
    bank: &Path,
    stem: &str,
    ending: Option<&str>,
    taken: &mut BTreeSet<String>,
) -> io::Result<String> {
    arrive(own, bank, stem, ending, taken, put_own)
}

/// What [`move_into`] and [`move_own_into`] share: trying the next name until one is free.
fn arrive(
    from: &Path,
    bank: &Path,
    stem: &str,
    ending: Option<&str>,
    taken: &mut BTreeSet<String>,
    putting: fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<String> {
    loop {
        let (arriving, to) = next_name(bank, stem, ending, taken);
        match putting(from, &to) {
            Ok(()) => {
                taken.insert(arriving.clone());
                return Ok(arriving);
            }
            Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {
                taken.insert(arriving);
            }
            Err(why) => return Err(why),
        }
    }
}

/// The first stem for `stem` that is not in `taken`, numbered as `CAP.PATCH.NAME` numbers a repeat,
/// and the path it names in `bank`, followed by a full stop and `ending` where there is one.
fn next_name(
    bank: &Path,
    stem: &str,
    ending: Option<&str>,
    taken: &BTreeSet<String>,
) -> (String, PathBuf) {
    let arriving = made_unique(stem, taken);
    let to = bank.join(match ending {
        Some(ending) => format!("{arriving}.{ending}"),
        None => arriving.clone(),
    });
    (arriving, to)
}

/// Moves several files that other instruments may also move or save over into `bank` together.
/// Each is given as its path and the stem it is to have in `bank`, followed there by a full stop
/// and `ending` where there is one, and numbered as [`move_into`] numbers it where the name is in
/// `taken` or is found taken as the file arrives. The folder is flushed to the disk once for all of
/// them rather than once for each ([`Moving`]); the folders they came from are the caller's to
/// flush.
///
/// Stops at the first file that does not arrive, and leaves every file after it where it was.
pub(crate) fn move_all_into<P: AsRef<Path>, S: AsRef<str>>(
    files: impl IntoIterator<Item = (P, S)>,
    bank: &Path,
    ending: Option<&str>,
    taken: BTreeSet<String>,
) -> Moved {
    let mut moving = Moving::new(bank, ending, taken);
    let mut not_linked = None;
    for (from, stem) in files {
        if let Err(why) = moving.add(from.as_ref(), stem.as_ref()) {
            not_linked = Some(why);
            break;
        }
    }
    let mut moved = moving.finish();
    // Where a file added before the one not linked does not arrive, it is the first that does not.
    moved.refused = moved.refused.or(not_linked);
    moved
}

/// What became of the files [`move_all_into`] moved.
#[derive(Debug, Default)]
pub(crate) struct Moved {
    /// The stem each file arrived under, in the order given, up to the first that did not arrive.
    pub(crate) arrived: Vec<String>,
    /// Why the next file given did not arrive, where one did not. It is not under its new name, and
    /// every file given after it is where it was.
    pub(crate) refused: Option<io::Error>,
}

/// Several files moved into one folder together, so that the folder is flushed once for all of
/// them.
///
/// Each file [added](Self::add) is linked under its new name at once, and stays under its old name
/// too. [`finish`](Self::finish) then flushes the folder, so that every new name is on the disk,
/// and only after that takes each file off its old name, in the order added, as [`put`] does. A
/// power cut at any moment leaves each file under its old name, its new name or both, never under
/// neither.
///
/// A file the system will not link, on a file system without hard links or one this user may not
/// link, is moved by [`move_into`] once the others are linked and flushed, with a flush of its own.
struct Moving<'a> {
    /// The folder the files go to.
    bank: &'a Path,
    /// What each new name ends in, after a full stop, where anything.
    ending: Option<&'a str>,
    /// The stems taken in `bank`: those found there, and those given to the files added.
    taken: BTreeSet<String>,
    /// Each file added, in order.
    added: Vec<Added>,
}

/// A file added to a [`Moving`], and how far it has got.
enum Added {
    /// Linked under its new name, whose stem is `arrived`. `asked` is the stem asked for, from
    /// which the next name is numbered where the file has to arrive again.
    Linked {
        linked: Linked,
        asked: String,
        arrived: String,
    },
    /// Not linked, because the system will not link it, and still only under its old name.
    Unlinkable { from: PathBuf, asked: String },
}

impl<'a> Moving<'a> {
    /// A move into `bank` of no files yet. Each new name ends in `ending`, where there is one, and
    /// is numbered where its stem is in `taken` or is found taken as the file arrives.
    fn new(bank: &'a Path, ending: Option<&'a str>, taken: BTreeSet<String>) -> Self {
        Self {
            bank,
            ending,
            taken,
            added: Vec::new(),
        }
    }

    /// Links `from` into the folder as `stem`, numbered where that is taken. It leaves its old name
    /// only in [`finish`](Self::finish).
    ///
    /// # Errors
    ///
    /// What stopped it being linked, with `from` left where it was; `NotFound` where something else
    /// moved or removed it first, or where the folder has gone.
    fn add(&mut self, from: &Path, stem: &str) -> io::Result<()> {
        loop {
            let (arriving, to) = next_name(self.bank, stem, self.ending, &self.taken);
            match link(from, &to) {
                Ok(Linking::Linked(linked)) => {
                    self.taken.insert(arriving.clone());
                    self.added.push(Added::Linked {
                        linked,
                        asked: stem.to_owned(),
                        arrived: arriving,
                    });
                    return Ok(());
                }
                Ok(Linking::Refused(_)) => {
                    self.added.push(Added::Unlinkable {
                        from: from.to_path_buf(),
                        asked: stem.to_owned(),
                    });
                    return Ok(());
                }
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {
                    self.taken.insert(arriving);
                }
                Err(why) => return Err(why),
            }
        }
    }

    /// Flushes the folder, where any file was linked into it, then takes each file added off its
    /// old name, and moves each the system would not link, in the order added, stopping at the
    /// first that does not arrive.
    ///
    /// Where the disk refuses the flush, no file arrives, and every file linked is taken off its
    /// new name again. Where a file does not arrive, every file added after it is taken off its new
    /// name again, and stays where it was.
    fn finish(mut self) -> Moved {
        let mut moved = Moved::default();
        let mut added = std::mem::take(&mut self.added).into_iter();
        let any_linked = added
            .as_slice()
            .iter()
            .any(|each| matches!(each, Added::Linked { .. }));
        if any_linked && let Err(why) = flushing::folder(self.bank) {
            moved.refused = Some(why);
        } else {
            for each in added.by_ref() {
                match self.arrive(each) {
                    Ok(stem) => moved.arrived.push(stem),
                    Err(why) => {
                        moved.refused = Some(why);
                        break;
                    }
                }
            }
        }
        for each in added {
            if let Added::Linked { linked, .. } = each {
                linked.take_back();
            }
        }
        moved
    }

    /// Brings one file added the rest of the way, once the folder is flushed, and returns the stem
    /// it arrived under.
    fn arrive(&mut self, added: Added) -> io::Result<String> {
        let (from, asked) = match added {
            Added::Linked {
                linked,
                asked,
                arrived,
            } => match linked.leave() {
                Ok(()) => return Ok(arrived),
                // Its new name was saved over before it left its old one, where it is again: it
                // arrives under the next name.
                Err(why) if why.kind() == io::ErrorKind::AlreadyExists => (linked.from, asked),
                Err(why) => return Err(why),
            },
            Added::Unlinkable { from, asked } => (from, asked),
        };
        move_into(&from, self.bank, &asked, self.ending, &mut self.taken)
    }
}

/// Moves `from`, a file or folder that other instruments may also move or save over, to `to`, which
/// must be free. Refused with `AlreadyExists` where anything is at `to`, however it got there, and
/// `from` is then left where it was.
///
/// A file is hard-linked under its new name ([`link`]), and the folder of the new name flushed to
/// the disk, so that no power cut can leave the file under neither name. It then leaves its old
/// name ([`Linked::leave`]); where the disk refuses the flush, it is taken back off its new name
/// instead. A folder, or a file the system will not link, is renamed onto a claim of its new name
/// ([`claim_then_rename`]), which takes it off its old name in the same step, and the folder of the
/// new name is then flushed. The folder `from` was in is the caller's to flush.
///
/// # Errors
///
/// `AlreadyExists` where `to` is taken, or was saved over between the link and the taking, so that
/// the patch arrives under the next name instead; `NotFound` where `from` was moved or removed by
/// something else first; otherwise the system's error, the refusal of a flush included. `from` is
/// left where it was in each case.
pub(crate) fn put(from: &Path, to: &Path) -> io::Result<()> {
    match link(from, to)? {
        Linking::Linked(linked) => match flushing::folder(flushing::folder_of(to)) {
            Ok(()) => linked.leave(),
            Err(why) => {
                linked.take_back();
                Err(why)
            }
        },
        Linking::Refused(claim) => claim_then_rename(from, to, claim)
            .and_then(|()| flushing::folder(flushing::folder_of(to))),
    }
}

/// The device and inode of a file, which say which file it is, whatever names it has.
type Identity = (u64, u64);

/// What linking a file under its new name came to.
enum Linking {
    /// Linked, so that it is under both names.
    Linked(Linked),
    /// Not linked, and nothing done, because the system will not link it: a folder, a file on a
    /// file system without hard links, or a file this user may not link. It can arrive only by a
    /// rename onto a claim of this kind ([`claim_then_rename`]).
    Refused(Claim),
}

/// A file linked under its new name and still under its old one: a move half done.
struct Linked {
    /// Its old name.
    from: PathBuf,
    /// Its new name.
    to: PathBuf,
    /// The file being moved: the one at `from` when it was linked.
    moving: Identity,
    /// What was at `to` once linked, to tell a second name of the moved file from anything saved
    /// over `to` since, which is never removed.
    placed: Option<Identity>,
}

/// Hard-links `from`, a file or folder that other instruments may also move or save over, under
/// `to`, which must be free, or says that the system will not link it.
///
/// # Errors
///
/// `AlreadyExists` where anything is at `to`, however it got there; `NotFound` where `from` was
/// moved or removed by something else first, or where the folder of `to` does not exist; otherwise
/// the system's error. Nothing is linked in each case.
fn link(from: &Path, to: &Path) -> io::Result<Linking> {
    let found = std::fs::symlink_metadata(from)?;
    if found.is_dir() {
        return Ok(Linking::Refused(Claim::Folder));
    }
    let mut moving = (found.dev(), found.ino());
    loop {
        match std::fs::hard_link(from, to) {
            Ok(()) => {
                return Ok(Linking::Linked(Linked {
                    from: from.to_path_buf(),
                    to: to.to_path_buf(),
                    moving,
                    placed: identity(to),
                }));
            }
            Err(why) if why.kind() == io::ErrorKind::AlreadyExists => return Err(why),
            // Refused as `NotFound` while a save replaces the file at `from`: Linux will not link a
            // file whose last name has just been removed. Linked again, it is the file saved. Only
            // where a different file is at `from` now: a refusal with the same file still there
            // means the folder of `to` does not exist, which no retry changes, and retrying for
            // ever would hang the instrument.
            Err(why) if why.kind() == io::ErrorKind::NotFound => match identity(from) {
                Some(now) if now != moving => moving = now,
                _ => return Err(why),
            },
            Err(_) => return Ok(Linking::Refused(Claim::File)),
        }
    }
}

impl Linked {
    /// Takes the file off its old name, once its new name is on the disk: by renaming it onto a
    /// name of this mover's own beside it, which is then removed, so that nothing is removed by a
    /// name another instrument writes to. Where what was taken is not what is at the new name, a
    /// save landed on one of the two names since the link, and what was taken goes back where it
    /// came from.
    ///
    /// # Errors
    ///
    /// `AlreadyExists` where the new name was saved over since the link, so that the file, back
    /// under its old name, must arrive under the next; `NotFound` where something else took it off
    /// its old name first; otherwise the system's error, which says where anything taken and not
    /// put back is kept. Wherever the file has another name besides its new one, it is taken back
    /// off the new.
    fn leave(&self) -> io::Result<()> {
        let taking = claim_beside(&self.from, "moving").and_then(|(own, _)| {
            std::fs::rename(&self.from, &own)
                .map(|()| own.clone())
                .inspect_err(|_| {
                    let _ = std::fs::remove_file(&own);
                })
        });
        let own = match taking {
            Ok(own) => own,
            // Taken by something else since the link, as two instruments gathering one loose patch
            // at once do, or not taken at all. Where the linked file has another name besides its
            // new one, it is taken back off the new one, so that it is not kept twice; where it has
            // none, something else removed it from its old name and the new name holds the only
            // copy left, so it stays.
            Err(why) => {
                if !self.take_back()
                    && why.kind() == io::ErrorKind::NotFound
                    && self.placed.is_some()
                    && identity(&self.to) == self.placed
                {
                    return Ok(());
                }
                return Err(why);
            }
        };
        let taken = identity(&own);
        if taken.is_some() && taken == identity(&self.to) {
            let _ = std::fs::remove_file(&own);
            return Ok(());
        }
        // What was taken is not what is at the new name, so it goes back where it came from; where
        // even that fails, it stays under this mover's own name, and the error says which.
        put_back(&own, &self.from).map_err(|why| {
            io::Error::new(
                why.kind(),
                format!("{why}; what was moved is kept as {}", own.display()),
            )
        })?;
        if taken == Some(self.moving) {
            // The new name was saved over between the link and the taking: the file is moved again,
            // under the next name.
            Err(io::Error::from(io::ErrorKind::AlreadyExists))
        } else {
            // A save replaced the file at the old name between the link and the taking: the linked
            // file is the one moved, and what was saved is back where it was saved.
            Ok(())
        }
    }

    /// Removes the new name where it is still a second name of the file linked, so that a file that
    /// has not left its old name is not kept under both, and returns whether it did. Anything saved
    /// over the new name since the link is not the file linked, and stays.
    fn take_back(&self) -> bool {
        let still_linked = std::fs::symlink_metadata(&self.to).is_ok_and(|there| {
            Some((there.dev(), there.ino())) == self.placed && there.nlink() > 1
        });
        if still_linked {
            let _ = std::fs::remove_file(&self.to);
        }
        still_linked
    }
}

/// Puts `own`, a file of this mover's own, back at `from`, or under the next name beside it where
/// something has arrived at `from` since, and returns the stem it is under. A rename that does not
/// finish puts back what it took the same way, and tells its caller where
/// (`crate::arranging::rename`).
pub(crate) fn put_back(own: &Path, from: &Path) -> io::Result<String> {
    let name = Path::new(from.file_name().unwrap_or_default());
    let stem = crate::banks::stem_of(name);
    match put_own(own, from) {
        Ok(()) => Ok(stem),
        Err(why) if why.kind() == io::ErrorKind::AlreadyExists => {
            let (Some(bank), Some(_)) = (from.parent(), from.file_name()) else {
                return Err(why);
            };
            let ending = name
                .extension()
                .map(|ending| ending.to_string_lossy().into_owned());
            let mut taken = BTreeSet::from([stem.clone()]);
            move_own_into(own, bank, &stem, ending.as_deref(), &mut taken)
        }
        Err(why) => Err(why),
    }
}

/// The identity of the file at `path`, or `None` where nothing is there.
fn identity(path: &Path) -> Option<Identity> {
    std::fs::symlink_metadata(path)
        .ok()
        .map(|there| (there.dev(), there.ino()))
}

/// Puts `own`, a file of this caller's own made by [`claim_beside`], at `to`, which must be free:
/// hard-linked under that name and its own name then removed, or renamed onto a claim of that name
/// ([`claim_then_rename`]) where the system will not link it. Refused with `AlreadyExists` where
/// anything is at `to`, and `own` is then left where it was.
///
/// # Errors
///
/// `AlreadyExists` where `to` is taken; otherwise the system's error, with `own` left where it
/// was.
pub(crate) fn put_own(own: &Path, to: &Path) -> io::Result<()> {
    match std::fs::hard_link(own, to) {
        Ok(()) => {}
        Err(why)
            if matches!(
                why.kind(),
                io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound
            ) =>
        {
            return Err(why);
        }
        Err(_) => return claim_then_rename(own, to, Claim::File),
    }
    match std::fs::remove_file(own) {
        Ok(()) => Ok(()),
        // Already gone: nothing in this program moves or removes another writer's file, so
        // something else did, and the file is at `to`, which is all that was asked.
        Err(why) if why.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(why) => {
            let _ = std::fs::remove_file(to);
            Err(why)
        }
    }
}

/// What claims a name for something that cannot be hard-linked into place: the same kind of thing,
/// empty, since a rename replaces a folder only with a folder and a file only with a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Claim {
    /// An empty folder, for a folder.
    Folder,
    /// An empty file, for a file.
    File,
}

/// Claims `to` with an empty folder or empty file, refused where anything is there, then renames
/// `from` onto the claim. The claim is removed if the rename fails, and only while it is still
/// empty.
fn claim_then_rename(from: &Path, to: &Path, claim: Claim) -> io::Result<()> {
    match claim {
        Claim::Folder => std::fs::create_dir(to)?,
        Claim::File => drop(
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(to)?,
        ),
    }
    std::fs::rename(from, to).inspect_err(|_| match claim {
        Claim::Folder => {
            let _ = std::fs::remove_dir(to);
        }
        Claim::File => {
            if std::fs::symlink_metadata(to).is_ok_and(|there| there.is_file() && there.len() == 0)
            {
                let _ = std::fs::remove_file(to);
            }
        }
    })
}

/// Writes `bytes` to a file of this writer's own beside `file`, ending `.writing`, and returns its
/// path: the first of `name.writing`, `name.2.writing` and so on where nothing is. Two writers at
/// once never share one, so neither writes into the file the other is moving into place.
///
/// With [`When::Now`] the bytes are flushed to the disk before this returns, so that the file can
/// be put under its name; with [`When::AtTheEnd`] they are the caller's to flush.
///
/// # Errors
///
/// The system's error, with nothing left behind.
pub(crate) fn write_beside(file: &Path, bytes: &[u8], flushed: When) -> io::Result<PathBuf> {
    let (beside, mut opened) = claim_beside(file, "writing")?;
    opened
        .write_all(bytes)
        .and_then(|()| match flushed {
            When::Now => flushing::data(&opened, &beside),
            When::AtTheEnd => Ok(()),
        })
        .map(|()| beside.clone())
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
}

/// Creates an empty file of this caller's own beside `file`, ending `ending`, and returns its path
/// and the file opened for writing: the first of `name.ending`, `name.2.ending` and so on where
/// nothing is. Two callers at once never share one, and nothing in this program writes to a name
/// another caller created this way.
pub(crate) fn claim_beside(file: &Path, ending: &str) -> io::Result<(PathBuf, std::fs::File)> {
    let mut copy = 1_usize;
    loop {
        let beside = if copy == 1 {
            file.with_extension(ending)
        } else {
            file.with_extension(format!("{copy}.{ending}"))
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&beside)
        {
            Ok(opened) => return Ok((beside, opened)),
            Err(why) if why.kind() == io::ErrorKind::AlreadyExists => copy += 1,
            Err(why) => return Err(why),
        }
    }
}
