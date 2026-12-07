//! Tests for the two lists of saved patches: the bank each shows, its rows, and what reading them
//! costs at a large bank. `CAP.UI.LIBRARY.PATCHES`.

use crate::patches;
use crate::patches::Row;
use crate::patches::Saving;
use crate::run::Setting;
use crate::run::banks::{Arrangement, PatchesView, patches_in};
use crate::run::opening::opening_patch;
use crate::run::test_support::told;
use crate::run::test_support::{
    home_names, listed, names_sent, opened_on, opened_on_my_sounds, patch_directory,
};
use crate::side::Side;

/// The name each row of a bank manager column shows, in order.
fn names(column: &PatchesView) -> Vec<&str> {
    column.rows.iter().map(|row| row.name.as_str()).collect()
}

/// The file each row of a bank manager column stands for, in order.
fn files(column: &PatchesView) -> Vec<&str> {
    column.rows.iter().map(|row| row.file.as_str()).collect()
}

/// Where nothing has been remembered, both splits open on HOME, and the upper list shows HOME's
/// patches.
#[test]
fn both_sides_open_on_home_where_nothing_is_remembered() {
    let home = patch_directory("opens-on-home");
    let mut state = opened_on(&home);
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.lower.bank, patches::HOME);
    assert_eq!(screen.lists.splits.upper.bank, patches::HOME);
    assert_eq!(names_sent(&screen.lists.splits.upper), Some(home_names()));
}

/// `ST.PATCH.11` criterion 1: selecting a bank shows that bank's patches and no others, in that
/// split's list only.
#[test]
fn choosing_a_bank_shows_that_banks_patches_and_no_others() {
    let home = patch_directory("choosing");
    let mut state = opened_on(&home);
    for (bank, name) in [
        ("Pads", "WARM PAD"),
        ("Pads", "BELL PAD"),
        ("Basses", "DEEP"),
    ] {
        phaisor_patch::banks::create(&home, bank).ok();
        phaisor_patch::save(
            state.patch(),
            &home.join(bank).join(format!("{name}.phaisor")),
            Some(name),
            None,
        )
        .expect("written");
    }
    assert_eq!(told(state.show_bank(Side::Upper, "Pads")), None);
    assert_eq!(
        listed(&mut state, Side::Upper),
        vec!["BELL PAD", "WARM PAD"]
    );
    assert_eq!(
        listed(&mut state, Side::Lower),
        home_names(),
        "the other list is untouched"
    );
    assert_eq!(told(state.show_bank(Side::Lower, "Basses")), None);
    assert_eq!(listed(&mut state, Side::Lower), vec!["DEEP"]);
    let screen = state.view(None);
    assert_eq!(
        (
            screen.lists.splits.upper.bank.as_str(),
            screen.lists.splits.lower.bank.as_str()
        ),
        ("Pads", "Basses")
    );
    assert!(told(state.show_bank(Side::Upper, "Never There")).is_some());
}

/// `ST.PATCH.13`: a patch that arrives where its name is taken gains a number, and the rows show
/// it. Copying the same patch twice into one bank gives two files, `Organ` and `Organ (2)`, which
/// carry the same name inside; both lists and the bank manager's column show each row by a name no
/// other row in it shares, the second by its numbered file name.
#[test]
fn two_patches_of_one_name_in_a_bank_show_as_different_rows() {
    let home = patch_directory("same-name");
    let mut state = opened_on(&home);
    let _ = state.create_bank("Mine");
    for _ in 0..2 {
        let _ = state.arrange(
            &Arrangement::Copy {
                to: "Mine".to_owned(),
            },
            &["Organ".to_owned()],
            patches::HOME,
        );
    }
    let column = patches_in(&home, "Mine");
    assert_eq!(files(&column), vec!["Organ (2)", "Organ"]);
    assert_eq!(
        names(&column),
        vec!["Organ (2)", "Organ"],
        "the bank manager's column shows each row differently"
    );
    assert_eq!(told(state.show_bank(Side::Upper, "Mine")), None);
    assert_eq!(told(state.show_bank(Side::Lower, "Mine")), None);
    for side in [Side::Upper, Side::Lower] {
        assert_eq!(
            listed(&mut state, side),
            vec!["Organ (2)", "Organ"],
            "the {side:?} list shows each row differently"
        );
    }
    // A name shared by no other row is shown as the name inside the patch, spaces included.
    phaisor_patch::save(
        state.patch(),
        &home.join("Mine").join("PIANO 1.phaisor"),
        Some("PIANO   1"),
        None,
    )
    .expect("written");
    assert_eq!(
        names(&patches_in(&home, "Mine")),
        vec!["Organ (2)", "Organ", "PIANO   1"]
    );
}

/// Two names that differ only in their spaces would be two rows that look the same, because the
/// page shows a run of spaces as one: `BASS 1` and `BASS    1` would both read `BASS 1`. Each is
/// then shown by its file's name, as an exact match is.
#[test]
fn two_names_differing_only_in_spaces_show_as_different_rows() {
    let home = patch_directory("spaced-names");
    let state = opened_on(&home);
    let mut state = state;
    let _ = state.create_bank("Mine");
    for (file, name) in [("BASS 1", "BASS 1"), ("BASS 1 (2)", "BASS    1")] {
        phaisor_patch::save(
            state.patch(),
            &home.join("Mine").join(format!("{file}.phaisor")),
            Some(name),
            None,
        )
        .expect("written");
    }
    let column = patches_in(&home, "Mine");
    let shown: Vec<String> = names(&column)
        .iter()
        .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    assert_ne!(
        shown[0], shown[1],
        "the two rows read {shown:?} on the screen, which cannot be told apart"
    );
    assert_eq!(told(state.show_bank(Side::Upper, "Mine")), None);
    assert_eq!(told(state.show_bank(Side::Lower, "Mine")), None);
    for side in [Side::Upper, Side::Lower] {
        let rows: Vec<String> = listed(&mut state, side)
            .iter()
            .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect();
        assert_ne!(
            rows[0], rows[1],
            "the {side:?} list reads {rows:?} on the screen"
        );
    }
}

/// How many saved patches the screen is built with.
///
/// Small enough to write inside a test. The counts asserted do not depend on the number, so 500 is
/// enough; real libraries run from about 1,300 to about 45,000 patches.
const PATCHES_FOR_THE_BOUND: usize = 500;

/// Building the screen does not load every saved patch.
///
/// The screen carries the patch list's names and is rebuilt after each of the 42 commands that
/// redraw it. Loading every saved patch into a full instrument setting to get its name would cost
/// about a third of a second per command at 1,295 patches and about twelve seconds at 45,145,
/// which makes a working interface look hung. So names come from a names cache.
///
/// It counts files opened, not milliseconds. The first redraw takes every name from the cache,
/// opening each file exactly once; a redraw that changes no patch opens none. Loading full
/// settings for the list bypasses the cache, so the first count reads nothing and fails; removing
/// the cache makes the second count equal the first and fails. A timing would depend on the
/// machine's load as much as on the code; a count is the same on every machine.
///
/// It cannot say that the window responds quickly, because it starts no window: the one test that
/// does is `closing_the_window_gives_back_every_device`, the only test allowed a virtual display.
#[test]
fn building_the_screen_does_not_open_every_saved_patch() {
    let directory = phaisor_test_support::Scratch::new("ui-run-screen-cost");

    let mut state = opened_on_my_sounds(&directory);
    for which in 0..PATCHES_FOR_THE_BOUND {
        let _ = state.save_into(&format!("patch {which:04}"), None, Saving::New);
    }

    state.forget_the_names();
    let listed = state
        .view(None)
        .lists
        .splits
        .lower
        .sent
        .expect("the first view after forgetting the names carries the list")
        .len();
    assert_eq!(
        listed, PATCHES_FOR_THE_BOUND,
        "the fixture must actually hold {PATCHES_FOR_THE_BOUND} patches, or this proves nothing"
    );
    // Two lists, one per split, each with its own cache, and both show this bank here, so each file
    // is opened once for each list.
    let opened = |state: &Setting| {
        Side::BOTH
            .iter()
            .map(|side| state.list_caches[*side].names.work().opened)
            .sum::<usize>()
    };
    let first = opened(&state);
    assert_eq!(
        first,
        2 * PATCHES_FOR_THE_BOUND,
        "the first redraw opened {first} files for {PATCHES_FOR_THE_BOUND} patches in two lists: \
         each name must come from the names cache, which opens each file once a list, and not \
         from loading every patch in full"
    );

    let _ = state.view(None);
    let again = opened(&state) - first;
    assert_eq!(
        again, 0,
        "a redraw that changes no patch opened {again} files — the names are being read again on \
         every command"
    );
    let _ = std::fs::remove_dir_all(&directory);
}

/// Clicking a patch in the list loads that patch, whatever it is called and however many others
/// share its name.
///
/// A row cannot address its patch by the name it shows, for two reasons. A patch carries its
/// author's name inside it, spaces included (`PIANO   1`), while its file is named by the rule that
/// makes a name safe, which collapses a run of spaces (`PIANO 1.phaisor`), so the shown name is not
/// the file name. And with all eight DX7 ROM banks in one library, 62 of the 256 names repeat, so
/// the shown name is not unique either. Each row therefore sends back its file.
///
/// The fixture has both: a name with internal spaces, and two patches sharing one shown name, as
/// importing overlapping banks produces.
#[test]
fn every_patch_in_the_list_loads_the_patch_in_its_own_row() {
    let directory = phaisor_test_support::Scratch::new("ui-run-picking");

    // Three patches of a kind a real library holds: one whose name has internal spaces, and two
    // sharing a name, as overlapping banks give. Each has a different Knot, so that loading the
    // wrong one shows.
    let awkward = [
        ("PIANO   1", "PIANO 1", 0.11),
        ("PIANO   1", "PIANO 1 (2)", 0.22),
        ("plain", "plain", 0.33),
    ];
    for (inside, file, knot) in awkward {
        let mut patch = opening_patch();
        for operator in &mut patch.operators {
            operator.controls.interior =
                phaisor_engine::wave::Unit::new(knot).expect("a real control value");
        }
        phaisor_patch::save(
            &patch,
            &directory
                .join(patches::MY_SOUNDS)
                .join(format!("{file}.phaisor")),
            Some(inside),
            None,
        )
        .expect("saving to a scratch directory works");
    }

    let mut state = opened_on_my_sounds(&directory);
    let screen = state.view(None);
    let listed = screen
        .lists
        .splits
        .lower
        .sent
        .as_ref()
        .expect("the first view carries the list");
    assert_eq!(
        listed.len(),
        3,
        "the fixture must hold three patches, and the list showed {listed:?}"
    );

    // Every row, clicked as the page clicks it: the page sends back the file the row stands for,
    // never the name it shows.
    // Taken before the loop, because the instrument sends the list only when it changes, and
    // loading a patch does not change it.
    for (row, Row { name: shown, file }) in listed.iter().enumerate() {
        let message = told(state.load_saved(Side::Lower, file));
        let after = state.view(None);
        assert_eq!(
            after.lists.in_hand().row,
            Some(row),
            "clicking row {row} ({shown:?}) should leave that row in hand, and it left {:?}; the \
             interface said {message:?}",
            after.lists.in_hand().row
        );
        // Looked up by the file the row names, never by the row's position. The list is sorted by
        // file name, and `PIANO 1 (2).phaisor` sorts before `PIANO 1.phaisor` because a space comes
        // before a full stop, so an expectation in the fixture's own order would check the wrong
        // patch.
        let wanted = awkward
            .iter()
            .find(|(_, in_fixture, _)| in_fixture == file)
            .map(|(_, _, knot)| *knot)
            .expect("every row names one of the fixture's files");
        let got = state.patch().operators[0].controls.interior.get();
        assert!(
            (got - wanted).abs() < 1e-12,
            "clicking row {row} ({shown:?}) should load the patch in that row, whose knot is \
             {wanted}, and it loaded one whose knot is {got}"
        );
    }
    println!("all three rows loaded the patch in their own row");
}

/// A bank of this many patches, written as fast as files can be: each holds only its name, which is
/// all the list reads.
fn a_bank_of_names(home: &std::path::Path, count: usize) {
    let bank = home.join(patches::MY_SOUNDS);
    let _ = std::fs::remove_dir_all(home);
    std::fs::create_dir_all(&bank).expect("a temporary bank can be made");
    for which in 0..count {
        std::fs::write(
            bank.join(format!("PATCH {which:06}.phaisor")),
            format!("name: PATCH {which:06}\n"),
        )
        .expect("a patch can be written");
    }
}

/// What one command costs at large bank sizes (24,717 and 148,469 patches), printed rather than
/// asserted.
///
/// Run by hand: `cargo test -p phaisor-ui --release --lib what_a_command_costs_at_a_large_bank --
/// --ignored --nocapture`. A timing depends on the machine's load as well as on the code, which is
/// why the guarantee is the count asserted by `a_redraw_that_changes_no_patch_lists_no_bank`; this
/// gives the figures.
#[test]
#[ignore = "a measurement, run by hand; it writes up to 148,469 files"]
fn what_a_command_costs_at_a_large_bank() {
    for count in [24_717, 148_469] {
        let home = phaisor_test_support::Scratch::new("ui-run-large-bank");
        a_bank_of_names(&home, count);
        // A bank between imports: not changed in the last second.
        as_if_unchanged_for_a_minute(&home.join(patches::MY_SOUNDS));
        let mut state = opened_on_my_sounds(&home);
        let started = std::time::Instant::now();
        let first = state.view(None);
        let cold = started.elapsed();
        assert_eq!(
            first.lists.splits.lower.sent.map(|rows| rows.len()),
            Some(count)
        );
        let commands = 20;
        let started = std::time::Instant::now();
        for _ in 0..commands {
            let _ = state.view(None);
        }
        let each = started.elapsed() / commands;
        println!(
            "{count} patches in the bank both lists show: first drawing {cold:?}, then {each:?} a command"
        );
        let _ = std::fs::remove_dir_all(&home);
    }
}

/// Sets a bank's directory to read as last changed a minute ago, as a bank nobody is changing does.
///
/// So that a test sees a bank as it is between changes. A directory changed within the last second
/// is listed again on every command, because a change in the same tick of the file system's clock
/// cannot be told from none; a test that wrote its patches a moment ago would always be inside that
/// second.
fn as_if_unchanged_for_a_minute(directory: &std::path::Path) {
    let a_minute_ago = std::time::SystemTime::now() - std::time::Duration::from_mins(1);
    std::fs::File::open(directory)
        .and_then(|opened| opened.set_modified(a_minute_ago))
        .expect("a directory's time can be set");
}

/// How many times the two lists have listed their bank's directory.
fn directories_listed(state: &Setting) -> usize {
    Side::BOTH
        .iter()
        .map(|side| state.list_caches[*side].names.work().listed)
        .sum()
}

/// A command that cannot have changed a bank does no work in proportion to the bank's size.
///
/// Listing every file of each shown bank on every command, to compare its names with the list last
/// sent, costs about 1.5 s per command at 148,469 patches. A bank's directory is listed again only
/// when its modification time says it has changed.
///
/// It counts listings, not milliseconds, for the reason
/// `building_the_screen_does_not_open_every_saved_patch` gives;
/// `what_a_command_costs_at_a_large_bank` gives the times.
#[test]
fn a_redraw_that_changes_no_patch_lists_no_bank() {
    let home = phaisor_test_support::Scratch::new("ui-run-lists-no-bank");
    a_bank_of_names(&home, 50);
    as_if_unchanged_for_a_minute(&home.join(patches::MY_SOUNDS));
    let mut state = opened_on_my_sounds(&home);
    let first = state.view(None);
    assert_eq!(
        first.lists.splits.lower.sent.map(|rows| rows.len()),
        Some(50)
    );
    let listed = directories_listed(&state);
    for _ in 0..5 {
        let again = state.view(None);
        assert!(
            again.lists.splits.lower.sent.is_none() && again.lists.splits.upper.sent.is_none(),
            "nothing changed"
        );
    }
    assert_eq!(
        directories_listed(&state) - listed,
        0,
        "five redraws of an unchanged bank listed its directory again"
    );
    let _ = std::fs::remove_dir_all(&home);
}

/// A patch added to a bank by any program is listed at the next command: the bank's directory
/// changes when a file arrives in it, and that is what is watched.
#[test]
fn a_patch_added_from_outside_is_listed_at_the_next_command() {
    let home = phaisor_test_support::Scratch::new("ui-run-added-from-outside");
    a_bank_of_names(&home, 50);
    let bank = home.join(patches::MY_SOUNDS);
    as_if_unchanged_for_a_minute(&bank);
    let mut state = opened_on_my_sounds(&home);
    let _ = state.view(None);
    let _ = state.view(None);
    std::fs::write(bank.join("ARRIVED.phaisor"), "name: ARRIVED\n").expect("written");
    let after = state.view(None);
    let rows = after
        .lists
        .splits
        .lower
        .sent
        .expect("the list changed, so it is sent");
    assert_eq!(rows.len(), 51);
    assert!(
        rows.iter().any(|row| row.name == "ARRIVED"),
        "{:?}",
        &rows[..3]
    );
    let _ = std::fs::remove_dir_all(&home);
}

/// A bank folder made unreadable for as long as this is held, and readable again when it is
/// dropped, so that a failing test leaves nothing its scratch directory cannot remove.
#[cfg(unix)]
struct Unreadable(std::path::PathBuf);

#[cfg(unix)]
impl Unreadable {
    fn made(folder: &std::path::Path) -> Self {
        phaisor_test_support::permissions::set_mode(folder, 0o000);
        Self(folder.to_path_buf())
    }
}

#[cfg(unix)]
impl Drop for Unreadable {
    /// Restores the mode with its result ignored rather than through `set_mode`, which panics where
    /// it fails: a panic here while a failing test unwinds would abort the whole run.
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// A bank with one patch, `HIDDEN`, whose folder's time is settled, so that the listing trusts it.
fn a_bank_holding_one_patch(state: &Setting, home: &std::path::Path, bank: &str) {
    phaisor_patch::banks::create(home, bank).expect("a bank can be made");
    phaisor_patch::save(
        state.patch(),
        &home.join(bank).join("HIDDEN.phaisor"),
        Some("HIDDEN"),
        None,
    )
    .expect("written");
    as_if_unchanged_for_a_minute(&home.join(bank));
}

/// A list showing a bank that cannot be read says why it shows no patches, in `CMP.PATCH`'s words,
/// rather than showing it as an empty bank; and it shows the bank's patches again at the next
/// command once the bank can be read, although making a folder readable leaves its time alone.
/// `CAP.UI.LIBRARY.PATCHES`: anything unreadable is reported by `CMP.PATCH` and shown as its
/// message says.
#[test]
#[cfg(unix)]
fn a_list_showing_an_unreadable_bank_says_why_it_is_empty() {
    let home = patch_directory("unreadable-list");
    let mut state = opened_on(&home);
    a_bank_holding_one_patch(&state, &home, "Locked");
    assert_eq!(told(state.show_bank(Side::Upper, "Locked")), None);
    let locked = Unreadable::made(&home.join("Locked"));
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.sent, Some(Vec::new()));
    let why = screen
        .lists
        .splits
        .upper
        .unreadable
        .expect("the list says why it shows no patches");
    assert!(
        why.contains("Locked could not be read"),
        "the bank's folder is named, in CMP.PATCH's words: {why}"
    );
    assert_eq!(
        screen.lists.splits.lower.unreadable, None,
        "the other list's bank was read"
    );
    drop(locked);
    let screen = state.view(None);
    assert_eq!(screen.lists.splits.upper.unreadable, None);
    assert_eq!(
        names_sent(&screen.lists.splits.upper),
        Some(vec!["HIDDEN".to_owned()])
    );
}

/// A bank manager column showing a bank that cannot be read says why it shows no patches, as a
/// list does.
#[test]
#[cfg(unix)]
fn a_column_showing_an_unreadable_bank_says_why_it_is_empty() {
    let home = patch_directory("unreadable-column");
    let state = opened_on(&home);
    a_bank_holding_one_patch(&state, &home, "Locked");
    let locked = Unreadable::made(&home.join("Locked"));
    let column = patches_in(&home, "Locked");
    assert!(column.rows.is_empty());
    let why = column
        .unreadable
        .expect("the column says why it shows no patches");
    assert!(why.contains("Locked could not be read"), "{why}");
    drop(locked);
    let column = patches_in(&home, "Locked");
    assert_eq!(
        (names(&column), column.unreadable.as_deref()),
        (vec!["HIDDEN"], None)
    );
}

/// The view `tests/the_patch_lists.rs` drives the page's lists with, kept in
/// `tests/the_patch_lists.json`, is the one the instrument sends for the patches that test names:
/// three in the upper list, each in a file named otherwise than the patch it holds, and one in the
/// lower, the first of each list playing on its split and the upper split being edited.
///
/// That test runs the page's own module under Node and cannot reach the instrument, so its view is
/// written out from this one and held to it here. A field renamed or reshaped fails this test
/// rather than leaving that one driving the page with `undefined`.
#[test]
fn the_view_the_page_lists_are_tested_with_is_the_one_the_instrument_sends() {
    let home = patch_directory("page-lists-view");
    let banks: [(&str, &[(&str, &str)]); 2] = [
        (
            "Leads",
            &[
                ("brass-1", "BRASS 1"),
                ("e-piano-1", "E.PIANO 1"),
                ("strings", "STRINGS"),
            ],
        ),
        ("Basses", &[("bass", "BASS")]),
    ];
    for (bank, held) in banks {
        phaisor_patch::banks::create(&home, bank).expect("a bank can be made");
        for (file, name) in held {
            phaisor_patch::save(
                &opening_patch(),
                &home.join(bank).join(format!("{file}.phaisor")),
                Some(name),
                None,
            )
            .expect("written");
        }
    }
    let mut state = opened_on(&home);
    state.set_split_point(4);
    for (side, bank, file) in [
        (Side::Lower, "Basses", "bass"),
        (Side::Upper, "Leads", "brass-1"),
    ] {
        assert_eq!(told(state.show_bank(side, bank)), None);
        assert_eq!(told(state.load_saved(side, file)), None);
    }
    let sent = serde_json::to_value(&state.view(None).lists).expect("the view serialises");

    let kept = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("the_patch_lists.json");
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&kept).expect("the kept view can be read"))
            .expect("the kept view is JSON");
    assert_eq!(
        written,
        sent,
        "{} must hold the view the instrument sends, which is now:\n{}",
        kept.display(),
        serde_json::to_string_pretty(&sent).expect("the view serialises")
    );
}
