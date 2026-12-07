//! The screen at two scaling factors: doubling the factor doubles everything on it, a question's
//! box and text included (`ST.SCREEN.02`).

use std::collections::BTreeMap;

use crate::allowed;
use crate::readings::readings;
use crate::screen::{Kind, Measured};

/// Doubling the scaling factor doubles every dimension.
///
/// `ST.SCREEN.02` criterion 2, which names the fault it exists to catch: a border does not scale
/// while the padding beside it does, so a layout built from one scaled number for both is wrong at
/// every factor except 1.
///
/// Both halves are checked: everything is twice the size, within the tolerance the table above
/// holds; and nothing kept its original size, which catches a rule still written in unscaled
/// pixels, such as a pair of switches staying 45 by 16 px while everything around it doubles.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_whole_screen_scales_together() {
    let drawn = readings();
    let (one, two) = (&drawn.small, &drawn.large);
    let at_two: BTreeMap<(Kind, &str), &Measured> = two
        .iter()
        .map(|row| ((row.kind, row.name.as_str()), row))
        .collect();

    let mut wrong: Vec<String> = Vec::new();
    let mut unchanged: Vec<String> = Vec::new();
    let mut compared = 0;
    for small in one.iter().filter(|row| row.drawn()) {
        let Some(large) = at_two.get(&(small.kind, small.name.as_str())) else {
            wrong.push(format!(
                "{} is on the screen at a factor of one and not at a factor of two",
                small.name
            ));
            continue;
        };
        compared += 1;
        for (from, to, what, bound) in [
            (small.x, large.x, "x", allowed::PLACE_AT_TWICE),
            (small.y, large.y, "y", allowed::PLACE_AT_TWICE),
            (small.wide, large.wide, "width", allowed::SIZE_AT_TWICE),
            (small.high, large.high, "height", allowed::SIZE_AT_TWICE),
        ] {
            let off = (to - 2.0 * from).abs();
            if off > bound {
                wrong.push(format!(
                    "{}'s {what} is {from:.2} at one and {to:.2} at two, which is {off:.2} from \
                     twice",
                    small.name
                ));
            }
        }
        // A position that did not move is not evidence: a control at the top left of the window is
        // at zero at both sizes, correctly. Only a size that stayed the same is a finding.
        if small.wide > 0.0 && (large.wide - small.wide).abs() < 0.01 {
            unchanged.push(format!(
                "{} is {:.2} across at both sizes",
                small.name, small.wide
            ));
        }
        if small.high > 0.0 && (large.high - small.high).abs() < 0.01 {
            unchanged.push(format!(
                "{} is {:.2} down at both sizes",
                small.name, small.high
            ));
        }
    }
    println!("{compared} things were compared at a factor of one and a factor of two");
    assert!(
        wrong.is_empty(),
        "not twice the size:\n  {}",
        wrong.join("\n  ")
    );
    assert!(
        unchanged.is_empty(),
        "kept its original size:\n  {}",
        unchanged.join("\n  ")
    );
}

/// What a question puts on the screen scales with the rest of the screen.
///
/// `ST.SCREEN.02`, and the promise `CAP.UI.LAYOUT` makes: every dimension scales together, so that
/// the screen at one factor is the screen at another, magnified.
///
/// This is separate from `the_whole_screen_scales_together` because that check compares the screen
/// as it opens, where no question is shown. A question whose text and margins were written in
/// unscaled pixels would be drawn, at a factor of two, in a box twice the size with its text at the
/// original size, and only a comparison with a question on both sides catches that.
///
/// What is compared is the box the question is drawn in and the text inside it, not the
/// full-window dimmer behind them: the dimmer is the window, so comparing it at two sizes compares
/// the window with itself. The measurement reports both, since a control the measurement cannot
/// see cannot be checked, however clearly the promise is written.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn everything_a_question_puts_up_scales_too() {
    let drawn = readings();
    let (one, two) = (&drawn.new_patch_edited, &drawn.new_patch_edited_large);
    let asked = |rows: &'static [Measured]| -> BTreeMap<String, &'static Measured> {
        rows.iter()
            .filter(|row| row.kind == Kind::Asked && row.drawn())
            .map(|row| (row.name.clone(), row))
            .collect()
    };
    let (small, large) = (asked(one.as_slice()), asked(two.as_slice()));

    // The question must have been on the screen, or this check passes by measuring nothing.
    assert!(
        !small.is_empty(),
        "no question was on the screen at a factor of one, so nothing was compared: the run \
         presses `osc-key-sync,new-patch`, which should raise the question before something \
         unsaved is thrown away"
    );

    let mut wrong: Vec<String> = Vec::new();
    for (name, from) in &small {
        let Some(to) = large.get(name) else {
            wrong.push(format!(
                "{name} is on the screen at a factor of one and not at a factor of two"
            ));
            continue;
        };
        for (was, now, what) in [
            (from.wide, to.wide, "width"),
            (from.high, to.high, "height"),
        ] {
            // A wrapped run of text is the one thing here whose width is not set by the grid, so
            // its width gets its own bound and its height does not. See
            // `allowed::WRAPPED_WIDTH_AT_TWICE`.
            let bound = if from.label == "words" && what == "width" {
                allowed::WRAPPED_WIDTH_AT_TWICE
            } else {
                allowed::SIZE_AT_TWICE
            };
            let off = (now - 2.0 * was).abs();
            if off > bound {
                wrong.push(format!(
                    "{name}'s {what} is {was:.2} at one and {now:.2} at two, which is {off:.2} \
                     from twice"
                ));
            }
        }
    }
    println!(
        "{} thing(s) a question puts on the screen were compared at both sizes",
        small.len()
    );
    assert!(
        wrong.is_empty(),
        "what a question puts on the screen did not scale with it:\n  {}",
        wrong.join("\n  ")
    );
}
