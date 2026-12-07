//! Measuring the engine's output, and checking what the interface draws.
//!
//! Component: `CMP.TOOLING`, specified in `docs/specifications/CMP.TOOLING.md` and its
//! sub-components `CMP.TOOLING.ANALYSIS`, `CMP.TOOLING.REFERENCE` and `CMP.TOOLING.DEMO`.
//!
//! This is a separate component because the renderer guarantees that frequencies which were never
//! played stay quiet. If the renderer also owned the measurement of that, the guarantee and its
//! evidence would come from the same place, and a fault in one could hide a fault in the other. So
//! the measurement lives here, and the renderer's own tests call into it.
//!
//! Nothing here runs on the audio thread, so the real-time rules that bind the renderer (no
//! allocation, no locks, no system calls) do not bind this crate. It may allocate freely, write
//! files, and take as long as it needs.
//!
//! # Requirements
//!
//! Linux: [`benchmark`] reads the machine's description from `/proc` and `/etc/hostname`, and
//! [`capture`] finds its virtual display through `/tmp/.X11-unix` and what it started through
//! `/proc`. Capture also needs the release build of the interface, and `Xvfb`, `xdotool` and
//! `import` (from `ImageMagick`) on the path. The comparison programs need a DX7 reference
//! renderer, a separate program whose path they are given. `README.md` beside this crate lists
//! every program, what it needs, and the reference renderer's command line.
//!
//! Modules:
//!
//! - [`spectrum`]: the energy at each frequency, and the separation of the note's harmonics from
//!   unrelated energy.
//! - [`aliasing`]: the aliasing table.
//! - [`benchmark`]: render time per block against the time available.
//! - [`soundfile`]: samples written as a WAV file, and WAV files read back.
//! - [`capture`]: a screenshot of a running program's window on a virtual display.
//! - [`inspect`]: which parts of an image are one flat colour, as a part of the screen that failed
//!   to draw is.
//! - [`compare`]: whether two renders of a note match, window by window and band by band: a
//!   question about the signal path.
//! - [`character`]: whether two renders are the same kind of sound, which is a different question
//!   and the only answerable one where the patch is chaotic by design.
//! - [`measures`]: level, spectral centroid and spectral flatness of two renders, to check the
//!   closeness figure against, and the one-window measurement of a held note's body.
//! - [`sweep`]: every patch in a library measured against the reference renderer, ranked by the
//!   worst.
//! - [`reproduce`]: whether the output is the waveform that was designed.
//!
//! And five that the others and the programs share: [`level`] (peak, energy, RMS, decibels),
//! [`convert`] (counts to and from `f64`), [`command_line`] (the programs' arguments), [`bank`]
//! (one voice of a DX7 bank, read and imported) and [`offline`] (the instrument's own player, run
//! without an audio device); with one constant, [`DEVICE_BLOCK`], the block the benchmark, the
//! sweep and the reproduction measurement run at.

use std::num::NonZeroUsize;

pub mod aliasing;
pub mod bank;
pub mod benchmark;
pub mod capture;
pub mod character;
pub mod command_line;
pub mod compare;
pub mod convert;
pub mod inspect;
pub mod level;
pub mod measures;
pub mod offline;
pub mod reproduce;
pub mod soundfile;
pub mod spectrum;
pub mod sweep;

/// The block the instrument requests from an audio device, in samples: the block a measurement is
/// taken at when it stands for the running instrument.
///
/// Taken from the audio code rather than written again, so that a change to the device block moves
/// every such measurement with it.
pub const DEVICE_BLOCK: NonZeroUsize =
    NonZeroUsize::new(phaisor_io::audio::BLOCK as usize).expect("the audio block is not empty");
