//! Tests for `CAP.UI.OPERATOR.SHOW`.

use crate::convert::count_to_f64;
use std::time::{Duration, Instant};

use phaisor_engine::wave::Orientation;

use super::{Fault, POINTS, draw, samples_of_oriented};
use crate::controls::{HOW_MANY, Panel};

/// The engine's own sample values for a panel's controls, one full cycle, with neither waveform
/// switch on: what the drawing is compared against.
fn samples_of(panel: &Panel) -> Vec<f64> {
    samples_of_oriented(&panel.as_controls(), Orientation::AS_IS)
}

/// The drawing is made from the engine's own values and from no other source.
///
/// Criterion 3 of `ST.WAVEFORM.04`, the one most easily broken by accident. An approximation of
/// the waveform would look right and be wrong, and nothing on screen would show it. This asserts
/// the drawing's own points against the engine, not against a second copy of the drawing
/// arithmetic, which would prove only that two copies agree.
///
/// The comparison is exact, as `CMP.UI` requires. The drawing writes each coordinate to two
/// decimal places, and rounding the expected value the same way makes the two equal character for
/// character, so no tolerance is needed.
#[test]
fn the_drawing_follows_the_engine() {
    let panel = Panel::at([0.3, 0.7, 0.2, 0.9]);
    let width = 400usize;
    let height = 200usize;
    let drawing = draw(&panel, width, height).expect("a drawing with room to draw in");

    let values = samples_of(&panel);
    let highest = values
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f64, f64::max)
        .max(f64::MIN_POSITIVE);
    let scale = highest * 1.1;
    let middle = count_to_f64(height) / 2.0;
    let margin = super::MARGIN
        .min(count_to_f64(width) / 4.0)
        .min(count_to_f64(height) / 4.0);

    // Read the y of every point back out of the drawing and compare it with the engine's value.
    let path = drawing
        .svg
        .split(r#"<path class="trace" d=""#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("the drawing carries a path");
    let drawn: Vec<&str> = path
        .split(['M', 'L'])
        .filter(|piece| !piece.trim().is_empty())
        .map(|piece| {
            piece
                .split_whitespace()
                .nth(1)
                .expect("each point has an x and a y")
        })
        .collect();

    assert_eq!(
        drawn.len(),
        values.len(),
        "one drawn point per engine value"
    );
    for (index, (drawn_y, value)) in drawn.iter().zip(values.iter()).enumerate() {
        let expected = middle - (value / scale) * (middle - margin) * 0.96;
        assert_eq!(
            *drawn_y,
            format!("{expected:.2}"),
            "point {index} was drawn at {drawn_y} and the engine's value puts it at {expected}; \
             the picture is not being made from the engine's output"
        );
    }
}

/// The drawing stays inside the box it was given.
///
/// No point may reach the edge: in a picture of the screen, ink at the edge of a box reads as
/// clipping, so a drawing that touched its own boundary would look clipped.
#[test]
fn the_drawing_stays_inside_its_box() {
    for panel in [
        Panel::default(),
        Panel::at([0.0; HOW_MANY]),
        Panel::at([1.0; HOW_MANY]),
        Panel::at([0.5, 0.0, 1.0, 0.5]),
    ] {
        let height = 200usize;
        let drawing = draw(&panel, 400, height).expect("a drawing with room to draw in");
        let path = drawing
            .svg
            .split(r#"<path class="trace" d=""#)
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("the drawing carries a path");
        for piece in path.split(['M', 'L']).filter(|p| !p.trim().is_empty()) {
            let mut parts = piece.split_whitespace();
            let x: f64 = parts.next().expect("an x").parse().expect("a number");
            let y: f64 = parts.next().expect("a y").parse().expect("a number");
            // Exclusive bounds, deliberately. A point exactly on the edge makes the drawing span
            // edge to edge, which would look clipped in a picture of the screen; inclusive bounds
            // would allow it.
            assert!(
                x > 0.0 && x < 400.0,
                "a point was drawn at x {x}, touching or past the edge of a 400-wide box, which \
                 a picture of the screen shows as clipped"
            );
            assert!(
                y > 0.0 && y < count_to_f64(height),
                "a point was drawn at y {y}, touching or past the edge of a {height}-tall box, \
                 which a picture of the screen shows as clipped"
            );
        }
    }
}

/// One full cycle of the waveform is shown. The test asserts that the drawing carries every one of
/// the `POINTS` values computed along the cycle.
#[test]
fn one_whole_cycle_is_shown() {
    let drawing = draw(&Panel::default(), 300, 150).expect("a drawing");
    let points = drawing.svg.matches(" L").count() + drawing.svg.matches('M').count();
    assert_eq!(
        points, POINTS,
        "the drawing should carry one point per computed value"
    );
}

/// Two drawings of the same waveform are identical, byte for byte.
///
/// The automated screenshot check compares two renders exactly, so the drawing behind them must be
/// exactly reproducible. Written as text it is, and this asserts it rather than assuming it.
#[test]
fn the_same_controls_draw_the_same_picture() {
    let panel = Panel::at([0.2, 0.4, 0.6, 0.8]);
    let one = draw(&panel, 320, 160).expect("a drawing");
    let again = draw(&panel, 320, 160).expect("a drawing");
    assert_eq!(one, again, "two drawings of one tone differed");
}

/// Moving a control changes the drawing.
///
/// The testable half of `ST.WAVEFORM.04` criterion 2: the drawing follows the control. Whether it
/// follows while the control is moving needs a person, and the story says so.
#[test]
fn moving_a_control_changes_the_drawing() {
    let mut panel = Panel::default();
    let before = draw(&panel, 320, 160).expect("a drawing");
    // Moved to a stated value, not scaled from its current one: Departure opens at 0, which no
    // scaling moves.
    panel.set(1, 0.3);
    let after = draw(&panel, 320, 160).expect("a drawing");
    assert_ne!(before, after, "the drawing did not follow the control");
}

/// The two direction controls, Bearing and Tilt, do nothing at a Departure of 0, and something
/// elsewhere on Departure's travel, its top included.
///
/// This is a cost of measuring the waveform controls from a sine. At a Departure of 0 the waveform
/// is the sine, and there is no direction to have departed in, as a compass gives no bearing at a
/// pole. So Bearing and Tilt change nothing there, an exception to `ST.WAVEFORM.02` criterion 2,
/// "no step produces no change at all", at that one point of the dial's range (and at the inverted
/// sine, which is the same point with Invert on).
///
/// It is shown in `docs/specifications/CMP.ENGINE.WAVE.mockup-departure.svg`. The test keeps it a
/// known property.
#[test]
fn the_direction_controls_do_nothing_at_the_ends_of_the_departure() {
    // Departure's travel ends a quarter turn from the sine on the narrowed dials, where there is a
    // direction; the other pole, the inverted sine, is the near pole with Invert on.
    for (departure, should_move) in [(0.0, false), (0.35, true), (0.5, true)] {
        for which in [2, 3] {
            let mut panel = Panel::at([0.5, departure, 0.25, 0.5]);
            let before = draw(&panel, 320, 160).expect("a drawing");
            panel.set(which, if which == 2 { 0.7 } else { 0.8 });
            let after = draw(&panel, 320, 160).expect("a drawing");
            if should_move {
                assert_ne!(
                    before, after,
                    "control {which} moved nothing at a departure of {departure}, where it should"
                );
            } else {
                assert_eq!(
                    before, after,
                    "control {which} moved the tone at a departure of {departure}, where there is \
                     no direction to choose. Either the departure is not reaching the pole or the \
                     frame about it is not what this claims"
                );
            }
        }
    }
}

/// A box with no room in it is refused rather than drawn.
#[test]
fn a_box_with_no_room_is_refused() {
    assert_eq!(draw(&Panel::default(), 0, 100), Err(Fault::NoRoom));
    assert_eq!(draw(&Panel::default(), 100, 0), Err(Fault::NoRoom));
}

/// One redraw is fast enough to feel immediate.
///
/// The regression this catches is a build without optimisation, in which the waveform's matrix
/// arithmetic runs unoptimised. Measured in the running interface (2026-08-10), the delay from a
/// click on a control to the drawing changing was then 565 to 578 ms; with optimisation it was
/// 22 ms, the measurement's own floor.
///
/// The bound is deliberately loose. One redraw measures about 1.5 ms in an optimised build, so
/// 100 ms leaves a factor of about sixty for a loaded machine and still catches a regression of
/// that size, a factor of about four hundred. A tight bound would fail on a busy machine and come
/// to be ignored.
#[test]
fn one_redraw_is_quick_enough_to_feel_immediate() {
    const BOUND: Duration = Duration::from_millis(100);
    let panel = Panel::default();
    // One untimed redraw first, so that one-time work is not counted.
    let _ = draw(&panel, 1_600, 520);

    let started = Instant::now();
    let drawing = draw(&panel, 1_600, 520).expect("a drawing");
    let took = started.elapsed();

    assert!(
        !drawing.svg.is_empty(),
        "the drawing was empty, so nothing was measured"
    );
    assert!(
        took < BOUND,
        "one redraw took {took:?}, which is past the bound of {BOUND:?}. The interface will feel \
         slow under the hand. Check that the build carries optimisation: this is what an \
         unoptimised build looks like."
    );
}
