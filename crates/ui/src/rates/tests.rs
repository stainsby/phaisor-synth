//! Tests for `CAP.UI.SETUP.RATES`.

use phaisor_engine::render::Quality;

use super::{purpose, running};

/// The rate shown is the rate the device granted, not the rate that was asked for.
#[test]
fn the_rate_shown_is_the_rate_granted() {
    // Three sample rates audio devices offer, including two other than 48 kHz, so that a silent
    // fallback to 48 kHz would fail.
    for granted in [44_100_u32, 48_000, 96_000] {
        let shown = running(Some(f64::from(granted)));
        let digits: String = shown.chars().filter(char::is_ascii_digit).collect();
        assert_eq!(
            digits,
            granted.to_string(),
            "the interface shows {shown:?} while the device granted {granted}"
        );
    }
}

/// With no audio output open, the sample rate reading says so rather than showing a number.
#[test]
fn with_no_output_open_it_says_so() {
    let shown = running(None);
    assert!(
        !shown.chars().any(|c| c.is_ascii_digit()),
        "with no output open the interface showed a number: {shown:?}"
    );
    assert!(
        shown.contains("no output"),
        "it should say plainly that no output is open: it said {shown:?}"
    );
}

/// A sample rate is shown with its thousands separated by a narrow no-break space, then Hz.
#[test]
fn a_rate_is_grouped_for_reading() {
    assert_eq!(running(Some(48_000.0)), "48\u{202f}000 Hz");
}

/// Every oversampling setting says what it is for, and no two say the same thing: the description
/// each multiplier's button gives in its hover text, criterion 1 of `ST.TONE.02`.
#[test]
fn every_setting_says_what_it_is_for() {
    for (position, setting) in Quality::ALL.iter().enumerate() {
        assert!(!purpose(*setting).is_empty());
        for other in &Quality::ALL[position + 1..] {
            assert_ne!(purpose(*setting), purpose(*other));
        }
    }
}
