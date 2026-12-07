//! The patch file: YAML, written here and read back with `X.YAML-RUST2`.
//!
//! The file is written by hand rather than by a serialiser, so that its layout is decided here: a
//! comment above each block, the operators last, and every float with seventeen significant
//! figures, which round-trips any `f64` exactly.
//!
//! Every file carries its contents version ([`CONTENTS_VERSION`]), which the reader checks: a file
//! naming a version this one does not read is refused, naming both. Every field follows one rule:
//! absent means its default, and present but not a value this instrument can use is refused,
//! naming the field. Nothing is loaded silently wrong (`ST.PATCH.01`). A setting a later version
//! adds is given a default that means what a file without it plays, so that a file of this version
//! still loads as it played.
//!
//! A setting at its default is written only where the file is clearer for it: the LFO, the pitch
//! envelope, oscillator key sync, the two All Ops switches, each operator's own pitch envelope,
//! Invert and Reverse, detune, keyboard level scaling, amplitude modulation sensitivity and a
//! feedback loop from one operator into another are left out where they hold nothing, so that a
//! file says what makes its patch what it is.

mod read;
mod write;

pub use write::write_double_quoted;

pub(crate) use read::{handles_of, name_of, parse, patch_of};
pub(crate) use write::text_of;

/// The patch file's contents version, written into every file and checked when one is read. It is
/// the only version there is, and the only one this reader reads.
pub const CONTENTS_VERSION: u32 = 1;

/// How many waveform dial positions one operator carries.
///
/// They are where the four dials that set an operator's waveform were left. This crate does not
/// interpret them; the conversion between them and [`crate::OperatorSetting::controls`] belongs to
/// the interface. They are stored because they cannot always be recovered from the controls: at a
/// pure sine there is no direction of departure, so the inverse conversion returns the dials'
/// opening positions.
pub const HANDLES_PER_OPERATOR: usize = 4;

/// No keyboard level scaling on this operator, with the headroom that follows from its Level and
/// Vel sens: what a file that omits the operator's keyboard level scaling block means.
///
/// The writer omits the block exactly where it equals this, and the reader fills it in where it is
/// absent, so the two cannot disagree about what an omitted block means.
fn unscaled(operator: &crate::OperatorSetting) -> phaisor_engine::op::LevelScaling {
    phaisor_engine::op::LevelScaling {
        headroom: crate::dx7::headroom_for(operator.level.get(), operator.velocity),
        ..phaisor_engine::op::LevelScaling::NONE
    }
}
