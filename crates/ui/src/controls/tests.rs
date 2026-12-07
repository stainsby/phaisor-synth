//! Tests for `CAP.UI.OPERATOR.CONTROLS`.

use super::{HOW_MANY, Panel, TOPS};

/// Every part of a control's travel changes the value it reports.
///
/// Criterion 4 of `ST.WAVEFORM.04`, the companion of `ST.WAVEFORM.02`'s dead-zone criterion: a
/// stretch of travel that does nothing is wasted, and dragging through it leaves the drawing still.
#[test]
fn every_part_of_the_travel_changes_the_value() {
    for (which, top) in TOPS.iter().enumerate() {
        let mut panel = Panel::at([0.0; HOW_MANY]);
        let steps = 200;
        // Over the control's own travel, which for Departure ends a quarter turn from the sine.
        let step = top / f64::from(steps);
        let mut previous = panel.set(which, 0.0);
        for index in 1..=steps {
            let now = panel.set(which, f64::from(index) * step);
            assert!(
                (now - previous).abs() > 0.0,
                "control {which} did not change between {previous} and {now}; that is a dead \
                 region, and a person dragging through it would see nothing happen"
            );
            previous = now;
        }
    }
}

/// A value never leaves its range, whatever the pointer does. Departure's range ends a quarter
/// turn from the sine (`TOPS`, the narrowed dials).
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a value held at an end of its range is that end exactly"
)]
fn a_control_never_leaves_its_range() {
    let mut panel = Panel::default();
    for (which, top) in TOPS.iter().copied().enumerate() {
        assert_eq!(
            panel.set(which, panel.value(which) + 1_000.0),
            top,
            "dragging far past the top"
        );
        assert_eq!(
            panel.set(which, panel.value(which) - 1_000.0),
            0.0,
            "dragging far past the bottom"
        );
        assert_eq!(panel.set(which, 5.0), top, "clicking beyond the top");
        assert_eq!(panel.set(which, -5.0), 0.0, "clicking below the bottom");
    }
}

/// A movement that is not a real number leaves the control where it was.
///
/// A NaN or infinity would corrupt both the drawing and the audio, so it is refused at the input
/// rather than propagated.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a control that is left alone keeps its value exactly"
)]
fn a_movement_that_is_not_a_number_changes_nothing() {
    let mut panel = Panel::default();
    let before = panel.values();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        panel.set(0, panel.value(0) + bad);
        panel.set(1, bad);
    }
    assert_eq!(
        panel.values(),
        before,
        "a meaningless movement moved a control"
    );
}

/// The instrument opens showing the values actually in force, and nothing drifts.
///
/// Criterion 6 of `ST.WAVEFORM.04`: the drawing, the controls and the sound agree before anything
/// has been touched.
///
/// A handle's position is not the same number as the engine's control value, since the controls
/// are laid out evenly, so the test does not assert they are equal. It asserts that the handles
/// open inside their travel, that reading the panel does not move them, and that the panel yields
/// the same engine controls each time it is read.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "reading the panel must not move it at all, and two readings of one panel must agree exactly"
)]
fn the_controls_open_showing_what_is_in_force() {
    let panel = Panel::default();
    let opened = panel.values();

    // Reading the panel must not move it.
    let once = panel.as_controls();
    let twice = panel.as_controls();
    assert_eq!(
        panel.values(),
        opened,
        "reading the panel moved its handles"
    );
    assert_eq!(
        once.interior.get(),
        twice.interior.get(),
        "reading the panel twice gave two different sounds"
    );
    for (first, second) in once.shape.iter().zip(twice.shape.iter()) {
        assert_eq!(
            first.get(),
            second.get(),
            "reading the panel twice gave two different sounds"
        );
    }

    // Every handle opens inside its travel.
    for (which, handle) in opened.iter().enumerate() {
        assert!(
            (0.0..=1.0).contains(handle),
            "control {which} opened at {handle}, outside its own travel"
        );
    }
}

/// Asking about a control that does not exist gives an answer rather than failing.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a value inside the range is held and read back with no arithmetic between"
)]
fn a_control_beyond_the_four_is_answered_rather_than_refused() {
    let mut panel = Panel::default();
    let last = panel.value(HOW_MANY - 1);
    assert_eq!(
        panel.value(99),
        last,
        "a control beyond the last reads as the last"
    );
    assert_eq!(
        panel.set(99, 0.25),
        0.25,
        "and can be set, rather than the interface failing"
    );
}
