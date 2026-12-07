//! Reading DX7 voice banks and converting their voices into patches.
//!
//! A DX7 32-voice bank is a 4,104-byte MIDI system exclusive dump: a six-byte header, thirty-two
//! voices of 128 packed bytes each, a checksum and an end byte. Each voice packs six operators into
//! 17 bytes apiece, followed by the voice-wide parameters. This reads that packing and returns
//! settings this instrument holds.
//!
//! What is reproduced exactly and what is approximated:
//!
//! - The algorithms are exact. The DX7's thirty-two algorithms are the thirty-two this instrument
//!   holds, checked against `docs/reference/dx7-algorithms.md`, the document they were transcribed
//!   from.
//! - Frequencies are exact to within the screen's display step, for ratio and fixed-frequency
//!   operators alike, which moves a ratio by under a hundredth of a cent (`crate::reading`).
//! - Envelopes are exact. This instrument describes an envelope as the DX7 does, as four levels
//!   and four rates with the DX7's segment shapes, so only the levels are converted, through a
//!   measured table. The fastest rates are slowed so that nothing clicks.
//! - Fixed-frequency operators are read at the frequency they name.
//! - Feedback at settings 5 to 7 is approximated: its character is reproduced and its exact samples
//!   are not. The measured comparison is in `docs/reference/dx7-comparison.md`.
//!
//! implements: CAP.PATCH.IMPORT

use phaisor_engine::graph::{CLASSIC_ALGORITHMS, OPERATORS};

use crate::Patch;

mod convert;
mod losses;
#[cfg(test)]
mod tests;

#[cfg(any(test, feature = "testing"))]
pub use convert::under_the_dx7s_rule;
pub use convert::{
    envelope_setting, envelope_strength, headroom_for, into_patch, loudness_of, output_for,
    raised_to_full_velocity,
};
#[cfg(test)]
use convert::{feedback_operator, scaled_output};
#[cfg(test)]
pub(crate) use convert::{fixed_pitch_of, ratio_of};
pub use losses::{Loss, what_was_lost};

/// The number of voices in a bank.
pub const VOICES: usize = 32;

/// The size of one packed voice in a bank, in bytes.
const PACKED: usize = 128;

/// The size of a voice's name, in bytes, at [`at::NAME`] in the packed voice.
const NAME_BYTES: usize = 10;

/// The bytes before the first voice: the system exclusive start byte, the Yamaha manufacturer ID,
/// the substatus and channel, the format number (9 for 32 voices), and the byte count in two bytes.
const HEADER: usize = 6;

/// The size of a bank file, in bytes: the header, the voices, then a checksum and the system
/// exclusive end byte.
pub(crate) const BANK_BYTES: usize = HEADER + PACKED * VOICES + 2;

/// Where each setting sits in a packed voice, from the DX7's format documentation.
///
/// Several settings share a byte, packed at bit positions given where each is read. An offset one
/// byte out fails silently, with operators simply not sounding, which is why each has a name.
mod at {
    /// The bytes each operator takes. The six come first, operator 6 first.
    pub(super) const OPERATOR: usize = 17;

    // Within an operator's bytes.
    /// The four envelope rates, then the four levels.
    pub(super) const RATES: usize = 0;
    pub(super) const LEVELS: usize = 4;
    /// Keyboard level scaling: the break point, the left and right depths, then both curves in one
    /// byte at two bits each.
    pub(super) const BREAK_POINT: usize = 8;
    pub(super) const LEFT_DEPTH: usize = 9;
    pub(super) const RIGHT_DEPTH: usize = 10;
    pub(super) const CURVES: usize = 11;
    /// Rate scaling in the low three bits, detune above.
    pub(super) const RATE_SCALING_AND_DETUNE: usize = 12;
    /// Amplitude modulation sensitivity in the low two bits, velocity sensitivity above.
    pub(super) const AMP_MOD_AND_VELOCITY: usize = 13;
    pub(super) const OUTPUT: usize = 14;
    /// The oscillator mode in the lowest bit, frequency coarse above.
    pub(super) const MODE_AND_COARSE: usize = 15;
    pub(super) const FINE: usize = 16;

    // The voice-wide bytes, after the six operators.
    /// The pitch envelope's four rates, then its four levels.
    pub(super) const PITCH_ENVELOPE: usize = 102;
    /// Stored from 0, numbered from 1.
    pub(super) const ALGORITHM: usize = 110;
    /// Feedback in the low three bits, oscillator key sync in bit 3.
    pub(super) const FEEDBACK_AND_KEY_SYNC: usize = 111;
    pub(super) const LFO_RATE: usize = 112;
    pub(super) const LFO_DELAY: usize = 113;
    pub(super) const LFO_PITCH_DEPTH: usize = 114;
    pub(super) const LFO_AMP_DEPTH: usize = 115;
    /// LFO key sync in the lowest bit, the waveform in the next three, pitch modulation
    /// sensitivity in the three above those.
    pub(super) const LFO_SYNC_WAVE_AND_PITCH_SENSITIVITY: usize = 116;
    pub(super) const TRANSPOSE: usize = 117;
    /// The name's ten characters.
    pub(super) const NAME: usize = 118;
}

/// What can be wrong with a bank file, or with a request for one of its voices.
///
/// Each variant's [`Display`](std::fmt::Display) is a clause the person reads, such as "not a DX7
/// 32-voice bank (4103 bytes; expected 4104)", for a caller to set in its own sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The file is not the size of a bank.
    WrongSize {
        /// The file's size in bytes.
        found: usize,
    },
    /// The file does not begin with a Yamaha 32-voice bulk dump header.
    NotABank,
    /// A voice number outside 1 to 32 was asked for.
    NoSuchVoice {
        /// The number that was asked for.
        asked: usize,
    },
    /// A voice to convert names an algorithm outside 1 to 32. A voice read by [`unpack`] never
    /// does; one built or changed by its caller can.
    NoSuchAlgorithm {
        /// The algorithm it names.
        asked: u8,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WrongSize { found } => write!(
                out,
                "not a DX7 32-voice bank ({found} bytes; expected {BANK_BYTES})"
            ),
            Self::NotABank => out.write_str("not a DX7 32-voice bank (unrecognised SysEx header)"),
            Self::NoSuchVoice { asked } => write!(
                out,
                "a bank holds voices 1 to {VOICES}, and {asked} was asked for"
            ),
            Self::NoSuchAlgorithm { asked } => write!(
                out,
                "the voice names algorithm {asked}, and there are 1 to {CLASSIC_ALGORITHMS}"
            ),
        }
    }
}

impl std::error::Error for Error {}

/// One voice from a bank, unpacked into the DX7's own parameters and ranges.
///
/// A separate step because the packing is where the errors are likely, and separating it lets the
/// unpacking be checked on its own against known bytes.
#[derive(Debug, Clone, Copy)]
pub struct Unpacked {
    /// The six operators in the file's order: operator 6 first, operator 1 last.
    pub operators: [UnpackedOperator; OPERATORS],
    /// The algorithm, 1 to 32.
    pub algorithm: u8,
    /// The feedback setting, 0 to 7.
    pub feedback: u8,
    /// Oscillator key sync: whether every operator's phase restarts at each note-on.
    ///
    /// Byte 111 bit 3, three bits above the feedback in the same byte.
    pub osc_key_sync: bool,
    /// Transpose, 0 to 48, where 24 is no transpose.
    ///
    /// Kept in the DX7's range here, as everything in this type is; [`into_patch`] converts it to
    /// semitones either way.
    pub transpose: u8,
    /// The LFO, in the DX7's ranges: speed, delay, pitch modulation depth, amplitude modulation
    /// depth, key sync, waveform and pitch modulation sensitivity.
    pub lfo: UnpackedLfo,
    /// The pitch envelope: four rates, then four levels, each 0 to 99.
    ///
    /// Kept in the DX7's range. A level of 50 is no pitch change, so all four levels at 50 is a
    /// flat pitch envelope.
    pub pitch_envelope: [u8; 8],
    /// The voice name, ten bytes.
    pub name: [u8; NAME_BYTES],
}

/// One operator's parameters, unpacked.
#[derive(Debug, Clone, Copy)]
pub struct UnpackedOperator {
    /// The four envelope rates, each 0 to 99. Higher is faster.
    pub rates: [u8; 4],
    /// The four envelope levels, each 0 to 99.
    pub levels: [u8; 4],
    /// Output level, 0 to 99.
    pub output: u8,
    /// Oscillator mode: ratio (false) or fixed frequency (true).
    pub fixed: bool,
    /// Frequency coarse, 0 to 31. 0 means a ratio of 0.5.
    pub coarse: u8,
    /// Frequency fine, 0 to 99, adding up to one further coarse step.
    pub fine: u8,
    /// Detune, 0 to 14, where 7 is none.
    pub detune: u8,
    /// Rate scaling, 0 to 7.
    pub rate_scaling: u8,
    /// Velocity sensitivity, 0 to 7.
    pub velocity: u8,
    /// Amplitude modulation sensitivity, 0 to 3.
    pub amp_mod_sensitivity: u8,
    /// The keyboard level scaling break point, 0 to 99 in the DX7's numbering.
    pub break_point: u8,
    /// Keyboard level scaling left depth, 0 to 99.
    pub left_depth: u8,
    /// Keyboard level scaling right depth, 0 to 99.
    pub right_depth: u8,
    /// Keyboard level scaling left curve, 0 to 3.
    pub left_curve: u8,
    /// Keyboard level scaling right curve, 0 to 3.
    pub right_curve: u8,
}

/// Unpacks one voice from a bank file.
///
/// # Errors
///
/// [`Error`] if the file is the wrong size or does not start with a bank's header, or the voice
/// number is outside 1 to 32. The checksum is not checked: many banks in circulation carry a wrong
/// one, from editors that did not compute it, and their voices are intact.
pub fn unpack(bank: &[u8], voice: usize) -> Result<Unpacked, Error> {
    if bank.len() != BANK_BYTES {
        return Err(Error::WrongSize { found: bank.len() });
    }
    // Bytes 0, 1 and 3 of the header are checked: the system exclusive start byte, the Yamaha
    // manufacturer ID, and the format number, 9 for 32 voices.
    if bank[0] != 0xf0 || bank[1] != 0x43 || bank[3] != 0x09 {
        return Err(Error::NotABank);
    }
    if !(1..=VOICES).contains(&voice) {
        return Err(Error::NoSuchVoice { asked: voice });
    }

    let start = HEADER + (voice - 1) * PACKED;
    let packed = &bank[start..start + PACKED];

    let mut operators = [UnpackedOperator {
        rates: [0; 4],
        levels: [0; 4],
        output: 0,
        fixed: false,
        coarse: 0,
        fine: 0,
        detune: 7,
        rate_scaling: 0,
        velocity: 0,
        amp_mod_sensitivity: 0,
        break_point: 0,
        left_depth: 0,
        right_depth: 0,
        left_curve: 0,
        right_curve: 0,
    }; OPERATORS];

    for (operator, b) in operators.iter_mut().zip(packed.chunks_exact(at::OPERATOR)) {
        let four = |from: usize| [0, 1, 2, 3].map(|step| b[from + step] & 0x7f);
        operator.rates = four(at::RATES);
        operator.levels = four(at::LEVELS);
        operator.break_point = b[at::BREAK_POINT] & 0x7f;
        operator.left_depth = b[at::LEFT_DEPTH] & 0x7f;
        operator.right_depth = b[at::RIGHT_DEPTH] & 0x7f;
        operator.left_curve = b[at::CURVES] & 0x03;
        operator.right_curve = (b[at::CURVES] >> 2) & 0x03;
        operator.rate_scaling = b[at::RATE_SCALING_AND_DETUNE] & 0x07;
        operator.detune = (b[at::RATE_SCALING_AND_DETUNE] >> 3) & 0x0f;
        operator.amp_mod_sensitivity = b[at::AMP_MOD_AND_VELOCITY] & 0x03;
        operator.velocity = (b[at::AMP_MOD_AND_VELOCITY] >> 2) & 0x07;
        operator.output = b[at::OUTPUT] & 0x7f;
        operator.fixed = (b[at::MODE_AND_COARSE] & 0x01) == 1;
        operator.coarse = (b[at::MODE_AND_COARSE] >> 1) & 0x1f;
        operator.fine = b[at::FINE] & 0x7f;
    }

    let algorithm = (packed[at::ALGORITHM] & 0x1f) + 1;
    let feedback = packed[at::FEEDBACK_AND_KEY_SYNC] & 0x07;
    // Oscillator key sync sits directly above the feedback in the same byte, so reading it one bit
    // out would also fail silently.
    let osc_key_sync = (packed[at::FEEDBACK_AND_KEY_SYNC] & 0x08) != 0;
    // Transpose runs 0 to 48 with 24 meaning none, so a larger byte is damage; it is clamped to 48
    // rather than allowed to transpose by four octaves. No voice in the collection of 41 DX7 banks
    // (1,312 patches) exceeds 48; the clamp is here because the field is seven bits wide.
    let transpose = (packed[at::TRANSPOSE] & 0x7f).min(48);
    // The pitch envelope sits directly after the six operators and directly before the algorithm,
    // so one byte out would read a rate as the algorithm. Each setting is clamped to 99, the
    // largest, because the fields are seven bits wide.
    let mut pitch_envelope = [0u8; 8];
    let pitch_bytes = &packed[at::PITCH_ENVELOPE..at::PITCH_ENVELOPE + pitch_envelope.len()];
    for (slot, byte) in pitch_envelope.iter_mut().zip(pitch_bytes) {
        *slot = (byte & 0x7f).min(99);
    }
    // Read as the reference renderer's own unpacking reads them.
    let shared = packed[at::LFO_SYNC_WAVE_AND_PITCH_SENSITIVITY];
    let lfo = UnpackedLfo {
        rate: packed[at::LFO_RATE] & 0x7f,
        delay: packed[at::LFO_DELAY] & 0x7f,
        pitch_depth: packed[at::LFO_PITCH_DEPTH] & 0x7f,
        amp_depth: packed[at::LFO_AMP_DEPTH] & 0x7f,
        key_sync: (shared & 0x01) == 1,
        waveform: (shared >> 1) & 0x07,
        pitch_sensitivity: (shared >> 4) & 0x07,
    };
    let name = std::array::from_fn(|character| packed[at::NAME + character]);

    Ok(Unpacked {
        operators,
        algorithm,
        feedback,
        osc_key_sync,
        transpose,
        lfo,
        pitch_envelope,
        name,
    })
}

/// The LFO, unpacked, in the DX7's ranges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnpackedLfo {
    /// Speed, 0 to 99.
    pub rate: u8,
    /// Delay after note-on, 0 to 99, where 0 is no delay.
    pub delay: u8,
    /// Pitch modulation depth, 0 to 99.
    pub pitch_depth: u8,
    /// Amplitude modulation depth, 0 to 99.
    pub amp_depth: u8,
    /// Key sync.
    pub key_sync: bool,
    /// Waveform, 0 to 5.
    pub waveform: u8,
    /// Pitch modulation sensitivity, 0 to 7.
    pub pitch_sensitivity: u8,
}

/// A voice's name as text, with the padding removed.
#[must_use]
pub fn name_of(sound: &Unpacked) -> String {
    // Seven bits per character, as the DX7 stores them. The name field is ten seven-bit characters
    // with a spare top bit; reading eight bits turns a byte with that bit set into a different
    // character or the replacement character, and the patch gets a name the DX7 would not show.
    //
    // The name is the one the DX7's display shows (`ST.PATCH.15` criterion 4), which differs from
    // ASCII in three characters. `CAP.PATCH.NAME` owns that rule.
    crate::naming::as_the_dx7_shows(&sound.name)
}

/// How many of a bank file's thirty-two names hold a character no name typed on a DX7 can hold: a
/// byte below 32, once its spare top bit is removed, other than trailing zeros.
///
/// It tells a voice bank from another file of the same size. A 4,104-byte file with a bank's
/// header is not always a voice bank: collections in circulation hold performance and other dumps
/// of that size, whose names read as voices are full of control characters. One such name in a
/// real bank is a typing slip; of the 11,094 files of that size in one large collection, 37
/// have more than four, and none of those is a voice bank. Returns `None` for a file that is not
/// the size of a bank.
#[must_use]
pub fn names_holding_control_characters(bank: &[u8]) -> Option<usize> {
    if bank.len() != BANK_BYTES {
        return None;
    }
    Some(
        (0..VOICES)
            .filter(|voice| {
                let start = HEADER + voice * PACKED + at::NAME;
                let name = &bank[start..start + NAME_BYTES];
                let end = name
                    .iter()
                    .rposition(|byte| *byte != 0)
                    .map_or(0, |last| last + 1);
                name[..end].iter().any(|byte| byte & 0x7f < 0x20)
            })
            .count(),
    )
}

/// Reads a bank and converts one voice from it.
///
/// # Errors
///
/// Anything [`unpack`] or [`into_patch`] returns.
pub fn import(bank: &[u8], voice: usize) -> Result<Patch, Error> {
    into_patch(&unpack(bank, voice)?)
}
