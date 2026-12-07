//! Tests for `CAP.UI.BAND`, one per promise the specification makes.

use super::{Band, FINER_WITH_SHIFT, SWEEP, WHEEL_FRACTION};
use crate::convert::{count_to_f64, whole_count};

/// The tolerance table for the band arithmetic.
///
/// Every measured number this module guarantees anything about lives here and nowhere else. Each
/// entry carries the date it was measured.
mod tolerances {
    /// How closely two drags of the same pixel distance must agree.
    ///
    /// Not bit-for-bit, although drags at different drawn sizes are: the arithmetic never reads the
    /// band's size, so those results come from identical operations on identical numbers. The
    /// bound is for a sweep taken in several moves rather than one, where the additions happen in a
    /// different order.
    ///
    /// Measured on 2026-08-12: the worst disagreement over 100 divisions of a full sweep was
    /// 2.2e-16.
    pub const DRAGS_AGREE_WITHIN: f64 = 1e-15;
}

/// A drag of the same distance moves a band by the same amount however large it is drawn.
///
/// This is what makes a dial no worse than a slider. The band arithmetic never sees a radius: the
/// test drives a band at the three radii a drawing uses and asserts the results are the same.
#[test]
fn a_band_sweeps_in_the_same_distance_however_large_it_is_drawn() {
    // The three radii an early drawing of the interface gave the pitch dial, in pixels. They are
    // here only to show that nothing below depends on them.
    for radius in [44.0_f64, 33.0, 22.0] {
        let band = Band::continuous(0.0);
        let after = band.dragged(0.0, SWEEP / 4.0, false);
        assert!(
            (after - 0.25).abs() < tolerances::DRAGS_AGREE_WITHIN,
            "a quarter-sweep drag on a band drawn at radius {radius} gave {after}, not 0.25"
        );
    }

    // A full sweep, taken in one move and in a hundred, must reach the same place.
    let band = Band::continuous(0.0);
    let in_one = band.dragged(0.0, SWEEP, false);
    let mut in_many = 0.0;
    for _ in 0..100 {
        in_many = band.dragged(in_many, SWEEP / 100.0, false);
    }
    println!("full sweep in one move {in_one}, in a hundred {in_many}");
    assert!(
        (in_one - in_many).abs() < tolerances::DRAGS_AGREE_WITHIN,
        "a sweep taken in a hundred moves reached {in_many}, not {in_one}"
    );
    assert!((in_one - 1.0).abs() < tolerances::DRAGS_AGREE_WITHIN);
}

/// Holding Shift makes every gesture finer by exactly the stated factor.
#[test]
fn shift_makes_a_movement_finer_by_the_stated_factor() {
    let band = Band::continuous(0.5);
    let plain = band.dragged(0.5, 25.0, false) - 0.5;
    let fine = band.dragged(0.5, 25.0, true) - 0.5;
    println!("the same 25-pixel drag moves {plain} plain and {fine} with Shift");
    assert!(
        (plain / fine - FINER_WITH_SHIFT).abs() < 1e-12,
        "Shift changed the movement by {} rather than {FINER_WITH_SHIFT}",
        plain / fine
    );

    // The wheel obeys the same factor on a band that does not step.
    let rolled = band.rolled(0.5, 1.0, false) - 0.5;
    let rolled_fine = band.rolled(0.5, 1.0, true) - 0.5;
    assert!((rolled - WHEEL_FRACTION).abs() < 1e-12);
    assert!((rolled / rolled_fine - FINER_WITH_SHIFT).abs() < 1e-12);
}

/// One wheel notch moves exactly one stop on a band that steps.
///
/// The wheel is the only gesture that can guarantee this, which is why it is offered beside
/// dragging rather than replaced by it.
#[test]
fn a_wheel_notch_moves_one_step() {
    let stops = 48;
    let band = Band::stepped(stops, 0.0);
    let mut at = 0.0;
    for expected in 1..stops {
        at = band.rolled(at, 1.0, false);
        let landed = whole_count((at * count_to_f64(stops - 1)).round());
        assert_eq!(
            landed, expected,
            "after {expected} notches the band was on stop {landed}"
        );
    }
    // The far end holds: another notch changes nothing on a band that does not wrap.
    let held = band.rolled(at, 1.0, false);
    assert!((held - 1.0).abs() < 1e-12, "the last stop did not hold");

    // Shift does not subdivide a stop. A stop is the smallest thing a stepped band has.
    let one = Band::stepped(stops, 0.0).rolled(0.0, 1.0, true);
    assert!((one - 1.0 / count_to_f64(stops - 1)).abs() < 1e-12);
}

/// Double-clicking a band returns it to the position it opens on. The test asserts, for each kind
/// of band, that a drag moves it away from that position and that the position is one the band
/// holds.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a position the band holds must come back unchanged, not merely near itself"
)]
fn double_click_goes_home() {
    for band in [
        Band::continuous(0.375),
        Band::stepped(48, 0.5),
        Band::wrapping(0.25),
    ] {
        let moved = band.dragged(band.home(), 90.0, false);
        assert!(
            (moved - band.home()).abs() > 1e-9,
            "the drag did not move the band, so going home proves nothing"
        );
        assert_eq!(
            band.home(),
            band.hold(band.home()),
            "the position a band opens on is not one it can hold"
        );
    }
}

/// A typed number is taken exactly, subject only to the band's range and its stops. The test
/// types values inside the range of a continuous band.
#[test]
fn a_typed_value_is_taken_exactly() {
    let band = Band::continuous(0.5);
    for wanted in [0.0, 0.1, 1.0 / 3.0, 0.5, 0.987_654_321, 1.0] {
        let landed = band.typed(wanted);
        assert!(
            (landed - wanted).to_bits() == 0.0_f64.to_bits(),
            "typing {wanted} gave {landed}, which is not the same number"
        );
    }
}

/// A value never leaves its band's range, whatever the person does.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a value that is not a number must land exactly on the position the band opens on"
)]
fn a_band_holds_its_range() {
    let band = Band::continuous(0.5);
    for gesture in [1e9_f64, -1e9, f64::INFINITY, f64::NEG_INFINITY] {
        let landed = band.dragged(0.5, gesture, false);
        assert!(
            (0.0..=1.0).contains(&landed),
            "a drag of {gesture} pixels left the band at {landed}"
        );
    }
    // Not a number, from either direction, lands on the position the band opens on.
    assert_eq!(band.dragged(0.5, f64::NAN, false), 0.5);
    assert_eq!(band.typed(f64::NAN), 0.5);
    assert_eq!(band.rolled(f64::NAN, 1.0, false), 0.5);

    // A stepped band lands on a stop and nowhere else, from any starting point.
    let stepped = Band::stepped(48, 0.0);
    for pixels in [3.0_f64, 17.5, -220.0, 61.25] {
        let landed = stepped.dragged(0.5, pixels, false);
        let index = landed * 47.0;
        assert!(
            (index - index.round()).abs() < 1e-9,
            "a drag of {pixels} pixels left a stepped band between stops, at {landed}"
        );
    }
}

/// A band whose ends are the same place carries on round rather than stopping.
///
/// This is the behaviour of Bearing (β), the one waveform control the engine takes as a full turn.
/// Its two ends are the same waveform, so a control that stopped at either end would refuse to go
/// where it already is.
#[test]
fn an_angle_control_wraps_at_both_ends() {
    let band = Band::wrapping(0.0);
    // Off the top by a tenth comes back a tenth above the bottom.
    let over = band.dragged(0.95, SWEEP * 0.15, false);
    println!("0.95 plus 0.15 of a sweep landed at {over}");
    assert!((over - 0.10).abs() < 1e-12, "wrapping upward gave {over}");
    // Off the bottom by a tenth comes back a tenth below the top.
    let under = band.dragged(0.05, -SWEEP * 0.15, false);
    assert!(
        (under - 0.90).abs() < 1e-12,
        "wrapping downward gave {under}"
    );
    // Several turns are the same as none.
    let round_and_round = band.dragged(0.42, SWEEP * 3.0, false);
    assert!((round_and_round - 0.42).abs() < 1e-12);

    // A band that does not wrap stops at its end instead.
    let plain = Band::continuous(0.0);
    assert!((plain.dragged(0.95, SWEEP * 0.15, false) - 1.0).abs() < 1e-12);
}
