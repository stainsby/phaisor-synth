//! Copying, moving and removing patches between banks, and renaming one in its bank:
//! `CAP.PATCH.ARRANGE`.
//!
//! Patches are identified by file stem, because that is what distinguishes them: two patches in
//! one bank can show the same name but never share a file.
//!
//! HOME may be copied from and nothing else. The rule is enforced here rather than left to the
//! screen not offering the actions, so that no route through this component changes HOME
//! (`ST.PATCH.12` criterion 2, `ST.PATCH.13` criterion 5).

use std::collections::BTreeSet;
use std::fmt;
use std::io;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

use crate::banks::{ENDING, HOME, bank_directory, stays_inside, stems_in};
use crate::flushing::{self, When};
use crate::naming::safe_stem;
use crate::{Error, arriving, format};

#[cfg(test)]
mod tests;

/// The result of a request to arrange several patches.
#[derive(Debug, Default)]
pub struct Arranged {
    /// Each patch done, in the order asked.
    pub done: Vec<Done>,
    /// Why the next patch was not done, where one was not. Everything before it was done and is in
    /// `done`; every patch after it is where it was. Where every patch asked was done and the disk
    /// then refused to flush the folder they changed, [`Refusal::NotFlushed`], naming the last
    /// patch done.
    pub refused: Option<Refusal>,
}

/// One patch copied, moved or removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    /// Its file stem in the bank it came from.
    pub was: String,
    /// Its file stem in the bank it went to, numbered where that name was taken; `None` for a
    /// patch removed.
    pub now: Option<String>,
}

/// Why a patch was not copied, moved, removed or renamed. Its [`Display`](fmt::Display) is the
/// reason as the person reads it.
#[derive(Debug)]
pub enum Refusal {
    /// It would change HOME.
    Home,
    /// A move into the bank the patches are already in.
    AlreadyIn {
        /// The bank.
        bank: String,
    },
    /// A bank named is not there.
    Bank(crate::banks::Error),
    /// No such patch is in the bank.
    NoSuchPatch {
        /// The patch's file stem.
        patch: String,
        /// The bank.
        bank: String,
    },
    /// The file system refused one patch of a copy, move or removal.
    NotDone {
        /// The patch's file stem.
        patch: String,
        /// Which of the three it was.
        doing: Doing,
        /// What the operating system said.
        because: io::Error,
    },
    /// Every patch asked for was done, and the disk refused to flush the bank they changed, so what
    /// was done may not survive a power cut.
    NotFlushed {
        /// The file stem of the last patch done.
        last: String,
        /// Which of a copy, a move and a removal it was.
        doing: Doing,
        /// What the operating system said.
        because: io::Error,
    },
    /// The patch's file could not be read, or the renamed file could not be written or put in
    /// place.
    File(Error),
    /// The new name has nothing a patch name can hold.
    NoName,
    /// The rename was cut short at one of its moments, as only the tests cut one short.
    #[cfg(test)]
    CutShort,
    /// The renamed file is in place and the old one could not be taken off its name.
    UnderBothNames {
        /// The old file stem.
        old: String,
        /// The new file stem.
        new: String,
        /// What the operating system said.
        because: io::Error,
    },
    /// Another instrument saved over the patch while it was being renamed, so nothing was renamed.
    SavedOver {
        /// The patch's file stem.
        patch: String,
    },
    /// What was taken off the old name could not be put back, and is kept under the rename's own
    /// name beside it.
    KeptAs {
        /// Where it is kept.
        kept: PathBuf,
        /// The patch's file stem, where what is kept is a save another instrument made while the
        /// rename ran.
        saved_over: Option<String>,
        /// What the operating system said.
        because: io::Error,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Home => write!(out, "{}", crate::banks::Error::HomeIsReadOnly),
            Self::AlreadyIn { bank } => write!(out, "those patches are already in {bank}"),
            Self::Bank(why) => write!(out, "{why}"),
            Self::NoSuchPatch { patch, bank } => write!(out, "there is no patch {patch} in {bank}"),
            Self::NotDone {
                patch,
                doing,
                because,
            } => write!(out, "{patch} could not be {doing}: {because}"),
            Self::NotFlushed {
                last,
                doing,
                because,
            } => write!(
                out,
                "{last} was {doing}, but the disk refused to flush the change, so it may not \
                 survive a power cut: {because}"
            ),
            Self::File(why) => write!(out, "{why}"),
            Self::NoName => out.write_str("a patch needs a name"),
            #[cfg(test)]
            Self::CutShort => out.write_str("the rename was cut short"),
            Self::UnderBothNames { old, new, because } => write!(
                out,
                "the patch is under both names, {old} and {new}, because the old one could not be \
                 removed: {because}"
            ),
            Self::SavedOver { patch } => write!(
                out,
                "{patch} was saved over while it was being renamed, so nothing was renamed"
            ),
            Self::KeptAs {
                kept,
                saved_over: Some(patch),
                because,
            } => write!(
                out,
                "the patch saved as {patch} while it was renamed could not be put back, and is \
                 kept as {}: {because}",
                kept.display()
            ),
            Self::KeptAs {
                kept,
                saved_over: None,
                because,
            } => write!(
                out,
                "the patch could not be put back, and is kept as {}: {because}",
                kept.display()
            ),
        }
    }
}

/// The cause is in the words, so it is not given again as the source, as the crate's
/// documentation says of every error here.
impl std::error::Error for Refusal {}

/// Which of a copy, a move and a removal a refusal is of: the one that refused a patch, in
/// [`Refusal::NotDone`], or the one whose last flush the disk refused, in [`Refusal::NotFlushed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Copying it into another bank.
    Copying,
    /// Moving it into another bank.
    Moving,
    /// Removing it from its bank.
    Removing,
}

impl fmt::Display for Doing {
    /// The past participle: "copied", "moved", "removed".
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Copying => "copied",
            Self::Moving => "moved",
            Self::Removing => "removed",
        })
    }
}

impl From<Error> for Refusal {
    fn from(why: Error) -> Self {
        Self::File(why)
    }
}

impl From<crate::banks::Error> for Refusal {
    fn from(why: crate::banks::Error) -> Self {
        Self::Bank(why)
    }
}

/// Copies patches from one bank into another.
///
/// A copy is the same file, byte for byte, so it plays exactly as the original does (`ST.PATCH.13`
/// criterion 2). It is written beside its destination, flushed to the disk and moved into place, so
/// an interrupted copy leaves no partly written patch, and once this returns the destination bank's
/// folder is flushed too, so the copies survive a power cut. A copy out of HOME is not read-only,
/// though HOME's own files are: it is the person's patch now. A patch arriving where its name is
/// taken is numbered, as `CAP.PATCH.NAME` numbers a repeat, and never replaces anything there, even
/// a patch arriving under the same name at the same moment.
///
/// implements: CAP.PATCH.ARRANGE
/// uses: CAP.PATCH.NAME
/// uses: CAP.PATCH.BANKS
#[must_use]
pub fn copy(directory: &Path, sounds: &[String], from: &str, to: &str) -> Arranged {
    arrange(directory, sounds, from, Action::Copy { to })
}

/// Moves patches from one bank into another.
///
/// A move puts every patch in the destination bank and flushes that bank to the disk, once, before
/// removing any from the source, so not even a power cut can leave a patch in neither
/// (`ST.PATCH.13` criterion 3); once they have all left it, the source bank's folder is flushed,
/// once. A patch arriving where its name is taken is numbered, and never replaces anything there.
///
/// implements: CAP.PATCH.ARRANGE
/// uses: CAP.PATCH.NAME
/// uses: CAP.PATCH.BANKS
#[must_use]
pub fn move_to(directory: &Path, sounds: &[String], from: &str, to: &str) -> Arranged {
    arrange(directory, sounds, from, Action::Move { to })
}

/// Removes patches from a bank, deleting their files, and flushes the bank's folder to the disk
/// once they are all removed.
///
/// implements: CAP.PATCH.ARRANGE
/// uses: CAP.PATCH.BANKS
#[must_use]
pub fn remove(directory: &Path, sounds: &[String], from: &str) -> Arranged {
    arrange(directory, sounds, from, Action::Remove)
}

/// What [`arrange`] does to each patch, as asked: with the bank it goes to by name.
#[derive(Debug, Clone, Copy)]
enum Action<'a> {
    /// Copy it into the bank `to`.
    Copy { to: &'a str },
    /// Move it into the bank `to`.
    Move { to: &'a str },
    /// Delete its file.
    Remove,
}

impl Action<'_> {
    /// What a refusal of one patch says was being done.
    const fn doing(self) -> Doing {
        match self {
            Self::Copy { .. } => Doing::Copying,
            Self::Move { .. } => Doing::Moving,
            Self::Remove => Doing::Removing,
        }
    }
}

/// An [`Action`] with the folder of the bank it goes to found, which is what is done to each patch.
enum Resolved {
    /// Copy it into this folder.
    Copy { into: PathBuf },
    /// Move it into this folder.
    Move { into: PathBuf },
    /// Delete its file.
    Remove,
}

/// The body every action shares: checks the banks and finds each patch's file, then does the
/// patches in order, stopping at the first that cannot be done, and flushes the bank they changed
/// once. A patch going into another bank is numbered as it arrives, since only moving it into place
/// can say whether its name was free.
fn arrange(directory: &Path, sounds: &[String], from: &str, action: Action<'_>) -> Arranged {
    let mut arranged = Arranged::default();
    if let Err(why) = may_arrange(from, action) {
        arranged.refused = Some(why);
        return arranged;
    }
    let banks = bank_directory(directory, from).and_then(|source| {
        let resolved = match action {
            Action::Copy { to } => Resolved::Copy {
                into: bank_directory(directory, to)?,
            },
            Action::Move { to } => Resolved::Move {
                into: bank_directory(directory, to)?,
            },
            Action::Remove => Resolved::Remove,
        };
        Ok((source, resolved))
    });
    let (source_bank, resolved) = match banks {
        Ok(banks) => banks,
        Err(why) => {
            arranged.refused = Some(why.into());
            return arranged;
        }
    };
    // Each patch asked for, with its file, up to the first that is not in the bank.
    let mut files = Vec::with_capacity(sounds.len());
    let mut missing = None;
    for sound in sounds {
        let Some(file) = sound_file(&source_bank, sound) else {
            missing = Some(Refusal::NoSuchPatch {
                patch: sound.clone(),
                bank: from.to_owned(),
            });
            break;
        };
        files.push((sound.as_str(), file));
    }
    let doing = action.doing();
    // The bank the patches done arrived in or left.
    let changed = match &resolved {
        Resolved::Copy { into } => {
            let mut taken = stems_in(into);
            each(&files, &mut arranged, doing, |sound, file| {
                copy_one(file, into, sound, &mut taken).map(Some)
            });
            into
        }
        Resolved::Move { into } => {
            move_all(&files, into, &mut arranged, doing);
            &source_bank
        }
        Resolved::Remove => {
            each(&files, &mut arranged, doing, |_, file| {
                std::fs::remove_file(file).map(|()| None)
            });
            &source_bank
        }
    };
    // A patch missing from the bank is the one refused only where every patch before it was done.
    if arranged.refused.is_none() {
        arranged.refused = missing;
    }
    // That bank is flushed once, now that they are done: a copy's data reached the disk before it
    // took its name, and the moved patches reached it under their new names before any left its old
    // one.
    if let Some(last) = arranged.done.last()
        && let Err(because) = flushing::folder(changed)
    {
        arranged.refused.get_or_insert(Refusal::NotFlushed {
            last: last.was.clone(),
            doing,
            because,
        });
    }
    arranged
}

/// Does `one` to each patch in turn, given its file stem and its file, and records each done, with
/// the stem it went to, stopping at the first it cannot do.
fn each(
    files: &[(&str, PathBuf)],
    arranged: &mut Arranged,
    doing: Doing,
    mut one: impl FnMut(&str, &Path) -> io::Result<Option<String>>,
) {
    for (sound, file) in files {
        match one(sound, file) {
            Ok(now) => arranged.done.push(Done {
                was: (*sound).to_owned(),
                now,
            }),
            Err(because) => {
                arranged.refused = Some(not_done(sound, doing, because));
                return;
            }
        }
    }
}

/// Moves the patches into `bank` together (`arriving::move_all_into`): every one is put there and
/// the bank flushed once before any leaves the bank it came from. Where one does not arrive, the
/// patches before it are moved and the rest are where they were, and it is refused as [`each`]
/// refuses one, as `doing` names it.
fn move_all(files: &[(&str, PathBuf)], bank: &Path, arranged: &mut Arranged, doing: Doing) {
    let arriving::Moved { arrived, refused } = arriving::move_all_into(
        files.iter().map(|(sound, file)| (file, sound)),
        bank,
        Some(ENDING),
        stems_in(bank),
    );
    // The patch refused is the one after the last that arrived.
    arranged.refused = refused.map(|because| not_done(files[arrived.len()].0, doing, because));
    arranged
        .done
        .extend(files.iter().zip(arrived).map(|((sound, _), now)| Done {
            was: (*sound).to_owned(),
            now: Some(now),
        }));
}

/// [`Refusal::NotDone`] for `patch`.
fn not_done(patch: &str, doing: Doing, because: io::Error) -> Refusal {
    Refusal::NotDone {
        patch: patch.to_owned(),
        doing,
        because,
    }
}

/// Whether an action is allowed between these banks at all: HOME may be copied from and nothing
/// else, and a move needs two banks.
fn may_arrange(from: &str, action: Action<'_>) -> Result<(), Refusal> {
    match action {
        Action::Copy { to } if to == HOME => Err(Refusal::Home),
        Action::Move { to } if from == HOME || to == HOME => Err(Refusal::Home),
        Action::Move { to } if from == to => Err(Refusal::AlreadyIn {
            bank: to.to_owned(),
        }),
        Action::Remove if from == HOME => Err(Refusal::Home),
        _ => Ok(()),
    }
}

/// Copies one patch file into `bank` as `stem`, numbered where that is taken, and returns the stem
/// it arrived under.
fn copy_one(
    source: &Path,
    bank: &Path,
    stem: &str,
    taken: &mut BTreeSet<String>,
) -> io::Result<String> {
    let bytes = std::fs::read(source)?;
    let beside = arriving::write_beside(&bank.join(format!("{stem}.{ENDING}")), &bytes, When::Now)?;
    arriving::move_own_into(&beside, bank, stem, Some(ENDING), taken).inspect_err(|_| {
        let _ = std::fs::remove_file(&beside);
    })
}

/// Renames one patch in its bank: its file, and the name it carries inside, which is the name the
/// patch list shows. What it plays and its waveform dial positions are unchanged, and the file
/// takes `to` made safe by `CAP.PATCH.NAME`'s rule. Returns the new file stem.
///
/// It never replaces a patch already at the new name: the new file is moved into place by
/// `arriving::put_own`, which is refused where anything is there at that moment, as a save that did
/// not ask to replace is. Asserted by
/// `a_sound_renamed_onto_a_name_taken_at_that_moment_replaces_nothing`.
///
/// The patch is written under its new name first, and the old file is removed last, only where it
/// is still the file that was read. So a rename cut short leaves the patch under its old name, or
/// under both. The old file is taken off its name, onto a name of this caller's own ending
/// `.renaming`, and its contents are compared with what was read: the same, it is removed; changed,
/// because another instrument open on the same patch directory saved over it meanwhile, it goes
/// back under its old name, or the next beside it where something has arrived there since, and the
/// rename stands. Nothing is removed by a name another instrument writes to, so a save landing on
/// the old name after the taking stands too. Cut short between the taking and the removal, the
/// renamed patch is listed and the old file is beside it under the `.renaming` name. Asserted by
/// `a_rename_cut_short_leaves_the_patch_in_view_and_loses_nothing`,
/// `a_save_over_the_old_name_at_any_moment_of_a_rename_is_kept` and, with the save racing the
/// rename, `a_save_over_a_sound_while_it_is_renamed_is_never_lost`.
///
/// A rename that changes only the name inside keeps the file's name, so the renamed file can take
/// the old one's place only once the old one is off it: the old file is taken, compared with what
/// was read, and the renamed file put in its place. Where the old has changed meanwhile, it goes
/// back and the rename is refused; where something arrived at the name between the taking and the
/// putting, the patch as read comes back under the next name beside it, and the refusal names that
/// name. Cut short between the two, both files are beside the name, ending `.renaming` and
/// `.writing`, and neither is listed. Asserted by the same tests and by
/// `a_rename_refused_says_the_name_the_sound_came_back_under`.
///
/// A rename that has returned survives a power cut. The renamed file is flushed to the disk before
/// it is put under its name, and the bank's folder is flushed once it is there, before the old file
/// is taken off its name, and again once the old file is removed. A power cut part-way leaves what
/// a rename cut short at that point leaves. Asserted by
/// `a_rename_flushes_its_new_name_before_it_removes_the_old_one`.
///
/// A rename to the name the patch already has, file and name inside alike, touches nothing.
/// Asserted by `renaming_a_sound_to_its_own_name_touches_nothing`.
///
/// implements: CAP.PATCH.ARRANGE
/// uses: CAP.PATCH.NAME
/// uses: CAP.PATCH.LOAD
/// uses: CAP.PATCH.SAVE
///
/// # Errors
///
/// [`Error::AlreadyThere`] where another patch has the new name; [`Refusal::Home`] for HOME;
/// [`Refusal::Bank`] or [`Refusal::NoSuchPatch`] for a bank or patch that is not there;
/// [`Refusal::NoName`] for a name with nothing usable in it; a patch that cannot be read is refused
/// as [`crate::load`] refuses it, and a file that could not be written or moved as
/// [`Error::NotWritten`]. In each case nothing is renamed or replaced, and the patch is under its
/// own name, untouched. The exceptions are a rename of the name inside alone: met by another
/// instrument's save landing on the name, it leaves the patch under the next name beside that save,
/// which [`NotRenamed::came_back_as`] gives; and where even that could not be written, it is kept
/// under the name ending `.renaming` ([`Refusal::KeptAs`]). A rename whose new file is in place but
/// whose old file could not be taken off its name, or whose new name the disk would not flush, is
/// refused too, saying that the patch is under both names ([`Refusal::UnderBothNames`]). Where the
/// disk refuses a later flush, the patch is renamed and the rename is refused as a file not
/// written, since it may not survive a power cut.
pub fn rename(directory: &Path, bank: &str, sound: &str, to: &str) -> Result<String, NotRenamed> {
    renaming(directory, bank, sound, to, &mut |_| {
        ControlFlow::Continue(())
    })
}

/// A moment in a rename at which it can be cut short, as a killed instrument would cut it, or at
/// which another instrument can act on the same files. A rename to a new file name
/// passes them in the order written here; a rename of the name inside alone passes `Taken` before
/// `InPlace`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Moment {
    /// The renamed file is written beside its new name, under a name of the rename's own ending
    /// `.writing`, and the old file is untouched.
    Written,
    /// The renamed file is in place under its new name.
    InPlace,
    /// The old file is taken off its name, onto a name of the rename's own ending `.renaming`, and
    /// not yet compared with what was read.
    Taken,
}

/// [`rename`], with `at_moment` called at each [`Moment`]. Where it breaks, the rename stops there
/// with the refusal it breaks with and does nothing more, as a rename cut short does; the tests use
/// it to cut a rename short, or to save over a patch at a chosen moment. [`rename`] continues at
/// every moment.
fn renaming(
    directory: &Path,
    bank: &str,
    sound: &str,
    to: &str,
    at_moment: &mut dyn FnMut(Moment) -> ControlFlow<NotRenamed>,
) -> Result<String, NotRenamed> {
    if bank == HOME {
        return Err(Refusal::Home.into());
    }
    let bank_dir = bank_directory(directory, bank).map_err(Refusal::from)?;
    let Some(from) = sound_file(&bank_dir, sound) else {
        return Err(no_such_patch(sound, bank));
    };
    let stem = safe_stem(to).ok_or(Refusal::NoName)?;
    let file = bank_dir.join(format!("{stem}.{ENDING}"));
    // Read once: what is renamed, and what the old file must still hold for it to be removed.
    let text = std::fs::read_to_string(&from).map_err(|because| {
        Refusal::File(Error::Unreadable {
            file: from.clone(),
            because,
        })
    })?;
    let document = format::parse(&text, &from).map_err(Refusal::File)?;
    let named = format::name_of(&document, &from).map_err(Refusal::File)?;
    // A rename to the name the patch already has, file and name inside alike, touches nothing. A
    // file that carries no name inside is named by its file stem.
    if stem == sound && named.as_deref().unwrap_or(sound) == to {
        return Ok(stem);
    }
    // Refused before anything is written where another patch has the name; checked again, when it
    // matters, by moving the file into place.
    if stem != sound && std::fs::symlink_metadata(&file).is_ok() {
        return Err(Refusal::File(Error::AlreadyThere { file }).into());
    }
    let patch = format::patch_of(&document, &from).map_err(Refusal::File)?;
    let renamed = format::text_of(&patch, Some(to), format::handles_of(&document).as_deref());
    let beside = arriving::write_beside(&file, renamed.as_bytes(), When::Now)
        .map_err(|because| Refusal::File(not_written(&file, because)))?;
    if let ControlFlow::Break(stopped) = at_moment(Moment::Written) {
        return Err(stopped);
    }
    let rename = Rename {
        bank,
        sound,
        from,
        text,
        stem,
        file,
        beside,
    };
    if rename.stem == sound {
        rename.in_place(at_moment)
    } else {
        rename.onto_its_new_name(at_moment)
    }
}

/// [`Error::NotWritten`] for `file`.
fn not_written(file: &Path, because: io::Error) -> Error {
    Error::NotWritten {
        file: file.to_path_buf(),
        because,
    }
}

/// A rename whose renamed file is written beside its new name, and what it needs to finish.
struct Rename<'a> {
    /// The bank.
    bank: &'a str,
    /// The old file stem.
    sound: &'a str,
    /// The old file.
    from: PathBuf,
    /// The old file's text, as it was read.
    text: String,
    /// The new file stem.
    stem: String,
    /// The new file.
    file: PathBuf,
    /// The renamed file, under a name of the rename's own beside `file`.
    beside: PathBuf,
}

impl Rename<'_> {
    /// Whether the old file, once taken off its name, is still the file that was read. One that
    /// cannot be read again is counted as changed, so it is kept.
    fn as_read(&self, own: &Path) -> bool {
        std::fs::read(own).is_ok_and(|now| now == self.text.as_bytes())
    }

    /// The refusal of a renamed file that could not be put in place.
    fn not_placed(&self, because: io::Error) -> Refusal {
        if because.kind() == io::ErrorKind::AlreadyExists {
            Refusal::File(Error::AlreadyThere {
                file: self.file.clone(),
            })
        } else {
            Refusal::File(not_written(&self.file, because))
        }
    }

    /// Flushes the bank's folder to the disk: what this rename has put under a name or removed.
    fn flushed(&self) -> Result<(), Refusal> {
        flushing::folder(flushing::folder_of(&self.file))
            .map_err(|because| Refusal::File(not_written(&self.file, because)))
    }

    /// Finishes a rename to a new file name: the renamed file under its new name first, refused
    /// where anything is there at that moment, and flushed there, and the old file last, only where
    /// it is still the file that was read.
    fn onto_its_new_name(
        self,
        at_moment: &mut dyn FnMut(Moment) -> ControlFlow<NotRenamed>,
    ) -> Result<String, NotRenamed> {
        if let Err(because) = arriving::put_own(&self.beside, &self.file) {
            let _ = std::fs::remove_file(&self.beside);
            return Err(self.not_placed(because).into());
        }
        if let Err(because) = flushing::folder(flushing::folder_of(&self.file)) {
            return Err(Refusal::UnderBothNames {
                old: self.sound.to_owned(),
                new: self.stem,
                because,
            }
            .into());
        }
        if let ControlFlow::Break(stopped) = at_moment(Moment::InPlace) {
            return Err(stopped);
        }
        let own = match take(&self.from) {
            Ok(Some(own)) => own,
            // Removed or moved by something else meanwhile: there is nothing left to remove.
            Ok(None) => return Ok(self.stem),
            Err(because) => {
                return Err(Refusal::UnderBothNames {
                    old: self.sound.to_owned(),
                    new: self.stem,
                    because,
                }
                .into());
            }
        };
        if let ControlFlow::Break(stopped) = at_moment(Moment::Taken) {
            return Err(stopped);
        }
        if self.as_read(&own) {
            let _ = std::fs::remove_file(&own);
        } else if let Err(because) = arriving::put_back(&own, &self.from) {
            // Saved over between the reading and the taking: kept, under its old name or beside
            // it, or where neither can be had, under the rename's own name.
            return Err(Refusal::KeptAs {
                kept: own,
                saved_over: Some(self.sound.to_owned()),
                because,
            }
            .into());
        }
        self.flushed()?;
        Ok(self.stem)
    }

    /// Finishes a rename of the name inside alone: the renamed file takes the old one's place, once
    /// the old one is off its name and found to be the file that was read, and is flushed there
    /// before the old one is removed.
    fn in_place(
        self,
        at_moment: &mut dyn FnMut(Moment) -> ControlFlow<NotRenamed>,
    ) -> Result<String, NotRenamed> {
        let own = match take(&self.from) {
            Ok(Some(own)) => own,
            Ok(None) => {
                let _ = std::fs::remove_file(&self.beside);
                return Err(no_such_patch(self.sound, self.bank));
            }
            Err(because) => {
                let _ = std::fs::remove_file(&self.beside);
                return Err(Refusal::File(not_written(&self.from, because)).into());
            }
        };
        if let ControlFlow::Break(stopped) = at_moment(Moment::Taken) {
            return Err(stopped);
        }
        // Whenever it does not finish, what was taken goes back where it was, or under the next
        // name where something has arrived there since, and the refusal says which.
        let give_back = |why: Refusal| {
            let _ = std::fs::remove_file(&self.beside);
            match arriving::put_back(&own, &self.from) {
                Ok(came_back) => NotRenamed {
                    why,
                    came_back_as: (came_back != self.sound).then_some(came_back),
                },
                Err(because) => Refusal::KeptAs {
                    kept: own.clone(),
                    saved_over: None,
                    because,
                }
                .into(),
            }
        };
        if !self.as_read(&own) {
            return Err(give_back(Refusal::SavedOver {
                patch: self.sound.to_owned(),
            }));
        }
        match arriving::put_own(&self.beside, &self.from) {
            Ok(()) => {
                // Flushed under the name before the old file, now off it, is removed.
                self.flushed()?;
                if let ControlFlow::Break(stopped) = at_moment(Moment::InPlace) {
                    return Err(stopped);
                }
                let _ = std::fs::remove_file(&own);
                self.flushed()?;
                Ok(self.stem)
            }
            Err(because) => Err(give_back(self.not_placed(because))),
        }
    }
}

/// [`Refusal::NoSuchPatch`], as a rename's refusal.
fn no_such_patch(patch: &str, bank: &str) -> NotRenamed {
    Refusal::NoSuchPatch {
        patch: patch.to_owned(),
        bank: bank.to_owned(),
    }
    .into()
}

/// Takes the file at `from` off its name, in one step, onto a name of this caller's own beside it
/// ending `.renaming`, and returns that name; `None` where nothing is at `from` any more. Nothing
/// else writes to that name, so what is there afterwards is exactly what was taken.
fn take(from: &Path) -> io::Result<Option<PathBuf>> {
    let (own, _) = arriving::claim_beside(from, "renaming")?;
    match std::fs::rename(from, &own) {
        Ok(()) => Ok(Some(own)),
        Err(why) => {
            let _ = std::fs::remove_file(&own);
            if why.kind() == io::ErrorKind::NotFound {
                Ok(None)
            } else {
                Err(why)
            }
        }
    }
}

/// Why a patch was not renamed, and where it is now.
#[derive(Debug)]
pub struct NotRenamed {
    /// Why it was not renamed.
    pub why: Refusal,
    /// The file stem the patch came back under, where that is not its own: during a rename of the
    /// name inside alone, something arrived at its own name while it was off it, so it came back
    /// beside it, numbered as `CAP.PATCH.NAME` numbers a repeat. `None` where it is under its own
    /// name, and where it could not be put back at all, in which case [`Refusal::KeptAs`] says
    /// where it is kept. A rename to a new file name never moves the patch off its name before the
    /// renamed file is in place, so its refusals always give `None`.
    pub came_back_as: Option<String>,
}

impl From<Refusal> for NotRenamed {
    fn from(why: Refusal) -> Self {
        Self {
            why,
            came_back_as: None,
        }
    }
}

impl fmt::Display for NotRenamed {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.came_back_as {
            None => write!(out, "{}", self.why),
            Some(back) => write!(out, "{}; the patch is now {back}", self.why),
        }
    }
}

/// The refusal is in the words, so it is not given again as the source.
impl std::error::Error for NotRenamed {}

/// A patch's file in a bank, where the stem is a plain file name and the file is there.
fn sound_file(bank: &Path, sound: &str) -> Option<PathBuf> {
    let file = bank.join(format!("{sound}.{ENDING}"));
    (stays_inside(sound) && file.is_file()).then_some(file)
}
