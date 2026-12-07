use super::*;
use crate::convert::to_count;

const RATE: f64 = 44_100.0;

fn tone(hz: f64, level: f64) -> Vec<f64> {
    (0..to_count(RATE))
        .map(|i| level * (std::f64::consts::TAU * hz * count_to_f64(i) / RATE).sin())
        .collect()
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a value of 53 bits, and 2^53, are exact in an f64"
)]
fn noise(level: f64) -> Vec<f64> {
    let mut state = 12_345_u64;
    (0..to_count(RATE))
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            level * (((state >> 11) as f64 / (1_u64 << 53) as f64) * 2.0 - 1.0)
        })
        .collect()
}

/// A render compared with itself measures zero on all three measures.
#[test]
fn a_rendering_compared_with_itself_measures_nothing() {
    let a = tone(440.0, 0.5);
    let out = plain(&a, &a, RATE).expect("a sounding render is measured");
    assert!(out.level_db.abs() < 1e-9 && out.brightness_semitones.abs() < 1e-9);
    assert!(out.noisiness_db.abs() < 1e-9);
}

/// Each measure finds its own difference: doubling the amplitude reads 6 dB of level with
/// brightness and noisiness near zero, an octave up reads 12 semitones of brightness, and added
/// noise reads more than 10 dB of noisiness.
#[test]
fn each_measure_finds_its_own_difference() {
    let a = tone(440.0, 0.5);
    let louder = plain(&a, &tone(440.0, 1.0), RATE).expect("two sounding renders are measured");
    assert!(
        (louder.level_db - 6.02).abs() < 0.1,
        "twice the amplitude is 6 dB: {louder:?}"
    );
    assert!(louder.brightness_semitones.abs() < 0.1 && louder.noisiness_db.abs() < 0.5);

    let octave = plain(&a, &tone(880.0, 0.5), RATE).expect("two sounding renders are measured");
    assert!(
        (octave.brightness_semitones - 12.0).abs() < 0.5,
        "an octave up: {octave:?}"
    );

    let hissy: Vec<f64> = a.iter().zip(noise(0.05)).map(|(x, y)| x + y).collect();
    let noisier = plain(&a, &hissy, RATE).expect("two sounding renders are measured");
    assert!(
        noisier.noisiness_db > 10.0,
        "added hiss is noisier: {noisier:?}"
    );
}

/// The rank correlation is 1 for lists that rise together, including one that rises nonlinearly,
/// −1 for opposite orders, and below 0.5 in magnitude for an unrelated order.
#[test]
fn the_rank_correlation_reads_as_it_should() {
    let a = [1.0, 2.0, 3.0, 4.0, 5.0];
    assert!((rank_correlation(&a, &[10.0, 20.0, 30.0, 40.0, 50.0]) - 1.0).abs() < 1e-12);
    assert!((rank_correlation(&a, &[5.0, 4.0, 3.0, 2.0, 1.0]) + 1.0).abs() < 1e-12);
    assert!(rank_correlation(&a, &[2.0, 5.0, 1.0, 4.0, 3.0]).abs() < 0.5);
    assert!((rank_correlation(&a, &[1.0, 4.0, 9.0, 16.0, 100.0]) - 1.0).abs() < 1e-12);
}

/// Exact silence between partials is not measured as purity. One render is a sine computed
/// exactly; the other is the same sine with noise about 100 dB below it in amplitude, under the
/// flatness floor. Without the floor, the exact zeros in the first would make the second read tens
/// of decibels noisier.
#[test]
fn silence_between_partials_is_not_measured_as_purity() {
    let a = tone(440.0, 0.5);
    let trace: Vec<f64> = a.iter().zip(noise(0.5e-5)).map(|(x, y)| x + y).collect();
    let out = plain(&a, &trace, RATE).expect("two sounding renders are measured");
    assert!(
        out.noisiness_db.abs() < 3.0,
        "a trace far below hearing read as noise: {out:?}"
    );
}

/// The pairs the timbre comparison refuses are refused here too, for the same reasons: a render
/// holding a sample that is not a number, which the spectrum would leave out without a word; a
/// silent reference, against which the level would read thousands of decibels; and an empty render.
#[test]
fn the_pairs_the_timbre_comparison_refuses_are_refused() {
    use crate::character::Render;

    let sound = tone(440.0, 0.5);
    let mut faulty = sound.clone();
    faulty[sound.len() / 2] = f64::NAN;
    let silence = vec![0.0; sound.len()];
    for (reference, ours, refused) in [
        (
            &faulty,
            &sound,
            CharacterError::NotFinite(Render::Reference),
        ),
        (&sound, &faulty, CharacterError::NotFinite(Render::Ours)),
        (&silence, &sound, CharacterError::SilentReference),
        (&sound, &Vec::new(), CharacterError::NothingCompared),
    ] {
        assert_eq!(plain(reference, ours, RATE), Err(refused));
    }
}

/// The body of a render too short for the window, or holding a sample that is not a number, is
/// refused rather than measured; a render long enough is measured on the window alone.
#[test]
fn a_body_that_cannot_be_measured_is_refused() {
    let short = vec![0.1; BODY_FROM + BODY_LENGTH - 1];
    let refused = body(&short, RATE).expect_err("one sample short of the window");
    assert_eq!(
        refused,
        BodyError::TooShort {
            samples: BODY_FROM + BODY_LENGTH - 1
        }
    );
    assert!(
        refused
            .to_string()
            .contains(&(BODY_FROM + BODY_LENGTH).to_string()),
        "the refusal says how many samples are needed: {refused}"
    );

    let mut spoilt = tone(440.0, 0.5);
    spoilt[BODY_FROM + 10] = f64::NAN;
    assert_eq!(
        body(&spoilt, RATE).map(|found| found.centroid()),
        Err(BodyError::NotFinite)
    );

    // Outside the window, the same sample changes nothing but the peak it is normalised by.
    let mut outside = tone(440.0, 0.5);
    outside[BODY_FROM - 1] = f64::NAN;
    assert!(body(&outside, RATE).is_ok());
}

/// A body's centroid is the frequency of a pure tone, the energy-weighted middle of two tones, and
/// 0 for silence; and it does not move with the level.
#[test]
fn a_body_s_centroid_is_its_mean_frequency() {
    let pure = body(&tone(1_000.0, 0.5), RATE).expect("a second of tone measures");
    assert!(
        (pure.centroid() - 1_000.0).abs() < 1.0,
        "a 1 kHz tone: {}",
        pure.centroid()
    );

    let pair: Vec<f64> = tone(500.0, 0.5)
        .iter()
        .zip(tone(1_500.0, 0.5))
        .map(|(a, b)| a + b)
        .collect();
    let middle = body(&pair, RATE).expect("measures").centroid();
    assert!(
        (middle - 1_000.0).abs() < 1.0,
        "500 Hz and 1.5 kHz: {middle}"
    );

    let quiet = body(&tone(1_000.0, 0.01), RATE).expect("measures");
    assert!((quiet.centroid() - pure.centroid()).abs() < 1e-9);

    let silence = body(&vec![0.0; BODY_FROM + BODY_LENGTH], RATE).expect("silence measures");
    assert!(silence.centroid() == 0.0, "{}", silence.centroid());
}
