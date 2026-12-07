//! What this crate's tests share: DX7 voices and banks built byte by byte, an import of one such
//! bank, the DX7 bank collection the ignored tests read, the timing of the race tests, and a
//! listing of a directory.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use phaisor_engine::graph::OPERATORS;

use crate::dx7::VOICES;
use crate::importing::{self, Existing, Outcome, Refusal};

/// The size of one voice in a bank, in bytes.
pub(crate) const PACKED: usize = 128;

/// The bytes each operator takes in a packed voice.
pub(crate) const PER_OPERATOR: usize = 17;

/// An operator's index or number as a byte, which it always fits.
pub(crate) fn small(index: usize) -> u8 {
    u8::try_from(index).expect("an operator's index or number fits a byte")
}

/// One DX7 voice, described by the settings these tests vary; every other byte is fixed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Voice<'a> {
    /// The name, padded with spaces to ten characters, or cut to them.
    pub(crate) name: &'a str,
    /// The algorithm, 1 to 32.
    pub(crate) algorithm: u8,
    /// The feedback setting, 0 to 7.
    pub(crate) feedback: u8,
    /// Each operator's output level, operators 1 to 6.
    pub(crate) output: [u8; OPERATORS],
    /// Whether each operator is at a fixed frequency, operators 1 to 6.
    pub(crate) fixed: [bool; OPERATORS],
}

impl<'a> Voice<'a> {
    /// A voice of this name on algorithm 1, without feedback, every operator at full output and at
    /// a ratio of 1.
    pub(crate) fn named(name: &'a str) -> Self {
        Self {
            name,
            algorithm: 1,
            feedback: 0,
            output: [99; OPERATORS],
            fixed: [false; OPERATORS],
        }
    }

    /// The voice in the packed form a bank file holds.
    ///
    /// The file stores operator 6 first, and `output` and `fixed` are given for operators 1 to 6:
    /// the reversal here is what lets a test catch a wrong reversal in the code under test.
    pub(crate) fn packed(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(PACKED);
        for stored in 0..OPERATORS {
            let operator = OPERATORS - stored - 1;
            bytes.extend_from_slice(&[95, 60, 40, 70]); // rates
            bytes.extend_from_slice(&[99, 85, 70, 0]); // levels
            bytes.extend_from_slice(&[0, 0, 0]); // break point and depths
            bytes.push(0); // curves
            bytes.push(7 << 3); // rate scaling 0, detune 7, which is none
            bytes.push(0); // amplitude modulation and velocity sensitivity
            bytes.push(self.output[operator]); // output level
            bytes.push(u8::from(self.fixed[operator]) | (1 << 1)); // oscillator mode, coarse 1
            bytes.push(0); // fine
        }
        bytes.extend_from_slice(&[99, 99, 99, 99, 50, 50, 50, 50]); // pitch envelope
        bytes.push(self.algorithm - 1); // stored from 0
        bytes.push(self.feedback | (1 << 3)); // feedback, and oscillator key sync above it
        bytes.extend_from_slice(&[35, 0, 0, 0]); // LFO rate, delay and depths
        bytes.push(0); // LFO key sync, waveform, pitch modulation sensitivity
        bytes.push(24); // transpose, 24 being none
        let mut label = [b' '; 10];
        for (slot, byte) in label.iter_mut().zip(self.name.bytes()) {
            *slot = byte;
        }
        bytes.extend_from_slice(&label);
        assert_eq!(bytes.len(), PACKED, "a packed voice is 128 bytes");
        bytes
    }
}

/// How many voices [`distinct`] has made different, so that each is different from every other.
static MADE_DISTINCT: AtomicU32 = AtomicU32::new(0);

/// The packed voice made different from every other this function returns, by the first envelope
/// rate of operators 6, 5 and 4, which are stored first.
///
/// An import skips a voice it has already written, so a test about names gives two voices that
/// share a name different contents; a test about a repeated voice repeats the bytes this returns.
pub(crate) fn distinct(mut voice: Vec<u8>) -> Vec<u8> {
    let made = MADE_DISTINCT.fetch_add(1, Ordering::Relaxed);
    for (stored, digits) in [made % 100, made / 100 % 100, made / 10_000 % 100]
        .into_iter()
        .enumerate()
    {
        voice[stored * PER_OPERATOR] = u8::try_from(digits).expect("under a hundred");
    }
    voice
}

/// A whole bank file holding the given packed voices first, padded out to thirty-two with voices
/// called FILLER, each different from every other.
pub(crate) fn bank_of(voices: &[Vec<u8>]) -> Vec<u8> {
    let mut packed: Vec<u8> = voices.iter().flatten().copied().collect();
    while packed.len() < PACKED * VOICES {
        packed.extend_from_slice(&distinct(
            Voice {
                feedback: 7,
                output: [85; OPERATORS],
                ..Voice::named("FILLER")
            }
            .packed(),
        ));
    }
    packed.truncate(PACKED * VOICES);
    let mut bank = vec![0xf0, 0x43, 0x00, 0x09, 0x20, 0x00];
    bank.extend_from_slice(&packed);
    let checksum = packed
        .iter()
        .fold(0u32, |total, byte| total + u32::from(*byte));
    bank.push(u8::try_from(checksum.wrapping_neg() & 0x7f).expect("seven bits fit in a byte"));
    bank.push(0xf7);
    bank
}

/// A bank of thirty-two voices with every parameter drawn across its whole range, from a fixed
/// seed, so that a property checked on it is checked on settings nobody chose: a bank built for a
/// test otherwise exercises only the parameters its author remembered.
pub(crate) fn varied_bank() -> Vec<u8> {
    let mut seed = 0x5eed_u64;
    let mut draw = |most: u8| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        u8::try_from((seed >> 33) % (u64::from(most) + 1)).expect("at most the byte asked for")
    };
    let voices: Vec<Vec<u8>> = (0..VOICES)
        .map(|_| {
            let mut voice = Vec::with_capacity(PACKED);
            for _ in 0..OPERATORS {
                for _ in 0..8 {
                    voice.push(draw(99)); // four rates, four levels
                }
                voice.extend([draw(99), draw(99), draw(99)]); // break point and depths
                voice.push(draw(3) | (draw(3) << 2)); // curves
                voice.push(draw(7) | (draw(14) << 3)); // rate scaling and detune
                // amplitude modulation and velocity sensitivity
                voice.push(draw(3) | (draw(7) << 2));
                voice.push(draw(99)); // output level
                voice.push(draw(1) | (draw(31) << 1)); // oscillator mode and coarse
                voice.push(draw(99)); // fine
            }
            for _ in 0..8 {
                voice.push(draw(99)); // pitch envelope
            }
            voice.push(draw(31)); // algorithm
            voice.push(draw(7) | (draw(1) << 3)); // feedback and oscillator key sync
            voice.extend([draw(99), draw(99), draw(99), draw(99)]); // LFO rate, delay and depths
            // LFO key sync, waveform, sensitivity
            voice.push(draw(1) | (draw(5) << 1) | (draw(7) << 4));
            voice.push(draw(48)); // transpose
            for _ in 0..10 {
                voice.push(b' ' + draw(b'~' - b' ')); // the name, in printable characters
            }
            voice
        })
        .collect();
    bank_of(&voices)
}

/// How many banks [`imported`] has written, so that each is written to a directory of its own.
static BANKS_WRITTEN: AtomicUsize = AtomicUsize::new(0);

/// What came of each voice of one bank, by voice number.
pub(crate) type Outcomes = Vec<(usize, Outcome)>;

/// Each file or destination an import refused, with the reason.
pub(crate) type Refused = Vec<(PathBuf, Refusal)>;

/// Imports a bank as the program does: writes its bytes to a `.syx` file in a scratch directory of
/// its own and imports that file through [`importing::banks`] into `into`. Returns what came of
/// each voice asked for; or, where the file or the destination is refused, the refusals.
pub(crate) fn imported(
    bank: &[u8],
    into: &Path,
    only: Option<usize>,
    existing: Existing,
) -> Result<Outcomes, Refused> {
    let written = BANKS_WRITTEN.fetch_add(1, Ordering::Relaxed);
    let place = phaisor_test_support::Scratch::new(&format!("imported-bank-{written}"));
    let file = place.join("bank.syx");
    std::fs::write(&file, bank).expect("a bank can be written");
    let mut import = importing::banks(std::slice::from_ref(&file), into, only, existing)
        .map_err(|nothing| nothing.refused)?;
    assert!(
        import.passed_over.is_empty(),
        "a named file is never passed over: {:?}",
        import.passed_over
    );
    assert_eq!(import.banks.len(), 1, "one file names one bank");
    Ok(import.banks.remove(0).outcomes)
}

/// Every bank file in the DX7 bank collection, in sorted order.
pub(crate) use phaisor_test_support::dx7_banks as the_dx7_collection;

/// Which of two threads started together is held back in a race test's round, and by how many
/// microseconds: one of the two, by up to 49, varying from round to round, so that the rounds sweep
/// every order the two can land in rather than repeating the one the scheduler favours. Against a
/// faulty move, `a_move_never_removes_a_patch_saved_over_it_at_the_same_moment` found the fault in
/// 8 to 100 rounds of 1,000 without the sweep and in 322 to 357 with it (measured on 2026-11-21).
pub(crate) fn held_back(round: u64) -> (u64, u64) {
    if round % 100 < 50 {
        (round % 50, 0)
    } else {
        (0, round % 50)
    }
}

/// Busy-waits this many microseconds, since a sleep would wait far longer.
pub(crate) fn hold(micros: u64) {
    let started = std::time::Instant::now();
    while started.elapsed() < std::time::Duration::from_micros(micros) {
        std::hint::spin_loop();
    }
}

/// Every entry in a directory, by name, in sorted order, so that a file left behind is seen.
pub(crate) fn names_in(directory: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(directory)
        .expect("the directory can be read")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// A transpose of so many semitones, as a test writes one into a patch.
pub(crate) fn semitones(shift: i8) -> crate::Transpose {
    crate::Transpose::new(shift).expect("a test's transpose is within the range")
}

/// Asserts that a value is exactly 0, as silence and no feedback are, not merely near it.
pub(crate) fn exactly_zero(value: f64, what: &str) {
    assert!(value == 0.0, "{what}, and is {value}");
}

/// The patch a file holding this text reads as, as [`crate::load`] reads one, without writing it.
pub(crate) fn patch_from_text(text: &str, file: &str) -> Result<crate::Patch, crate::Error> {
    loaded_from_text(text, file).map(|loaded| loaded.patch)
}

/// What a file holding this text reads as, as [`crate::load_whole`] reads one, without writing it.
pub(crate) fn loaded_from_text(text: &str, file: &str) -> Result<crate::Loaded, crate::Error> {
    crate::saving::loaded_from(text, Path::new(file))
}

/// Writes a file holding the given bytes, making the directories above it as needed.
pub(crate) fn write_making_folders(file: &Path, bytes: impl AsRef<[u8]>) {
    if let Some(above) = file.parent() {
        std::fs::create_dir_all(above).expect("the directories above a test file can be made");
    }
    std::fs::write(file, bytes).expect("a test file can be written");
}
