//! The patch library: the search boxes, the banks, the bank manager's questions and its import
//! report, a patch that will not load, and what a patch's name offers (`CAP.UI.LIBRARY.SEARCH`,
//! `CAP.UI.LIBRARY.BANKS`, `CAP.UI.LIBRARY.PATCHES`).

use crate::readings::{readings, said};
use crate::screen::{Kind, Measured};
use crate::seeding::{
    DAMAGED_BANK, DAMAGED_PATCH, EMPTY_BANK, IMPORTED_BANK, SEEDED, UNREADABLE_IN_IT,
};

/// Typing in a search box plays no note from the computer keyboard and shifts no octave.
///
/// `ST.PATCH.14` criterion 4, `CAP.UI.LIBRARY.SEARCH`. The computer keyboard is turned on and
/// `zasd` typed into the upper search box: Z shifts the octave down and A, S and D play notes when
/// no text box is focused. The same four keys typed with no box focused are the other half, and
/// must play three notes and shift the octave, or this reading could not see a note at all.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn typing_in_a_search_box_plays_nothing() {
    let drawn = readings();
    let keys = |rows: &[Measured]| said(rows, Kind::Keys, "computer keys").map(str::to_owned);
    let opened = keys(&drawn.small).expect("the page reports the computer keyboard");
    let on_the_page = keys(&drawn.typed_on_the_page).expect("reported after typing on the page");
    let in_the_box = keys(&drawn.typed_in_search).expect("reported after typing in the box");
    println!(
        "as opened: {opened:?}; typed in the box: {in_the_box:?}; on the page: {on_the_page:?}"
    );
    assert!(
        on_the_page.starts_with("3 held;") && on_the_page != opened.replace("0 held;", "3 held;"),
        "typing zasd with no box in hand must play three notes and move the octave, or this reading \
         cannot see a note: it read {on_the_page:?} against {opened:?} as the screen opened"
    );
    assert_eq!(
        said(&drawn.typed_in_search, Kind::Typed, "upper-search"),
        Some("zasd"),
        "the letters went into the search box"
    );
    assert_eq!(
        in_the_box, opened,
        "typing zasd in the search box played a note or moved the octave"
    );
}

/// Changing the bank a list shows keeps the text in its search box and applies it to the new bank.
///
/// `CAP.UI.LIBRARY.SEARCH`. `pad` is typed in the upper box while it shows HOME, then MY SOUNDS is
/// shown, which holds BELL PAD, DEEP and WARM PAD: the box still holds `pad`, and the list shows
/// the two pads and not DEEP.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn changing_the_bank_keeps_the_search() {
    let drawn = readings();
    let rows = &drawn.searched_then_changed_bank;
    assert_eq!(said(rows, Kind::Typed, "upper-search"), Some("pad"));
    let shown: Vec<&str> = rows
        .iter()
        .filter(|row| row.kind == Kind::Patch && row.within == "upper-list")
        .map(|row| row.label.as_str())
        .collect();
    assert_eq!(
        shown,
        vec!["BELL PAD", "WARM PAD"],
        "the upper list after changing bank under a search"
    );
}

/// The bank manager asks before a bank holding patches is deleted, stating how many, and before
/// patches are removed.
///
/// `ST.PATCH.13` criteria 4 and 6, `CAP.UI.LIBRARY.BANKS`. The question is put by the page, so what
/// shows it was put is its text on the screen and its two buttons drawn. The right-hand column
/// opens on MY SOUNDS, which holds the three seeded patches. Delete is pressed as soon as the bank
/// manager opens, so the count is shown to be right even before the manager's own bank list has
/// arrived.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_bank_manager_asks_before_anything_goes() {
    let drawn = readings();
    let asked = [
        (
            "deleting a bank",
            &drawn.deleting_a_bank,
            format!("Delete bank MY SOUNDS and its {} patches?", SEEDED.len()),
            "Delete",
        ),
        (
            "removing a patch",
            &drawn.removing_a_patch,
            "Delete 1 patch from MY SOUNDS?".to_owned(),
            "Delete",
        ),
    ];
    for (what, rows, words, yes) in asked {
        let question = said(rows, Kind::Said, "asking").unwrap_or_default();
        assert!(
            question.starts_with(&words),
            "{what} must ask first, saying {words:?}; the screen said {question:?}"
        );
        for button in ["Cancel", yes] {
            assert!(
                rows.iter()
                    .any(|row| row.kind == Kind::Button && row.label == button && row.drawn()),
                "{what}: the question's {button:?} button is not drawn"
            );
        }
    }
    assert!(
        said(&drawn.small, Kind::Said, "asking").is_none(),
        "nothing asks as the screen opens"
    );
}

/// Deleting a bank asks first even when it holds no patches.
///
/// Deleting a bank always asks. The right-hand column is shown the
/// seeded empty bank through its own chooser, and its Delete pressed.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn deleting_a_bank_asks_even_when_it_holds_nothing() {
    let drawn = readings();
    let rows = &drawn.deleting_an_empty_bank;
    assert_eq!(
        said(rows, Kind::Said, "asking"),
        Some(
            format!("Delete bank {EMPTY_BANK}? It holds no patches. This cannot be undone.")
                .as_str()
        ),
        "deleting an empty bank must ask first"
    );
    for button in ["Cancel", "Delete"] {
        assert!(
            rows.iter()
                .any(|row| row.kind == Kind::Button && row.label == button && row.drawn()),
            "the question's {button:?} button is not drawn"
        );
    }
}

/// New bank shows the bank it made in the column whose button was pressed, under the name the
/// instrument stored it as, which is not always the name typed.
///
/// `ST.PATCH.13` criterion 1, `CAP.UI.LIBRARY.BANKS`. A bank's name is made safe as a file name,
/// which keeps no ampersand, so a bank named "Brass & Strings" in the right-hand column is stored
/// as "Brass - Strings", and no bank of the name typed exists. The left-hand column stays on HOME,
/// where it opened.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn new_bank_shows_the_bank_it_made() {
    let rows = &readings().bank_made_under_a_cleaned_name;
    assert_eq!(
        (
            said(rows, Kind::Said, "left-bank"),
            said(rows, Kind::Said, "right-bank")
        ),
        (Some("HOME"), Some("Brass - Strings")),
        "the column whose New bank was pressed must show the bank made, as it was stored"
    );
    assert_eq!(
        said(rows, Kind::Said, "bank-report"),
        Some(""),
        "a bank made says nothing on the bank manager's line"
    );
}

/// A patch that will not load is named in its list's heading, with a reason a player can read, and
/// all of it fits there; the file's location goes in the tooltip only.
///
/// The heading must not hold the file's whole path, cut off, nor give the reason in the file
/// format's own terms. The upper list is shown a bank holding one line of text saved as a patch,
/// and that patch is chosen.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_patch_that_will_not_load_is_named_plainly_in_its_heading() {
    let drawn = readings();
    let rows = &drawn.chose_a_damaged_patch;
    let words = format!("{DAMAGED_PATCH} is not a valid patch file.");
    assert_eq!(
        said(rows, Kind::Said, "upper-name"),
        Some(words.as_str()),
        "the heading names the patch and says plainly why it did not load"
    );
    let heading = rows
        .iter()
        .find(|row| row.kind == Kind::Said && row.name == "upper-name")
        .expect("the heading is reported");
    assert!(
        heading.drawn() && heading.text_wide <= heading.fits_wide,
        "the words are cut off: {:.0} wide in a heading {:.0} wide",
        heading.text_wide,
        heading.fits_wide
    );
    let hover = said(rows, Kind::Hover, "upper-name").unwrap_or_default();
    let file = format!("{DAMAGED_BANK}/{DAMAGED_PATCH}.phaisor");
    assert!(
        hover.starts_with(&words) && hover.contains(&file),
        "the hover text gives the same words and where the file is, ending {file:?}: {hover:?}"
    );
}

/// A patch's name in its list's heading offers, in its hover text, to bring the controls back to
/// that patch only where pressing it does: where the panels show the other split and this one plays
/// a key (`CAP.UI.LIBRARY.PATCHES`). The fault this catches: with the split at Upper only, the
/// lower name offered it and a press did nothing.
///
/// Three readings. As the instrument opens, at Upper only, the lower patch plays no key. At Lower
/// only, the upper patch plays none. At C4 both play, and the lower name is pressed: the panels
/// then show the lower patch, so the upper name offers the press and the lower name, being edited,
/// does not. The last is the press seen working, so that a hover text never offering it cannot
/// pass.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn a_patch_name_offers_a_press_only_where_it_works() {
    let drawn = readings();
    let offers = |rows: &[Measured], heading: &str| {
        said(rows, Kind::Hover, heading)
            .unwrap_or_else(|| panic!("the {heading} hover text is reported"))
            .contains("press to bring the controls back")
    };
    for (what, rows, upper, lower) in [
        ("at Upper only, as it opens", &drawn.small, false, false),
        ("at Lower only", &drawn.split_lower_only, false, false),
        (
            "at C4 with the lower name pressed",
            &drawn.split_then_lower_pressed,
            true,
            false,
        ),
    ] {
        assert_eq!(
            offers(rows, "upper-name"),
            upper,
            "{what}, the upper name's hover text offers the press: {:?}",
            said(rows, Kind::Hover, "upper-name")
        );
        assert_eq!(
            offers(rows, "lower-name"),
            lower,
            "{what}, the lower name's hover text offers the press: {:?}",
            said(rows, Kind::Hover, "lower-name")
        );
    }
}

/// An import's report is shown in full where it is stated: on the bank manager's own line, wrapping
/// where it is longer than the line, not cut short with the rest only in the tooltip.
///
/// `ST.PATCH.15` criterion 2, `CAP.UI.LIBRARY.BANKS`. A directory of one bank and twelve files with
/// long names that are not banks is imported through the bank manager's Import box into a new bank
/// named after it. The line must hold the whole report, and the text the page laid out in it must
/// fit inside it.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_import_report_shows_in_full_where_it_is_said() {
    let drawn = readings();
    let rows = &drawn.imported_a_messy_folder;
    let named: Vec<String> = (1..=5)
        .map(|number| format!("a cartridge that cannot be read {number:02}.syx"))
        .collect();
    let report = format!(
        "Imported 1 patch into {IMPORTED_BANK}; {UNREADABLE_IN_IT} files could not be read: {} \
         and {} more.",
        named.join(", "),
        UNREADABLE_IN_IT - 5
    );
    assert_eq!(
        said(rows, Kind::Said, "bank-report"),
        Some(report.as_str()),
        "the bank manager's line holds the whole report"
    );
    let line = rows
        .iter()
        .find(|row| row.kind == Kind::Said && row.name == "bank-report")
        .expect("the bank manager's line is reported");
    assert!(line.drawn(), "the line is on the screen");
    assert!(
        line.text_wide <= line.fits_wide && line.text_high <= line.fits_high,
        "the report is cut short: its text is {:.0} by {:.0} in a line {:.0} by {:.0}",
        line.text_wide,
        line.text_high,
        line.fits_wide,
        line.fits_high
    );
}
