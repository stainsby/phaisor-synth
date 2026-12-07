//! Importing whole DX7 banks as patch files the instrument can open: `CAP.PATCH.ADOPT`.
//!
//! `CAP.PATCH.IMPORT` converts one voice into a patch; this writes imported patches where the
//! instrument finds them. It is here rather than in the `import-bank` command so that it can be
//! tested without running a program.
//!
//! Where the patches go, whether to replace what is there, and how the result is reported are the
//! caller's decisions. This writes the files and says what happened to each voice.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use crate::banks::{ENDING, patch_files_in, stem_of};
use crate::dx7::{self, VOICES};
use crate::flushing::{self, When};
use crate::gathering::{self, PassedOver};
use crate::naming::{file_stem_for, made_unique};
use crate::saving;

#[cfg(test)]
mod tests;

pub use crate::saving::Existing;

/// What happened to one voice of a bank.
#[derive(Debug)]
pub enum Outcome {
    /// Written, and playable.
    Written {
        /// The file stem: the voice name made safe for a file and numbered where it was taken. The
        /// patch also carries its DX7 name inside, which is the name the instrument lists.
        stem: String,
        /// Where it was written.
        file: PathBuf,
        /// Every parameter it could not reproduce exactly, as the person reads it. `ST.PATCH.02`
        /// asks the instrument to name each one.
        lost: Vec<dx7::Loss>,
    },
    /// Not written, with the reason.
    Refused(Refusal),
    /// Not written because the slot holds only a placeholder name, empty or only hyphens, and so is
    /// an empty slot rather than a voice. Counted, so that the report can say how many
    /// (`ST.PATCH.15` criterion 3).
    Skipped,
    /// Not written because it is the same patch as one this import has already written, or one
    /// already in the bank, whatever either is called. Counted, so that the report can say how
    /// many.
    Repeated {
        /// The file stem of the earlier patch in the bank.
        of: String,
    },
}

/// Why an import, a bank file, or one voice of a bank was not imported. Its
/// [`Display`](fmt::Display) is the reason as the person reads it.
#[derive(Debug)]
pub enum Refusal {
    /// The destination is HOME.
    Home,
    /// The destination is there and cannot be read, so the patches already in it cannot be
    /// checked for repeats or for names in use.
    DestinationUnreadable(io::Error),
    /// The file cannot be read.
    Unreadable(io::Error),
    /// The file could be read when the import began and cannot now.
    NoLongerReadable(io::Error),
    /// The file is not a DX7 32-voice bank.
    NotABank(dx7::Error),
    /// The file has a bank's size and header, and holds something other than voices.
    NotVoices {
        /// How many of its thirty-two names hold characters a DX7 cannot show.
        holding: usize,
    },
    /// A path named for import was passed over.
    PassedOver(PassedOver),
    /// One voice could not be read from the bank.
    Voice(dx7::Error),
    /// One voice could not be converted into a patch.
    NotConverted {
        /// The voice's name.
        name: String,
        /// Why.
        because: dx7::Error,
    },
    /// A file is already where the voice would be written, and replacing was not asked for.
    InTheWay {
        /// The voice's name.
        name: String,
        /// The file in the way.
        file: PathBuf,
    },
    /// The voice's patch could not be saved.
    NotSaved {
        /// The voice's name.
        name: String,
        /// Why.
        because: crate::Error,
    },
}

impl fmt::Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Home => write!(out, "{}", crate::banks::Error::HomeIsReadOnly),
            Self::DestinationUnreadable(because) => write!(
                out,
                "it cannot be read, so the patches already in it cannot be checked for repeats or \
                 for names in use: {because}"
            ),
            Self::Unreadable(because) => write!(out, "it cannot be read: {because}"),
            Self::NoLongerReadable(because) => write!(out, "it could no longer be read: {because}"),
            Self::NotABank(because) => {
                write!(out, "it is not a bank this instrument can read: {because}")
            }
            Self::NotVoices { holding } => write!(
                out,
                "it is not a DX7 voice bank: {holding} of its {VOICES} names hold characters a DX7 \
                 cannot show, so it is some other kind of file of the same size"
            ),
            Self::PassedOver(why) => write!(out, "{why}"),
            Self::Voice(because) => write!(out, "{because}"),
            Self::NotConverted { name, because } => {
                write!(out, "{name} could not be converted: {because}")
            }
            Self::InTheWay { name, file } => write!(
                out,
                "{name} was not written: {} is already there and was left alone",
                file.display()
            ),
            Self::NotSaved { name, because } => write!(out, "{name} was not written: {because}"),
        }
    }
}

/// The cause is in the words, so it is not given again as the source, as the crate's
/// documentation says of every error here.
impl std::error::Error for Refusal {}

/// Why an import wrote nothing: HOME as the destination, or each file named for it that is not a
/// bank.
#[derive(Debug)]
pub struct NothingImported {
    /// Each path refused, with why, in the order the sources were given.
    pub refused: Vec<(PathBuf, Refusal)>,
}

impl fmt::Display for NothingImported {
    /// "nothing was imported", then each path refused, with why.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("nothing was imported")?;
        for (number, (path, why)) in self.refused.iter().enumerate() {
            let joined = if number == 0 { ": " } else { "; " };
            write!(out, "{joined}{}: {why}", path.display())?;
        }
        Ok(())
    }
}

/// Each refusal's cause is in the words, so none is given again as the source.
impl std::error::Error for NothingImported {}

impl From<PassedOver> for Refusal {
    fn from(why: PassedOver) -> Self {
        Self::PassedOver(why)
    }
}

/// One thing the instrument could not reproduce exactly, and every voice of this import it
/// affects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    /// What it is, as the person reads it.
    pub what: String,
    /// The voices of this import that carry it, by voice number, in import order.
    pub sounds: Vec<usize>,
}

/// What could not be reproduced exactly across an import, one entry per distinct item.
///
/// Grouped by item rather than listed per voice, because the same few items recur across a whole
/// bank: a list per voice is thirty-two copies of the same sentences. Each item appears once with
/// every voice it affects, so a person can look up either the item or their own patch.
///
/// It is here rather than in the command that prints it so that it can be tested: the command has
/// no tests, and a statement shown to a person that no test reaches is not checked.
#[must_use]
pub fn shared_across(outcomes: &[(usize, Outcome)]) -> Vec<Shared> {
    let mut gathered: Vec<Shared> = Vec::new();
    for (voice, outcome) in outcomes {
        let Outcome::Written { lost, .. } = outcome else {
            continue;
        };
        for loss in lost {
            if let Some(row) = gathered.iter_mut().find(|row| row.what == loss.what) {
                row.sounds.push(*voice);
            } else {
                gathered.push(Shared {
                    what: loss.what.clone(),
                    sounds: vec![*voice],
                });
            }
        }
    }
    gathered
}

/// How many voices of an import came to each [`Outcome`].
///
/// One count, taken once, so that the numbers a report prints and the numbers the tests check are
/// one expression, and the four always add up to the voices asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    /// Patches written, which is what "every one of them" means.
    pub written: usize,
    /// Slots skipped as empty.
    pub skipped: usize,
    /// Voices skipped as repeats.
    pub repeated: usize,
    /// Voices refused, each with its reason in its outcome.
    pub refused: usize,
}

impl Counts {
    /// The counts of one bank's outcomes. [`Import::counts`] sums them over a whole import.
    #[must_use]
    pub fn of(outcomes: &[(usize, Outcome)]) -> Self {
        let mut counts = Self::default();
        for (_, outcome) in outcomes {
            *match outcome {
                Outcome::Written { .. } => &mut counts.written,
                Outcome::Skipped => &mut counts.skipped,
                Outcome::Repeated { .. } => &mut counts.repeated,
                Outcome::Refused(_) => &mut counts.refused,
            } += 1;
        }
        counts
    }
}

impl std::ops::Add for Counts {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            written: self.written + other.written,
            skipped: self.skipped + other.skipped,
            repeated: self.repeated + other.repeated,
            refused: self.refused + other.refused,
        }
    }
}

impl std::iter::Sum for Counts {
    fn sum<Each: Iterator<Item = Self>>(counts: Each) -> Self {
        counts.fold(Self::default(), std::ops::Add::add)
    }
}

/// The voices an item affects, as the report prints them.
///
/// "Every" is said only when more than one patch was written: a single-voice import writes one
/// patch, so an item affecting it trivially affects all of them, and saying so would tell the
/// reader something false about the bank.
#[must_use]
pub fn affected_in_words(sounds: &[usize], written: usize) -> String {
    if written > 1 && sounds.len() == written {
        return "every voice imported".to_owned();
    }
    format!(
        "voice{} {}",
        if sounds.len() == 1 { "" } else { "s" },
        sounds
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

/// The patch files already in the destination, in name order, which an import must neither repeat
/// nor write over; none with [`Existing::Replaced`], since what is there is what is being replaced.
///
/// A destination not there yet holds none: the first patch saved creates it. One that is there and
/// cannot be read whole refuses the import, since a patch it could not show might be the one a
/// voice repeats or whose name a voice would take.
fn already_in(into: &Path, existing: Existing) -> Result<Vec<PathBuf>, Refusal> {
    if existing == Existing::Replaced {
        return Ok(Vec::new());
    }
    match patch_files_in(into) {
        Ok(files) => Ok(files),
        Err(because) if because.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(because) => Err(Refusal::DestinationUnreadable(because)),
    }
}

/// The patches an import must not write again, keyed by content, each with its file stem in the
/// bank.
///
/// That is every patch in `already` ([`already_in`]), read back and compared by content rather
/// than name, so a patch saved there by hand counts as well as one an earlier import wrote. As with
/// [`names_to_avoid`], every patch this import writes is added as it goes, so a repeat within the
/// import is skipped whether or not replacing was asked for. A file that does not load as a patch
/// is not compared against, and is left for whatever else reads the bank to report.
///
/// The key is [`same_sound`]'s.
fn sounds_to_compare(already: &[PathBuf]) -> HashMap<String, String> {
    let mut seen = HashMap::new();
    // In name order, so that which of two identical patches already in the bank a repeat is said
    // to repeat does not depend on the order the directory lists them in.
    for file in already {
        if let Ok(patch) = crate::load(file) {
            seen.entry(same_sound(&patch))
                .or_insert_with(|| stem_of(file));
        }
    }
    seen
}

/// What makes two patches the same: the file each would be saved as, its name and dial positions
/// aside. That is every setting the patch holds, as this instrument holds it, written by the one
/// function that writes a patch file, so this cannot disagree with what a file holds.
fn same_sound(patch: &crate::Patch) -> String {
    crate::format::text_of(patch, None, None)
}

/// The names an import must not write over, before it has written anything: the stems of
/// `already` ([`already_in`]).
///
/// With [`Existing::Kept`], that is everything already in the directory, so importing a second
/// bank into the same place cannot silently replace the first bank's patches.
///
/// With [`Existing::Replaced`] it is empty, because replacing what is already there is what was
/// asked for. The set still stops an import replacing its own work, since every name written is
/// added as it goes. Without that, importing 41 cartridges replacing would report 1,312 patches
/// written and leave 1,206 files, because a `BRASS 1` in the fortieth bank would overwrite the one
/// from the second.
fn names_to_avoid(already: &[PathBuf]) -> BTreeSet<String> {
    already.iter().map(|file| stem_of(file)).collect()
}

/// One bank's voices, or the one `only` names, in bank order, against a set of taken names the
/// caller owns.
///
/// A voice that cannot be imported does not stop the others: a bank is thirty-two independent
/// voices, and refusing the whole bank for one would lose thirty-one usable patches.
///
/// The names are the caller's, so that an import of many banks lists the directory once rather
/// than once per bank. That changes no name written: every patch is on disk before the next bank is
/// read, so re-reading would find it and number the same way. It changes the cost: 800 banks into
/// one directory took 2.5 s carrying the names and 9.9 s re-reading, and the gap widens with the
/// count because each listing grows as the directory fills.
fn one_bank(
    bank: &[u8],
    into: &Path,
    only: Option<usize>,
    existing: Existing,
    taken: &mut BTreeSet<String>,
    seen: &mut HashMap<String, String>,
) -> Vec<(usize, Outcome)> {
    let wanted: Vec<usize> = match only {
        Some(voice) => vec![voice],
        None => (1..=VOICES).collect(),
    };
    wanted
        .into_iter()
        .map(|voice| (voice, one_sound(bank, voice, into, existing, taken, seen)))
        .collect()
}

/// Everything one bank of an import produced.
#[derive(Debug)]
pub struct FromBank {
    /// The file it was read from.
    pub source: PathBuf,
    /// What happened to each voice asked for, in bank order.
    pub outcomes: Vec<(usize, Outcome)>,
}

impl FromBank {
    /// The name a person recognises this bank by: its file stem.
    ///
    /// Two banks in different directories can share it. For the whole-import summary that is
    /// accepted: the summary says which cartridges an item appears in, and the report's table above
    /// it gives every bank's full path.
    #[must_use]
    pub fn name(&self) -> String {
        stem_of(&self.source)
    }
}

/// Everything an import of one or more banks produced.
#[derive(Debug, Default)]
pub struct Import {
    /// The banks that were read, in the order they were imported.
    pub banks: Vec<FromBank>,
    /// Places and files passed over, each with the reason.
    pub passed_over: Vec<(PathBuf, Refusal)>,
}

impl Import {
    /// How many voices of the whole import came to each [`Outcome`]: every bank's [`Counts`],
    /// summed.
    #[must_use]
    pub fn counts(&self) -> Counts {
        self.banks
            .iter()
            .map(|bank| Counts::of(&bank.outcomes))
            .sum()
    }
}

/// Imports every bank the sources name or hold, writing each patch where the instrument finds it.
///
/// A source is a bank file, or a directory searched to its full depth for banks; which is which is
/// decided by `CAP.PATCH.GATHER`.
///
/// A file the person named that is not a bank refuses the whole import before anything is written,
/// because every named file is checked first. A file that is not a bank cannot leave a directory
/// half full of patches, and with several files named, a bad fourth one cannot leave the first
/// three imported. A file found under a directory that is not a bank is passed over instead,
/// because naming a directory is not a claim about any file in it, and real collections hold such
/// files.
///
/// The destination is listed once, first, for the patches already in it, which no voice may repeat
/// or write over. One not there yet is made by the first patch saved; one that is there and cannot
/// be read refuses the whole import, because read as empty it would hide every patch in it.
///
/// The taken names are carried across every bank rather than re-read for each, which is a cost
/// decision, not a correctness one: see `one_bank`.
///
/// Every patch written is flushed to the disk once, at the end, with the folder it is in, so that
/// an import that has returned survives a power cut. A power cut during an import can leave the
/// patches written so far empty or partly written, and the bank's list then reports each as a file
/// it cannot read. A patch the disk refuses to flush is reported as not saved.
///
/// Returns what each bank produced and what was passed over; or, if the destination or any named
/// file was refused, those refusals and nothing else.
///
/// implements: CAP.PATCH.ADOPT
/// uses: CAP.PATCH.GATHER
/// uses: CAP.PATCH.IMPORT
/// uses: CAP.PATCH.SAVE
/// uses: CAP.PATCH.NAME
///
/// # Errors
///
/// [`NothingImported`] for HOME as the destination, for a destination that is there and cannot be
/// read, or for every file named in `sources` that is not a bank, each with the reason; nothing is
/// written then.
pub fn banks(
    sources: &[PathBuf],
    into: &Path,
    only: Option<usize>,
    existing: Existing,
) -> Result<Import, NothingImported> {
    banks_counting(sources, into, only, existing, &mut |_| {})
}

/// [`banks`], calling `so_far` after each bank with the number of patches written so far.
///
/// So that a person watching a large import sees it progress: the count rises bank by bank to the
/// import's total, which is the last value passed.
///
/// implements: CAP.PATCH.ADOPT
///
/// # Errors
///
/// As [`banks`].
pub fn banks_counting(
    sources: &[PathBuf],
    into: &Path,
    only: Option<usize>,
    existing: Existing,
    so_far: &mut dyn FnMut(usize),
) -> Result<Import, NothingImported> {
    let refused_into = |why| NothingImported {
        refused: vec![(into.to_path_buf(), why)],
    };
    if is_home(into) {
        return Err(refused_into(Refusal::Home));
    }
    let already = already_in(into, existing).map_err(refused_into)?;
    let gathered = gathering::banks_under(sources);
    let mut import = Import {
        banks: Vec::new(),
        passed_over: gathered
            .passed_over
            .into_iter()
            .map(|(path, why)| (path, why.into()))
            .collect(),
    };

    // First pass: check every file before any patch is written. A refusal here stops the import
    // only for a file the person named; one found under a directory is passed over.
    let mut refused = Vec::new();
    let mut readable = Vec::new();
    for bank in gathered.banks {
        match readable_bank(&bank.file) {
            Ok(()) => readable.push(bank.file),
            Err(why) if bank.named => refused.push((bank.file, why)),
            Err(why) => import.passed_over.push((bank.file, why)),
        }
    }
    if !refused.is_empty() {
        return Err(NothingImported { refused });
    }

    // Second pass: from the one listing of the destination, the names to avoid and the patches to
    // compare are carried from the first bank to the last, which stops one bank of this import
    // overwriting another's patches whether or not replacing was asked for.
    let mut taken = names_to_avoid(&already);
    let mut seen = sounds_to_compare(&already);
    let mut written = 0;
    for file in readable {
        match std::fs::read(&file) {
            Ok(bytes) => {
                let outcomes = one_bank(&bytes, into, only, existing, &mut taken, &mut seen);
                written += Counts::of(&outcomes).written;
                so_far(written);
                import.banks.push(FromBank {
                    outcomes,
                    source: file,
                });
            }
            // Readable in the first pass and not now; the error is reported as it is.
            Err(because) => import
                .passed_over
                .push((file, Refusal::NoLongerReadable(because))),
        }
    }
    flush_written(&mut import, into);
    Ok(import)
}

/// Flushes every patch an import wrote to the disk, all at once, and then the folder they are in.
///
/// Once, at the end, rather than as each patch is written, because each flush waits for the disk
/// and an import writes hundreds of patches (`flushing` gives the figures). A patch the disk
/// refuses to flush is reported as not saved, under its file stem, and where it refuses the folder,
/// every patch written is.
fn flush_written(import: &mut Import, into: &Path) {
    let written: Vec<PathBuf> = import
        .banks
        .iter()
        .flat_map(|bank| &bank.outcomes)
        .filter_map(|(_, outcome)| match outcome {
            Outcome::Written { file, .. } => Some(file.clone()),
            _ => None,
        })
        .collect();
    if written.is_empty() {
        return;
    }
    let mut failed: HashMap<PathBuf, io::Error> =
        flushing::data_of_every(&written).into_iter().collect();
    if let Err(why) = flushing::folder(into) {
        for file in written {
            failed
                .entry(file)
                .or_insert_with(|| io::Error::new(why.kind(), why.to_string()));
        }
    }
    for (_, outcome) in import.banks.iter_mut().flat_map(|bank| &mut bank.outcomes) {
        if let Outcome::Written { stem, file, .. } = outcome
            && let Some(because) = failed.remove(file)
        {
            *outcome = Outcome::Refused(Refusal::NotSaved {
                name: stem.clone(),
                because: crate::Error::NotWritten {
                    file: file.clone(),
                    because,
                },
            });
        }
    }
}

/// Whether a file can be read and is a bank, without importing any of it.
fn readable_bank(file: &Path) -> Result<(), Refusal> {
    let bytes = std::fs::read(file).map_err(Refusal::Unreadable)?;
    dx7::unpack(&bytes, 1).map_err(Refusal::NotABank)?;
    a_voice_bank(&bytes).map_err(|holding| Refusal::NotVoices { holding })
}

/// How many names holding control characters a file of a bank's size may have and still be a
/// voice bank.
///
/// A structural rule of the specification, not a tolerance: `CMP.PATCH` refuses a file with "more
/// than four of its thirty-two names" holding them. In one large collection, 37 of 11,094 files of
/// a bank's size exceed it, all of them dumps of something other than voices.
const SLIPS_ALLOWED: usize = 4;

/// Whether a file of a bank's size holds voices, judged by whether its names are text.
///
/// A refusal here comes before any patch is written, so a file that is not a voice bank leaves
/// nothing behind. `ST.PATCH.15` criterion 5. Refused with the number of names that are not text.
fn a_voice_bank(bytes: &[u8]) -> Result<(), usize> {
    match dx7::names_holding_control_characters(bytes) {
        Some(holding) if holding > SLIPS_ALLOWED => Err(holding),
        _ => Ok(()),
    }
}

/// Whether a directory is the HOME bank, which nothing may be imported into.
fn is_home(into: &Path) -> bool {
    into.file_name()
        .is_some_and(|name| name == crate::banks::HOME)
}

/// One thing the instrument could not reproduce exactly, across a whole import of many banks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedAcross {
    /// What it is, as the person reads it.
    pub what: String,
    /// How many patches of the whole import carry it.
    pub sounds: usize,
    /// The banks those patches are in, by the name a person recognises, in import order.
    pub banks: Vec<String>,
}

/// What could not be reproduced exactly across a whole import, one entry per distinct item.
///
/// Grouped by bank rather than by patch, which narrows what the person is told. For one bank a
/// person is told which voices carry each item; naming every patch of a tree of several hundred
/// banks is tens of thousands of names. Instead each item appears once, with how many patches
/// carry it and every bank they are in; the voice-by-voice answer for one bank is had by importing
/// that bank on its own.
///
/// Which items match is [`shared_across`]'s rule, not written twice: this calls it once per bank
/// and merges, so the two groupings cannot disagree about what counts as the same item.
#[must_use]
pub fn shared_across_banks(import: &Import) -> Vec<SharedAcross> {
    let mut gathered: Vec<SharedAcross> = Vec::new();
    for bank in &import.banks {
        let name = bank.name();
        for item in shared_across(&bank.outcomes) {
            if let Some(row) = gathered.iter_mut().find(|row| row.what == item.what) {
                row.sounds += item.sounds.len();
                if row.banks.last() != Some(&name) {
                    row.banks.push(name.clone());
                }
            } else {
                gathered.push(SharedAcross {
                    what: item.what,
                    sounds: item.sounds.len(),
                    banks: vec![name.clone()],
                });
            }
        }
    }
    gathered
}

/// Imports one voice and writes it, or says why not.
fn one_sound(
    bank: &[u8],
    voice: usize,
    into: &Path,
    existing: Existing,
    taken: &mut BTreeSet<String>,
    seen: &mut HashMap<String, String>,
) -> Outcome {
    let unpacked = match dx7::unpack(bank, voice) {
        Ok(unpacked) => unpacked,
        Err(because) => return Outcome::Refused(Refusal::Voice(because)),
    };
    // A placeholder slot is skipped and counted, not written (`ST.PATCH.15` criterion 3).
    if crate::naming::is_a_placeholder(&unpacked.name) {
        return Outcome::Skipped;
    }
    let name = dx7::name_of(&unpacked);
    let patch = match dx7::into_patch(&unpacked) {
        Ok(patch) => patch,
        Err(because) => return Outcome::Refused(Refusal::NotConverted { name, because }),
    };
    // A repeat is skipped before a name is chosen for it, so it neither takes a name nor causes one
    // to be numbered: the first patch met keeps its name and nothing is renamed.
    let what = same_sound(&patch);
    if let Some(of) = seen.get(&what) {
        return Outcome::Repeated { of: of.clone() };
    }

    // Made unique against `taken` whether or not replacing was asked for, because `taken` already
    // reflects that choice: everything in the directory when replacing was not asked for, nothing
    // when it was, and in both cases every name this import has written. So replacing writes over
    // what was there and still cannot write over its own work.
    let wanted = file_stem_for(&name, voice);
    let stem = made_unique(&wanted, taken);
    let file = into.join(format!("{stem}.{ENDING}"));
    if file.exists() && existing == Existing::Kept {
        // Reachable when the name is taken by a file `names_to_avoid` did not see: one written
        // after the directory was listed, or, on a case-insensitive file system, one differing only
        // in case. It is refused.
        return Outcome::Refused(Refusal::InTheWay { name, file });
    }
    // The voice name goes inside the patch as well as into the file name. The file name is made
    // safe and so may differ from the voice name; the line inside keeps the name exact.
    // No dial positions: an imported voice was never edited on this screen, so the interface works
    // the dials out from the waveform controls.
    // Written over only where replacing was asked for: the ordinary save refuses an existing file,
    // so a name taken by something not seen above is refused, not replaced. Flushed to the disk
    // with every other patch of the import, at its end.
    let written = saving::write_patch(
        &patch,
        &file,
        Some(name.as_str()),
        None,
        existing,
        When::AtTheEnd,
    );
    if let Err(because) = written {
        return Outcome::Refused(Refusal::NotSaved { name, because });
    }
    taken.insert(stem.clone());
    seen.insert(what, stem.clone());
    Outcome::Written {
        stem,
        file,
        lost: dx7::what_was_lost(&unpacked),
    }
}
