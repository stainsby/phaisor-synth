//! The tests the specification names for `CAP.TOOLING.ANALYSIS.ALIASING`.
//!
//! The specification is `docs/specifications/CMP.TOOLING.ANALYSIS.md`.

use super::{
    AMOUNTS, FOLDS_CHECKED, GUARD, PLACES, QUICK_PLACES, QUICK_WINDOW, RATE, Row, WINDOW, pitch_of,
    pitch_of_window, sound_at, table_as_text,
};
use crate::spectrum::{Block, Taper, spectrum, unrelated};
use phaisor_engine::render::Quality;

/// Every test frequency falls exactly on an FFT bin, at an odd bin index.
///
/// Exact bin alignment removes the need for a window function and the leakage it brings: choosing
/// the test frequencies to suit the measurement costs nothing, and correcting for badly chosen
/// ones does not. An even bin index would let aliased energy land on the note's own harmonics,
/// where the measurement would not count it; see the note on `PLACES`.
#[test]
fn every_test_pitch_lands_exactly() {
    let silence = vec![0.0; WINDOW];
    let measured = spectrum(
        Block::new(&silence).expect("the window is a power of two"),
        RATE,
        Taper::Rectangular,
    );
    for &place in &PLACES {
        let note = measured.note_at(pitch_of(place));
        assert!(
            note.is_some(),
            "the test pitch at place {place} does not land on a measured frequency"
        );
        assert_eq!(note.expect("just checked").place(), place);
        assert!(
            place % 2 == 1,
            "place {place} is even, so it shares a factor with the window length and folded \
             energy would land back on the note's own multiples, where this measurement would \
             not count it"
        );
    }
}

/// No test frequency lets aliased energy land on or beside one of the note's harmonics.
///
/// An odd bin index is not enough. At bin 129 of 16,384 (377.93 Hz), 16,384 is one more than
/// 127 × 129, so every harmonic aliased once around the sample rate lands one bin from another
/// harmonic, inside the guard, is counted as part of the note, and the output is reported cleaner
/// than it is.
///
/// This walks the harmonics themselves rather than relying on a formula: each harmonic up to
/// [`super::FOLDS_CHECKED`] times the sample rate is aliased back into the band from 0 to Nyquist,
/// and the bin it lands on must be further than [`GUARD`] from every harmonic of the note.
/// Harmonics below Nyquist do not alias and are skipped. It checks the full table's set and the
/// quick set, each at its own FFT size.
#[test]
fn no_test_pitch_lets_folding_land_on_a_harmonic() {
    for (places, window) in [(&PLACES[..], WINDOW), (&QUICK_PLACES[..], QUICK_WINDOW)] {
        for &place in places {
            let mut harmonic = 1;
            while harmonic * place < FOLDS_CHECKED * window {
                let at = harmonic * place;
                let within = at % window;
                let landed = if within > window / 2 {
                    window - within
                } else {
                    within
                };
                if at > window / 2 {
                    let off = landed % place;
                    let distance = off.min(place - off);
                    assert!(
                        distance > GUARD,
                        "at place {place} of {window} ({:.2} cycles per second), multiple \
                         {harmonic} folds to place {landed}, {distance} from one of the note's \
                         own multiples, inside the guard of {GUARD}, so this measurement would \
                         count folding as the note",
                        pitch_of_window(place, window)
                    );
                }
                harmonic += 1;
            }
        }
    }
}

/// The worst case for aliasing is in the set: the highest test frequency with the largest
/// modulation index.
///
/// That is where aliasing reaches furthest, and a table without it would understate the worst
/// case. It is criterion 3 of story `ST.TONE.01`.
#[test]
fn the_hardest_case_is_in_the_set() {
    let highest = PLACES.iter().copied().max().expect("the set is not empty");
    let loudest = AMOUNTS.iter().copied().fold(f64::MIN, f64::max);
    assert!(highest >= 1000, "the highest test pitch is not high");
    assert!(loudest >= 4.0, "the largest modulation amount is not large");
    // `table()` measures every oversampling setting at every combination of bin index and
    // modulation index, so the worst case is present by construction. These assertions check the
    // sets and the number of settings, not `table()` itself.
    assert!(PLACES.contains(&highest));
    assert!(AMOUNTS.iter().any(|&a| (a - loudest).abs() < f64::EPSILON));
    assert_eq!(Quality::ALL.len(), 5);
}

/// The measurement works end to end on rendered output, and a second render is identical.
///
/// This measures one case rather than the whole table. The whole table is expensive at the higher
/// oversampling settings and belongs in the `aliasing-table` program, run by hand, not in the tests
/// run on every change.
#[test]
fn one_measurement_works_end_to_end_and_repeats() {
    let place = PLACES[0];
    let samples = sound_at(Quality::Raw, place, 4.0);
    let measured = spectrum(
        Block::new(&samples).expect("the window is a power of two"),
        RATE,
        Taper::Rectangular,
    );
    let note = measured
        .note_at(pitch_of(place))
        .expect("every test pitch lands exactly");
    let split = unrelated(&measured, note, GUARD);

    let again = sound_at(Quality::Raw, place, 4.0);
    assert_eq!(
        samples, again,
        "the same sound rendered twice must be identical"
    );

    println!(
        "no oversampling, pitch {:.2}, amount 4.0: {:.1} decibels unrelated",
        pitch_of(place),
        split.decibels()
    );
    assert!(
        split.decibels().is_finite(),
        "the roughest setting must produce a real measurement, not silence"
    );
    assert!(
        split.unrelated > 0.0,
        "at no oversampling a rich modulated tone must fold; measuring none at all would mean \
         the measurement is not working rather than that the sound is perfect"
    );
}

/// The table renders in a fixed layout, so two runs compare line by line.
#[test]
fn the_table_renders_in_a_fixed_layout() {
    let rows = vec![Row {
        quality: Quality::Balanced,
        pitch: 96.68,
        amount: 1.0,
        decibels: -78.25,
        loudest_decibels: -92.5,
        guard: GUARD,
    }];
    let text = table_as_text(&rows);
    assert!(
        text.contains("| 96.68 | 1.0 | balanced | 4 | -78.2 | -92.5 |"),
        "{text}"
    );
}
