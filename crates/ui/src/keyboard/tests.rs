//! Tests for `CAP.UI.OPERATOR.KEYBOARD`.

use super::*;

/// A key reads as a note name and octave, as the panel shows it in place of a number, in scientific
/// pitch notation: key 60, middle C, is C4. The break point's two ends, and the lowest MIDI key,
/// are among them.
#[test]
fn a_key_reads_as_a_note_and_an_octave() {
    for (key, reads) in [
        (60_u8, "C4"),
        (21, "A0"),
        (108, "C8"),
        (61, "C#4"),
        (69, "A4"),
        (LOWEST, "F0"),
        (HIGHEST, "G#8"),
        (0, "C-1"),
        (11, "B-1"),
        (12, "C0"),
    ] {
        assert_eq!(key_reads(key), reads, "key {key} should read as {reads}");
    }
}

/// The break point and both depths are held inside their ranges rather than refusing what arrives,
/// NaN included.
#[test]
fn every_keyboard_control_is_held_inside_its_range() {
    let none = LevelScaling::NONE;
    for (typed, expected) in [
        (-100.0, LOWEST),
        (f64::from(LOWEST), LOWEST),
        (60.0, 60),
        (f64::from(HIGHEST), HIGHEST),
        (1_000.0, HIGHEST),
        (f64::NAN, LOWEST),
    ] {
        assert_eq!(
            set_break(none, typed).break_point.get(),
            expected,
            "a break of {typed} should settle at {expected}"
        );
    }
    for (typed, expected) in [
        (-5.0, 0),
        (0.0, 0),
        (49.6, 50),
        (99.0, 99),
        (500.0, 99),
        (f64::NAN, 0),
    ] {
        assert_eq!(set_depth(none, BreakSide::Left, typed).left.get(), expected);
        assert_eq!(
            set_depth(none, BreakSide::Right, typed).right.get(),
            expected
        );
    }
}

/// A curve beyond the four leaves the setting where it was rather than falling back to the first,
/// the rule the LFO waveform follows too.
#[test]
fn a_shape_that_does_not_exist_changes_nothing() {
    let started = set_shape(LevelScaling::NONE, BreakSide::Left, 2);
    assert_eq!(started.left_curve, Curve::PositiveExponential);
    let asked = set_shape(started, BreakSide::Left, 9);
    assert_eq!(
        asked.left_curve,
        Curve::PositiveExponential,
        "a shape that does not exist must leave the setting alone"
    );
    // All four curves are reachable.
    for (which, curve) in Curve::ALL.iter().enumerate() {
        assert_eq!(
            set_shape(LevelScaling::NONE, BreakSide::Right, which).right_curve,
            *curve
        );
    }
}

/// Setting one side's depth or curve leaves the other side unchanged.
#[test]
fn each_side_moves_only_itself() {
    let moved = set_depth(LevelScaling::NONE, BreakSide::Left, 80.0);
    assert_eq!(moved.left.get(), 80);
    assert_eq!(moved.right.get(), 0, "the right side must be untouched");
    let shaped = set_shape(moved, BreakSide::Right, 3);
    assert_eq!(shaped.right_curve, Curve::PositiveLinear);
    assert_eq!(
        shaped.left_curve,
        LevelScaling::NONE.left_curve,
        "the left shape must be untouched"
    );
    assert_eq!(shaped.left.get(), 80, "and the left depth must survive");
}

/// The drawn line stays inside its box and spans it, so the graph cannot mislead by running off the
/// edge or by drawing a real change as a flat line.
#[test]
fn the_line_stays_inside_its_box_and_spans_it() {
    let width = 300.0;
    let height = 90.0;
    let steep = LevelScaling {
        left: ScalingDepth::STEEPEST,
        right: ScalingDepth::STEEPEST,
        left_curve: Curve::NegativeLinear,
        right_curve: Curve::PositiveLinear,
        headroom: 99,
        ..LevelScaling::NONE
    };
    let svg = drawing(steep, width, height);
    let points = points_of(&svg);
    assert!(points.len() > 2, "the line should be drawn as many points");
    for (x, y) in &points {
        assert!(
            *x >= 0.0 && *x <= width,
            "a point at {x} is outside a box {width} wide"
        );
        assert!(
            *y >= 0.0 && *y <= height,
            "a point at {y} is outside a box {height} tall"
        );
    }
    let highest = points.iter().map(|(_, y)| *y).fold(f64::MAX, f64::min);
    let lowest = points.iter().map(|(_, y)| *y).fold(f64::MIN, f64::max);
    assert!(
        lowest - highest > height / 3.0,
        "a scaling this steep should span the box, and spanned {}",
        lowest - highest
    );

    // A scaling that changes nothing draws along the resting line, so no change reads as flat
    // rather than being scaled up to fill the box.
    //
    // The resting line's position is read out of the drawing rather than assumed to be half the
    // height, which it is not, since the graph leaves space below for the key names. The resting
    // line is what "no change" is read against, so the assertion is that a flat scaling is drawn on
    // that line, not at a position this test computes for itself.
    let picture = drawing(LevelScaling::NONE, width, height);
    let middle = resting_line_of(&picture);
    let flat = points_of(&picture);
    for (_, y) in &flat {
        assert!(
            (y - middle).abs() < 0.51,
            "a scaling that changes nothing should draw along the resting line at {middle}, and \
             drew at {y}"
        );
    }
}

/// Where the drawing puts the line that means "no change".
///
/// Read out of the drawing rather than computed, so the test cannot agree with itself about where
/// the middle of the box is.
fn resting_line_of(svg: &str) -> f64 {
    let from = svg
        .find(r#"class="resting" d="M"#)
        .expect("the drawing carries a resting line");
    let rest = &svg[from + r#"class="resting" d="M"#.len()..];
    let inside = &rest[..rest.find('"').expect("the path is quoted")];
    inside
        .split_whitespace()
        .nth(1)
        .and_then(|y| y.parse::<f64>().ok())
        .expect("the resting line starts at a point")
}

/// The points of the drawn line, as (x, y) pairs.
fn points_of(svg: &str) -> Vec<(f64, f64)> {
    let from = svg
        .find(r#"class="keyboard-line" d=""#)
        .expect("the drawing carries a line");
    let rest = &svg[from + r#"class="keyboard-line" d=""#.len()..];
    let to = rest.find('"').expect("the line's path is closed");
    rest[..to]
        .replace(['M', 'L'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| {
            (
                pair[0].parse().expect("a number"),
                pair[1].parse().expect("a number"),
            )
        })
        .collect()
}
