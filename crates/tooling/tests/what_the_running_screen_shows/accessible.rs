//! The roles and accessible names the page's test driver computes for the controls drawn: that
//! every control has both, in every state that puts different controls in front of a player, and
//! that the names a player most depends on are the expected ones.
//!
//! The driver, `crates/ui/ui/js/driver/accessible.js`, works both out from the page's markup by the
//! rules of the HTML Accessibility API Mappings and the Accessible Name and Description Computation
//! for the forms this page uses, and reports them as statements with no box: a `role` row and a
//! `named` row for each control, by the control's id, `data-name` or place, and a `drop-down` row
//! for each drop-down's button saying what it opens.
//!
//! What these tests judge is the markup, which is why each name says so. They cannot find a place
//! where the web view's own accessibility tree, which is what a screen reader is given, departs from
//! those rules: that tree is reachable only through the desktop's accessibility bus, outside the
//! page, and nothing here reads it. A fault in the driver's own computation would pass here too.

use crate::readings::{Drawn, readings, said};
use crate::screen::{Kind, Measured};

/// Every state that puts its own controls on the screen: the screen as it opens, the settings
/// popup, the algorithm picker, a drop-down's list, and each dialogue.
fn every_state(drawn: &Drawn) -> [(&'static str, &[Measured]); 9] {
    [
        ("the opening screen", drawn.small.as_slice()),
        ("the settings popup", drawn.cog_open.as_slice()),
        ("the algorithm picker", drawn.presets_open.as_slice()),
        ("the upper bank's list", drawn.bank_list_open.as_slice()),
        (
            "the question before a new patch",
            drawn.new_patch_edited.as_slice(),
        ),
        ("the save box", drawn.saving_a_home_patch.as_slice()),
        ("the bank manager asking", drawn.deleting_a_bank.as_slice()),
        (
            "the box naming a new bank",
            drawn.bank_naming_open.as_slice(),
        ),
        ("the import box", drawn.import_open.as_slice()),
    ]
}

/// Every control drawn has a role and an accessible name, in every state.
///
/// A control with no role is announced as text or not at all, and one with no name as "button" or
/// "edit text" with nothing to say which. The rows are the screen's own, so a control added later
/// is checked without this test being touched. The count guards against a measurement that
/// reported nothing, which would pass.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_markup_gives_every_control_a_role_and_a_name() {
    let drawn = readings();
    let mut wrong: Vec<String> = Vec::new();
    for (state, rows) in every_state(drawn) {
        let roles = rows.iter().filter(|row| row.kind == Kind::Role).count();
        if roles < 20 {
            wrong.push(format!("{state} reports only {roles} controls"));
        }
        for row in rows
            .iter()
            .filter(|row| matches!(row.kind, Kind::Role | Kind::Named) && row.label.is_empty())
        {
            let missing = if row.kind == Kind::Role {
                "no role"
            } else {
                "no name"
            };
            wrong.push(format!(
                "{state}: {} in {} has {missing}",
                row.name, row.within
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "every control must say what it is and what it is called: {wrong:?}"
    );
}

/// A dial's reading box is a spin button named after its dial.
///
/// The box is how a player who cannot use the wheel sets the dial, so it must be announced as a
/// value that steps, and by the dial's label, with the ring's own name after a colon where the
/// dial has more than one. Every reading box drawn on the opening screen and in the settings popup
/// is checked; a reading box is reported within its dial's label.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_markup_makes_every_reading_box_a_spin_button_named_after_its_dial() {
    let drawn = readings();
    let mut wrong: Vec<String> = Vec::new();
    let mut checked = 0;
    for (state, rows) in [
        ("the opening screen", &drawn.small),
        ("the settings popup", &drawn.cog_open),
    ] {
        for reading in rows
            .iter()
            .filter(|row| row.kind == Kind::Reading && row.drawn())
        {
            checked += 1;
            let role = said(rows, Kind::Role, &reading.name);
            if role != Some("spinbutton") {
                wrong.push(format!(
                    "{state}: {}'s reading box is {role:?}",
                    reading.name
                ));
            }
            let Some(named) = rows
                .iter()
                .find(|row| row.kind == Kind::Named && row.name == reading.name)
            else {
                wrong.push(format!(
                    "{state}: {}'s reading box has no name",
                    reading.name
                ));
                continue;
            };
            let dial = named.within.as_str();
            let after_its_dial = !dial.is_empty()
                && (named.label == dial || named.label.starts_with(&format!("{dial}: ")));
            if !after_its_dial {
                wrong.push(format!(
                    "{state}: {}'s reading box is called {:?}, not after its dial {dial:?}",
                    reading.name, named.label
                ));
            }
        }
    }
    assert!(
        checked >= 30,
        "only {checked} reading boxes were drawn, too few to be the screen's"
    );
    assert!(
        wrong.is_empty(),
        "a reading box must be a spin button named after its dial: {wrong:?}"
    );
}

/// A drop-down's button says it opens a list, and is named for what it chooses before what is
/// chosen; its list, open, is a list box of the same name.
///
/// A drop-down announced by what is chosen alone, "MY SOUNDS", does not say what it would change.
/// Every drop-down drawn in every state is checked, and the upper bank's own list once open.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_markup_names_what_every_drop_down_chooses() {
    let drawn = readings();
    let mut wrong: Vec<String> = Vec::new();
    for (state, rows) in every_state(drawn) {
        for drop in rows.iter().filter(|row| row.kind == Kind::DropDown) {
            let chooses = drop.within.as_str();
            if drop.label != "listbox" {
                wrong.push(format!(
                    "{state}: {} says it opens {:?}",
                    drop.name, drop.label
                ));
            }
            let named = said(rows, Kind::Named, &drop.name).unwrap_or_default();
            if chooses.is_empty() || !named.starts_with(chooses) {
                wrong.push(format!(
                    "{state}: the drop-down {} is called {named:?}, not first by what it chooses, \
                     {chooses:?}",
                    drop.name
                ));
            }
        }
    }
    let opening = &drawn.small;
    assert!(
        opening
            .iter()
            .any(|row| row.kind == Kind::DropDown && row.name == "Upper bank"),
        "the upper bank's drop-down is not reported on the opening screen"
    );
    let open = &drawn.bank_list_open;
    assert_eq!(
        (
            said(open, Kind::Role, "upper-bank-list"),
            said(open, Kind::Named, "upper-bank-list")
        ),
        (Some("listbox"), Some("Upper bank")),
        "the upper bank's list, open, must be a list box named for the drop-down"
    );
    assert!(
        wrong.is_empty(),
        "a drop-down must say it opens a list and name what it chooses: {wrong:?}"
    );
}

/// An open dialogue is announced as a dialogue, with a name; a closed one is not there at all.
///
/// Each of the five dialogues is read open: the question, the save box, the bank manager, the box
/// naming a new bank and the import box. The opening screen, where none is open, must report none,
/// so a dialogue left in the page's reading order while shut is found too.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_markup_makes_every_open_dialogue_a_dialog_with_a_name() {
    let drawn = readings();
    let open: [(&str, &[Measured]); 6] = [
        ("asking", drawn.new_patch_edited.as_slice()),
        ("naming", drawn.saving_a_home_patch.as_slice()),
        ("bank-manager", drawn.deleting_a_bank.as_slice()),
        ("asking", drawn.deleting_a_bank.as_slice()),
        ("bank-naming", drawn.bank_naming_open.as_slice()),
        ("importing", drawn.import_open.as_slice()),
    ];
    let mut wrong: Vec<String> = Vec::new();
    for (dialogue, rows) in open {
        let role = said(rows, Kind::Role, dialogue);
        let named = said(rows, Kind::Named, dialogue).unwrap_or_default();
        if role != Some("dialog") || named.is_empty() {
            wrong.push(format!("{dialogue} is {role:?}, called {named:?}"));
        }
    }
    let shut: Vec<&str> = drawn
        .small
        .iter()
        .filter(|row| row.kind == Kind::Role && row.label == "dialog")
        .map(|row| row.name.as_str())
        .collect();
    assert!(
        wrong.is_empty() && shut.is_empty(),
        "an open dialogue must be a dialog with a name: {wrong:?}; and the opening screen, with \
         none open, reports these: {shut:?}"
    );
}

/// The two patch lists are list boxes named for their split, and each operator in the algorithm
/// diagram is a button named by its number.
///
/// These are the controls a player reaches most, and the diagram's operators are drawn shapes that
/// would otherwise say nothing.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_markup_says_what_the_patch_lists_and_the_operators_are() {
    let opening = &readings().small;
    assert_eq!(
        (
            said(opening, Kind::Role, "upper-list"),
            said(opening, Kind::Named, "upper-list")
        ),
        (Some("listbox"), Some("Upper patches")),
        "the upper patch list"
    );
    assert_eq!(
        (
            said(opening, Kind::Role, "saved"),
            said(opening, Kind::Named, "saved")
        ),
        (Some("listbox"), Some("Lower patches")),
        "the lower patch list"
    );
    assert_eq!(
        said(opening, Kind::Role, "op 1"),
        Some("button"),
        "operator 1"
    );
    let named = said(opening, Kind::Named, "op 1").unwrap_or_default();
    assert!(
        named == "Operator 1" || named.starts_with("Operator 1,"),
        "operator 1 is called {named:?}"
    );
}
