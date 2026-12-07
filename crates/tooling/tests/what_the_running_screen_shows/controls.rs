//! How the controls answer the pointer, the mouse wheel and the keyboard: one control selected at a
//! time, a wheel notch and an arrow key on every dial, Page Up and Shift against Up, LFO depth
//! faded, the right-click menu, connecting operators by dragging, and a coarse ratio's reading.

use std::collections::BTreeMap;

use crate::allowed;
use crate::readings::{readings, said};
use crate::screen::{Kind, Measured};

/// One control on the whole screen is in the selected state at a time.
///
/// `ST.SCREEN.01` criterion 7, and `CMP.UI`'s promise of the same name: only one control in the
/// whole interface is selected at any moment, rather than one per panel.
///
/// Every ring of every dial is chosen in turn, not two dials. Two would show only that those two do
/// not both light. Walking all of them shows it of every dial the screen has, and of whatever is
/// added later without this test being touched, which a check written against a list of names
/// would miss.
///
/// Both halves are checked, and the second keeps this honest: a screen where choosing never lights
/// anything would pass a check that only asked whether at most one is lit, because nothing is
/// trivially at most one. So the count after choosing must be exactly one, and the screen as it
/// opens must have none.
///
/// What this does not cover: a connection in the algorithm diagram keeps a selected state of its
/// own that choosing a dial does not clear. `CMP.UI.DIAL` does not count a connection as a control.
/// The measurement reports a chosen connection, so if a connection comes to count as one, this test
/// fails as soon as the two states can coexist, without being rewritten.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn only_one_control_is_selected_at_a_time() {
    let drawn = readings();

    let selected = |rows: &[Measured]| -> Vec<String> {
        rows.iter()
            .filter(|row| row.kind == Kind::Selected)
            .map(|row| row.label.clone())
            .collect()
    };

    let opens_with = selected(&drawn.small);
    assert!(
        opens_with.is_empty(),
        "the instrument opens with {} control(s) already in the selected state — {} — and it \
         should open with none",
        opens_with.len(),
        opens_with.join(", ")
    );

    let after = selected(&drawn.every_ring_chosen);
    assert_eq!(
        after.len(),
        1,
        "every ring of every dial was chosen one after another, and {} control(s) are in the \
         selected state at the end — {}. The screen promises exactly one: choosing a control \
         unchooses whatever was chosen before it, anywhere on the screen",
        after.len(),
        if after.is_empty() {
            "none".to_owned()
        } else {
            after.join(", ")
        }
    );
    println!(
        "every ring of every dial was chosen in turn and exactly one control is lit at the end: {}",
        after[0]
    );
}

/// A coarse ratio that is a fraction reads as a ratio, to three places, and is shown whole in its
/// reading, as every other reading on the screen is (`ST.SCREEN.04` criterion 1). The fault this
/// catches: 2/3 read "x0.6666666666666666", cut off by its box. That every coarse reading types
/// back as its own step is asserted by
/// `every_pitch_the_reference_instrument_can_hold_types_back_exactly`.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_fractional_coarse_ratio_reads_whole() {
    let drawn = readings();
    let coarse = drawn
        .coarse_typed
        .iter()
        .find(|row| row.kind == Kind::Reading && row.name == "Pitch 0")
        .expect("the Pitch control's coarse reading is reported");
    assert_eq!(
        coarse.label, "x0.667",
        "the coarse ratio 2/3 reads as a ratio to three places"
    );
    for (what, rows) in [
        ("as the instrument opens", &drawn.small),
        ("with the coarse ratio at 2/3", &drawn.coarse_typed),
    ] {
        assert!(
            rows.iter().any(|row| row.kind == Kind::Reading),
            "no reading is reported {what}, so nothing was checked"
        );
        let cut: Vec<String> = rows
            .iter()
            .filter(|row| row.kind == Kind::Reading && row.text_wide > row.fits_wide + 0.5)
            .map(|row| {
                format!(
                    "{} reads {:?}, {} px wide in a box {} px wide",
                    row.name, row.label, row.text_wide, row.fits_wide
                )
            })
            .collect();
        assert!(
            cut.is_empty(),
            "a reading is cut off by its box {what}: {}",
            cut.join("; ")
        );
    }
}

/// A drag from anywhere on an operator's box connects it, its two marks included, and a press on a
/// mark released without moving still does what the mark does.
///
/// `CAP.UI.ALGORITHM.WIRE`. The speaker and feedback marks cover most of each box, so if they took
/// a drag for themselves a connection could start only from what is left between them; and
/// connections must be wide enough to see and select.
///
/// Read as a pointer reaches: each step's events go to what lies under each point, so anything
/// covering part of a box takes the press as it would from a hand. Three operators are connected by
/// three drags: from a speaker onto a speaker, from a feedback mark onto the middle of a box, and
/// from the middle of a box onto a feedback mark. None of the three may toggle a speaker, so every
/// operator stays a carrier. Then a speaker is pressed and released 3 px from where it was pressed,
/// as a hand meaning to keep still does, and a feedback mark pressed and released without moving:
/// the speaker turns its operator off and selects it, and the feedback mark selects its own. The
/// 3 px test the drag threshold: with no threshold the press would be a drag and the speaker would
/// not toggle.
///
/// Every part of every box responds to the pointer over its whole area, with one operator and with
/// three connected, which is what a press or a drop there lands on; and every connection is drawn
/// on screen at least as wide as the bounds in `allowed`.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn an_operator_is_wired_by_a_drag_from_anywhere_on_its_box() {
    let drawn = readings();
    let wiring = |rows: &[Measured]| {
        said(rows, Kind::Wiring, "algorithm")
            .expect("the reading reports what the wiring picture says")
            .to_owned()
    };
    let dragged = wiring(&drawn.wired_by_dragging);
    assert!(
        dragged.starts_with("modulates 2-1 3-1 3-2; carriers 1 2 3;"),
        "three drags, from a speaker, a feedback mark and the middle of a box, each wire one operator \
         to another and switch nothing: the picture says {dragged:?}"
    );
    assert_eq!(
        wiring(&drawn.marks_tapped),
        "modulates ; carriers 1; in hand 1",
        "a speaker pressed and let go switches its operator off, and a feedback mark pressed and let \
         go picks its operator"
    );

    let mut parts = 0;
    for (what, rows) in [
        ("as the instrument opens", &drawn.small),
        ("with three operators wired", &drawn.wired_by_dragging),
    ] {
        for part in rows.iter().filter(|row| row.kind == Kind::Lands) {
            parts += 1;
            let (landed, tried) = part
                .label
                .split_once(" of ")
                .expect("a part says how many points of how many landed on it");
            assert_eq!(
                landed, tried,
                "{what}, a pointer on {} lands somewhere else at some of its points: {}",
                part.name, part.label
            );
        }
    }
    assert_eq!(
        parts, 12,
        "three parts of one box as it opens and of three boxes once wired are read"
    );

    let wires: Vec<&Measured> = drawn
        .wired_by_dragging
        .iter()
        .filter(|row| row.kind == Kind::Wire)
        .collect();
    assert_eq!(wires.len(), 3, "the three connections made are each read");
    for wire in wires {
        let width = |which: &str| -> f64 {
            wire.label
                .split("; ")
                .find_map(|part| part.strip_prefix(which))
                .and_then(|number| number.parse().ok())
                .unwrap_or_else(|| panic!("connection {} says how wide its {which}", wire.name))
        };
        let (line, band) = (width("line "), width("band "));
        println!(
            "connection {} is drawn {line:.2} pixels wide, in a band {band:.2} wide",
            wire.name
        );
        assert!(
            line >= allowed::WIRE_LINE_LEAST,
            "connection {} is drawn {line:.2} pixels wide, and the least is {}",
            wire.name,
            allowed::WIRE_LINE_LEAST
        );
        assert!(
            band >= allowed::WIRE_BAND_LEAST,
            "connection {} takes a press over {band:.2} pixels, and the least is {}",
            wire.name,
            allowed::WIRE_BAND_LEAST
        );
    }
}

/// One notch of the mouse wheel moves every ring of every dial on the screen, and the outer ring by
/// no more than a third of its range.
///
/// `CAP.UI.BAND`: one notch is one step on a band that steps and a hundredth of the range on one
/// that does not, and on the screen a notch moves the reading by at least one displayed step. A
/// dial the instrument quantises, as it does Polyphony to thirteen steps, drawn as a continuous
/// band would round a notch back and never move. A notch that threw a dial to the end of its range
/// would be wrong too: a third of the range is more than one step of any dial with four or more
/// steps, so the bound catches it. Every ring is read before and after one notch, the outer one
/// up, or down at the top of its range.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn one_notch_of_the_wheel_moves_every_dial() {
    let drawn = readings();
    let rows: Vec<&Measured> = drawn
        .every_dial_wheeled
        .iter()
        .filter(|row| row.kind == Kind::Wheeled)
        .collect();
    let outer = rows
        .iter()
        .filter(|row| row.name.ends_with(" ring 0"))
        .count();
    let inner = rows
        .iter()
        .filter(|row| row.name.ends_with(" ring 1"))
        .count();
    assert!(
        outer >= 50 && inner >= 40,
        "the reading covers the screen's dials, but only {outer} outer and {inner} inner rings \
         were wheeled"
    );
    let unmoved: Vec<String> = rows
        .iter()
        .filter(|row| {
            let mut sides = row.label.split(" -> ");
            sides.next() == sides.next()
        })
        .map(|row| format!("{} ({})", row.name, row.label))
        .collect();
    let thrown: Vec<String> = rows
        .iter()
        .filter(|row| row.name.ends_with(" ring 0") && (row.wide - row.x).abs() > 0.34)
        .map(|row| {
            format!(
                "{} ({}, {:.2} to {:.2})",
                row.name, row.label, row.x, row.wide
            )
        })
        .collect();
    assert!(
        unmoved.is_empty() && thrown.is_empty(),
        "one notch of the wheel left these rings where they were: {unmoved:?}; and moved these \
         dials more than a third of their travel: {thrown:?}"
    );
}

/// Up and Down in a dial's reading box step its ring as one notch of the wheel does, on every
/// dial that has a reading box.
///
/// `CAP.UI.BAND`: a reading box is a spin button, and a player who cannot use the wheel reaches
/// every setting with the keys instead. Every reading box the opening screen has on a dial's outer
/// two rings, the rings the wheel's readings turn, is pressed once, Up, or Down where its dial is
/// at the top, from a new instrument and in the order the wheel's readings turn the dials, so each
/// must read after the key exactly what it read after the wheel.
/// Equal rather than merely moved: a key that stepped two notches, or a tenth of the range on a
/// band that steps, would move the dial and still be wrong. Which boxes there are is read from the
/// screen, so a dial added later is covered without this test being touched.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn arrow_keys_step_every_dial_as_the_wheel_does() {
    let drawn = readings();
    let wheeled: BTreeMap<&str, &str> = drawn
        .every_dial_wheeled
        .iter()
        .filter(|row| row.kind == Kind::Wheeled)
        .map(|row| (row.name.as_str(), row.label.as_str()))
        .collect();
    let stepped: BTreeMap<&str, &str> = drawn
        .every_dial_arrowed
        .iter()
        .filter(|row| row.kind == Kind::Stepped)
        .map(|row| (row.name.as_str(), row.label.as_str()))
        .collect();
    // A reading box is reported as `<dial> <ring>`, and the ring a key moved as
    // `<dial> ring <ring>`. The outer two rings, which the wheel's readings cover.
    let boxes: Vec<String> = drawn
        .small
        .iter()
        .filter(|row| row.kind == Kind::Reading)
        .filter_map(|row| row.name.rsplit_once(' '))
        .filter(|(_dial, ring)| matches!(*ring, "0" | "1"))
        .map(|(dial, ring)| format!("{dial} ring {ring}"))
        .collect();
    assert!(
        boxes.len() >= 50,
        "the opening screen reports only {} reading boxes, too few to be every dial's",
        boxes.len()
    );

    let mut wrong: Vec<String> = Vec::new();
    for name in &boxes {
        let Some(label) = stepped.get(name.as_str()) else {
            wrong.push(format!(
                "{name} has a reading box and no key was pressed in it"
            ));
            continue;
        };
        let mut sides = label.split(" -> ");
        if sides.next() == sides.next() {
            wrong.push(format!("{name} did not move ({label})"));
        } else if wheeled.get(name.as_str()) != Some(label) {
            wrong.push(format!(
                "{name} read {label} by the key and {} by the wheel",
                wheeled.get(name.as_str()).unwrap_or(&"nothing")
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "one arrow key in a reading box did not do what one notch of the wheel does: {wrong:?}"
    );
}

/// Page Up moves a dial further than Up, and Shift+Up moves it less far than Up.
///
/// In a reading box Page Up is ten notches and Shift makes a key finer, as Shift does with the
/// wheel. Operator one's Modulation, a plain band, and Volume, a fader, are each pressed once with
/// each key from a new instrument. How far along its travel the outer ring went is compared for
/// Page Up, since a measured row holds a place to two decimals and ten notches show at that.
/// Shift's finer notch is a tenth of a plain one, which a place to two decimals cannot show, so
/// for Modulation it is judged by the reading, which shows four decimals: Shift+Up must change it,
/// and by less than Up does. Volume is held on steps about 1.5 dB apart, so a finer notch is held
/// back where it was, with the wheel as with the key; it is asserted only to move no further than
/// Up.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn page_up_moves_further_than_up_and_shift_no_further() {
    let drawn = readings();
    let stepped = |rows: &[Measured], dial: &str| -> Measured {
        let name = format!("{dial} ring 0");
        rows.iter()
            .find(|row| row.kind == Kind::Stepped && row.name == name)
            .cloned()
            .unwrap_or_else(|| panic!("no key was pressed in {dial}'s reading box"))
    };
    // A stepped row keeps the ring's place along its travel before the key as its left edge, and
    // after it as its width; its label is the reading before and after, `before -> after`.
    let travelled = |row: &Measured| row.wide - row.x;
    let reading_moved = |row: &Measured| -> f64 {
        let (before, after) = row
            .label
            .split_once(" -> ")
            .expect("a stepped row's label is its reading before and after");
        let number = |text: &str| -> f64 {
            text.trim()
                .parse()
                .unwrap_or_else(|_| panic!("{text:?} is not a number"))
        };
        number(after) - number(before)
    };
    for dial in ["Modulation", "master-volume"] {
        let up = stepped(drawn.arrowed_up.as_slice(), dial);
        let page = stepped(drawn.arrowed_page_up.as_slice(), dial);
        let shift = stepped(drawn.arrowed_shift_up.as_slice(), dial);
        assert!(
            travelled(&up) > 0.0,
            "Up moved {dial} by {:.2} of its travel, not up",
            travelled(&up)
        );
        assert!(
            travelled(&page) > travelled(&up),
            "Page Up moved {dial} by {:.2} of its travel and Up by {:.2}; Page Up must go further",
            travelled(&page),
            travelled(&up)
        );
        assert!(
            (0.0..=travelled(&up)).contains(&travelled(&shift)),
            "Shift+Up moved {dial} by {:.2} of its travel and Up by {:.2}; Shift+Up must move it no \
             further than Up, and never down",
            travelled(&shift),
            travelled(&up)
        );
    }
    let up = reading_moved(&stepped(drawn.arrowed_up.as_slice(), "Modulation"));
    let shift = reading_moved(&stepped(drawn.arrowed_shift_up.as_slice(), "Modulation"));
    assert!(
        shift > 0.0 && shift < up,
        "Shift+Up moved Modulation's reading by {shift:.4} and Up by {up:.4}; Shift+Up must move it, \
         and by less than Up"
    );
}

/// LFO depth is faded while the LFO's Level is 0, after every kind of redraw.
///
/// The operator panels are rebuilt whenever another operator is selected, so a fading decided
/// before the keyboard level scaling row is built would be lost. Read on the opening screen, where
/// a new patch's LFO Level is 0, and after an operator is added and another selected, which
/// rebuilds the panels twice; and read unfaded once the LFO's Level is turned up, so a dial that is
/// always faded cannot pass.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn lfo_depth_is_faded_after_every_redraw_while_the_lfo_level_is_nought() {
    let drawn = readings();
    for (screen, rows) in [
        ("on the opening screen", &drawn.small),
        ("after operators are taken in hand", &drawn.marks_tapped),
    ] {
        let level = rows
            .iter()
            .find(|row| {
                row.kind == Kind::Dial && row.label == "Level" && row.within.starts_with("LFO ")
            })
            .map(|row| row.label.clone());
        assert!(
            level.is_some(),
            "{screen}, the LFO's Level dial is measured"
        );
        assert!(
            rows.iter()
                .any(|row| row.kind == Kind::Faded && row.label == "LFO depth"),
            "{screen}, LFO depth is not faded while the LFO's Level is 0"
        );
    }
    // And not faded once the LFO's Level is up, or a dial that is always faded would pass.
    assert!(
        !drawn
            .lfo_level_raised
            .iter()
            .any(|row| row.kind == Kind::Faded && row.label == "LFO depth"),
        "with the LFO's Level turned up, LFO depth is still faded"
    );
}

/// A right-click opens no context menu, except in a text box.
///
/// The web view's own context menu (Back, Forward, Stop, Reload) must not appear, since Reload
/// discards the page's state. A search box keeps it, for Cut, Copy and Paste. Read on the screen as
/// it opens: the page reports whether it refused a right-click on a dial, in the upper search box
/// and on the Split slider.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_right_click_opens_no_menu_but_in_a_text_box() {
    let drawn = readings();
    assert_eq!(
        said(&drawn.small, Kind::RightClick, "a dial"),
        Some("no menu"),
        "a right-click on a dial opens no menu"
    );
    assert_eq!(
        said(&drawn.small, Kind::RightClick, "upper-search"),
        Some("menu"),
        "a right-click in the upper search box keeps the menu, for Cut, Copy and Paste"
    );
    // The Split slider is an input element but takes no typing, so it opens no menu either.
    assert_eq!(
        said(&drawn.small, Kind::RightClick, "split slider"),
        Some("no menu"),
        "a right-click on the Split slider opens no menu"
    );
}
