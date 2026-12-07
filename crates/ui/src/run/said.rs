//! What a command tells the player besides the screen: why it did nothing or less than it was
//! asked ([`Refusal`]), or a note on what it did ([`Notice`]).
//!
//! The work behind each command returns one of these, typed, and [`Answer`] turns it into the words
//! the page shows in one place, [`super::change`]. Each type's [`Display`] is those words.

use std::fmt::{self, Display};
use std::path::PathBuf;

use phaisor_engine::graph::WouldLoop;
use phaisor_patch::{arranging, banks, importing};
use serde::{Serialize, Serializer};

use super::importing::{import_report, nothing_imported};
use super::library::{not_loaded, patch_or_patches};
use crate::scaling;

/// Why a command did nothing, or less than it was asked.
#[derive(Debug)]
pub(super) enum Refusal {
    /// The setting could not be reached: a command failed part way while holding it.
    Internal,
    /// The last operator of a patch is never removed.
    LastOperator,
    /// Every operator is in use, so there is none to clone into.
    AllOperatorsInUse,
    /// Clone was asked of more than one operator.
    CloneOneAtATime,
    /// A connection names an operator the patch does not have.
    NotInThisPatch,
    /// The connection would close a modulation loop.
    WouldLoop(WouldLoop),
    /// The patch being edited has never been saved, so it has no file to rename or delete.
    NeverSaved,
    /// A patch would not load: by its name and why, and its file on a second line.
    NotLoaded(phaisor_patch::Error),
    /// A patch could not be written, in the patch writer's words.
    NotWritten(phaisor_patch::Error),
    /// A bank could not be made, renamed, deleted or used, in the bank code's words.
    Bank(banks::Error),
    /// A patch is already in the bank under the name asked for, so nothing was done.
    AlreadyThere {
        /// The patch there, by its own name.
        there: String,
        /// The bank.
        bank: String,
        /// What was not done.
        not: NotDone,
    },
    /// A patch could not be renamed: as one sentence, or as a patch that will not load.
    NotArranged(arranging::Refusal),
    /// A patch could not be deleted, as one sentence.
    NotDeleted(arranging::Refusal),
    /// A rename was refused, and the patch came back under another name, beside a patch another
    /// instance of the instrument saved under its own name meanwhile.
    CameBack {
        /// Why the rename was refused.
        refused: Box<Self>,
        /// The name it came back under.
        back: String,
        /// Its own name, which the other patch now has.
        file: String,
    },
    /// A copy, move or removal of several patches stopped part way.
    StoppedAfter {
        /// How many were done.
        count: usize,
        /// Why the next was not.
        why: arranging::Refusal,
    },
    /// An import brought nothing in: each file, with why.
    NothingImported(Vec<(PathBuf, importing::Refusal)>),
    /// An import failed part way, for a reason of the program's own.
    ImportFailed(tauri::Error),
    /// The instrument would not start on the devices chosen.
    NotStarted(phaisor_io::run::Error),
    /// A window scale the window will not open at.
    Scale(scaling::Refused),
    /// The window would not take the size a new scale asks for, so the scale was not changed.
    NotResized(tauri::Error),
    /// A measuring command came to an instrument not started to measure.
    NotMeasuring {
        /// The option it was not started with.
        option: &'static str,
    },
    /// A measurement could not be written.
    MeasurementNotWritten {
        /// The file.
        file: PathBuf,
        /// What the system said.
        because: std::io::Error,
    },
}

/// What a refusal says was not done, where a patch was in the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NotDone {
    /// Nothing was saved.
    Saved,
    /// Nothing was renamed.
    Renamed,
}

impl Display for Refusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Internal => out.write_str("Internal error. Restart phaisor-synth."),
            Self::LastOperator => out.write_str("The last operator cannot be removed."),
            Self::AllOperatorsInUse => out.write_str("All six operators are in use."),
            Self::CloneOneAtATime => out.write_str(
                "Clone op works on one operator at a time. Select a single operator first.",
            ),
            Self::NotInThisPatch => out.write_str("That operator is not in this patch."),
            Self::WouldLoop(WouldLoop { from, to }) if from == to => write!(
                out,
                "Op {from} cannot modulate itself through the routing, which would make a loop; \
                 its feedback amount does that."
            ),
            Self::WouldLoop(WouldLoop { from, to }) => write!(
                out,
                "Op {from} cannot modulate Op {to}: Op {to} already modulates Op {from}, directly \
                 or through other operators, and the connection would make a loop."
            ),
            Self::NeverSaved => out.write_str("This patch has never been saved."),
            Self::NotLoaded(fault) => out.write_str(&not_loaded(fault)),
            Self::NotWritten(fault) => out.write_str(&as_a_sentence(&fault.to_string())),
            Self::Bank(fault) => out.write_str(&as_a_sentence(&fault.to_string())),
            Self::AlreadyThere { there, bank, not } => {
                let not = match not {
                    NotDone::Saved => "saved",
                    NotDone::Renamed => "renamed",
                };
                write!(
                    out,
                    "A patch called {there} is already in {bank}. Nothing was {not}."
                )
            }
            Self::NotArranged(refusal) => match refusal {
                arranging::Refusal::File(phaisor_patch::Error::NotWritten { because, .. }) => {
                    out.write_str(&as_a_sentence(&because.to_string()))
                }
                arranging::Refusal::File(fault) => out.write_str(&not_loaded(fault)),
                why => out.write_str(&as_a_sentence(&why.to_string())),
            },
            Self::NotDeleted(why) => out.write_str(&as_a_sentence(&why.to_string())),
            Self::CameBack {
                refused,
                back,
                file,
            } => write!(
                out,
                "{refused} This patch is now {back}: another was saved as {file} meanwhile."
            ),
            Self::StoppedAfter { count, why } => {
                write!(
                    out,
                    "Stopped after {count} {}: {why}",
                    patch_or_patches(*count)
                )
            }
            Self::NothingImported(refused) => out.write_str(&nothing_imported(refused)),
            Self::ImportFailed(why) => write!(out, "Import failed: {why}."),
            Self::NotStarted(fault) => {
                write!(out, "Could not start: {}", ended(fault.to_string()))
            }
            Self::Scale(why) => out.write_str(&as_a_sentence(&why.to_string())),
            Self::NotResized(why) => {
                write!(
                    out,
                    "The window could not be resized: {}",
                    ended(why.to_string())
                )
            }
            Self::NotMeasuring { option } => {
                write!(out, "This instrument was not started with {option}.")
            }
            Self::MeasurementNotWritten { file, because } => {
                write!(out, "Could not write {}: {because}.", file.display())
            }
        }
    }
}

impl std::error::Error for Refusal {}

/// A command that fails answers the page with the words, which the page shows where the action
/// was taken.
impl Serialize for Refusal {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl From<banks::Error> for Refusal {
    fn from(fault: banks::Error) -> Self {
        Self::Bank(fault)
    }
}

/// A note on what a command did, shown where it was taken, as a refusal is.
#[derive(Debug)]
pub(super) enum Notice {
    /// Every operator was selected for removal, so one was kept rather than none.
    OneOperatorKept,
    /// What an import brought into a bank.
    Imported {
        /// What it brought in.
        import: importing::Import,
        /// The bank.
        bank: String,
    },
}

impl Display for Notice {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OneOperatorKept => out.write_str(
                "Every operator was selected, so one remains at its opening settings rather than \
                 leaving the instrument silent.",
            ),
            Self::Imported { import, bank } => out.write_str(&import_report(import, bank)),
        }
    }
}

/// What a command's work leaves the page to say beside the screen: the words, or nothing.
pub(super) trait Answer {
    /// The words the page shows, where the action was taken.
    fn words(self) -> Option<String>;
}

impl Answer for () {
    fn words(self) -> Option<String> {
        None
    }
}

impl Answer for Notice {
    fn words(self) -> Option<String> {
        Some(self.to_string())
    }
}

impl Answer for Option<Notice> {
    fn words(self) -> Option<String> {
        self.map(|notice| notice.to_string())
    }
}

impl<T: Answer> Answer for Result<T, Refusal> {
    fn words(self) -> Option<String> {
        self.map_or_else(|refusal| Some(refusal.to_string()), Answer::words)
    }
}

/// Words ended as a sentence: as they are where they already end in a full stop, a question mark
/// or an exclamation mark, and with a full stop added where they do not. Some of the devices' faults
/// end in a full stop and some, such as one ending in a list of what is attached, do not.
fn ended(mut words: String) -> String {
    if !words.ends_with(['.', '?', '!']) {
        words.push('.');
    }
    words
}

/// A clause, such as `CMP.PATCH`'s "there is no patch Bell in Leads", made into a sentence the
/// screen can show on its own: an initial capital, and ended as [`ended`] ends it.
pub(super) fn as_a_sentence(clause: &str) -> String {
    let mut letters = clause.trim().chars();
    ended(
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default(),
    )
}
