//! The screen's layout: the grid, the space around each control, words inside their buttons, the
//! names of choices, what a press opens, the window's size, and something drawn in every control
//! (`CAP.UI.LAYOUT`).

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use phaisor_test_support::Scratch;
use phaisor_tooling::convert::to_count;
use phaisor_tooling::inspect::Region;

use crate::readings::readings;
use crate::screen::{self, Kind, Measured, PATIENCE};
use crate::{PADDING, TILE, allowed};

/// How far a length is from the nearest whole number of tiles of size `tile`.
fn off_the_grid(length: f64, tile: f64) -> f64 {
    let tiles = length / tile;
    (tiles - tiles.round()).abs() * tile
}

/// Every control occupies a whole number of tiles, and starts on one.
///
/// `ST.SCREEN.01` criterion 1, whose two halves are separate faults. A control that is not a whole
/// number of tiles across has been sized by its contents; a control that is a whole number of
/// tiles and starts between two of them has been pushed sideways by something above it. The second
/// can push a whole column off its panel, and reading the markup would not show it.
///
/// Where each group's grid begins is taken from the group itself, as the leftmost and topmost tile
/// in it, rather than from a number written here. A group's own border and padding are not the
/// grid's business, and arithmetic about them in this test would make it agree with the stylesheet
/// rather than check it.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn every_tile_sits_on_the_grid() {
    let drawn = readings();
    let one = &drawn.small;
    let mut wrong: Vec<String> = Vec::new();
    for row in one
        .iter()
        .filter(|row| row.kind == Kind::Tile && row.drawn())
    {
        for (length, way) in [(row.wide, "across"), (row.high, "down")] {
            let off = off_the_grid(length, TILE);
            if off > allowed::OFF_THE_GRID {
                wrong.push(format!(
                    "{} is {length:.2} {way}, which is {off:.2} from a whole number of tiles",
                    row.name
                ));
            }
        }
    }

    let mut by_group: BTreeMap<&str, Vec<&Measured>> = BTreeMap::new();
    for row in one
        .iter()
        .filter(|row| row.kind == Kind::Tile && row.drawn())
    {
        by_group.entry(&row.within).or_default().push(row);
    }
    for (group, tiles) in &by_group {
        let left = tiles.iter().map(|row| row.x).fold(f64::MAX, f64::min);
        let top = tiles.iter().map(|row| row.y).fold(f64::MAX, f64::min);
        for row in tiles {
            for (from, way) in [(row.x - left, "across"), (row.y - top, "down")] {
                let off = off_the_grid(from, TILE);
                if off > allowed::OFF_THE_GRID {
                    wrong.push(format!(
                        "{} starts {from:.2} {way} from the first tile in {group}, which is \
                         {off:.2} off the grid",
                        row.name
                    ));
                }
            }
        }
    }
    let counted = one
        .iter()
        .filter(|row| row.kind == Kind::Tile && row.drawn())
        .count();
    println!("{counted} controls occupy tiles, and every one of them is on the grid");
    assert!(
        counted > 0,
        "no tile was reported on the opening screen, so nothing was checked"
    );
    assert!(wrong.is_empty(), "off the grid:\n  {}", wrong.join("\n  "));
}

/// A group holding more controls than fit across it sends what does not fit to the next row, whole.
///
/// `ST.SCREEN.01` criterion 4, which the story calls the boundary criterion: a layout that works
/// only when everything happens to fit is not a layout. No group on the screen is too wide, so the
/// run takes one column away from the Performance group (`narrow:` in the page's list of presses,
/// which changes the two classes a group's width is written with and nothing else), and this
/// compares that group with the same group on the screen as it opens.
///
/// "Whole" means the story's own list: not clipped, not shrunk, not pushed outside the panel. Each
/// tile is the size it was; each lies inside the group and the group inside its panel; each
/// control lies inside its tile; and the group reaches at least a tile lower than it did, which is
/// the next row down.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_group_too_wide_for_its_panel_wraps_whole() {
    let drawn = readings();
    let before = tiles_in(&drawn.small, NARROWED_GROUP);
    let after = tiles_in(&drawn.narrowed, NARROWED_GROUP);
    let (was, group) = (
        group_in(&drawn.small, NARROWED_GROUP),
        group_in(&drawn.narrowed, NARROWED_GROUP),
    );
    let panel = drawn
        .narrowed
        .iter()
        .find(|row| row.kind == Kind::Panel && row.label == group.within)
        .expect("the group's panel is on the screen");
    let slack = allowed::OFF_THE_GRID;

    assert!(
        (was.wide - group.wide - TILE).abs() <= slack,
        "the group was {:.2} wide and is {:.2} after narrowing, not one tile less — the run did not \
         narrow it, so this proves nothing",
        was.wide,
        group.wide
    );
    assert!(
        !before.is_empty() && before.len() == after.len(),
        "the group held {} tiles and holds {} after narrowing",
        before.len(),
        after.len()
    );

    let mut wrong = not_wrapped_whole(&before, &after, group, panel, &drawn.narrowed);
    if lowest(&after) < lowest(&before) + TILE - slack {
        wrong.push(format!(
            "the group reaches down to {:.0}, as it did before narrowing ({:.0}): nothing went to \
             the next row",
            lowest(&after),
            lowest(&before)
        ));
    }
    println!(
        "narrowed from {:.0} to {:.0} across, the group's {} tiles reach {:.0} down against {:.0}",
        was.wide,
        group.wide,
        after.len(),
        lowest(&after),
        lowest(&before)
    );
    assert!(
        wrong.is_empty(),
        "not wrapped whole:\n  {}",
        wrong.join("\n  ")
    );
}

/// The group the narrowed reading takes a column from.
const NARROWED_GROUP: &str = "Performance";

/// The tiles drawn in one group, by name.
fn tiles_in<'a>(readings: &'a [Measured], group: &str) -> BTreeMap<&'a str, &'a Measured> {
    readings
        .iter()
        .filter(|row| row.kind == Kind::Tile && row.within == group && row.drawn())
        .map(|row| (row.name.as_str(), row))
        .collect()
}

/// A group as one reading reports it.
fn group_in<'a>(readings: &'a [Measured], group: &str) -> &'a Measured {
    readings
        .iter()
        .find(|row| row.kind == Kind::Group && row.name == group)
        .unwrap_or_else(|| panic!("the {group} group is on the screen"))
}

/// Whether `inner` lies inside `outer`, to within [`allowed::OFF_THE_GRID`].
fn inside(inner: &Measured, outer: &Measured) -> bool {
    let slack = allowed::OFF_THE_GRID;
    inner.x >= outer.x - slack
        && inner.y >= outer.y - slack
        && inner.x + inner.wide <= outer.x + outer.wide + slack
        && inner.y + inner.high <= outer.y + outer.high + slack
}

/// How far down the lowest of these tiles reaches.
fn lowest(tiles: &BTreeMap<&str, &Measured>) -> f64 {
    tiles
        .values()
        .map(|row| row.y + row.high)
        .fold(f64::MIN, f64::max)
}

/// What is not whole about a narrowed group: a tile shrunk from its size `before`, or outside the
/// group; the group outside its panel; or a control outside its tile.
fn not_wrapped_whole(
    before: &BTreeMap<&str, &Measured>,
    after: &BTreeMap<&str, &Measured>,
    group: &Measured,
    panel: &Measured,
    narrowed: &[Measured],
) -> Vec<String> {
    let slack = allowed::OFF_THE_GRID;
    let mut wrong: Vec<String> = Vec::new();
    for (name, now) in after {
        let then = before[name];
        if (now.wide - then.wide).abs() > slack || (now.high - then.high).abs() > slack {
            wrong.push(format!(
                "{name} was {:.0} by {:.0} and is {:.0} by {:.0}: shrunk",
                then.wide, then.high, now.wide, now.high
            ));
        }
        if !inside(now, group) {
            wrong.push(format!(
                "{name} at {:.0},{:.0} ({:.0} by {:.0}) is not inside the group",
                now.x, now.y, now.wide, now.high
            ));
        }
    }
    if !inside(group, panel) {
        wrong.push(format!(
            "the group is pushed outside the {} panel",
            panel.label
        ));
    }
    for control in narrowed.iter().filter(|row| {
        matches!(row.kind, Kind::Button | Kind::Dial)
            && row.drawn()
            && after.contains_key(row.within.as_str())
    }) {
        if !inside(control, after[control.within.as_str()]) {
            wrong.push(format!("{} has left its tile", control.name));
        }
    }
    wrong
}

/// Nothing is crowded against its neighbour.
///
/// `ST.SCREEN.01` criterion 2, checked two ways. Every tile has the same padding inside it, so each
/// control must be at least that far inside its tile, from which it follows that two controls in
/// neighbouring tiles are twice the padding apart. That says nothing about two controls in one
/// tile, so the gap between every pair of neighbouring controls in one group is measured as well.
/// A row's buttons are drawn at seven tenths of their half-tile cells, which leaves 14.4 px between
/// two of them and passes.
///
/// It also counts the controls that are in no tile at all, the same criterion read the other way: a
/// control outside every tile has no padding to keep.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn nothing_is_crowded_against_its_neighbour() {
    let drawn = readings();
    let one = &drawn.small;
    let (mut wrong, loose_names) = inside_the_padding(one);
    // The gap between two neighbouring controls in one group, measured directly, since the rule
    // above says nothing about two controls sharing a tile; the criterion asks for twice the
    // padding. The settings popup is read open as well, because the criterion says anywhere on the
    // screen and its controls are not drawn while it is closed. With the popup open, only the
    // popup's own groups are read; everything behind it is the opening screen again and is read
    // once.
    let opening: BTreeSet<&str> = one
        .iter()
        .filter(|row| row.kind == Kind::Group && row.drawn())
        .map(|row| row.name.as_str())
        .collect();
    let (on_the_screen, pairs_on_the_screen) =
        crowded_pairs("the opening screen", one, &BTreeSet::new());
    let (in_the_popup, pairs_in_the_popup) =
        crowded_pairs("the settings popup", &drawn.cog_open, &opening);
    wrong.extend(on_the_screen);
    wrong.extend(in_the_popup);
    let loose = loose_names.len();
    println!(
        "{loose} drawn controls are in no tile at all: {}",
        loose_names.join(", ")
    );
    println!(
        "{pairs_on_the_screen} pairs of neighbouring controls in one group were measured apart on \
         the opening screen, and {pairs_in_the_popup} in the settings popup"
    );
    assert!(
        pairs_on_the_screen > 0 && pairs_in_the_popup > 0,
        "a reading with no pair of neighbouring controls checks nothing: {pairs_on_the_screen} \
         pairs were measured on the opening screen and {pairs_in_the_popup} in the settings popup"
    );
    assert!(wrong.is_empty(), "crowded:\n  {}", wrong.join("\n  "));
    assert!(
        loose <= allowed::OUTSIDE_ANY_TILE,
        "{loose} drawn controls are in no tile, and {} were expected: {}. This is a ratchet: it \
         comes down as a control moves into a tile, and it never goes up without a reason written \
         beside it.",
        allowed::OUTSIDE_ANY_TILE,
        loose_names.join(", ")
    );
}

/// The Algorithm group's column of eight actions, the one exception to the gap between two
/// controls: they stand one padding apart.
const ACTIONS: [&str; 8] = [
    "New", "Save", "Rename", "Delete", "Add", "Clone", "Reset", "Remove",
];

/// Every control closer to an edge of its tile than the tile's padding, and the names of the
/// controls drawn in no tile at all.
///
/// The controls outside every tile are named, not merely counted, so that when the ratchet they
/// are held to is met or missed a reader can see which controls moved. Sliders are counted as
/// controls. The split slider is the one the criterion leaves out of the tiles, by name, with the
/// two patch lists beside it; any other slider outside a tile is counted.
fn inside_the_padding(one: &[Measured]) -> (Vec<String>, Vec<String>) {
    let tiles: BTreeMap<&str, &Measured> = one
        .iter()
        .filter(|row| row.kind == Kind::Tile)
        .map(|row| (row.name.as_str(), row))
        .collect();
    let mut wrong: Vec<String> = Vec::new();
    let mut loose_names: Vec<String> = Vec::new();
    for row in one.iter().filter(|row| {
        matches!(row.kind, Kind::Button | Kind::Dial | Kind::Slider)
            && row.drawn()
            && !(row.kind == Kind::Slider && row.label == "Split")
    }) {
        let Some(tile) = tiles.get(row.within.as_str()).filter(|tile| tile.drawn()) else {
            loose_names.push(row.name.clone());
            continue;
        };
        for (gap, side) in [
            (row.x - tile.x, "left"),
            (tile.x + tile.wide - row.x - row.wide, "right"),
            (row.y - tile.y, "top"),
            (tile.y + tile.high - row.y - row.high, "bottom"),
        ] {
            if gap < PADDING - allowed::OFF_THE_GRID {
                wrong.push(format!(
                    "{} sits {gap:.2} from the {side} of {}, and the padding is {PADDING}",
                    row.name, row.within
                ));
            }
        }
    }
    (wrong, loose_names)
}

/// Every pair of neighbouring controls in one group closer together than [`least_gap`] allows, on
/// one reading, and how many pairs were measured. The groups in `passed_over` are not read.
fn crowded_pairs(
    screen: &str,
    readings: &[Measured],
    passed_over: &BTreeSet<&str>,
) -> (Vec<String>, usize) {
    let group_of: BTreeMap<&str, &str> = readings
        .iter()
        .filter(|row| row.kind == Kind::Tile)
        .map(|row| (row.name.as_str(), row.within.as_str()))
        .collect();
    let controls: Vec<(&Measured, &str)> = readings
        .iter()
        .filter(|row| matches!(row.kind, Kind::Button | Kind::Dial | Kind::Slider) && row.drawn())
        .filter_map(|row| group_of.get(row.within.as_str()).map(|group| (row, *group)))
        .collect();
    let mut wrong: Vec<String> = Vec::new();
    let mut pairs = 0;
    for (at, (a, group)) in controls.iter().enumerate() {
        for (b, other) in &controls[at + 1..] {
            if group != other || passed_over.contains(group) {
                continue;
            }
            let Some(gap) = gap_between(a, b) else {
                continue;
            };
            pairs += 1;
            let least = least_gap(a, b);
            if gap < least - allowed::OFF_THE_GRID {
                wrong.push(format!(
                    "on {screen}, {} and {} are {gap:.2} apart, and the least allowed is {least}",
                    a.name, b.name
                ));
            }
        }
    }
    (wrong, pairs)
}

/// The space between two neighbouring controls, or `None` where they are not neighbours. Two
/// controls are neighbours when they overlap along one axis and not along the other.
fn gap_between(a: &Measured, b: &Measured) -> Option<f64> {
    let across = (a.x + a.wide).min(b.x + b.wide) - a.x.max(b.x);
    let down = (a.y + a.high).min(b.y + b.high) - a.y.max(b.y);
    if down > 0.0 {
        Some((b.x - a.x - a.wide).max(a.x - b.x - b.wide))
    } else if across > 0.0 {
        Some((b.y - a.y - a.high).max(a.y - b.y - b.high))
    } else {
        None
    }
}

/// The least gap allowed between two neighbouring controls in one group: twice the padding, or one
/// padding between two of the Algorithm group's [`ACTIONS`] in one tile.
fn least_gap(a: &Measured, b: &Measured) -> f64 {
    let in_the_column = |row: &Measured| {
        row.within.starts_with("Algorithm ") && ACTIONS.contains(&row.label.as_str())
    };
    if in_the_column(a) && in_the_column(b) && a.within == b.within {
        PADDING
    } else {
        2.0 * PADDING
    }
}

/// Every button's text lies inside it.
///
/// `ST.SCREEN.01` criterion 5. It is checked by machine because a word that runs out of its button
/// and across its neighbour is easily missed by eye in a screenshot.
///
/// The space the contents need is compared with the space they were given, never with the button's
/// size on screen. A button shrinks itself to make the gap between it and the next, so comparing
/// across the two would report every button here as broken.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn no_word_leaves_its_button() {
    let drawn = readings();
    let one = &drawn.small;
    let mut wrong: Vec<String> = Vec::new();
    let mut counted = 0;
    for row in one
        .iter()
        .filter(|row| row.kind == Kind::Button && row.drawn() && row.fits_wide > 0.0)
    {
        counted += 1;
        if row.text_wide > row.fits_wide + allowed::OFF_THE_GRID {
            wrong.push(format!(
                "\"{}\" needs {:.2} across and has {:.2}",
                row.name, row.text_wide, row.fits_wide
            ));
        }
        if row.text_high > row.fits_high + allowed::OFF_THE_GRID {
            wrong.push(format!(
                "\"{}\" needs {:.2} down and has {:.2}",
                row.name, row.text_high, row.fits_high
            ));
        }
    }
    println!("{counted} buttons are drawn, and every word is inside its own button");
    assert!(
        counted > 0,
        "no button with words was reported on the opening screen, so nothing was checked"
    );
    assert!(
        wrong.is_empty(),
        "words leaving their buttons:\n  {}",
        wrong.join("\n  ")
    );
}

/// The rows of icon buttons that show no label beside them, by design: the LFO's waveforms, and
/// keyboard level scaling's two rows of curves. Each button's tooltip still names its
/// choice. `the_lfo_shapes_and_the_keyboard_curves_show_no_words` asserts it;
/// `every_icon_choice_shows_its_name` leaves them out.
const UNNAMED_RUNS: [&str; 3] = [
    "lfo-shapes",
    "keyboard-shapes-below",
    "keyboard-shapes-above",
];

/// Every row of icon buttons on the screen names its choice in words, except the three exempted.
///
/// `ST.SCREEN.04` criterion 1: every setting shows its value as a number or a named choice. The
/// portamento modes and the mod wheel's destinations are icons, and a lit icon is neither. The
/// LFO's waveforms and the keyboard curves are left out (`UNNAMED_RUNS`).
///
/// The label is compared with the lit buttons, both as the page reports them: each row's label must
/// be the names of its lit buttons, joined with " + " where several are lit, and must lie inside
/// its own box. Read on the opening screen and again after three rows are changed, two of them
/// named, so a label that said whatever was lit when the screen was built would fail the second
/// reading.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn every_icon_choice_shows_its_name() {
    let drawn = readings();
    let mut wrong: Vec<String> = Vec::new();
    let mut named: Vec<String> = Vec::new();
    for (screen, readings) in [
        ("on the opening screen", &drawn.small),
        ("after three changes", &drawn.choices_changed),
    ] {
        let mut runs = 0;
        let mut judged = 0;
        for run in readings
            .iter()
            .filter(|row| row.kind == Kind::Chosen && row.drawn())
        {
            runs += 1;
            if UNNAMED_RUNS.contains(&run.within.as_str()) {
                continue;
            }
            judged += 1;
            let lit: Vec<&str> = readings
                .iter()
                .filter(|row| row.kind == Kind::Lit && row.within == run.within)
                .map(|row| row.label.as_str())
                .collect();
            if run.label.is_empty() {
                wrong.push(format!("{screen}, {} shows no name", run.within));
            } else if !lit.is_empty() && run.label != lit.join(" + ") {
                wrong.push(format!(
                    "{screen}, {} reads \"{}\" and has \"{}\" lit",
                    run.within,
                    run.label,
                    lit.join(" + ")
                ));
            }
            if run.text_wide > run.fits_wide + allowed::OFF_THE_GRID
                || run.text_high > run.fits_high + allowed::OFF_THE_GRID
            {
                wrong.push(format!(
                    "{screen}, \"{}\" needs {:.2} by {:.2} and has {:.2} by {:.2}",
                    run.label, run.text_wide, run.text_high, run.fits_wide, run.fits_high
                ));
            }
            named.push(format!("{}: {}", run.within, run.label));
        }
        // Five rows of icons are on the screen as it opens, and a reading that found none would
        // pass everything above while checking nothing. Two of them are named, portamento and the
        // mod wheel, and both must have been judged.
        if runs < 5 {
            wrong.push(format!(
                "{screen}, {runs} runs of picture buttons were found, and there are five"
            ));
        }
        if judged < 2 {
            wrong.push(format!(
                "{screen}, {judged} named runs of picture buttons were judged, and there are two"
            ));
        }
    }
    // The two presses on named rows landed, or the second reading shows nothing. The third, on the
    // LFO's waveforms, is checked by `the_lfo_shapes_and_the_keyboard_curves_show_no_words`.
    for (run, expected) in [
        ("glide", "Legato portamento"),
        ("mod-destinations", "LFO Pitch + Volume"),
    ] {
        let found = drawn
            .choices_changed
            .iter()
            .find(|row| row.kind == Kind::Chosen && row.within == run)
            .map(|row| row.label.as_str());
        if found != Some(expected) {
            wrong.push(format!(
                "after three changes, {run} reads {found:?} and should read \"{expected}\""
            ));
        }
    }
    println!("{}", named.join("\n"));
    assert!(
        wrong.is_empty(),
        "choices not named:\n  {}",
        wrong.join("\n  ")
    );
}

/// The LFO's waveforms and keyboard level scaling's curves show no label beside their buttons, and
/// each button's tooltip still names its choice: the two exceptions `ST.SCREEN.04` criterion 1
/// records.
///
/// Read on the opening screen and after the LFO is set to Sine, which its lit button must show, so
/// a press that did not land cannot pass for a row with nothing to say. The label is empty and
/// takes no room; an empty element left in the page with no width would also pass, and a player
/// could not tell the two apart.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_lfo_shapes_and_the_keyboard_curves_show_no_words() {
    let drawn = readings();
    let mut wrong: Vec<String> = Vec::new();
    for (screen, readings) in [
        ("on the opening screen", &drawn.small),
        ("after the LFO is set to Sine", &drawn.choices_changed),
    ] {
        for run in UNNAMED_RUNS {
            match readings
                .iter()
                .find(|row| row.kind == Kind::Chosen && row.within == run)
            {
                None => wrong.push(format!("{screen}, {run} is not reported")),
                Some(found) if !found.drawn() => {
                    wrong.push(format!("{screen}, {run} is not on the screen"));
                }
                Some(found) => {
                    if !found.label.is_empty() || found.text_wide > 0.0 || found.fits_wide > 0.0 {
                        wrong.push(format!(
                            "{screen}, {run} shows \"{}\" in words {:.2} wide",
                            found.label, found.fits_wide
                        ));
                    }
                }
            }
            let hovers: Vec<&Measured> = readings
                .iter()
                .filter(|row| row.kind == Kind::Hover && row.name.starts_with(&format!("{run} ")))
                .collect();
            let expected = if run == "lfo-shapes" { 6 } else { 4 };
            if hovers.len() != expected {
                wrong.push(format!(
                    "{screen}, {run} has {} buttons with hover text, and has {expected} buttons",
                    hovers.len()
                ));
            }
            for hover in hovers {
                let choice = hover.name[run.len()..].trim();
                let choice = choice.split(", ").next().unwrap_or_default();
                if choice.is_empty() || !hover.label.contains(choice) {
                    wrong.push(format!(
                        "{screen}, {run}'s button {choice:?} has the hover text \"{}\"",
                        hover.label
                    ));
                }
            }
        }
    }
    let lit: Vec<&str> = drawn
        .choices_changed
        .iter()
        .filter(|row| row.kind == Kind::Lit && row.within == "lfo-shapes")
        .map(|row| row.label.as_str())
        .collect();
    if lit != ["Sine"] {
        wrong.push(format!(
            "after the LFO is set to Sine, its lit button is {lit:?}, so the press did not land"
        ));
    }
    assert!(
        wrong.is_empty(),
        "words beside the LFO's shapes or the keyboard's curves:\n  {}",
        wrong.join("\n  ")
    );
}

/// A control that opens something opens all of it, and all of it is visible.
///
/// Something opened over the screen, such as a popup or a drop-down list, is drawn by the page and
/// extends beyond the tile its control is in. Every tile on this screen clips what leaves it,
/// deliberately, because a control overflowing its tile is a fault. So what opens can be clipped to
/// a sliver with nothing failing or warning, and only a person clicking it would see. The readings
/// here open the algorithm picker, the settings popup and the Defaults question; no drop-down list
/// is opened here.
///
/// What makes it checkable is that the page reports what can be seen, not what was drawn. An
/// element's own box is what everything else here measures, and for something drawn over the
/// screen it is the wrong number: the box gives the full size while a player sees a sliver. The
/// page intersects the box with every ancestor that clips its overflow, and with the window, and
/// reports the remainder.
///
/// Both halves matter, and the second keeps this honest: a press that opens nothing would pass a
/// check that only asked whether what opened was visible, because nothing is trivially all
/// visible. So the press must open something first.
///
/// It drives controls by name, never by position: a recorded position goes stale when the screen
/// is rebuilt, and a press at the wrong place still produces a measurement.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn what_a_press_opens_can_actually_be_seen() {
    let drawn = readings();
    for (pressed, reading) in [
        ("the algorithm picker", &drawn.presets_open),
        ("the cog", &drawn.cog_open),
        // The question Defaults puts is drawn over the open popup, so both are read.
        ("Defaults in the settings popup", &drawn.defaults_asked),
    ] {
        let opened: Vec<&Measured> = reading
            .iter()
            .filter(|row| row.kind == Kind::Revealed)
            .collect();
        assert!(
            !opened.is_empty(),
            "pressing {pressed} opened nothing at all — the screen reports no popup, so either the \
             control did not answer the press or what it opens is not drawn"
        );
        for row in &opened {
            // A tenth of a pixel, not zero. A browser reports fractional pixels once a scaling
            // factor other than 1 applies, and a popup a hundredth of a pixel outside its window is
            // not a visible fault.
            let short_across = row.wide - row.fits_wide;
            let short_down = row.high - row.fits_high;
            assert!(
                short_across < 0.1 && short_down < 0.1,
                "pressing {pressed} opened {} at {:.0} by {:.0}, and only {:.0} by {:.0} of it can \
                 be seen — something between it and the window is hiding the rest, which is what \
                 made every drop-down on this screen look broken",
                row.label,
                row.wide,
                row.high,
                row.fits_wide,
                row.fits_high,
            );
        }
        println!(
            "pressing {pressed} opened {} thing(s), all of them wholly visible",
            opened.len()
        );
    }
}

/// The window refuses to be resized.
///
/// `ST.SCREEN.02`'s first criterion. The screen is a fixed size, since its content does not
/// resize.
///
/// It asks the running window whether it can be resized, and fails if it says yes. It does not
/// drag an edge, because there is no edge to drag: the virtual display these tests run on has no
/// window manager, so there is nothing to make the request and nothing to refuse it.
///
/// It is not a reading of `tauri.conf.json`. A setting that says a window is fixed and a window
/// that is actually fixed are two different facts, and a configuration change can fail to reach
/// the screen. This asks the window that is on the screen.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_window_refuses_to_be_resized() {
    let drawn = readings();
    let said: Vec<&Measured> = drawn
        .small
        .iter()
        .filter(|row| row.kind == Kind::Window && row.name == "window resizable")
        .collect();
    assert_eq!(
        said.len(),
        1,
        "the running window must say once whether it can be resized, and it said {} times",
        said.len()
    );
    assert_eq!(
        said[0].label, "no",
        "the running window says it can be resized, so a person could drag its edge on a desktop \
         that has one"
    );
}

/// Every control on the screen has something drawn inside it, read from a screenshot of the
/// running instrument rather than from its own report of where it drew.
///
/// Every other check in this program asks the interface where it put things and judges the
/// answers, and a measurer that also reports can agree with itself. This one reads pixels. The
/// instrument is captured at a factor of one, the factor the measurement it is compared with was
/// read at, and inside every dial, button and tile the measurement places, 4 px in from its edge so
/// that a border around an empty box does not count, the image must hold more than one colour. A
/// region of the screen that failed to draw is one flat colour there.
///
/// It fails when a fault is planted in the page's operator code: two graph tiles are then reported
/// flat.
#[test]
#[ignore = "needs the release build of the interface, Xvfb, xdotool, and ImageMagick's import and convert"]
fn every_control_has_something_drawn_in_the_photograph() {
    let drawn = readings();
    let program = screen::the_interface();
    // The window's size is taken from what was drawn, the furthest right and furthest down any
    // measured element reaches, so this test holds no copy of the window size to go stale. The
    // window is fixed in size, so this only has to be large enough for the display to hold it.
    let reach = |along: fn(&Measured) -> f64| {
        let furthest = drawn
            .small
            .iter()
            .filter(|row| row.drawn())
            .map(along)
            .fold(0.0_f64, f64::max);
        u32::try_from(to_count(furthest.ceil()))
            .expect("the screen is less than 2^32 pixels across")
            + 8
    };
    let size = (reach(|row| row.x + row.wide), reach(|row| row.y + row.high));
    // Named for this process, so a concurrent run of the suite has its own; removed when the test
    // passes, and left for inspection when it fails.
    let work = Scratch::new("photographed-controls");
    let png = work.join("screen.png");
    let ppm = work.join("screen.ppm");
    phaisor_tooling::capture::photograph_each_state(
        &program,
        "phaisor-synth",
        PATIENCE,
        &work,
        &[phaisor_tooling::capture::State {
            arguments: vec!["--scale".to_owned(), "1".to_owned()],
            size,
            to: png.clone(),
        }],
    )
    .expect("the running instrument must be photographed");
    let converted = Command::new("convert")
        .arg(&png)
        .arg(&ppm)
        .status()
        .expect("ImageMagick's convert runs on this machine");
    assert!(
        converted.success(),
        "the photograph must convert to a plain image"
    );

    let controls: Vec<&Measured> = drawn
        .small
        .iter()
        .filter(|row| matches!(row.kind, Kind::Dial | Kind::Button | Kind::Tile) && row.drawn())
        .collect();
    // A guard against reading nothing, not a count of the screen: a region that failed to draw
    // also reports fewer controls, which is what the pixel check below is for.
    assert!(
        controls.len() > 20,
        "only {} controls were measured, which is not a screen",
        controls.len()
    );
    let regions: Vec<Region> = controls
        .iter()
        .map(|row| Region {
            x: row.x,
            y: row.y,
            width: row.wide,
            height: row.high,
        })
        .collect();
    let flat = phaisor_tooling::inspect::flat_regions(&ppm, &regions, 4)
        .expect("the photograph must be readable");
    let names: Vec<String> = flat
        .iter()
        .map(|&i| {
            format!(
                "{} {} {}",
                controls[i].kind, controls[i].name, controls[i].label
            )
        })
        .collect();
    println!(
        "{} controls read from the photograph, {} flat",
        controls.len(),
        names.len()
    );
    assert!(
        names.is_empty(),
        "these controls are one flat colour in the photograph, so nothing was drawn in them: {names:?}"
    );
}
