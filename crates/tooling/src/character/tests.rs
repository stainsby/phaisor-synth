//! Tests for the character measure.
//!
//! What these have to show is that the measure can fail. A measure that reports agreement for
//! everything is worse than none, because it gets quoted. So most of these build two signals a
//! listener would call different and require the figure to show it. One,
//! `two_trajectories_of_one_character_agree_here_and_disagree_by_window`, builds two signals a
//! listener would call the same and requires this measure to agree while the trajectory-based one
//! does not. That case is the reason this module exists.

use super::*;
use crate::compare::{LONG_WINDOW, across_the_note};
use crate::convert::{samples_in, to_count};

const RATE: f64 = 44_100.0;

/// A deterministic pseudo-random source, so the noise here is the same on every machine and every
/// run. A measure whose test data changed from run to run could not show whether anything had
/// changed.
struct Noise(u64);

impl Noise {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a value of 53 bits, and 2^53, are exact in an f64"
    )]
    fn next(&mut self) -> f64 {
        // A plain linear congruential generator. Its statistical quality does not matter here:
        // what is needed is a repeatable broadband signal, not good random numbers.
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 11) as f64 / (1_u64 << 53) as f64) * 2.0 - 1.0
    }
}

/// Broadband noise through a one-pole low-pass filter, which gives it a spectral shape but no
/// reproducible trajectory. Two seeds give two signals of the same character with different
/// waveforms.
fn shaped_noise(seed: u64, seconds: f64) -> Vec<f64> {
    let mut noise = Noise(seed);
    let mut held = 0.0;
    (0..samples_in(seconds, RATE))
        .map(|_| {
            held = 0.85 * held + 0.15 * noise.next();
            held * 4.0
        })
        .collect()
}

/// A tone of `count` harmonics, the nth at amplitude 1/n.
fn harmonics(count: usize, pitch: f64, seconds: f64) -> Vec<f64> {
    (0..samples_in(seconds, RATE))
        .map(|index| {
            let at = count_to_f64(index) / RATE;
            (1..=count)
                .map(|h| {
                    let strength = 1.0 / count_to_f64(h);
                    strength * (std::f64::consts::TAU * pitch * count_to_f64(h) * at).sin()
                })
                .sum::<f64>()
        })
        .collect()
}

#[test]
fn a_rendering_compared_with_itself_is_identical_on_both_figures() {
    let sound = harmonics(12, 261.6, 1.5);
    let result = character(&sound, &sound, RATE).expect("two sounding renders are compared");

    assert!(
        result.tone_db < 1e-9,
        "a sound compared with itself must have no difference in tone, got {} dB",
        result.tone_db
    );
    assert!(
        result.shape_db < 1e-9,
        "a sound compared with itself must have no difference in shape, got {} dB",
        result.shape_db
    );
    assert!(
        result.compared_bands > 5,
        "a tone at middle C must fill more than five bands, got {}",
        result.compared_bands
    );
}

#[test]
fn missing_harmonics_are_found() {
    let full = harmonics(24, 261.6, 1.5);
    let thin = harmonics(4, 261.6, 1.5);
    let result = character(&full, &thin, RATE).expect("two sounding renders are compared");

    assert!(
        result.tone_db > 10.0,
        "a sound missing two thirds of its harmonics must read far apart in tone, got {} dB",
        result.tone_db
    );
    let worst = result.worst_band.expect("some band must disagree");
    assert!(
        worst.centre_hz > 1000.0,
        "the worst band must be a high one, where the missing harmonics were; got {} Hz",
        worst.centre_hz
    );
    assert!(
        worst.difference_db < 0.0,
        "the thinner sound must have less energy there, not more"
    );
}

#[test]
fn a_sound_an_octave_brighter_is_found() {
    let low = harmonics(8, 261.6, 1.5);
    let high = harmonics(8, 523.2, 1.5);
    let result = character(&low, &high, RATE).expect("two sounding renders are compared");

    assert!(
        result.tone_db > 5.0,
        "the same tone an octave up must not read as the same character, got {} dB",
        result.tone_db
    );
}

#[test]
fn the_tone_figure_and_the_shape_figure_measure_different_faults() {
    // The same tone, one copy fading linearly to zero. The distribution of energy across
    // frequency is nearly unchanged; the amplitude envelope is completely different. Each figure
    // must see its own fault and not the other's.
    let steady = harmonics(12, 261.6, 2.0);
    let fading: Vec<f64> = steady
        .iter()
        .enumerate()
        .map(|(index, sample)| {
            let along = count_to_f64(index) / count_to_f64(steady.len());
            sample * (1.0 - along)
        })
        .collect();

    let result = character(&steady, &fading, RATE).expect("two sounding renders are compared");

    assert!(
        result.tone_db < 2.0,
        "fading a sound must barely change its tone figure, got {} dB",
        result.tone_db
    );
    assert!(
        result.shape_db > 6.0,
        "fading a sound must move its shape figure a long way, got {} dB",
        result.shape_db
    );
}

#[test]
fn two_trajectories_of_one_character_agree_here_and_disagree_by_window() {
    // This is the case the measure exists for. Two broadband signals built the same way from
    // different seeds: a listener would call them the same kind of sound, and no two of their
    // samples are alike. The reference renderer's feedback at its highest settings is exactly
    // this, since two of its own builds differ, so a measure that calls these two different is the
    // wrong one for judging it.
    let one = shaped_noise(1, 2.0);
    let other = shaped_noise(999_983, 2.0);

    let result = character(&one, &other, RATE).expect("two sounding renders are compared");
    let by_window = across_the_note(&one, &other, RATE, LONG_WINDOW)
        .expect("a power-of-two window gives a comparison");

    assert!(
        result.tone_db < 3.0,
        "two paths through the same character must agree on tone, got {} dB",
        result.tone_db
    );
    assert!(
        by_window.overall_db > result.tone_db * 2.0,
        "the window-by-window measure must call these two far more different than the character \
         measure does — that difference is the whole reason this measure exists. Got {} dB by \
         window against {} dB by character",
        by_window.overall_db,
        result.tone_db
    );
}

#[test]
fn every_band_meets_the_next_and_the_audible_range_is_covered() {
    let all = bands();
    assert!(!all.is_empty(), "there must be bands");

    let first_low = all[0].low_hz;
    let last_high = all[all.len() - 1].high_hz;
    assert!(
        first_low <= HEARD_FROM_HZ * 1.05,
        "the lowest band must reach down to about {HEARD_FROM_HZ} Hz, got {first_low}"
    );
    assert!(
        last_high >= HEARD_TO_HZ * 0.95,
        "the highest band must reach up to about {HEARD_TO_HZ} Hz, got {last_high}"
    );

    for pair in all.windows(2) {
        let high = pair[0].high_hz;
        let low = pair[1].low_hz;
        assert!(
            (high - low).abs() < high * 1e-9,
            "band edges must meet exactly, or energy falls between two bands: {high} then {low}"
        );
    }
}

#[test]
fn a_note_shorter_than_one_window_is_still_measured() {
    // Short notes are common, and a measure that reported nothing for them would silently exclude
    // the fast, percussive patches most likely to be wrong.
    let short = harmonics(8, 440.0, 0.05);
    let result = character(&short, &short, RATE).expect("two sounding renders are compared");

    assert!(
        result.compared_bands > 0,
        "a note of 50 milliseconds must still be compared"
    );
    assert!(result.tone_db < 1e-9, "and compared with itself must agree");
}

/// The reference alone decides which bands are compared, so two of this instrument's renders can be
/// ranked.
///
/// If the floor were set by the louder of the two renders, a render with a strong band could raise
/// it and push the reference's weaker bands out of the comparison. Two renders would then be scored
/// over different sets of bands, which defeats the ranking this measure is used for.
#[test]
fn the_reference_alone_decides_which_bands_are_compared() {
    let reference = harmonics(8, 220.0, 1.0);
    let faithful = harmonics(8, 220.0, 1.0);
    // A render with strong extra energy at 9 kHz: enough to be the strongest band of the two if it
    // were allowed to set the scale.
    let mut loud_up_high = harmonics(8, 220.0, 1.0);
    let extra = harmonics(1, 9000.0, 1.0);
    for (sample, added) in loud_up_high.iter_mut().zip(extra.iter()) {
        *sample += 40.0 * added;
    }

    let plain = character(&reference, &faithful, RATE).expect("two sounding renders are compared");
    let loud =
        character(&reference, &loud_up_high, RATE).expect("two sounding renders are compared");

    // No band the reference has may be dropped because of what this instrument's render does.
    // Bands may be added, by the rule that compares a band either render fills, but a band compared
    // in the faithful case stays compared, and the reference's own level in it does not change.
    for (a, b) in plain.bands.iter().zip(loud.bands.iter()) {
        if a.measured {
            assert!(
                b.measured,
                "band at {:.0} Hz stopped being compared because the other rendering changed",
                a.centre_hz
            );
        }
        assert!(
            (a.reference_db - b.reference_db).abs() < 1e-9,
            "the reference's own level at {:.0} Hz moved when the other rendering changed",
            a.centre_hz
        );
    }
    assert!(
        loud.compared_bands >= plain.compared_bands,
        "adding energy where the reference has none must add bands, never remove them"
    );
    // The 9 kHz band is compared, at the weight of the reference's floor there. It moves the tone
    // figure through the share of the whole it takes from the reference's own bands, which here is
    // most of it, and the every-band figure in full.
    let added = loud
        .bands
        .iter()
        .find(|band| band.low_hz <= 9000.0 && 9000.0 < band.high_hz)
        .expect("9 kHz is in the audible range");
    assert!(
        added.measured && added.difference_db > 60.0,
        "the band this render fills and the reference does not is compared, {added:?}"
    );
    assert!(
        loud.tone_db > plain.tone_db,
        "energy the reference has not got takes its share from the bands the reference has, so \
         the tone figure rises; it read {} against {}",
        loud.tone_db,
        plain.tone_db
    );
    assert!(
        loud.every_band_db > loud.tone_db,
        "the every-band figure counts the added band in full and the tone figure at the floor's \
         weight; they read {} and {}",
        loud.every_band_db,
        loud.tone_db
    );
    println!(
        "{} bands compared faithfully, {} with the extra energy; tone {:.1} dB against {:.1} dB, \
         every band {:.1} dB against {:.1} dB",
        plain.compared_bands,
        loud.compared_bands,
        plain.tone_db,
        loud.tone_db,
        plain.every_band_db,
        loud.every_band_db
    );
}

/// Energy this instrument adds where the reference has little moves the tone figure only through
/// the share of the whole it takes from the bands the two have in common, while the same energy
/// missing from this instrument's render moves it by the reference's level there.
///
/// The reference is a 440 Hz sine; the other render adds a 3 kHz partial 10 dB below it. Its own
/// band carries the floor's weight, a millionth of the fundamental's, so what moves the tone figure
/// is the fundamental's band reading 10 log10(1.1), 0.41 dB, quieter as a share of the whole. The
/// renders swapped, the missing partial carries its own weight and reads tens of decibels. The
/// every-band figure counts the added band in full either way. This is the asymmetry `tone_db`
/// states, held so that its statement cannot drift from the measure.
#[test]
fn energy_added_where_the_reference_has_none_moves_the_tone_figure_only_by_its_share() {
    let sine = tone_at(440.0, 0.5);
    let with_partial = mix(&sine, &tone_at(3000.0, 0.5 * amplitude_ratio(-10.0)));

    let added = character(&sine, &with_partial, RATE).expect("two sounding renders are compared");
    let missing = character(&with_partial, &sine, RATE).expect("two sounding renders are compared");
    println!(
        "a 3 kHz partial 10 dB down, added: tone {:.3} dB, every band {:.1} dB; missing: tone \
         {:.1} dB, every band {:.1} dB",
        added.tone_db, added.every_band_db, missing.tone_db, missing.every_band_db
    );

    let share = power_db(1.1);
    // Within 0.05 dB of the share. Measured on 2026-12-05: 0.417 dB against the share's 0.414 dB.
    // The 0.003 dB between them is, reasoned rather than measured, the added band's own difference
    // of some 50 dB counted at the floor's weight, a millionth of the fundamental's: 2,500 dB²
    // over a million in the weighted mean square, beside the fundamental's 0.17 dB². Counted in
    // full, the partial reads tens of decibels, as the every-band figure does here, so 0.05 dB
    // tells "by its share" from "in full" by a wide margin while leaving that contribution room.
    assert!(
        (added.tone_db - share).abs() < 0.05,
        "the added partial moves the tone figure by its share of the whole, {share:.3} dB; it \
         read {:.3} dB",
        added.tone_db
    );
    assert!(
        missing.tone_db > 25.0,
        "the same partial missing counts by the reference's level there; it read {:.1} dB",
        missing.tone_db
    );
    assert!(
        added.every_band_db > 25.0,
        "the every-band figure counts the added partial in full; it read {:.1} dB",
        added.every_band_db
    );
}

/// The reference alone decides which frames of the note are compared for the amplitude envelope,
/// so a render that ends sooner cannot improve its figure by shrinking what is scored.
///
/// The band test above asserts this for bands; this asserts it for frames, which produce the shape
/// figure this project quotes (5.1 dB for `E.PIANO 1`, for example). Otherwise a change that made
/// notes end sooner would also shrink the part of the note measured, and the figure could improve
/// because less of the note was scored.
#[test]
fn the_reference_alone_decides_which_moments_are_compared() {
    let seconds = 1.0;
    let reference = harmonics(6, 220.0, seconds);
    let faithful = harmonics(6, 220.0, seconds);

    // The same render, silent after the first third. A note that ends early is an amplitude
    // envelope fault this measure exists to catch, so it must score worse, never better.
    let mut stops_early = faithful.clone();
    let cut = stops_early.len() / 3;
    for sample in stops_early.iter_mut().skip(cut) {
        *sample = 0.0;
    }

    // And one louder than the reference for the whole note, the opposite fault, which must not
    // change which frames are compared either.
    let rings_on: Vec<f64> = faithful.iter().map(|sample| sample * 3.0).collect();

    let plain = character(&reference, &faithful, RATE).expect("two sounding renders are compared");
    let early =
        character(&reference, &stops_early, RATE).expect("two sounding renders are compared");
    let loud = character(&reference, &rings_on, RATE).expect("two sounding renders are compared");

    for (what, other) in [("stopping early", &early), ("ringing on louder", &loud)] {
        assert_eq!(
            other.compared_frames, plain.compared_frames,
            "{what} changed how many moments were compared, from {} to {}",
            plain.compared_frames, other.compared_frames
        );
        assert_eq!(
            other.frames.len(),
            plain.frames.len(),
            "{what} changed how many moments there are at all"
        );
        for (a, b) in plain.frames.iter().zip(other.frames.iter()) {
            assert!(
                (a.reference_db - b.reference_db).abs() < 1e-9,
                "{what} moved the reference's own level at {:.3} seconds",
                a.at
            );
            assert_eq!(
                a.measured, b.measured,
                "{what} changed whether the moment at {:.3} seconds is compared",
                a.at
            );
        }
    }

    // The figure must also move the right way: a measure with a fixed scope and an insensitive
    // figure would pass every assertion above.
    assert!(
        early.shape_db > plain.shape_db + 1.0,
        "a note that stops after a third of the reference must score much worse on shape, and \
         scored {:.2} dB against {:.2} dB",
        early.shape_db,
        plain.shape_db
    );
    println!(
        "{} moments compared in every case; shape {:.2} dB faithful, {:.2} dB stopping early, \
         {:.2} dB ringing on louder",
        plain.compared_frames, plain.shape_db, early.shape_db, loud.shape_db
    );
}

fn tone_at(hz: f64, level: f64) -> Vec<f64> {
    (0..to_count(RATE))
        .map(|i| level * (std::f64::consts::TAU * hz * count_to_f64(i) / RATE).sin())
        .collect()
}

fn mix(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// An inaudible band is not compared, which is what applying the floor after A-weighting is for.
///
/// One render carries a 25 Hz rumble 40 dB below the note; the other does not. Unweighted, the
/// rumble is within the 60 dB floor; A-weighting, about 45 dB down at 25 Hz, puts it more than
/// 60 dB below the note.
#[test]
fn a_band_the_ear_cannot_hear_is_not_compared() {
    let clean = tone_at(1000.0, 1.0);
    let out = character(&mix(&clean, &tone_at(25.0, 0.01)), &clean, RATE)
        .expect("two sounding renders are compared");
    let rumble = out
        .bands
        .iter()
        .find(|b| b.low_hz <= 25.0 && b.high_hz > 25.0)
        .expect("a band covers 25 cycles a second");
    assert!(
        !rumble.measured,
        "the band holding an inaudible rumble was compared"
    );
}

/// A barely audible difference does not dominate the figure, which is what weighting each band by
/// its A-weighted energy is for.
///
/// Both renders hold a 1 kHz tone and a 40 Hz tone of equal amplitude; one has the 40 Hz tone
/// 20 dB lower. Weighted by unweighted energy, the 40 Hz band would carry half the weight and
/// dominate the figure. A-weighting is about 35 dB down at 40 Hz, so with A-weighted energies the
/// figure is carried by the 1 kHz tone.
#[test]
fn a_difference_the_ear_barely_hears_does_not_carry_the_figure() {
    let note = tone_at(1000.0, 1.0);
    let reference = mix(&note, &tone_at(40.0, 1.0));
    let ours = mix(&note, &tone_at(40.0, 0.1));
    let out = character(&reference, &ours, RATE).expect("two sounding renders are compared");
    println!(
        "a weaker bass the ear barely hears scores {:.2} dB",
        out.tone_db
    );
    assert!(
        out.tone_db < 5.0,
        "a bass difference the ear barely hears carried the figure to {} dB",
        out.tone_db
    );
}

/// A note shorter than one window is analysed whole: what happens in its last part shows in its
/// spectrum, whether its length is a power of two or not.
///
/// Each note here changes tone part-way: a 1 kHz sine, then a 3 kHz one. Analysing a note of 4,096
/// samples on its first half, or one of 5,000 on its first 4,096, misses the second tone in both.
/// The second tone must carry at least a hundredth of the energy.
#[test]
fn a_note_shorter_than_one_window_is_analysed_whole() {
    let sine = |hz: f64, at: usize| (std::f64::consts::TAU * hz * count_to_f64(at) / RATE).sin();
    for (length, changes_at) in [(4096, 2048), (5000, 4096)] {
        let note: Vec<f64> = (0..length)
            .map(|at| sine(if at < changes_at { 1000.0 } else { 3000.0 }, at))
            .collect();
        let energies = average_spectrum(&note, RATE);
        assert!(
            !energies.is_empty(),
            "a note of {length} samples gave no spectrum"
        );
        let spacing = RATE / count_to_f64((energies.len() - 1) * 2);
        let near = |hz: f64| {
            let centre = to_count((hz / spacing).round());
            energies[centre - 5..=centre + 5].iter().sum::<f64>()
        };
        let total: f64 = energies.iter().sum();
        let (first, second) = (near(1000.0) / total, near(3000.0) / total);
        println!("{length} samples: 1 kHz {first:.3} of the energy, 3 kHz {second:.3}");
        assert!(
            second > 0.01,
            "a note of {length} samples whose last part is a 3 kHz tone shows {second:.2e} of its \
             energy there: its last part was not analysed"
        );
    }
}

/// A render holding a sample that is not a number is refused, whichever of the two it is, rather
/// than given a figure. A spectrum leaves out the windows it cannot take, so without the refusal
/// a render that is nothing but faults compares as identical.
#[test]
fn a_render_that_is_not_a_number_is_refused() {
    let sound = harmonics(8, 440.0, 0.5);
    let mut faulty = sound.clone();
    let middle = faulty.len() / 2;
    faulty[middle] = f64::NAN;
    let mut endless = sound.clone();
    endless[0] = f64::INFINITY;
    let all_faults = vec![f64::NAN; sound.len()];

    for (reference, ours, which) in [
        (&faulty, &sound, Render::Reference),
        (&sound, &faulty, Render::Ours),
        (&sound, &endless, Render::Ours),
        (&sound, &all_faults, Render::Ours),
    ] {
        assert_eq!(
            character(reference, ours, RATE),
            Err(CharacterError::NotFinite(which)),
            "{which} held a sample that is not a number and was not refused"
        );
    }
}

/// A reference that is silent is refused. There is no distribution of energy to compare this
/// instrument's with: scaled against nothing, its every band read thousands of decibels apart.
#[test]
fn a_silent_reference_is_refused() {
    let silence = vec![0.0; to_count(RATE)];
    let sound = harmonics(8, 440.0, 1.0);
    for (ours, what) in [(&sound, "a sounding render"), (&silence, "silence")] {
        let compared = character(&silence, ours, RATE);
        assert_eq!(
            compared.as_ref().err(),
            Some(&CharacterError::SilentReference),
            "a silent reference against {what} gave {compared:?}"
        );
    }
}

/// Renders too short to hold one frame of the amplitude envelope, or empty, are refused rather
/// than reported as agreeing: there is no envelope to compare, and a shape figure of 0 dB would
/// read as the same envelope.
#[test]
fn renders_too_short_to_compare_are_refused() {
    let short: Vec<f64> = harmonics(8, 440.0, 0.5)[..FRAME - 1].to_vec();
    let different: Vec<f64> = harmonics(2, 880.0, 0.5)[..FRAME - 1].to_vec();
    for (reference, ours, what) in [
        (&short, &different, "one sample short of a frame"),
        (&Vec::new(), &different, "an empty reference"),
        (&short, &Vec::new(), "an empty render of ours"),
    ] {
        let compared = character(reference, ours, RATE);
        assert_eq!(
            compared.as_ref().err(),
            Some(&CharacterError::NothingCompared),
            "{what} gave {compared:?}"
        );
    }
}

/// A reference whose energy lies almost all at 0 Hz, with a real sound far below it, is compared
/// on that sound: the reference renderer writes some voices so, with an offset carrying nearly all
/// the energy and the sound itself 70 dB below it. The same render reads as identical, and the
/// offset without the sound reads far apart, so the bands the ear hears are what is compared.
#[test]
fn a_reference_mostly_below_the_audible_range_is_compared_on_what_is_heard() {
    let quiet = power_ratio(-70.0).sqrt();
    let reference: Vec<f64> = harmonics(8, 440.0, 1.0)
        .iter()
        .map(|sample| 50.0 + quiet * sample)
        .collect();
    let same = character(&reference, &reference, RATE)
        .expect("a sound beneath an offset is compared, not refused");
    assert!(
        same.compared_bands >= 8 && same.tone_db < 0.01,
        "the same render: {} bands compared, {} dB",
        same.compared_bands,
        same.tone_db
    );
    let offset_alone = vec![50.0; reference.len()];
    let without = character(&reference, &offset_alone, RATE)
        .expect("a sound beneath an offset is compared, not refused");
    assert!(
        without.tone_db > 20.0,
        "the offset without the sound reads far apart: {} dB",
        without.tone_db
    );
}

/// A reference whose energy lies only where no band of the comparison reaches, at 0 Hz, is
/// refused: it sets no floor, so every band of this instrument's would be scored against nothing.
#[test]
fn a_reference_with_nothing_in_the_audible_bands_is_refused() {
    let constant = vec![0.5; to_count(RATE)];
    let sound = harmonics(8, 440.0, 1.0);
    let compared = character(&constant, &sound, RATE);
    assert_eq!(
        compared.as_ref().err(),
        Some(&CharacterError::NothingCompared),
        "a reference with energy only at 0 Hz gave {compared:?}"
    );
}
