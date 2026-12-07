//! The three tests `CMP.ENGINE.RENDER`'s specification names that measure which frequencies are
//! present in the output, which needs this crate's spectrum measurement.
//!
//! They belong to the renderer and live here, in the measuring crate's cross-component test
//! directory, because both sides are available here at once. Tests that span components go in a
//! crate's `tests` directory for this case.
//!
//! Written against `docs/specifications/CMP.ENGINE.RENDER.md` and
//! `docs/stories/ST.TONE.01-bright-does-not-mean-dirty.md`.
//!
//! What these tests cover, and what they do not, so that a passing result is not read as more than
//! it is: they measure two test notes at a smaller FFT size; the full table measures four at four
//! times the FFT size, and is produced by the `aliasing-table` command rather than on every change.
//! The full set takes about a minute in an unoptimised build, which is too slow for a command run
//! on every change, and a command that stops being run verifies nothing. The two notes here are
//! the extremes of the full set, the lowest and the highest, because that is where aliasing is
//! worst and where faults have been found. Anything the full table would catch in the middle of
//! the range, these would miss.

use phaisor_engine::render::Quality;
use phaisor_tooling::aliasing::{
    AMOUNTS, GUARD, QUICK_PLACES, QUICK_WINDOW, RATE, pitch_of_window, sound_at_window,
};
use phaisor_tooling::convert::count_to_f64;
use phaisor_tooling::level::{energy, power_db};
use phaisor_tooling::spectrum::{Block, Taper, spectrum, unrelated};

// ---------------------------------------------------------------- tolerances
//
// Every entry carries the date of the measurement it came from.

/// How much worse a higher oversampling setting may measure than the setting below it, in dB.
///
/// Zero would be the letter of the story. A small allowance is kept because these are
/// measurements of a physical quantity rather than exact arithmetic, and a rule that fires on
/// the last decimal place reports noise rather than faults. Measured on 2026-08-09: worst case
/// across every oversampling pair in the fixed set 0.0 dB, no higher setting measuring worse than
/// the one below it.
const RAMP_ALLOWANCE_DECIBELS: f64 = 0.5;

/// How far below the note unrelated energy must be before it stops mattering, in dB.
///
/// Set by ear on 2026-08-13: the audibility threshold lay between -23.2 dB (audible) and -25.0 dB
/// (inaudible), consistently at two pitches; the bar sits one step of margin below the inaudible
/// reading.
const CLEANLINESS_BAR_DECIBELS: f64 = -30.0;

/// The quick-set cases inside the instrument's stated clean range: the (bin index, modulation
/// index) pairs whose unrelated energy was at or below the bar at the highest oversampling setting
/// when the baseline in `aliasing_regression.rs` was measured on 2026-08-13 (-85.3, -38.7 and
/// -36.2 dB respectively). Story `ST.TONE.01` criterion 3 promises cleanliness inside the stated
/// range and honesty outside it; this list is the membership, written in rather than derived at
/// run time, so that a case falling out of the range fails a test instead of silently shrinking
/// the range. Extending it when the engine improves is ordinary work; removing a case weakens a
/// test, as loosening any bound does.
const CLEAN_RANGE: [(usize, f64); 3] = [(33, 0.0), (33, 1.0), (257, 0.0)];

/// How far the decimation filter must attenuate what the output sample rate cannot carry, in dB.
///
/// Measured by feeding the decimation filter a sine above the output Nyquist frequency and
/// measuring how much survives. Measured on 2026-08-09: worst case -109.5 dB at an oversampling
/// factor of 2, improving only slightly to -110.5 dB at 16. The bound is set close to the worst
/// measured case, because the figure barely moves with the setting and a loose bound here would
/// hide a real change.
const REMOVAL_BOUND_DECIBELS: f64 = -100.0;

// ---------------------------------------------------------------- the tests

/// Every oversampling setting is at least as clean as the one below it.
///
/// Criterion 5 of story `ST.TONE.01`. The setting without oversampling is outside the
/// progression, because criterion 4 of the same story makes it a choice of character rather than
/// the bottom of a quality scale.
#[test]
fn a_cleaner_setting_is_never_worse() {
    let oversampling: Vec<Quality> = Quality::ALL
        .iter()
        .copied()
        .filter(|q| q.factor() > 1)
        .collect();

    let mut worst_backwards_step: f64 = 0.0;
    for &place in &QUICK_PLACES {
        for &amount in &AMOUNTS {
            let mut previous: Option<(Quality, f64)> = None;
            for &quality in &oversampling {
                let decibels = measure(quality, place, amount);
                if let Some((before, earlier)) = previous {
                    let step = decibels - earlier;
                    worst_backwards_step = worst_backwards_step.max(step);
                    assert!(
                        step <= RAMP_ALLOWANCE_DECIBELS,
                        "at {:.2} cycles per second with modulation {amount}, oversampling by \
                         {} measured {decibels:.1} decibels against {earlier:.1} at {} — a \
                         cleaner setting is worse than a rougher one",
                        pitch_of_window(place, QUICK_WINDOW),
                        quality.factor(),
                        before.factor()
                    );
                }
                previous = Some((quality, decibels));
            }
        }
    }
    println!("worst backwards step among the oversampling settings: {worst_backwards_step:.3} dB");
}

/// Unrelated energy stays below the bar inside the clean range, and every measurement in the quick
/// set is a real number.
///
/// Criteria 1, 2 and 3 of story `ST.TONE.01`. The bar, [`CLEANLINESS_BAR_DECIBELS`], was set by
/// ear.
///
/// What is enforced, and what is deliberately not: the engine exceeds the bar at high modulation
/// index and high pitch. That is the known limit `ST.TONE.01` records, with three ways to improve
/// it, and asserting the bar there would fail and show nothing. What is assertable is criterion
/// 3's form: inside the stated clean range the bar holds at the highest oversampling setting, and
/// the range never silently shrinks. [`CLEAN_RANGE`] is that range over the quick set. The full
/// table remains the measurement to run before a release, and the baseline test in
/// `aliasing_regression.rs` guards every other case against worsening.
#[test]
fn folding_stays_below_the_bar_inside_the_clean_range() {
    println!("pitch (c/s)  modulation  setting   unrelated energy (dB)");
    for &place in &QUICK_PLACES {
        for &amount in &AMOUNTS {
            for quality in Quality::ALL {
                let decibels = measure(quality, place, amount);
                assert!(
                    decibels.is_finite(),
                    "the measurement produced no real number at {:.2} cycles per second, \
                     modulation {amount}, setting {}",
                    pitch_of_window(place, QUICK_WINDOW),
                    quality.name()
                );
                println!(
                    "{:>11.2}  {amount:>10.1}  {:>8}  {decibels:>8.1}",
                    pitch_of_window(place, QUICK_WINDOW),
                    quality.name()
                );
            }
        }
    }

    let cleanest = Quality::ALL
        .iter()
        .copied()
        .max_by_key(|quality| quality.factor())
        .expect("the settings are not empty");
    for &(place, amount) in &CLEAN_RANGE {
        let decibels = measure(cleanest, place, amount);
        println!(
            "clean range: {:.2} cycles per second, modulation {amount}: {decibels:.1} dB at \
             the cleanest setting, bar {CLEANLINESS_BAR_DECIBELS} dB",
            pitch_of_window(place, QUICK_WINDOW)
        );
        assert!(
            decibels <= CLEANLINESS_BAR_DECIBELS,
            "at {:.2} cycles per second with modulation {amount} — inside the stated clean \
             range — unrelated energy measured {decibels:.1} dB at the cleanest setting, \
             above the {CLEANLINESS_BAR_DECIBELS} dB bar set by ear on 2026-08-13. The clean \
             range has shrunk, which story ST.TONE.01 criterion 3 \
             forbids happening silently",
            pitch_of_window(place, QUICK_WINDOW)
        );
    }
}

/// The decimation filter removes what the output sample rate cannot carry.
///
/// A sine above the output Nyquist frequency is fed through the decimation filter
/// (`Renderer::reduce`). What survives is what would alias back down as a tone nobody played. This
/// measures the filter on its own, with a signal made for the purpose, rather than inferring it
/// from rendered output.
#[test]
fn the_reducer_removes_what_the_rate_cannot_carry() {
    use phaisor_engine::render::Renderer;

    let samples = 4096_usize;
    let mut worst = f64::NEG_INFINITY;

    for quality in Quality::ALL {
        let factor = quality.factor();
        if factor == 1 {
            continue; // no oversampling, no decimation filter: criterion 4 places it outside this
        }
        let renderer = Renderer::new(quality, samples);
        let oversampled = renderer.values_per_block(samples);

        // A sine above the output Nyquist frequency, in the oversampled stream. In cycles per
        // output sample, Nyquist is 0.5, so 0.7 is comfortably above it and below the oversampled
        // stream's own Nyquist frequency.
        let cycles_per_output_sample = 0.7;
        let values: Vec<f64> = (0..oversampled)
            .map(|i| {
                let position = count_to_f64(i) / count_to_f64(factor);
                (std::f64::consts::TAU * cycles_per_output_sample * position).sin()
            })
            .collect();

        let mut out = vec![0.0_f64; samples];
        renderer.reduce(&values, &mut out);

        // Away from the ends, where the filter's kernel runs past the values supplied.
        let margin = 128;
        let kept = &out[margin..samples - margin];
        let survived = energy(kept) / count_to_f64(kept.len());
        // The sine has a mean square of 1/2.
        let decibels = power_db(survived / 0.5);
        println!("factor {factor:>2}: what survived: {decibels:>7.1} dB");
        worst = worst.max(decibels);

        assert!(
            decibels <= REMOVAL_BOUND_DECIBELS,
            "at factor {factor} the reducer left {decibels:.1} decibels of a tone the output \
             rate cannot carry"
        );
    }
    println!("worst removal: {worst:.1} dB");
}

// ---------------------------------------------------------------- helpers

/// Renders one of the fixed test cases and returns its unrelated energy, in dB relative to the
/// note.
fn measure(quality: Quality, place: usize, amount: f64) -> f64 {
    let samples = sound_at_window(quality, place, amount, QUICK_WINDOW);
    let block = Block::new(&samples).expect("the window is a power of two");
    let measured = spectrum(block, RATE, Taper::Rectangular);
    let note = measured
        .note_at(pitch_of_window(place, QUICK_WINDOW))
        .expect("every test pitch lands exactly on a measured frequency by construction");
    unrelated(&measured, note, GUARD).decibels()
}
