//! WAV files: samples written for a listener, and recordings and reference renders read back.
//!
//! Writing is capability `CAP.TOOLING.DEMO.SOUNDFILE`. Reading serves the comparison programs,
//! which take the reference renderer's 32-bit floating-point output and 16-bit recordings of the
//! running instrument.
//!
//! No library is adopted for either. A WAV file is a RIFF container with a few dozen bytes of
//! fixed layout around the samples, and adopting an external component for it would cost more in
//! review than it saves in code.

use std::fmt;
use std::io;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Full scale in the written sample format.
///
/// The format stores each sample as a 16-bit signed integer, from -32,768 to 32,767. Scaling by
/// the smaller magnitude keeps positive and negative full scale symmetrical, which matters
/// because a waveform's positive peak is not its negative peak.
const FULL_SCALE: f64 = 32_767.0;

/// Bytes in each written sample: 16-bit mono.
const BYTES_PER_SAMPLE: usize = 2;

/// The bytes of a written file before its samples: the RIFF header, a 16-byte format chunk and the
/// data chunk's header.
const HEADER: usize = 44;

/// What the RIFF length counts beyond the samples: the header less the RIFF chunk's own 8 bytes.
const RIFF_OVERHEAD: u32 = 36;

/// The format tag of integer PCM.
const PCM: u16 = 1;

/// The format tag of IEEE floating point.
const FLOAT: u16 = 3;

/// The format tag that defers to a sub-format, whose first two bytes are the real tag.
const EXTENSIBLE: u16 = 0xFFFE;

/// Writes samples to a mono 16-bit PCM WAV file.
///
/// Writing the same samples twice gives a byte-identical file. Nothing about when or where it was
/// written is stored in it.
///
/// The samples in the file are not the samples the measurements use. They are quantised to 16
/// bits, which is what an audio player expects and which adds a little quantisation noise. Every
/// measurement in this crate reads the engine's own samples directly and never this file, so the
/// file's quantisation can neither flatter nor spoil a result.
///
/// implements: CAP.TOOLING.DEMO.SOUNDFILE
///
/// # Errors
///
/// If the file system refuses the write: no space, or no permission. A missing directory is
/// created first. Also, with [`io::ErrorKind::InvalidInput`] and nothing written, if the
/// recording is longer than a WAV file can describe (its lengths are 32-bit counts of bytes, so
/// about 13.5 hours at 44.1 kHz), or the rate is not one its header holds: a whole number of hertz
/// from 1 up, which the rate is rounded to, and no more than its 32-bit byte rate can state.
pub fn write(samples: &[f64], rate: f64, to: &Path) -> io::Result<()> {
    let mut bytes = header(rate_as_whole(rate)?, samples.len())?;
    bytes.reserve_exact(samples.len() * BYTES_PER_SAMPLE);
    for &sample in samples {
        bytes.extend_from_slice(&to_whole(sample).to_le_bytes());
    }

    if let Some(directory) = to.parent() {
        std::fs::create_dir_all(directory)?;
    }
    std::fs::write(to, bytes)
}

/// The header of a mono 16-bit file holding `count` samples at `rate`, or a refusal where a
/// length or the byte rate does not fit the header's 32-bit fields.
fn header(rate: u32, count: usize) -> io::Result<Vec<u8>> {
    let refused = |what: String| io::Error::new(io::ErrorKind::InvalidInput, what);
    let data_length = count
        .checked_mul(BYTES_PER_SAMPLE)
        .and_then(|bytes| u32::try_from(bytes).ok())
        .filter(|&bytes| bytes <= u32::MAX - RIFF_OVERHEAD)
        .ok_or_else(|| {
            refused(format!(
                "{count} samples are more than a WAV file can describe; it holds at most {}",
                (u32::MAX - RIFF_OVERHEAD) as usize / BYTES_PER_SAMPLE
            ))
        })?;
    let byte_rate = rate.checked_mul(2).ok_or_else(|| {
        refused(format!(
            "a rate of {rate} Hz is more than a WAV header holds"
        ))
    })?;

    let mut bytes = Vec::with_capacity(HEADER);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(RIFF_OVERHEAD + data_length).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");

    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes()); // the format chunk's size
    bytes.extend_from_slice(&PCM.to_le_bytes());
    bytes.extend_from_slice(&1_u16.to_le_bytes()); // one channel
    bytes.extend_from_slice(&rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&2_u16.to_le_bytes()); // block align: bytes per frame
    bytes.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample

    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_length.to_le_bytes());
    Ok(bytes)
}

/// One sample as the 16-bit integer the file format stores.
///
/// A sample beyond full scale is clipped rather than wrapped, which would turn a moment of
/// overload into a burst of noise. The renderer already guarantees this cannot happen; the clamp is
/// here because a file writer should not depend on its caller.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the value is clamped into the range of the target type first"
)]
fn to_whole(sample: f64) -> i16 {
    // NaN and infinity are treated differently deliberately. NaN has no sign and no magnitude, so
    // there is nothing to clamp towards and silence is the only defensible output. Infinity has a
    // sign, so it clips to full scale on that side like any other out-of-range value.
    if sample.is_nan() {
        return 0;
    }
    (sample * FULL_SCALE).round().clamp(-FULL_SCALE, FULL_SCALE) as i16
}

/// The sample rate as the integer the file format stores, rounded to the nearest hertz, or a
/// refusal where that is not a rate from 1 Hz to the largest the field holds. Not a number, below
/// half a hertz and beyond the field are refused rather than written as some other rate.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is checked to be a whole number within range first"
)]
fn rate_as_whole(rate: f64) -> io::Result<u32> {
    let whole = rate.round();
    if !(1.0..=f64::from(u32::MAX)).contains(&whole) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{rate} Hz is not a sample rate a WAV file can state"),
        ));
    }
    Ok(whole as u32)
}

/// A WAV file as [`read`] found it.
#[derive(Debug, Clone, PartialEq)]
pub struct Recording {
    /// The sample rate the file declares, in Hz.
    pub rate: u32,
    /// How many channels the file holds.
    pub channels: u16,
    /// The first channel's samples, between −1 and 1. Every caller compares one channel; a mono
    /// file's only channel is its first.
    pub first_channel: Vec<f64>,
}

/// Why [`read`] refused a file.
#[derive(Debug)]
pub enum ReadError {
    /// The file could not be read at all. The I/O error is this one's source, and is not repeated
    /// in its message.
    Unreadable(io::Error),
    /// It does not begin with a RIFF header of form type `WAVE`.
    NotWave,
    /// The samples come before any format chunk says what they are, or there is no format chunk.
    NoFormat,
    /// The format chunk is shorter than the 16 bytes every format chunk holds, or declares no
    /// channels.
    BadFormat,
    /// The samples are neither 32-bit floating point nor 16-bit integer PCM.
    Unsupported {
        /// The format tag, after following an extensible format to its sub-format.
        tag: u16,
        /// The bits in each sample.
        bits: u16,
    },
    /// The file holds no data chunk.
    NoSamples,
    /// The data chunk declares more bytes than the file holds.
    Truncated {
        /// The bytes of samples the data chunk declares.
        declared: usize,
        /// The bytes the file holds after the data chunk's header.
        present: usize,
    },
}

impl fmt::Display for ReadError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(_) => write!(out, "it cannot be read"),
            Self::NotWave => write!(out, "it is not a WAV file"),
            Self::NoFormat => write!(out, "it says nothing about its samples before them"),
            Self::BadFormat => write!(out, "its format chunk is malformed"),
            Self::Unsupported { tag, bits } => write!(
                out,
                "it holds {bits}-bit samples in format {tag}, and only 32-bit floating point \
                 and 16-bit integer PCM are read"
            ),
            Self::NoSamples => write!(out, "it carries no sample data"),
            Self::Truncated { declared, present } => write!(
                out,
                "it stops before its samples do: {declared} bytes declared, {present} present"
            ),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable(why) => Some(why),
            _ => None,
        }
    }
}

/// How the samples are stored, from the format chunk.
#[derive(Debug, Clone, Copy)]
struct Layout {
    rate: u32,
    channels: u16,
    encoding: Encoding,
}

/// The two sample encodings read.
#[derive(Debug, Clone, Copy)]
enum Encoding {
    /// 32-bit IEEE floating point, which the reference renderer writes.
    Float32,
    /// 16-bit signed integer PCM, which a recording of the running instrument holds.
    Integer16,
}

impl Encoding {
    const fn bytes(self) -> usize {
        match self {
            Self::Float32 => 4,
            Self::Integer16 => 2,
        }
    }

    fn sample(self, bytes: &[u8]) -> f64 {
        match self {
            Self::Float32 => {
                f64::from(f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
            }
            Self::Integer16 => f64::from(i16::from_le_bytes([bytes[0], bytes[1]])) / 32_768.0,
        }
    }
}

/// Reads a WAV file of 32-bit floating-point or 16-bit integer samples, by walking its chunks.
///
/// The format chunk is checked for its tag, bit depth and channel count, so a file of another
/// format is refused rather than read as noise. Of several channels the first is returned, frame
/// by frame. A data chunk that declares more bytes than the file holds is refused, so a file cut
/// short is never measured as a short note.
///
/// One exception: a data size of zero, or of `u32::MAX`, is the placeholder a recorder writes
/// until it is closed cleanly, so it is read as the rest of the file, in whole frames. A recording
/// still being written, or one whose recorder was stopped without closing it, is then readable.
///
/// # Errors
///
/// [`ReadError`], naming what is wrong with the file.
pub fn read(from: &Path) -> Result<Recording, ReadError> {
    let bytes = std::fs::read(from).map_err(ReadError::Unreadable)?;
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(ReadError::NotWave);
    }
    let mut layout = None;
    let mut at = 12;
    while let Some(head) = bytes.get(at..at + 8) {
        let id = &head[0..4];
        let size = u32::from_le_bytes([head[4], head[5], head[6], head[7]]);
        let body = at + 8;
        let present = bytes.len() - body;
        if id == b"fmt " {
            layout = Some(layout_of(
                &bytes[body..body + (size as usize).min(present)],
            )?);
        } else if id == b"data" {
            let layout = layout.ok_or(ReadError::NoFormat)?;
            let length = match size {
                0 | u32::MAX => present,
                declared if declared as usize > present => {
                    return Err(ReadError::Truncated {
                        declared: declared as usize,
                        present,
                    });
                }
                declared => declared as usize,
            };
            let width = layout.encoding.bytes();
            let first_channel = bytes[body..body + length]
                .chunks_exact(width * usize::from(layout.channels))
                .map(|frame| layout.encoding.sample(frame))
                .collect();
            return Ok(Recording {
                rate: layout.rate,
                channels: layout.channels,
                first_channel,
            });
        }
        // Chunks are padded to an even length.
        at = body + size as usize + (size as usize & 1);
    }
    Err(ReadError::NoSamples)
}

/// The layout a format chunk describes, or why it cannot be read.
fn layout_of(chunk: &[u8]) -> Result<Layout, ReadError> {
    let field = |at: usize| u16::from_le_bytes([chunk[at], chunk[at + 1]]);
    if chunk.len() < 16 {
        return Err(ReadError::BadFormat);
    }
    let channels = field(2);
    let rate = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
    let bits = field(14);
    // An extensible format names its real format in the first two bytes of its sub-format, 24
    // bytes into the chunk.
    let tag = match field(0) {
        EXTENSIBLE if chunk.len() >= 26 => field(24),
        tag => tag,
    };
    if channels == 0 {
        return Err(ReadError::BadFormat);
    }
    let encoding = match (tag, bits) {
        (FLOAT, 32) => Encoding::Float32,
        (PCM, 16) => Encoding::Integer16,
        _ => return Err(ReadError::Unsupported { tag, bits }),
    };
    Ok(Layout {
        rate,
        channels,
        encoding,
    })
}
