//! The Algorithm group's patch actions: New, Save, Rename and Delete, the questions they put, what
//! they do to the files, and how the actions are drawn (`CAP.UI.LIBRARY.PATCHES`).

use crate::readings::{readings, said};
use crate::screen::{Kind, Measured};
use crate::seeding::seeded_sound;
use crate::{PADDING, allowed};

/// Nothing unsaved is discarded without asking, and nothing is asked when there is nothing to
/// lose.
///
/// `ST.PATCH.06`: unsaved work is never discarded without a question.
///
/// Both halves are checked, and the second decides whether the warning keeps its value. The
/// story's fifth criterion is that nothing is asked where nothing has changed: a question that
/// appears when nothing is at stake is soon clicked through by habit, and then the one that matters
/// is clicked through as well.
///
/// It reads the running screen rather than the code that draws it. The question is put by the page,
/// so the instrument's side cannot report whether it was put; what shows it is that the question's
/// two buttons are drawn on the screen.
///
/// The patch is changed by pressing Retrigger, a setting a saved patch carries, so afterwards the
/// current patch differs from what was saved, which is what unsaved work means here.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn nothing_unsaved_is_thrown_away_without_asking() {
    let drawn = readings();

    let asked = |rows: &[Measured]| {
        rows.iter()
            .filter(|row| row.kind == Kind::Button && row.drawn())
            .filter(|row| matches!(row.label.as_str(), "Cancel" | "Discard"))
            .count()
    };

    assert_eq!(
        asked(&drawn.new_patch_edited),
        2,
        "a sound was changed and then a new one started, and the question that asks before the \
         change is thrown away was not on the screen"
    );
    assert_eq!(
        asked(&drawn.new_patch_untouched),
        0,
        "a new sound was started with nothing changed, and the instrument asked anyway. A question \
         that appears when nothing is at stake is trained away in a day, and then the one that \
         matters is clicked through with it"
    );
    println!("the question is put when there is something to lose, and not when there is not");
}

/// The save box opens on the patch's own name, without "(edited)", and always with a bank
/// drop-down; for a patch from HOME, which it cannot offer, it opens on MY SOUNDS and says HOME is
/// read-only.
///
/// HOME's Piano is edited by pressing Retrigger and Save is pressed. A
/// patch from MY SOUNDS opening on its own bank is read in
/// `saving_over_a_patch_asks_before_replacing_it`, where the box comes back as it opened.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_save_box_opens_on_the_patchs_name_and_bank() {
    let drawn = readings();
    let rows = &drawn.saving_a_home_patch;
    assert_eq!(said(rows, Kind::Said, "upper-name"), Some("Piano (edited)"));
    assert_eq!(
        said(rows, Kind::Typed, "naming-what"),
        Some("Piano"),
        "the box offers the name without (edited)"
    );
    assert_eq!(said(rows, Kind::Said, "naming-into"), Some("MY SOUNDS"));
    assert!(
        drawn_row(rows, Kind::Said, "naming-into"),
        "the bank drop-down is on the screen, not only in the page"
    );
    assert_eq!(
        said(rows, Kind::Said, "naming-home"),
        Some("shown"),
        "it says HOME is read-only"
    );
}

/// Whether a reading's row was drawn: on the screen with a size, not merely present in the page.
fn drawn_row(rows: &[Measured], kind: Kind, name: &str) -> bool {
    rows.iter()
        .any(|row| row.kind == kind && row.name == name && row.drawn())
}

/// Saving an edited patch back under its own name asks before it replaces the patch saved there;
/// Cancel goes back to the save box with the name and the bank still in it, and Replace saves it,
/// after which its list's heading names it without "(edited)".
///
/// Replacing a patch always asks first, including saving back over the
/// patch being edited. DEEP in MY SOUNDS is edited by pressing Retrigger, then Save and the box's
/// Save are pressed with what the box offered.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn saving_over_a_patch_asks_before_replacing_it() {
    let drawn = readings();
    let asked = &drawn.replace_asked;
    assert_eq!(
        said(asked, Kind::Said, "asking"),
        Some("A patch called DEEP is already in MY SOUNDS. Replace it?"),
        "saving over DEEP must ask first"
    );
    for button in ["Cancel", "Replace"] {
        assert!(
            asked
                .iter()
                .any(|row| row.kind == Kind::Button && row.label == button && row.drawn()),
            "the question's {button:?} button is not drawn"
        );
    }
    assert_eq!(
        said(asked, Kind::Typed, "naming-what"),
        None,
        "the box is shut while it asks"
    );

    let cancelled = &drawn.replace_cancelled;
    assert_eq!(
        said(cancelled, Kind::Said, "asking"),
        None,
        "Cancel closes the question"
    );
    assert_eq!(
        (
            said(cancelled, Kind::Typed, "naming-what"),
            said(cancelled, Kind::Said, "naming-into"),
            said(cancelled, Kind::Said, "naming-home"),
        ),
        (Some("DEEP"), Some("MY SOUNDS"), Some("hidden")),
        "Cancel goes back to the save box with the name and bank kept"
    );
    assert!(
        drawn_row(cancelled, Kind::Said, "naming-into"),
        "the bank drop-down is on the screen for a patch from MY SOUNDS too"
    );
    assert_eq!(
        said(cancelled, Kind::Said, "upper-name"),
        Some("DEEP (edited)")
    );

    let replaced = &drawn.replaced;
    assert_eq!(said(replaced, Kind::Said, "asking"), None);
    assert_eq!(said(replaced, Kind::Typed, "naming-what"), None);
    assert_eq!(
        said(replaced, Kind::Said, "upper-name"),
        Some("DEEP"),
        "after replacing, the heading names the saved patch without (edited)"
    );
}

/// The Algorithm group's eight actions are one column of buttons of one size, at the group's left
/// edge, top to bottom New, Save, Rename, Delete, Add, Clone, Reset and Remove.
///
/// `CAP.UI.ALGORITHM.OPERATORS` and `CAP.UI.LIBRARY.PATCHES`: one column rather
/// than two of icons, every button the same size, and Rename and Delete below Save. Each is the
/// tile's own padding from the tile's left edge, as close as
/// `nothing_is_crowded_against_its_neighbour` allows; that test holds the gap between two of them,
/// and `no_word_leaves_its_button` holds each label inside its button.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_eight_algorithm_actions_are_one_column_of_one_size() {
    let drawn = readings();
    let rows = &drawn.small;
    let order = [
        "New", "Save", "Rename", "Delete", "Add", "Clone", "Reset", "Remove",
    ];
    let buttons: Vec<&Measured> = order
        .iter()
        .map(|name| {
            rows.iter()
                .find(|row| {
                    row.kind == Kind::Button
                        && row.label == *name
                        && row.within.starts_with("Algorithm ")
                })
                .unwrap_or_else(|| panic!("the Algorithm group's {name} button is measured"))
        })
        .collect();
    let tile = rows
        .iter()
        .find(|row| row.kind == Kind::Tile && row.name == buttons[0].within)
        .expect("the tile holding the eight is measured");
    let first = buttons[0];
    for (button, below) in buttons.iter().zip(buttons.iter().skip(1)) {
        assert!(
            below.y > button.y + button.high,
            "{} stands below {}, in one column",
            below.label,
            button.label
        );
    }
    for button in &buttons {
        assert_eq!(
            button.within, first.within,
            "{} is in the same tile as New",
            button.label
        );
        assert!(
            (button.x - first.x).abs() <= allowed::OFF_THE_GRID
                && (button.wide - first.wide).abs() <= allowed::OFF_THE_GRID
                && (button.high - first.high).abs() <= allowed::OFF_THE_GRID,
            "{} is {:.2} by {:.2} at {:.2} across, and New is {:.2} by {:.2} at {:.2}",
            button.label,
            button.wide,
            button.high,
            button.x,
            first.wide,
            first.high,
            first.x
        );
    }
    let from_the_edge = first.x - tile.x;
    assert!(
        (from_the_edge - PADDING).abs() <= allowed::OFF_THE_GRID,
        "the column stands {from_the_edge:.2} from its tile's left edge, and the padding is {PADDING}"
    );
    println!(
        "the eight actions are {:.2} by {:.2}, {from_the_edge:.2} from their tile's left edge",
        first.wide, first.high
    );
}

/// The `rgb(r, g, b)` form of a theme colour the page reports in hex, which is how a browser
/// reports a computed colour: `#2E9F90` is `rgb(46, 159, 144)`.
fn as_computed(hex: &str) -> String {
    let hex = hex.trim().trim_start_matches('#');
    let part = |at: usize| u8::from_str_radix(hex.get(at..at + 2).unwrap_or("zz"), 16).ok();
    match (hex.len(), part(0), part(2), part(4)) {
        (6, Some(red), Some(green), Some(blue)) => format!("rgb({red}, {green}, {blue})"),
        _ => format!("not a colour: {hex:?}"),
    }
}

/// New is filled with the theme's green, Save and Rename with its blue, and Delete with its red,
/// with the dark lettering of a filled button; the four operator buttons keep the lettering, border
/// and fill every other button has.
///
/// Read from the opening screen, where Rename and Delete are greyed, and with
/// a patch from MY SOUNDS chosen, where they are not: a greyed button is greyed as every greyed
/// button is, with neither its lettering, border nor fill in its colour. Each colour is read as the
/// page computed it, against the theme's own values as the page reports them.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_patch_actions_are_green_blue_and_red() {
    let drawn = readings();
    // The lettering on a filled button, `#1b1930`, as a browser reports it.
    let dark = "rgb(27, 25, 48)";
    let mut wrong = Vec::new();
    let mut offered = 0;
    for (screen, rows) in [
        ("on the opening screen", &drawn.small),
        (
            "with a patch from MY SOUNDS chosen",
            &drawn.chose_from_my_sounds,
        ),
    ] {
        let theme = |name: &str| {
            said(rows, Kind::Theme, name).map_or_else(|| format!("no {name}"), as_computed)
        };
        let families = [theme("--loud"), theme("--speed"), theme("--stop")];
        for (button, family) in [
            ("New", Some("--loud")),
            ("Save", Some("--speed")),
            ("Rename", Some("--speed")),
            ("Delete", Some("--stop")),
            ("Add", None),
            ("Clone", None),
            ("Reset", None),
            ("Remove", None),
        ] {
            let Some((lettered, rest)) =
                said(rows, Kind::Colour, button).and_then(|found| found.split_once(" on "))
            else {
                wrong.push(format!("{screen}, the colour of {button} is not reported"));
                continue;
            };
            let Some((edged, filled)) = rest.split_once(" filled ") else {
                wrong.push(format!("{screen}, the fill of {button} is not reported"));
                continue;
            };
            let greyed = rows.iter().any(|row| {
                row.kind == Kind::Greyed
                    && row.label == button
                    && row.within.starts_with("Algorithm ")
            });
            let in_a_family = |colour: &str| families.iter().any(|family| family == colour);
            match (greyed, family) {
                (false, Some(family)) => {
                    offered += 1;
                    if filled != theme(family) || lettered != dark {
                        wrong.push(format!(
                            "{screen}, {button} is filled {filled} and lettered {lettered}, and \
                             should be filled {} and lettered {dark}",
                            theme(family)
                        ));
                    }
                }
                (true, _) => {
                    if in_a_family(filled) || in_a_family(edged) || in_a_family(lettered) {
                        wrong.push(format!(
                            "{screen}, {button} is greyed and still in a colour"
                        ));
                    }
                    if lettered != theme("--quiet") {
                        wrong.push(format!(
                            "{screen}, {button} is greyed and lettered {lettered}, not {}",
                            theme("--quiet")
                        ));
                    }
                }
                (false, None) => {
                    if (lettered, edged) != (theme("--ink").as_str(), theme("--line").as_str())
                        || in_a_family(filled)
                    {
                        wrong.push(format!(
                            "{screen}, {button} is lettered {lettered}, edged {edged} and filled \
                             {filled}, and should be as every other button is"
                        ));
                    }
                }
            }
        }
    }
    // New and Save on the opening screen, and all four with a patch from MY SOUNDS chosen, must be
    // seen in their colour, six in all, or a reading where all were greyed would pass this while
    // checking no colour.
    if offered < 6 {
        wrong.push(format!(
            "{offered} of the patch actions were seen offered, and New and Save on the opening \
             screen and all four with a patch from MY SOUNDS make six"
        ));
    }
    assert!(
        wrong.is_empty(),
        "the Algorithm group's colours:\n  {}",
        wrong.join("\n  ")
    );
}

/// Whether the Algorithm group's button of this name is greyed in a reading.
fn greyed_in_the_algorithm_group(rows: &[Measured], button: &str) -> bool {
    rows.iter().any(|row| {
        row.kind == Kind::Greyed && row.label == button && row.within.starts_with("Algorithm ")
    })
}

/// The patches a list shows in a reading, by each row's label.
fn listed_in(rows: &[Measured], list: &str) -> Vec<String> {
    rows.iter()
        .filter(|row| row.kind == Kind::Patch && row.within == list)
        .map(|row| row.label.clone())
        .collect()
}

/// Rename and Delete are greyed for a patch never saved and for one from HOME, and offered for one
/// saved in a user bank.
///
/// The opening screen holds a patch never saved; HOME's Piano and MY SOUNDS' DEEP are chosen in the
/// two readings that choose them. New, Save and the four operator buttons are read too, so a page
/// that greyed the whole column would fail.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn rename_and_delete_are_greyed_for_home_and_a_patch_never_saved() {
    let drawn = readings();
    let mut wrong = Vec::new();
    for (screen, rows, greyed) in [
        ("never saved", &drawn.small, true),
        ("from HOME", &drawn.chose_from_home, true),
        ("from MY SOUNDS", &drawn.chose_from_my_sounds, false),
    ] {
        for button in ["Rename", "Delete"] {
            if greyed_in_the_algorithm_group(rows, button) != greyed {
                wrong.push(format!(
                    "a patch {screen}: {button} is {}",
                    if greyed { "offered" } else { "greyed" }
                ));
            }
        }
        // Add is left out for HOME's Piano, which uses all six operators, so Add is rightly greyed
        // there; the other two screens have a free operator.
        for button in ["New", "Save", "Add", "Reset"] {
            if button == "Add" && screen == "from HOME" {
                continue;
            }
            if greyed_in_the_algorithm_group(rows, button) {
                wrong.push(format!("a patch {screen}: {button} is greyed"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "Rename and Delete:\n  {}",
        wrong.join("\n  ")
    );
}

/// Delete asks first, naming the patch and its bank, and Cancel changes nothing: the patch is still
/// current, still in its list, and its file is unchanged byte for byte.
///
/// Nothing is deleted without asking, as everywhere else on the screen. KEPT, in the spare bank, is
/// chosen and the Algorithm group's Delete pressed, and then Cancel. In a reading of its own, KEPT
/// is edited with Retrigger before Delete is pressed, and the question says that its unsaved
/// changes go with it.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn deleting_the_patch_asks_first_and_a_no_changes_nothing() {
    let drawn = readings();
    let asked = &drawn.delete_asked;
    assert_eq!(
        said(asked, Kind::Said, "asking"),
        Some("Delete patch KEPT from SPARE? This cannot be undone."),
        "Delete must ask first, naming the patch and its bank"
    );
    assert_eq!(said(asked, Kind::Said, "asking-yes"), Some("Delete"));
    for button in ["Cancel", "Delete"] {
        assert!(
            asked.iter().any(|row| row.kind == Kind::Button
                && row.label == button
                && row.within == "nothing"
                && row.drawn()),
            "the question's {button:?} button is not drawn"
        );
    }
    let declined = &drawn.delete_declined;
    assert_eq!(
        said(declined, Kind::Said, "asking"),
        None,
        "Cancel closes it"
    );
    assert_eq!(said(declined, Kind::Said, "upper-name"), Some("KEPT"));
    assert!(
        listed_in(declined, "upper-list").contains(&"KEPT".to_owned()),
        "KEPT is still in its list: {:?}",
        listed_in(declined, "upper-list")
    );
    assert_eq!(
        drawn.spare_after.get("KEPT.phaisor").map(Vec::as_slice),
        Some(seeded_sound(&drawn.starting, "KEPT").as_bytes()),
        "KEPT's file is there byte for byte"
    );
    assert_eq!(
        said(&drawn.delete_asked_edited, Kind::Said, "asking"),
        Some("Delete patch KEPT from SPARE, with its unsaved changes? This cannot be undone."),
        "edited, the question says its unsaved changes go with it"
    );
}

/// The question's Delete removes the patch's file from its bank and nothing else, and the first
/// patch in the bank is selected and loaded in its place, as saved (`ST.PATCH.17` criterion 6):
/// its list's heading reads that patch's name, without `(edited)`, the
/// deleted patch's row is gone, Rename and Delete are offered for the patch now current, and no
/// question is left standing.
///
/// GONE, in the spare bank, is chosen, edited with Retrigger and deleted. CLASH is the first patch
/// in the spare bank whatever the other readings on it do: they rename OLD and refuse to rename
/// CLASH.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_yes_deletes_the_patch_and_selects_the_first_in_its_bank() {
    let drawn = readings();
    let deleted = &drawn.deleted;
    assert_eq!(
        said(deleted, Kind::Said, "upper-name"),
        Some("CLASH"),
        "the first patch in the bank is loaded, as saved"
    );
    assert_eq!(
        listed_in(deleted, "upper-list").first().map(String::as_str),
        Some("CLASH"),
        "the list stays on the spare bank: {:?}",
        listed_in(deleted, "upper-list")
    );
    assert!(
        !listed_in(deleted, "upper-list").contains(&"GONE".to_owned()),
        "GONE is gone from its list: {:?}",
        listed_in(deleted, "upper-list")
    );
    for button in ["Rename", "Delete"] {
        assert!(
            !greyed_in_the_algorithm_group(deleted, button),
            "{button} is offered for the patch loaded in its place"
        );
    }
    assert_eq!(
        said(deleted, Kind::Said, "asking"),
        None,
        "no question is left standing"
    );
    assert!(
        !drawn.spare_after.contains_key("GONE.phaisor"),
        "GONE's file is deleted"
    );
    for kept in ["CLASH", "CLASHED", "KEPT"] {
        assert_eq!(
            drawn
                .spare_after
                .get(&format!("{kept}.phaisor"))
                .map(Vec::as_slice),
            Some(seeded_sound(&drawn.starting, kept).as_bytes()),
            "{kept} is untouched"
        );
    }
}

/// Rename opens the save box's name field on the patch's own name, with no bank to choose; the
/// patch's file is renamed in its bank and its list and heading follow; a name another patch in the
/// bank has is refused in words in the box, and nothing is replaced.
///
/// KEPT is opened for renaming; OLD is renamed OLDER by typing after its name; CLASH is refused
/// CLASHED, which the bank already holds.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn renaming_the_patch_opens_its_name_and_refuses_one_taken() {
    let drawn = readings();
    let opened = &drawn.rename_opened;
    assert_eq!(said(opened, Kind::Typed, "naming-what"), Some("KEPT"));
    assert_eq!(said(opened, Kind::Said, "naming-yes"), Some("Rename"));
    assert!(
        !drawn_row(opened, Kind::Said, "naming-into"),
        "no bank is offered: a patch is renamed in its own bank"
    );

    let renamed = &drawn.renamed;
    assert_eq!(
        said(renamed, Kind::Typed, "naming-what"),
        None,
        "the box closes"
    );
    assert_eq!(said(renamed, Kind::Said, "upper-name"), Some("OLDER"));
    let list = listed_in(renamed, "upper-list");
    assert!(
        list.contains(&"OLDER".to_owned()) && !list.contains(&"OLD".to_owned()),
        "the list follows: {list:?}"
    );
    assert!(!drawn.spare_after.contains_key("OLD.phaisor"));
    let older = drawn
        .spare_after
        .get("OLDER.phaisor")
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned());
    assert_eq!(
        older,
        Some(seeded_sound(&drawn.starting, "OLDER")),
        "OLDER is OLD under its new name, inside and out"
    );

    let refused = &drawn.rename_refused;
    assert_eq!(
        said(refused, Kind::Said, "naming-problem"),
        Some("A patch called CLASHED is already in SPARE. Nothing was renamed."),
        "the box says why, in words"
    );
    assert_eq!(
        said(refused, Kind::Typed, "naming-what"),
        Some("CLASHED"),
        "and stays open on the name typed"
    );
    assert_eq!(said(refused, Kind::Said, "upper-name"), Some("CLASH"));
    for name in ["CLASH", "CLASHED"] {
        assert_eq!(
            drawn
                .spare_after
                .get(&format!("{name}.phaisor"))
                .map(Vec::as_slice),
            Some(seeded_sound(&drawn.starting, name).as_bytes()),
            "{name} is byte for byte as it was"
        );
    }
}

/// The save box opens with nothing stated in it, after a refused rename too.
///
/// A rename of CLASH to CLASHED is refused in the box, as
/// `renaming_the_patch_opens_its_name_and_refuses_one_taken` reads; then Cancel, and the box is
/// opened again, by Save and by Rename. Its line stating what is wrong is empty both times, and the
/// box is the one asked for.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_save_box_opens_with_nothing_said_after_a_refused_rename() {
    let drawn = readings();
    for (pressed, rows, yes) in [
        ("Save", &drawn.refused_then_save, "Save"),
        ("Rename", &drawn.refused_then_rename, "Rename"),
    ] {
        assert_eq!(
            said(rows, Kind::Said, "naming-yes"),
            Some(yes),
            "{pressed} opened the box for {yes}"
        );
        assert_eq!(
            said(rows, Kind::Typed, "naming-what"),
            Some("CLASH"),
            "{pressed} opened the box on the patch's own name"
        );
        assert_eq!(
            said(rows, Kind::Said, "naming-problem"),
            Some(""),
            "the box opened by {pressed} still says what was wrong with the rename before it"
        );
    }
}
