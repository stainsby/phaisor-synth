//! The measured half of the spectral comparison.
//!
//! Every test here checks that the measure can fail: a comparison that reports agreement whatever
//! it is given is worse than none, because it passes faulty patches.

use super::{LONG_WINDOW, QUIET_FLOOR_DB, SHORT_WINDOW, across_the_note};
use crate::convert::{count_to_f64, samples_in};

const RATE: f64 = 44_100.0;

/// A sine at `hz` with the amplitude envelope `shape`, a function of time in seconds.
fn tone(hz: f64, seconds: f64, shape: impl Fn(f64) -> f64) -> Vec<f64> {
    let n = samples_in(seconds, RATE);
    (0..n)
        .map(|i| {
            let t = count_to_f64(i) / RATE;
            shape(t) * (std::f64::consts::TAU * hz * t).sin()
        })
        .collect()
}

/// A signal compared with itself shows no difference at either window length, with most of the
/// note measured.
#[test]
fn a_sound_compared_with_itself_shows_no_difference() {
    let sound = tone(440.0, 1.0, |t| (-3.0 * t).exp());
    for window in [SHORT_WINDOW, LONG_WINDOW] {
        let out = across_the_note(&sound, &sound, RATE, window)
            .expect("a power-of-two window gives a comparison");
        assert!(
            out.overall_db < 1e-6,
            "a sound against itself measured {} dB at window {window}",
            out.overall_db
        );
        assert!(
            out.measured_fraction > 0.5,
            "most of the note should be loud enough to measure"
        );
    }
}

/// A missing harmonic is found, where a spectral centroid would barely move.
///
/// Two signals differing by one strong harmonic have nearly the same spectral centroid; here the
/// worst difference is at the harmonic's own frequency and more than 10 dB.
#[test]
fn a_missing_harmonic_is_found() {
    let full: Vec<f64> = tone(220.0, 1.0, |_| 1.0)
        .iter()
        .zip(tone(1100.0, 1.0, |_| 0.25))
        .map(|(a, b)| a + b)
        .collect();
    let without = tone(220.0, 1.0, |_| 1.0);

    let out = across_the_note(&full, &without, RATE, LONG_WINDOW)
        .expect("a power-of-two window gives a comparison");
    assert!(
        out.overall_db > 1.0,
        "a missing harmonic measured only {} dB",
        out.overall_db
    );
    let worst = out.worst_window.expect("something was measured");
    assert!(
        (worst.worst_at_hz - 1100.0).abs() < 50.0,
        "the worst frequency should be the missing harmonic at 1100 Hz, and was {} Hz",
        worst.worst_at_hz
    );
    assert!(
        worst.worst_db < -10.0,
        "the missing harmonic should read as much less energy, and read {} dB",
        worst.worst_db
    );
}

/// Two signals with the same spectrum but different amplitude envelopes are told apart.
///
/// Normalising each render to its own peak, window by window, would declare these two identical.
/// They are not: one is a struck note and the other swells.
#[test]
fn a_different_loudness_contour_is_found() {
    let struck = tone(440.0, 2.0, |t| (-2.5 * t).exp());
    let swelling = tone(440.0, 2.0, |t| 1.0 - (-2.5 * t).exp());

    let out = across_the_note(&struck, &swelling, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");
    assert!(
        out.overall_db > 5.0,
        "two opposite loudness contours measured only {} dB apart",
        out.overall_db
    );
}

/// The quiet tail of a note is not compared, and the measure reports how much of the note it left
/// out.
#[test]
fn the_quiet_tail_is_not_compared_and_says_so() {
    // A note that decays to silence well before it ends.
    let a = tone(440.0, 3.0, |t| (-12.0 * t).exp());
    let b = tone(440.0, 3.0, |t| (-12.0 * t).exp());
    let out = across_the_note(&a, &b, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");
    assert!(
        out.measured_fraction < 0.9,
        "a note that dies early should leave part of itself unmeasured, and measured {}",
        out.measured_fraction
    );
    assert!(
        out.measured_fraction > 0.05,
        "the loud part should still be measured, and only {} was",
        out.measured_fraction
    );
    println!(
        "quiet floor {QUIET_FLOOR_DB} dB left {:.0}% measured",
        out.measured_fraction * 100.0
    );
}

/// There is more than one window and consecutive windows overlap, so a short transient cannot fall
/// between two of them. Whether the windows reach both ends of the note is not checked here.
#[test]
fn the_windows_overlap_and_cover_the_note() {
    let sound = tone(440.0, 1.0, |_| 1.0);
    let out = across_the_note(&sound, &sound, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");
    assert!(out.windows.len() > 1, "one window is not a temporal range");
    for pair in out.windows.windows(2) {
        let step = pair[1].at - pair[0].at;
        let length = count_to_f64(SHORT_WINDOW) / RATE;
        assert!(
            step < length,
            "windows step {step} apart and are only {length} long, so a transient between two \
             would be missed"
        );
    }
}

/// Which windows are scored is decided by the reference alone, so two runs can be compared.
///
/// If both renders decided the window set, a change that made this instrument's notes end sooner
/// would also shrink the part of the note measured: a figure could improve because less of the
/// note was scored, and before and after would not measure the same thing.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the same windows scored give the same fraction exactly"
)]
fn the_reference_alone_decides_which_windows_are_scored() {
    let reference = tone(440.0, 3.0, |t| (-6.0 * t).exp());
    // Two renders of this instrument: one that decays as the reference does, and one that decays
    // three times as fast. The second is what an envelope change looks like.
    let rings_on = tone(440.0, 3.0, |t| (-6.0 * t).exp());
    let stops_early = tone(440.0, 3.0, |t| (-18.0 * t).exp());

    let long = across_the_note(&reference, &rings_on, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");
    let short = across_the_note(&reference, &stops_early, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");

    assert_eq!(
        long.measured_fraction, short.measured_fraction,
        "how much of the note is measured must not depend on what this instrument does"
    );
    let long_scored = long.windows.iter().filter(|w| w.measured).count();
    let short_scored = short.windows.iter().filter(|w| w.measured).count();
    assert_eq!(
        long_scored, short_scored,
        "the same reference must give the same set of scored windows whatever it is compared with"
    );
    println!(
        "both comparisons scored {long_scored} of {} windows",
        long.windows.len()
    );
}

/// Output after the reference has decayed to silence is counted, not silently dropped.
///
/// Scoring only the reference's windows would otherwise hide it. A window in which the reference is
/// silent is not scored for difference, because there is nothing to compare against; this
/// instrument still sounding there is a real fault and is reported separately.
#[test]
fn sounding_on_after_the_reference_has_stopped_is_counted() {
    let reference = tone(440.0, 3.0, |t| (-18.0 * t).exp());
    let matching = tone(440.0, 3.0, |t| (-18.0 * t).exp());
    let ringing_on = tone(440.0, 3.0, |t| (-2.0 * t).exp());

    let good = across_the_note(&reference, &matching, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");
    let bad = across_the_note(&reference, &ringing_on, RATE, SHORT_WINDOW)
        .expect("a power-of-two window gives a comparison");

    assert_eq!(
        good.sounding_alone_windows, 0,
        "two renderings that stop together must report nothing sounding alone"
    );
    assert!(
        bad.sounding_alone_windows > 0,
        "a rendering that rings on long after the reference has stopped must be reported, and \
         nothing was"
    );
    println!(
        "a note ringing on sounded alone in {} of {} windows",
        bad.sounding_alone_windows,
        bad.windows.len()
    );
}

/// An inaudible difference does not count, which is what the A-weighting is for.
///
/// A 25 Hz component 60 dB below the note is missing from one side. A-weighting is about 45 dB
/// down at 25 Hz relative to 1 kHz, so after weighting the component is more than 80 dB below the
/// strongest band and is left out. Compared per bin with no weighting, it would count as a
/// difference.
#[test]
fn an_inaudible_difference_does_not_count() {
    let with_rumble: Vec<f64> = tone(1000.0, 1.0, |_| 1.0)
        .iter()
        .zip(tone(25.0, 1.0, |_| 1e-3))
        .map(|(a, b)| a + b)
        .collect();
    let clean = tone(1000.0, 1.0, |_| 1.0);
    let out = across_the_note(&with_rumble, &clean, RATE, LONG_WINDOW)
        .expect("a power-of-two window gives a comparison");
    assert!(
        out.overall_db < 0.1,
        "a component the ear cannot hear measured {} dB",
        out.overall_db
    );
}

/// Agreement in the treble does not swamp a difference in the bass, because each critical band
/// counts once.
///
/// Both signals share a dense treble, a component every 50 Hz from 8 kHz to 16 kHz, and one lacks a
/// 150 Hz component. Compared per bin, the hundreds of agreeing bins in the treble outweigh the one
/// band that differs, and the missing component reads as 3.9 dB. By critical band it reads as
/// 21.6 dB, the treble being about seven bands rather than hundreds of bins.
#[test]
fn agreement_in_the_treble_does_not_drown_the_bass() {
    let treble = |seconds: f64| -> Vec<f64> {
        let mut sum = vec![0.0; samples_in(seconds, RATE)];
        let mut hz = 8000.0;
        while hz <= 16_000.0 {
            for (out, v) in sum.iter_mut().zip(tone(hz, seconds, |_| 0.02)) {
                *out += v;
            }
            hz += 50.0;
        }
        sum
    };
    let shared: Vec<f64> = tone(1000.0, 1.0, |_| 1.0)
        .iter()
        .zip(treble(1.0))
        .map(|(a, b)| a + b)
        .collect();
    let with_bass: Vec<f64> = shared
        .iter()
        .zip(tone(150.0, 1.0, |_| 0.3))
        .map(|(a, b)| a + b)
        .collect();
    let out = across_the_note(&with_bass, &shared, RATE, LONG_WINDOW)
        .expect("a power-of-two window gives a comparison");
    println!(
        "a missing bass component under a shared treble measures {:.2} dB",
        out.overall_db
    );
    assert!(
        out.overall_db > 10.0,
        "the missing bass component was drowned by the shared treble: {} dB",
        out.overall_db
    );
}

/// A window the spectrum cannot take gives no comparison, rather than one that calls two different
/// notes identical: a window length that is not a power of two, and a render holding a sample that
/// is not a number.
///
/// A window the spectrum cannot analyse, scored as no difference at all, makes a comparison at a
/// window of 6,000 samples measure every window and call a missing harmonic 0 dB.
#[test]
fn a_window_the_spectrum_cannot_take_gives_no_comparison() {
    let full: Vec<f64> = tone(220.0, 1.0, |_| 1.0)
        .iter()
        .zip(tone(1100.0, 1.0, |_| 0.25))
        .map(|(a, b)| a + b)
        .collect();
    let without = tone(220.0, 1.0, |_| 1.0);

    for window in [0, 6000, LONG_WINDOW - 1, LONG_WINDOW + 1] {
        let out = across_the_note(&full, &without, RATE, window);
        assert!(
            out.is_none(),
            "a window of {window} samples gave a comparison, of {:?} dB",
            out.map(|out| out.overall_db)
        );
    }
    let mut broken = without.clone();
    broken[20_000] = f64::NAN;
    for (reference, ours) in [(&full, &broken), (&broken, &full)] {
        assert!(
            across_the_note(reference, ours, RATE, LONG_WINDOW).is_none(),
            "a render holding a sample that is not a number gave a comparison"
        );
    }
    // A sample that is not a number in a tail too quiet to be scored still spoils the gain the
    // whole note is matched by, on either side.
    let decaying = tone(440.0, 1.0, |t| (-6.0 * t).exp());
    let mut quiet_tail = decaying.clone();
    let near_the_end = quiet_tail.len() - 100;
    quiet_tail[near_the_end] = f64::NAN;
    for (reference, ours) in [(&quiet_tail, &decaying), (&decaying, &quiet_tail)] {
        assert!(
            across_the_note(reference, ours, RATE, LONG_WINDOW).is_none(),
            "a render holding a sample that is not a number in its quiet tail gave a comparison"
        );
    }
    let out = across_the_note(&full, &without, RATE, LONG_WINDOW)
        .expect("a power-of-two window gives a comparison");
    assert!(
        out.overall_db > 1.0,
        "the missing harmonic still measures at a window the spectrum can take: {} dB",
        out.overall_db
    );
}
