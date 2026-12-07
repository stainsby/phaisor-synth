//! Tests for `CAP.UI.MARKS`, one per guarantee the specification makes.

use super::{Strength, coarse_pitch, detune, fine_pitch};
use crate::band::{Band, SWEEP};
use crate::pitch;

/// How close two marks may come before the eye stops seeing two.
///
/// The densest band in use is the coarse ratio band, whose 48 steps sit 1/47 apart, about four
/// pixels on the dial as drawn. Anything closer would read as a smudge, so a list denser than this
/// is a fault in the list rather than in the drawing.
const NO_CLOSER_THAN: f64 = 1.0 / 48.0;

/// Every mark lies within its band, and no two are closer than `NO_CLOSER_THAN`.
#[test]
fn marks_are_inside_the_band_and_never_crowd() {
    for (name, marks) in [
        ("coarse pitch", coarse_pitch()),
        ("fine pitch", fine_pitch()),
        ("detune", detune()),
    ] {
        assert!(!marks.is_empty(), "{name} has no marks at all");
        for mark in &marks {
            assert!(
                (0.0..=1.0).contains(&mark.at),
                "{name} has a mark at {}, outside the band",
                mark.at
            );
        }
        let mut places: Vec<f64> = marks.iter().map(|mark| mark.at).collect();
        places.sort_by(|a, b| a.partial_cmp(b).expect("no place is not a number"));
        let mut tightest = f64::INFINITY;
        for pair in places.windows(2) {
            tightest = tightest.min(pair[1] - pair[0]);
        }
        if places.len() > 1 {
            println!("{name}: {} marks, tightest gap {tightest}", places.len());
            assert!(
                tightest >= NO_CLOSER_THAN - 1e-12,
                "{name} has two marks {tightest} apart, closer than {NO_CLOSER_THAN}"
            );
        }
    }

    // The integer ratios carry the strong marks on the coarse band, and there are 32 of them.
    let strong = coarse_pitch()
        .iter()
        .filter(|mark| mark.strength == Strength::Strong)
        .count();
    assert_eq!(strong, 32, "the whole multiples marked came to {strong}");
}

/// Passing a mark changes nothing about where a band lands.
///
/// This is the difference between a mark and a value that sticks, and the bands have marks in
/// place of sticking values. The test drags a band across every mark on it in small steps and
/// asserts each position is exactly where the arithmetic puts it, with no pull.
#[test]
fn marks_do_not_move_a_value() {
    let band = Band::continuous(0.0);
    let marks = fine_pitch();
    assert!(!marks.is_empty());

    // A step small enough to land inside the capture range any sticking rule would have.
    let step = SWEEP / 500.0;
    let mut at = 0.0;
    let mut moves = 0;
    while at < 1.0 {
        let expected = (at + step / SWEEP).min(1.0);
        let landed = band.dragged(at, step, false);
        assert!(
            (landed - expected).abs() < 1e-15,
            "a drag near the marks landed at {landed}, not {expected}"
        );
        at = landed;
        moves += 1;
        assert!(moves < 1_000, "the drag loop did not finish");
    }
    println!(
        "{moves} moves across {} marks, none of them pulled",
        marks.len()
    );

    // The coarse band lands on its stops because it steps, not because of its marks: it has one
    // stop per mark, so nothing would be gained by pulling.
    let coarse = pitch::coarse_band();
    let stops = coarse.stops().expect("the coarse band steps");
    assert_eq!(stops, coarse_pitch().len());
}
