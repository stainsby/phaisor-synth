//! Tests for `CAP.TOOLING.DEMO.SOUNDFILE`, including `the_same_samples_give_an_identical_file`
//! and `a_writer_makes_the_folder_it_writes_into`, which the specification names, and for the
//! reader the comparison programs use.

use std::path::Path;

use super::{ReadError, Recording, read, write};
use phaisor_test_support::Scratch;

/// A recording longer than the format can describe is refused, not written with a header that
/// wraps or saturates.
///
/// A WAV file states its lengths as 32-bit counts of bytes, so 16-bit mono holds at most
/// `(u32::MAX - 36) / 2` samples, about 13.5 hours at 44.1 kHz. The header is tested directly
/// because a note that long would need 16 GiB of samples in memory to reach it through
/// [`write`], which writes every file through it.
#[test]
fn a_recording_too_long_for_the_format_is_refused() {
    let longest = (u32::MAX as usize - 36) / 2;
    assert!(
        super::header(48_000, longest).is_ok(),
        "the longest recording the format holds is written"
    );
    for too_many in [longest + 1, u32::MAX as usize, usize::MAX / 2] {
        assert!(
            super::header(48_000, too_many).is_err(),
            "{too_many} samples cannot be described by the header, and are refused"
        );
    }
    assert!(
        super::header(u32::MAX, 1).is_err(),
        "a rate whose byte rate does not fit the header is refused"
    );
}

/// A rate the header cannot state is refused and nothing is written, rather than the file being
/// written at some other rate; a fractional rate is written rounded to the nearest hertz.
#[test]
fn a_rate_the_header_cannot_state_is_refused() {
    let folder = Scratch::new("tooling-soundfile-rates");
    for rate in [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        0.0,
        -44_100.0,
        0.4,
        f64::from(u32::MAX) + 1.0,
    ] {
        let file = folder.join("refused.wav");
        let refused = write(&[0.5, -0.5], rate, &file).expect_err("the rate is refused");
        assert_eq!(refused.kind(), std::io::ErrorKind::InvalidInput, "{rate}");
        assert!(!file.exists(), "nothing is written at a rate of {rate}");
    }
    let file = folder.join("rounded.wav");
    write(&[0.5, -0.5], 44_099.6, &file).expect("a fractional rate is written");
    assert_eq!(read(&file).expect("it reads back").rate, 44_100);
}

/// Writing the same samples twice gives byte-identical 16-bit mono WAV files.
#[test]
fn the_same_samples_give_an_identical_file() {
    let samples: Vec<f64> = (0..2000)
        .map(|n| (f64::from(n) * 0.05).sin() * 0.6)
        .collect();
    let where_to = Scratch::new("soundfile-test");
    let first = where_to.join("a.wav");
    let second = where_to.join("b.wav");
    write(&samples, 48_000.0, &first).expect("the temporary directory is writable");
    write(&samples, 48_000.0, &second).expect("the temporary directory is writable");

    let a = std::fs::read(&first).expect("the file was just written");
    let b = std::fs::read(&second).expect("the file was just written");
    assert_eq!(a, b, "two identical writes produced different files");
    assert_eq!(&a[..4], b"RIFF");
    assert_eq!(&a[8..12], b"WAVE");
    assert_eq!(a.len(), 44 + samples.len() * 2);
}

/// A sample outside the range the file can hold is clipped to full scale rather than wrapping, and
/// NaN is written as zero.
///
/// Wrapping would turn a peak into a burst of noise, the worst failure for a file about to be
/// listened to.
#[test]
fn a_sample_out_of_range_is_brought_to_the_edge() {
    let samples = [2.0, -2.0, f64::NAN, f64::INFINITY, 0.0];
    let where_to = Scratch::new("soundfile-clamp");
    let path = where_to.join("c.wav");
    write(&samples, 48_000.0, &path).expect("the temporary directory is writable");
    let bytes = std::fs::read(&path).expect("the file was just written");
    let value = |n: usize| i16::from_le_bytes([bytes[44 + n * 2], bytes[45 + n * 2]]);
    assert_eq!(value(0), 32_767);
    assert_eq!(value(1), -32_767);
    assert_eq!(value(2), 0, "not-a-number becomes silence, not noise");
    assert_eq!(value(3), 32_767);
    assert_eq!(value(4), 0);
}

/// The writer creates the directory it writes into where it does not exist yet.
///
/// Every other test here has its directory created for it, so this is asserted in its own test.
#[test]
fn a_writer_makes_the_folder_it_writes_into() {
    let directory = Scratch::new("soundfile-new-folder");
    let one = directory.join("not there yet").join("one.wav");
    write(&[0.5, -0.5], 48_000.0, &one)
        .expect("one channel is written into a folder that was not there");
    assert_eq!(
        std::fs::read(&one).expect("it can be read").len(),
        44 + 4,
        "the one-channel file is all there"
    );
}

/// A mono file declares one channel and holds 2 bytes per sample after the 44-byte header.
#[test]
fn a_mono_file_declares_one_channel_and_two_bytes_a_sample() {
    let directory = Scratch::new("soundfile-still-mono");
    let file = directory.join("one.wav");
    write(&[0.5, -0.5, 0.25], 48_000.0, &file).expect("it can be written");
    let bytes = std::fs::read(&file).expect("it can be read");
    assert_eq!(
        u16::from_le_bytes([bytes[22], bytes[23]]),
        1,
        "a mono file declares one channel"
    );
    assert_eq!(
        bytes.len(),
        44 + 6,
        "and is 44 header bytes plus 2 bytes a sample"
    );
}

/// A RIFF chunk: its identifier, its size and its body, padded to an even length.
fn chunk(id: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = id.to_vec();
    out.extend_from_slice(
        &u32::try_from(body.len())
            .expect("a test chunk is small")
            .to_le_bytes(),
    );
    out.extend_from_slice(body);
    if body.len() % 2 == 1 {
        out.push(0);
    }
    out
}

/// A format chunk's body: tag, channels, rate, byte rate, block align and bits.
fn format(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
    let align = channels * bits / 8;
    let mut out = Vec::new();
    out.extend_from_slice(&tag.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * u32::from(align)).to_le_bytes());
    out.extend_from_slice(&align.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out
}

/// A WAV file of the given chunks, with its RIFF length filled in.
fn wave(chunks: &[Vec<u8>]) -> Vec<u8> {
    let body: Vec<u8> = chunks.concat();
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&u32::try_from(body.len() + 4).expect("small").to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&body);
    out
}

/// 32-bit floats as a data chunk's body.
fn floats(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

/// Writes `bytes` into a scratch directory and reads them back.
fn read_bytes(named: &str, bytes: &[u8]) -> Result<Recording, ReadError> {
    let directory = Scratch::new(named);
    let file = directory.join("file.wav");
    std::fs::write(&file, bytes).expect("the scratch directory is writable");
    read(&file)
}

/// What [`write`] writes, [`read`] reads back: the rate, one channel, and each sample as the
/// 16-bit value it was quantised to.
#[test]
fn what_is_written_reads_back() {
    let samples = [0.0, 0.5, -0.5, 0.999, -1.0];
    let directory = Scratch::new("soundfile-round-trip");
    let file = directory.join("note.wav");
    write(&samples, 44_100.0, &file).expect("it can be written");
    let recording = read(&file).expect("what was written can be read");
    assert_eq!(recording.rate, 44_100);
    assert_eq!(recording.channels, 1);
    let expected: Vec<f64> = samples
        .iter()
        .map(|&s| f64::from(super::to_whole(s)) / 32_768.0)
        .collect();
    assert_eq!(recording.first_channel, expected);
}

/// The reference renderer's 32-bit floating-point file is read sample for sample, exactly.
#[test]
fn a_reference_render_is_read_as_floats() {
    let samples = [0.0_f32, 0.25, -0.125, 1.0e-7, -0.999_9];
    let bytes = wave(&[
        chunk(*b"fmt ", &format(3, 1, 44_100, 32)),
        chunk(*b"data", &floats(&samples)),
    ]);
    let recording = read_bytes("soundfile-floats", &bytes).expect("a float file is read");
    let expected: Vec<f64> = samples.iter().map(|&s| f64::from(s)).collect();
    assert_eq!(recording.first_channel, expected);
    assert_eq!((recording.rate, recording.channels), (44_100, 1));
}

/// Of a stereo file, the first channel is read, frame by frame, and the channel count reported.
#[test]
fn the_first_of_several_channels_is_read() {
    let interleaved = [0.5_f32, -0.5, 0.25, -0.25, 0.125, -0.125];
    let bytes = wave(&[
        chunk(*b"fmt ", &format(3, 2, 48_000, 32)),
        chunk(*b"data", &floats(&interleaved)),
    ]);
    let recording = read_bytes("soundfile-stereo", &bytes).expect("a stereo file is read");
    assert_eq!(recording.first_channel, vec![0.5, 0.25, 0.125]);
    assert_eq!(recording.channels, 2);
}

/// An extensible format chunk is followed to its sub-format's tag.
#[test]
fn an_extensible_format_is_followed_to_its_sub_format() {
    let mut extensible = format(0xFFFE, 1, 44_100, 32);
    extensible.extend_from_slice(&22_u16.to_le_bytes()); // the extension's size
    extensible.extend_from_slice(&32_u16.to_le_bytes()); // valid bits
    extensible.extend_from_slice(&4_u32.to_le_bytes()); // speaker positions
    extensible.extend_from_slice(&3_u16.to_le_bytes()); // the sub-format: floating point
    extensible.extend_from_slice(&[0; 14]); // the rest of the sub-format's identifier
    let bytes = wave(&[
        chunk(*b"fmt ", &extensible),
        chunk(*b"data", &floats(&[0.5, -0.5])),
    ]);
    let recording = read_bytes("soundfile-extensible", &bytes).expect("it is read as floats");
    assert_eq!(recording.first_channel, vec![0.5, -0.5]);
}

/// A chunk before the samples, of odd length and so padded, is stepped over, and the bytes
/// `data` inside it are not mistaken for the samples.
#[test]
fn a_chunk_before_the_samples_is_stepped_over() {
    let bytes = wave(&[
        chunk(*b"fmt ", &format(3, 1, 44_100, 32)),
        chunk(*b"LIST", b"INFOdata!"),
        chunk(*b"data", &floats(&[0.75])),
    ]);
    let recording = read_bytes("soundfile-list", &bytes).expect("the list is stepped over");
    assert_eq!(recording.first_channel, vec![0.75]);
}

/// A recorder that has not closed its file declares a data size of zero; the rest of the file is
/// read, in whole frames.
#[test]
fn an_unfinished_recording_is_read_to_its_end() {
    let mut bytes = wave(&[chunk(*b"fmt ", &format(1, 1, 44_100, 16))]);
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    for sample in [16_384_i16, -16_384, 8_192] {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    bytes.push(0x7F); // half a sample, cut off mid-write
    let recording = read_bytes("soundfile-unfinished", &bytes).expect("it is read to its end");
    assert_eq!(recording.first_channel, vec![0.5, -0.5, 0.25]);
}

/// A file cut short inside its samples is refused, naming both lengths, rather than measured as
/// a shorter note.
#[test]
fn a_file_cut_short_is_refused() {
    let mut bytes = wave(&[
        chunk(*b"fmt ", &format(3, 1, 44_100, 32)),
        chunk(*b"data", &floats(&[0.5, 0.5, 0.5, 0.5])),
    ]);
    bytes.truncate(bytes.len() - 6);
    match read_bytes("soundfile-cut-short", &bytes) {
        Err(ReadError::Truncated { declared, present }) => {
            assert_eq!((declared, present), (16, 10));
        }
        other => panic!("a file cut short must be refused as such, and gave {other:?}"),
    }
}

/// A file that cannot be read at all carries the I/O error as its cause, given once: in the
/// error's source, not also in its message.
#[test]
fn an_unreadable_file_gives_its_cause_once() {
    let missing = read(Path::new("/nonexistent/phaisor-soundfile/none.wav"))
        .expect_err("there is no such file");
    let cause = std::error::Error::source(&missing)
        .expect("the I/O error is the source")
        .to_string();
    assert_eq!(missing.to_string(), "it cannot be read");
    assert_eq!(
        crate::command_line::in_full(&missing),
        format!("it cannot be read: {cause}")
    );
}

/// Each way a file can fail to be a readable WAV file is refused by name.
#[test]
fn what_is_not_a_readable_wav_file_is_refused() {
    let missing = read(Path::new("/nonexistent/phaisor-soundfile/none.wav"));
    assert!(
        matches!(missing, Err(ReadError::Unreadable(_))),
        "{missing:?}"
    );

    let text = read_bytes("soundfile-text", b"this is not a sound file at all");
    assert!(matches!(text, Err(ReadError::NotWave)), "{text:?}");

    let no_data = read_bytes(
        "soundfile-no-data",
        &wave(&[chunk(*b"fmt ", &format(3, 1, 44_100, 32))]),
    );
    assert!(matches!(no_data, Err(ReadError::NoSamples)), "{no_data:?}");

    let data_first = read_bytes(
        "soundfile-data-first",
        &wave(&[
            chunk(*b"data", &floats(&[0.5])),
            chunk(*b"fmt ", &format(3, 1, 44_100, 32)),
        ]),
    );
    assert!(
        matches!(data_first, Err(ReadError::NoFormat)),
        "{data_first:?}"
    );

    let short_format = read_bytes(
        "soundfile-short-format",
        &wave(&[chunk(*b"fmt ", &[1, 0, 1, 0]), chunk(*b"data", &[0, 0])]),
    );
    assert!(
        matches!(short_format, Err(ReadError::BadFormat)),
        "{short_format:?}"
    );

    let silent = read_bytes(
        "soundfile-no-channels",
        &wave(&[
            chunk(*b"fmt ", &format(1, 0, 44_100, 16)),
            chunk(*b"data", &[0, 0]),
        ]),
    );
    assert!(matches!(silent, Err(ReadError::BadFormat)), "{silent:?}");
}

/// A file of another sample format is refused, never read as noise: 24-bit and 8-bit integers,
/// 64-bit floating point, and compressed formats.
#[test]
fn another_sample_format_is_refused() {
    for (tag, bits) in [(1, 24), (1, 8), (1, 32), (3, 64), (2, 4), (6, 8)] {
        let bytes = wave(&[
            chunk(*b"fmt ", &format(tag, 1, 44_100, bits)),
            chunk(*b"data", &[0; 24]),
        ]);
        match read_bytes("soundfile-other-format", &bytes) {
            Err(ReadError::Unsupported { tag: t, bits: b }) => assert_eq!((t, b), (tag, bits)),
            other => panic!("format {tag} at {bits} bits must be refused, and gave {other:?}"),
        }
    }
}
