//! Tests for importing DX7 banks: where the patches go, the one-line report, and where the dialogue
//! opens. `CAP.UI.LIBRARY.BANKS`.

use super::{COUNT_SEPARATOR, grouped, place_to_remember, run_import, where_the_import_opens};
use crate::patches;
use crate::run::test_support::told;
use crate::run::test_support::{
    a_dx7_bank, assert_plays_alike, half_a_second_at_middle_c, listed, opened_on, patch_directory,
};
use crate::side::Side;

/// `ST.PATCH.15` criteria 1 to 3: a folder of banks imported into a new bank named after it; every
/// bank under it is taken, each patch named as its author named it (in the DX7's character set),
/// one checked to play sample for sample as the voice read straight from its bank does, empty slots
/// skipped, and the report is one line: how many came in, where, and which files could not be read.
#[test]
fn importing_a_folder_into_a_new_bank_reports_it_in_one_line() {
    let home = patch_directory("import");
    let folder = home.join("outside").join("Cartridges");
    std::fs::create_dir_all(folder.join("deeper")).expect("made");
    let first = a_dx7_bank(&["E.PIANO 1", "BRASS~1"]);
    std::fs::write(folder.join("one.syx"), &first).expect("written");
    std::fs::write(
        folder.join("deeper").join("two.syx"),
        a_dx7_bank(&["ORGAN"]),
    )
    .expect("w");
    std::fs::write(folder.join("deeper").join("notes.syx"), b"not a bank").expect("written");

    let mut state = opened_on(&home);
    let said = told(state.import_into(&folder.display().to_string(), "", true)).unwrap_or_default();
    // One line and no list of files: the count, the destination, and the file that could not be
    // read, named because there are five or fewer.
    assert_eq!(
        said,
        "Imported 3 patches into Cartridges; 1 file could not be read: notes.syx."
    );

    let _ = state.show_bank(Side::Upper, "Cartridges");
    assert_eq!(
        listed(&mut state, Side::Upper),
        vec!["BRASS\u{2192}1", "E.PIANO 1", "ORGAN"]
    );
    let imported = phaisor_patch::load_whole(&home.join("Cartridges").join("E.PIANO 1.phaisor"))
        .expect("loads")
        .patch;
    let today = phaisor_patch::dx7::import(&first, 1).expect("imports");
    assert_plays_alike(
        &half_a_second_at_middle_c(&imported),
        &half_a_second_at_middle_c(&today),
        "the imported patch against the same voice read straight from its bank",
    );
}

/// An import of a folder holding one bank twice, under two file names, brings each patch in once
/// and reports in its one line how many duplicates it skipped.
#[test]
fn an_import_reports_the_repeats_it_skipped() {
    let home = patch_directory("import-repeats");
    let folder = home.join("outside").join("Twice");
    std::fs::create_dir_all(&folder).expect("made");
    let bank = a_dx7_bank(&["E.PIANO 1", "ORGAN"]);
    std::fs::write(folder.join("one.syx"), &bank).expect("written");
    std::fs::write(folder.join("copy of one.syx"), &bank).expect("written");

    let mut state = opened_on(&home);
    let said = told(state.import_into(&folder.display().to_string(), "", true)).unwrap_or_default();
    assert_eq!(said, "Imported 2 patches into Twice; 2 duplicates skipped.");
    let _ = state.show_bank(Side::Upper, "Twice");
    assert_eq!(listed(&mut state, Side::Upper), vec!["E.PIANO 1", "ORGAN"]);
}

/// `ST.PATCH.15` criterion 6, on the instrument's side: HOME is refused as an import's
/// destination, and an import that brings nothing in leaves no new bank behind.
#[test]
fn home_is_not_a_destination_and_a_refused_import_leaves_nothing() {
    let home = patch_directory("import-home");
    let bank = home.join("one.syx");
    std::fs::write(&bank, a_dx7_bank(&["ONE"])).expect("written");
    let mut state = opened_on(&home);
    let refused = told(state.import_into(&bank.display().to_string(), patches::HOME, false))
        .unwrap_or_default();
    assert!(refused.contains("HOME is read-only"), "{refused}");
    assert_eq!(
        phaisor_patch::banks::count(&home.join(patches::HOME)),
        phaisor_patch::home::built_in().len()
    );

    let rubbish = home.join("rubbish.syx");
    std::fs::write(&rubbish, b"nothing like a bank").expect("written");
    let said =
        told(state.import_into(&rubbish.display().to_string(), "", true)).unwrap_or_default();
    assert!(said.starts_with("Nothing imported"), "{said}");
    assert!(
        !home.join("rubbish").exists(),
        "no empty bank is left behind"
    );
}

/// The Import dialogue opens where the last one left off. After a folder is chosen it opens in that
/// folder's parent, so the folder's neighbours are in view; after a file, in the file's folder.
/// With nothing remembered, or a remembered place that has gone, it opens in the home folder.
#[test]
fn the_import_dialogue_opens_where_the_last_one_left_off() {
    let root = phaisor_test_support::Scratch::new("ui-import-place");
    let collection = root.join("collection");
    let banks = collection.join("Brass banks");
    std::fs::create_dir_all(&banks).expect("a folder of banks can be made");
    let home = root.join("home");
    std::fs::create_dir_all(&home).expect("a home can be made");

    assert_eq!(
        where_the_import_opens(None, Some(&home)),
        Some(home.clone()),
        "the first dialogue opens at home"
    );

    let after_a_folder = place_to_remember(&banks);
    assert_eq!(
        after_a_folder,
        Some(collection.clone()),
        "a folder's parent"
    );
    assert_eq!(
        where_the_import_opens(after_a_folder.as_deref(), Some(&home)),
        Some(collection.clone()),
        "the next dialogue opens among the chosen folder's neighbours"
    );

    let after_a_file = place_to_remember(&banks.join("ROM1A.SYX"));
    assert_eq!(after_a_file, Some(banks.clone()), "a file's own folder");

    std::fs::remove_dir_all(&banks).expect("the folder can be taken away");
    assert_eq!(
        where_the_import_opens(after_a_file.as_deref(), Some(&home)),
        Some(home.clone()),
        "a place that has gone opens at home"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// `ST.PATCH.15` criterion 2: the first five files that could not be read are named and the rest
/// counted, in the order the import met them. The report stays one line however many there are,
/// rather than a list of names that can run to hundreds.
#[test]
fn the_first_five_unreadable_files_are_named_and_the_rest_counted() {
    let home = patch_directory("import-many-unreadable");
    let folder = home.join("outside").join("Messy");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join("good.syx"), a_dx7_bank(&["ORGAN"])).expect("written");
    for number in 1..=6 {
        std::fs::write(folder.join(format!("bad {number}.syx")), b"not a bank").expect("written");
    }
    let mut state = opened_on(&home);
    let said = told(state.import_into(&folder.display().to_string(), "", true)).unwrap_or_default();
    assert_eq!(
        said,
        "Imported 1 patch into Messy; 6 files could not be read: bad 1.syx, bad 2.syx, bad 3.syx, \
         bad 4.syx, bad 5.syx and 1 more."
    );
}

/// Exactly five files that could not be read are all named, and none is counted: "and 0 more" is
/// never shown.
#[test]
fn five_unreadable_files_are_all_named_and_none_counted() {
    let home = patch_directory("import-five-unreadable");
    let folder = home.join("outside").join("Five");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join("good.syx"), a_dx7_bank(&["ORGAN"])).expect("written");
    for number in 1..=5 {
        std::fs::write(folder.join(format!("bad {number}.syx")), b"not a bank").expect("written");
    }
    let mut state = opened_on(&home);
    let said = told(state.import_into(&folder.display().to_string(), "", true)).unwrap_or_default();
    assert_eq!(
        said,
        "Imported 1 patch into Five; 5 files could not be read: bad 1.syx, bad 2.syx, bad 3.syx, \
         bad 4.syx, bad 5.syx."
    );
}

/// Large counts are written with a comma between each group of three digits.
#[test]
fn a_large_count_is_grouped_in_thousands() {
    assert_eq!(grouped(0_usize, COUNT_SEPARATOR), "0");
    assert_eq!(grouped(999_usize, COUNT_SEPARATOR), "999");
    assert_eq!(grouped(24_717_usize, COUNT_SEPARATOR), "24,717");
    assert_eq!(grouped(1_234_567_usize, COUNT_SEPARATOR), "1,234,567");
}

/// An import shows its running count as it rises and ends on the total, driven through the same
/// three steps the Import command takes (`plan_import`, `run_import`, `finish_import`), so what the
/// bank manager shows while an import runs and when it ends is tested without a window.
#[test]
fn an_import_tells_its_count_as_it_rises_and_ends_on_one_line() {
    let home = patch_directory("import-count");
    let folder = home.join("outside").join("Three Banks");
    std::fs::create_dir_all(&folder).expect("made");
    std::fs::write(folder.join("a.syx"), a_dx7_bank(&["ONE", "TWO"])).expect("written");
    std::fs::write(folder.join("b.syx"), a_dx7_bank(&["THREE"])).expect("written");
    std::fs::write(folder.join("c.syx"), a_dx7_bank(&["FOUR", "FIVE", "SIX"])).expect("written");

    let mut state = opened_on(&home);
    let plan = state
        .plan_import(&folder.display().to_string(), "", true)
        .expect("a new bank is made ready");
    let mut counted = Vec::new();
    let result = run_import(&plan, &mut |so_far| counted.push(so_far));
    assert!(
        counted.len() >= 3,
        "the count was told once a bank at least: {counted:?}"
    );
    assert!(
        counted.windows(2).all(|pair| pair[0] <= pair[1]),
        "the count went down: {counted:?}"
    );
    assert_eq!(
        counted.last(),
        Some(&6),
        "the count did not end on the total: {counted:?}"
    );
    let said = told(state.finish_import(&plan, result)).unwrap_or_default();
    assert_eq!(said, "Imported 6 patches into Three Banks.");
    assert!(!said.contains(".syx"), "the line lists files: {said}");
}

/// An import gives back the bank it went into, under the name it was made as, for the page to show
/// it; and none where a new bank was made for it and removed again because nothing came in.
#[test]
fn an_import_gives_back_the_bank_it_left() {
    let home = patch_directory("import-bank-left");
    let source = home.join("outside").join("Brass & Strings.syx");
    std::fs::create_dir_all(home.join("outside")).expect("made");
    std::fs::write(&source, a_dx7_bank(&["BRASS 1"])).expect("written");
    let unreadable = home.join("outside").join("not a bank.syx");
    std::fs::write(&unreadable, b"not a bank").expect("written");

    let mut state = opened_on(&home);
    let plan = state
        .plan_import(&source.display().to_string(), "", true)
        .expect("a new bank is made ready");
    let result = run_import(&plan, &mut |_| {});
    let _ = state.finish_import(&plan, result);
    assert_eq!(
        plan.bank_left().as_deref(),
        Some("Brass - Strings"),
        "the bank is given back as it was made, its name made safe as a file name"
    );

    let plan = state
        .plan_import(&unreadable.display().to_string(), "", true)
        .expect("a new bank is made ready");
    let result = run_import(&plan, &mut |_| {});
    let _ = state.finish_import(&plan, result);
    assert_eq!(
        plan.bank_left(),
        None,
        "a new bank removed because nothing came in is not given back"
    );
}
