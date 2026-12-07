//! Tests for `CAP.UI.LAYOUT`'s arithmetic.
//!
//! These are the tests that need no screen. The guarantees that can only be checked against a
//! running window (that it refuses to be resized, that every tile sits on the grid, that nothing
//! is crowded) are driven through the interface and live with the tests that do that.

use super::*;

/// How wide a run of `tiles` tiles is, in pixels, at a factor.
///
/// Exactly the tiles and nothing else. A tile's padding is inside it, so nothing is ever added
/// between tiles or taken off the end.
fn run(scale: Scale, tiles: f64) -> f64 {
    tiles * TILE * scale.factor()
}

#[test]
fn a_silly_scaling_factor_is_refused() {
    // Each of these can arrive from the command line or a text field, so each is an ordinary case,
    // not a hostile one.
    for silly in [
        "0", "-1", "-0.5", "1000", "4.1", "0.49", "nonsense", "", " ", "1,5", "NaN", "inf",
    ] {
        let refused = Scale::read(silly);
        assert!(
            refused.is_err(),
            "the scaling factor {silly:?} was taken and should not have been"
        );
        // The words name what was given and nothing of the route it came by, because they answer
        // the settings menu as well as the command line. What the screen is at instead differs by
        // route, and the command line's words are tested with the command line.
        let words = refused.unwrap_err().to_string();
        assert!(
            words.contains(silly.trim()) && !words.contains("--scale"),
            "the refusal of {silly:?} does not name it, or names the command line: {words}"
        );
    }
}

#[test]
fn a_sensible_scaling_factor_is_taken_exactly() {
    for (given, expected) in [
        ("1", 1.0),
        ("0.5", 0.5),
        ("4", 4.0),
        ("1.25", 1.25),
        (" 2 ", 2.0),
    ] {
        let taken = Scale::read(given).expect("a sensible factor");
        assert!(
            (taken.factor() - expected).abs() < f64::EPSILON,
            "{given:?} was read as {} rather than {expected}",
            taken.factor()
        );
    }
}

#[test]
fn a_run_of_tiles_is_exactly_the_tiles() {
    // The guarantee the grid rests on: a tile's padding is inside it, so no gutter is ever added
    // between tiles or taken off the end of a run.
    for factor in [0.5, 1.0, 1.25, 2.0, 4.0] {
        let scale = Scale::read(&factor.to_string()).expect("a sensible factor");
        for tiles in [1.0, 2.0, 3.0, 4.0, 8.0, 16.0] {
            let want = tiles * TILE * factor;
            assert!(
                (run(scale, tiles) - want).abs() < 1e-9,
                "a run of {tiles} tiles at {factor} is {} and should be {want}",
                run(scale, tiles)
            );
        }
    }
}

#[test]
fn the_window_scales_its_padding_and_not_its_border() {
    // With padding and border added as one scaled number, the window is too narrow for its own
    // tiles at every factor but 1, and the last column of a panel wraps. The error shows in a
    // screenshot rather than in the markup, so the arithmetic is asserted here.
    let one = Scale::read("1").expect("a sensible factor");
    let two = Scale::read("2").expect("a sensible factor");

    // Doubling the factor doubles everything except the border, so the width at a factor of 2 is
    // twice the width at 1, less one border.
    let doubled_but_for_the_border = one.window_width() * 2.0 - FIXED_FURNITURE;
    assert!(
        (two.window_width() - doubled_but_for_the_border).abs() < 1e-9,
        "at twice the factor the window is {} and should be {doubled_but_for_the_border}",
        two.window_width()
    );

    // The tiles inside it are exactly twice as wide.
    assert!((run(two, TILES_ACROSS) - run(one, TILES_ACROSS) * 2.0).abs() < 1e-9);
}

#[test]
fn the_window_holds_its_sixteen_tiles_at_every_factor() {
    // A window narrower than its tiles is the failure this arithmetic exists to prevent, so it is
    // checked at every factor, not only at 1.
    for factor in [0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0] {
        let scale = Scale::read(&factor.to_string()).expect("a sensible factor");
        assert!(
            scale.window_width() >= run(scale, TILES_ACROSS),
            "at {factor} the window is {} wide and its tiles need {}",
            scale.window_width(),
            run(scale, TILES_ACROSS)
        );
    }
}

/// A factor chosen from the settings menu arrives as a number, and is held to the same range as one
/// typed on the command line.
#[test]
fn a_silly_factor_given_as_a_number_is_refused() {
    for silly in [0.0, -1.0, 0.49, 4.1, 1000.0, f64::NAN, f64::INFINITY] {
        assert!(
            matches!(Scale::new(silly), Err(Refused::OutOfRange(_))),
            "the scaling factor {silly} was taken and should not have been"
        );
    }
    for sensible in [SMALLEST, 1.25, LARGEST] {
        let taken = Scale::new(sensible).expect("a sensible factor");
        assert!(
            (taken.factor() - sensible).abs() < f64::EPSILON,
            "{sensible} was taken as {}",
            taken.factor()
        );
    }
}

/// The scale the screen opens at, where nothing has been remembered, is a factor of 1.
#[test]
fn the_screen_opens_at_a_factor_of_one() {
    assert!((Scale::RESTING.factor() - 1.0).abs() < f64::EPSILON);
}
