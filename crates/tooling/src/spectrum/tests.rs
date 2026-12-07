//! The eight tests `docs/specifications/CMP.TOOLING.ANALYSIS.md` names for
//! `CAP.TOOLING.ANALYSIS.SPECTRUM` and `CAP.TOOLING.ANALYSIS.UNRELATED`, two that check input is
//! refused, and one that the strongest unrelated frequency is named, which
//! `CAP.TOOLING.ANALYSIS.REPRODUCE` reports.
//!
//! Every input is fixed; there are no random numbers, so a failure reproduces exactly.

use super::{Block, Taper, spectrum, unrelated};
use crate::convert::{count_to_f64 as at, to_count};
use crate::level::energy;

// ---------------------------------------------------------------- tolerances
//
// The one table of numbers for this component. Every entry carries the date of the measurement it
// came from. No number here appears in the specification: the specification states the guarantee
// and names the test, and the test owns the number.

/// How far the total energy across all bins may be from the mean square of the samples, as a
/// fraction of that mean square.
///
/// Measured on 2026-08-09: worst case 2.417e-15, over four signals at a block of 4096 samples. This
/// is a few rounding steps, as it should be: Parseval's identity is exact in real arithmetic.
const CONSERVATION_RELATIVE_BOUND: f64 = 1e-12;

/// How much of a sine's energy may land outside its own bin, as a fraction of the whole.
///
/// Measured on 2026-08-09: worst case exactly zero. Every other bin came back as exactly zero,
/// because the sine is placed exactly on a bin. That is why the test frequencies are chosen
/// as they are: a sine between two bins would leak across the whole spectrum and no bound like
/// this would be possible. The bound is not tightened to zero, because that would assert a
/// property of these inputs rather than the guarantee.
const LEAKAGE_RELATIVE_BOUND: f64 = 1e-20;

/// How much unrelated energy a clean note may report, relative to the note, in dB.
///
/// Measured on 2026-08-09: worst case -283.5 dB for a signal containing only the note's harmonics,
/// and -285.1 dB for one with a DC offset as well. Anything below about -100 dB is far
/// below audibility, so the bound is set there rather than at the measurement, leaving room for a
/// test signal built differently.
const CLEAN_NOTE_DECIBELS_BOUND: f64 = -100.0;

/// How far a planted sine's measured energy may be from the energy it was given, relative to it.
///
/// Measured on 2026-08-09: worst case 6.776e-16.
const PLANTED_TONE_RELATIVE_BOUND: f64 = 1e-12;

/// By how many times a sine between two bins must leak less with a Hann window than without one.
///
/// Measured on 2026-09-10: worst case 7.3 times, over three sines at bins 97.4, 33.5 and 512.25.
/// The bound is 5 rather than the measurement, so that it asserts the window does real work without
/// asserting a property of these three sines.
///
/// The figure understates the window's effect because of how it is measured: energy counts as
/// leaked when it is outside the three bins nearest the sine, and a Hann window deliberately
/// spreads a sine over three bins. What the window removes is the far tail, which a comparison of
/// two engines would otherwise pick up as a difference between them.
const FADE_LEAKAGE_GAIN: f64 = 5.0;

// ---------------------------------------------------------------- helpers

const COUNT: usize = 4096;
const RATE: f64 = 48_000.0;

/// A sine whose frequency falls between two bins, which is the ordinary case for any real signal
/// and the case a window function exists for.
fn tone_between_places(place: f64, size: f64) -> Vec<f64> {
    (0..COUNT)
        .map(|n| size * (std::f64::consts::TAU * place * at(n) / at(COUNT)).sin())
        .collect()
}

/// A sine exactly at the given bin, so it lands in that bin and nowhere else.
fn tone_at_place(place: usize, size: f64) -> Vec<f64> {
    (0..COUNT)
        .map(|n| size * (std::f64::consts::TAU * at(place) * at(n) / at(COUNT)).sin())
        .collect()
}

fn mean_square(samples: &[f64]) -> f64 {
    energy(samples) / at(samples.len())
}

fn block(samples: &[f64]) -> Block<'_> {
    Block::new(samples).expect("every block in these tests is a power of two of real numbers")
}

// ---------------------------------------------------------------- the tests

/// The total energy across all bins equals the mean square of the samples.
///
/// This catches a scaling mistake, the commonest fault in this kind of arithmetic, which is
/// invisible without it.
#[test]
fn the_spectrum_conserves_energy() {
    let mixed: Vec<f64> = (0..COUNT)
        .map(|n| {
            0.7 * (std::f64::consts::TAU * 33.0 * at(n) / at(COUNT)).sin()
                + 0.2 * (std::f64::consts::TAU * 129.0 * at(n) / at(COUNT)).cos()
                + 0.05
        })
        .collect();
    let signals = [
        tone_at_place(33, 1.0),
        tone_at_place(1, 0.25),
        tone_at_place(COUNT / 2, 0.5),
        mixed,
    ];

    let mut worst: f64 = 0.0;
    for samples in &signals {
        let expected = mean_square(samples);
        let got = spectrum(block(samples), RATE, Taper::Rectangular).total();
        let relative = (got - expected).abs() / expected;
        worst = worst.max(relative);
        assert!(
            relative <= CONSERVATION_RELATIVE_BOUND,
            "spectrum total {got} against mean square {expected}: relative error {relative:e}"
        );
    }
    println!("worst conservation error: {worst:e}");
}

/// With a Hann window, the identity holds exactly against the windowed samples.
///
/// This is the conservation test corrected for the window rather than relaxed. Windowing changes
/// what the energies sum to, and the new sum is just as exact: the mean square of the windowed
/// samples. A bound loosened to let the window through would stop catching the scaling mistake the
/// test exists for.
#[test]
fn a_faded_spectrum_conserves_the_faded_energy() {
    let mixed: Vec<f64> = (0..COUNT)
        .map(|n| {
            0.7 * (std::f64::consts::TAU * 33.0 * at(n) / at(COUNT)).sin()
                + 0.2 * (std::f64::consts::TAU * 129.5 * at(n) / at(COUNT)).cos()
                + 0.05
        })
        .collect();
    let signals = [
        tone_at_place(33, 1.0),
        tone_between_places(97.4, 0.8),
        mixed,
    ];

    let mut worst: f64 = 0.0;
    for samples in &signals {
        let faded: Vec<f64> = samples
            .iter()
            .enumerate()
            .map(|(place, &s)| s * Taper::Hann.shape(place, samples.len()))
            .collect();
        let expected = mean_square(&faded);
        let got = spectrum(block(samples), RATE, Taper::Hann).total();
        let relative = (got - expected).abs() / expected;
        worst = worst.max(relative);
        assert!(
            relative <= CONSERVATION_RELATIVE_BOUND,
            "faded spectrum total {got} against faded mean square {expected}: \
             relative error {relative:e}"
        );
    }
    println!("worst faded conservation error: {worst:e}");
}

/// A sine between two bins leaks at least [`FADE_LEAKAGE_GAIN`] times less with a Hann window than
/// without.
///
/// This shows the window is worth having, not merely harmless. Without it a sine at a fractional
/// bin leaks across the whole spectrum, which a comparison of two engines would measure as a
/// difference between them.
#[test]
fn a_fade_stops_a_tone_between_places_smearing() {
    let mut worst_gain: f64 = f64::INFINITY;
    for place in [97.4_f64, 33.5, 512.25] {
        let samples = tone_between_places(place, 0.8);
        let nearest = to_count(place.round());

        // The fraction of the energy outside the three bins nearest the sine.
        let elsewhere = |taper: Taper| {
            let measured = spectrum(block(&samples), RATE, taper);
            let total = measured.total();
            let near: f64 = (nearest.saturating_sub(1)..=nearest + 1)
                .filter_map(|p| measured.energies().get(p))
                .sum();
            (total - near) / total
        };

        let bare = elsewhere(Taper::Rectangular);
        let faded = elsewhere(Taper::Hann);
        let gain = bare / faded;
        worst_gain = worst_gain.min(gain);
        assert!(
            gain >= FADE_LEAKAGE_GAIN,
            "a tone at place {place} leaked {bare:e} bare and {faded:e} faded — \
             only {gain:.1} times better, and the fade must do more than that"
        );
    }
    println!("worst leakage improvement from the fade: {worst_gain:.1} times");
}

/// A sine at a bin frequency puts all its energy in that bin.
///
/// This is what makes separating the note from everything else exact rather than approximate, and
/// why the test frequencies are chosen to land exactly on bins.
#[test]
fn a_pure_tone_lands_in_one_place() {
    let mut worst: f64 = 0.0;
    for place in [1_usize, 33, 129, 1024] {
        let samples = tone_at_place(place, 0.8);
        let measured = spectrum(block(&samples), RATE, Taper::Rectangular);
        let total = measured.total();
        let elsewhere = total - measured.energies()[place];
        let relative = elsewhere.abs() / total;
        worst = worst.max(relative);
        assert!(
            relative <= LEAKAGE_RELATIVE_BOUND,
            "a tone at place {place} put {relative:e} of its energy elsewhere"
        );
    }
    println!("worst leakage: {worst:e}");
}

/// The same samples give the same spectrum, bit for bit.
#[test]
fn the_same_samples_give_the_same_spectrum() {
    let samples = tone_at_place(97, 0.6);
    let first = spectrum(block(&samples), RATE, Taper::Rectangular);
    let second = spectrum(block(&samples), RATE, Taper::Rectangular);
    for (index, energy) in first.energies().iter().enumerate() {
        assert_eq!(
            energy.to_bits(),
            second.energies()[index].to_bits(),
            "energy at place {index} differed between two identical measurements"
        );
    }
}

/// A clean note measures as clean, with unrelated energy at or below
/// [`CLEAN_NOTE_DECIBELS_BOUND`].
///
/// Without this the measurement could report anything and nobody would know.
#[test]
fn a_clean_note_measures_as_clean() {
    let place = 33_usize;
    // The note's harmonics and nothing else, the nth at amplitude 1/n², falling as a real
    // waveform's do.
    let samples: Vec<f64> = (0..COUNT)
        .map(|n| {
            (1..=8)
                .map(|harmonic| {
                    let size = 1.0 / at(harmonic * harmonic);
                    size * (std::f64::consts::TAU * at(place * harmonic) * at(n) / at(COUNT)).sin()
                })
                .sum()
        })
        .collect();

    let measured = spectrum(block(&samples), RATE, Taper::Rectangular);
    let note = measured
        .note_at(at(place) * measured.spacing())
        .expect("a place multiplied by the spacing is a pitch that lands exactly on that place");
    let split = unrelated(&measured, note, 1);
    println!("clean note reports {} decibels", split.decibels());
    assert!(
        split.decibels() <= CLEAN_NOTE_DECIBELS_BOUND,
        "a signal made only of the note's own multiples reported {} decibels of unrelated \
         energy",
        split.decibels()
    );
}

/// A sine planted between the harmonics is found, and its measured energy matches the energy it
/// was given.
///
/// This shows the measurement detects what it exists to detect, rather than merely producing a
/// plausible number.
#[test]
fn a_planted_tone_is_found_and_measured() {
    let place = 33_usize;
    let intruder = 50_usize; // not a harmonic of bin 33, and more than one bin from any
    let intruder_size = 0.01;

    let samples: Vec<f64> = (0..COUNT)
        .map(|n| {
            let note = (std::f64::consts::TAU * at(place) * at(n) / at(COUNT)).sin();
            let planted =
                intruder_size * (std::f64::consts::TAU * at(intruder) * at(n) / at(COUNT)).sin();
            note + planted
        })
        .collect();

    let measured = spectrum(block(&samples), RATE, Taper::Rectangular);
    let note = measured
        .note_at(at(place) * measured.spacing())
        .expect("the pitch lands exactly on its place");
    let split = unrelated(&measured, note, 1);

    // A sine of amplitude A has mean square A²/2.
    let expected = intruder_size * intruder_size / 2.0;
    let relative = (split.unrelated - expected).abs() / expected;
    println!(
        "planted tone: expected {expected:e}, found {:e}, relative error {relative:e}, \
         {} decibels",
        split.unrelated,
        split.decibels()
    );
    assert!(
        relative <= PLANTED_TONE_RELATIVE_BOUND,
        "a planted tone of energy {expected:e} was measured as {:e}",
        split.unrelated
    );
}

/// The strongest unrelated frequency is named, not only measured: of two sines planted between the
/// harmonics, the louder one's frequency is given, and silence names none.
///
/// What a listener hears as a whistle is one strong component, and where it lies tells aliasing
/// from a fault in the waveform; a level without its frequency answers neither.
#[test]
fn the_loudest_unrelated_frequency_is_named() {
    let place = 33_usize;
    let louder = 71_usize; // neither within one bin of a harmonic of bin 33
    let quieter = 50_usize;

    let samples: Vec<f64> = (0..COUNT)
        .map(|n| {
            let at_place = |which: usize, size: f64| {
                size * (std::f64::consts::TAU * at(which) * at(n) / at(COUNT)).sin()
            };
            at_place(place, 1.0) + at_place(louder, 0.01) + at_place(quieter, 0.003)
        })
        .collect();
    let measured = spectrum(block(&samples), RATE, Taper::Rectangular);
    let note = measured
        .note_at(at(place) * measured.spacing())
        .expect("the pitch lands exactly on its place");
    let split = unrelated(&measured, note, 1);
    assert_eq!(
        split.loudest_unrelated_hz,
        Some(at(louder) * measured.spacing()),
        "the louder of the two planted sines is the one named"
    );

    let silence = vec![0.0; COUNT];
    let measured = spectrum(block(&silence), RATE, Taper::Rectangular);
    let split = unrelated(&measured, note, 1);
    assert_eq!(
        split.loudest_unrelated_hz, None,
        "where no bin holds anything, no frequency is named, rather than one at no level"
    );
}

/// A DC offset is never counted as unrelated energy, and is reported on its own.
///
/// A DC offset is a different fault with a different cause, and including it in the aliasing
/// figure would hide both.
#[test]
fn a_constant_offset_is_reported_on_its_own() {
    let place = 33_usize;
    let offset = 0.25;
    let samples: Vec<f64> = (0..COUNT)
        .map(|n| offset + (std::f64::consts::TAU * at(place) * at(n) / at(COUNT)).sin())
        .collect();

    let measured = spectrum(block(&samples), RATE, Taper::Rectangular);
    let note = measured
        .note_at(at(place) * measured.spacing())
        .expect("the pitch lands exactly on its place");
    let split = unrelated(&measured, note, 1);

    let expected_offset = offset * offset;
    let relative = (split.offset - expected_offset).abs() / expected_offset;
    assert!(
        relative <= PLANTED_TONE_RELATIVE_BOUND,
        "the constant offset was measured as {} against {expected_offset}",
        split.offset
    );
    assert!(
        split.decibels() <= CLEAN_NOTE_DECIBELS_BOUND,
        "a constant offset leaked into the unrelated energy: {} decibels",
        split.decibels()
    );
    println!(
        "offset reported separately as {}, unrelated still {} decibels",
        split.offset,
        split.decibels()
    );
}

/// A block that is empty, whose length is not a power of two, or that contains a non-finite value
/// cannot be measured at all.
///
/// Not one of the specification's named tests. It is here because the specification says this
/// capability does not fail, which holds only if the type refuses such input first.
#[test]
fn a_block_that_cannot_be_measured_is_refused() {
    assert!(
        Block::new(&[0.0; 1000]).is_none(),
        "1000 is not a power of two"
    );
    assert!(Block::new(&[]).is_none(), "there is nothing to measure");
    assert!(Block::new(&[0.0, f64::NAN, 0.0, 0.0]).is_none());
    assert!(Block::new(&[0.0, f64::INFINITY, 0.0, 0.0]).is_none());
    assert!(Block::new(&[0.0; 1024]).is_some());
}

/// A frequency between two bins, not positive, NaN, or above the highest bin cannot be turned into
/// a note.
///
/// This keeps the separation above free of failure cases: the bad input is refused one step
/// earlier, where the caller can do something sensible about it.
#[test]
fn a_pitch_between_two_places_is_refused() {
    let samples = tone_at_place(33, 1.0);
    let measured = spectrum(block(&samples), RATE, Taper::Rectangular);
    let spacing = measured.spacing();

    assert!(measured.note_at(33.0 * spacing).is_some());
    assert!(measured.note_at(33.5 * spacing).is_none());
    assert!(measured.note_at(0.0).is_none());
    assert!(measured.note_at(-100.0).is_none());
    assert!(measured.note_at(f64::NAN).is_none());
    assert!(
        measured.note_at(at(COUNT) * spacing).is_none(),
        "a pitch above the highest measured frequency has no place"
    );
}
