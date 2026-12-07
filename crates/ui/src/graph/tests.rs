//! Tests for the frame the three small graphs share.

use super::{Ending, Frame};

/// How many points a path written by [`Frame::line`] has.
fn points_in(svg: &str) -> usize {
    svg.matches(['M', 'L']).count()
}

/// A line held to the edge runs on flat from its last point to the right-hand edge; one that stops
/// does not; and one that already reaches the edge is given no second point there.
#[test]
fn a_held_line_runs_on_flat_to_the_edge_and_no_further() {
    let frame = Frame::inside(200.0, 100.0);
    let level = frame.up(0.75);
    let short = [
        (frame.across(0.0), frame.up(0.25)),
        (frame.across(0.5), level),
    ];

    let mut held = String::new();
    frame.line(&mut held, "line", short, Ending::HeldToEdge);
    assert_eq!(
        points_in(&held),
        3,
        "the held line should gain one point: {held}"
    );
    let edge = format!(" L{:.2} {level:.2}\"/>", frame.right());
    assert!(
        held.ends_with(&edge),
        "the held line should end at the right-hand edge, level with its last point: {held}"
    );

    let mut stopped = String::new();
    frame.line(&mut stopped, "line", short, Ending::Stops);
    assert_eq!(
        points_in(&stopped),
        2,
        "a line that stops gained a point: {stopped}"
    );

    let reaching = [
        (frame.across(0.0), frame.up(0.25)),
        (frame.across(1.0), level),
    ];
    let mut full = String::new();
    frame.line(&mut full, "line", reaching, Ending::HeldToEdge);
    assert_eq!(
        points_in(&full),
        2,
        "a line already at the edge gained a point: {full}"
    );
}

/// Every point is held inside the picture, and the picture is the right way round, even in a box
/// too small for its margins: a picture with its edges crossed would draw the graph mirrored.
#[test]
fn points_are_held_inside_a_picture_the_right_way_round() {
    for (width, height) in [(200.0, 100.0), (16.0, 27.0), (0.0, 0.0)] {
        let frame = Frame::inside(width, height);
        let (left, right) = (frame.across(0.0), frame.across(1.0));
        let (bottom, top) = (frame.up(0.0), frame.up(1.0));
        assert!(
            left < right && top < bottom,
            "a box {width} by {height} gave a picture from {left} to {right} across and {top} to \
             {bottom} down"
        );
        for fraction in [-1.0e9, -2.0, -1.0, -0.5, 0.0, 0.5, 1.0, 2.0, 1.0e9] {
            let x = frame.across(fraction);
            let y = frame.up(fraction);
            let either = frame.either_way(fraction);
            assert!(
                (left..=right).contains(&x)
                    && (top..=bottom).contains(&y)
                    && (top..=bottom).contains(&either),
                "in a box {width} by {height}, {fraction} gave {x} across, {y} up and {either} \
                 either way, outside {left} to {right} and {top} to {bottom}"
            );
        }
    }
}
