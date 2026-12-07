//! A bank listed: every patch that loads, in name order, with what could not be read reported,
//! and the names alone listed without loading every patch.

use std::path::Path;

use super::{AWKWARD_NAMES, a_patch, scratch, without_lines};
use crate::{bank, named_files_in, save};

/// The names a bank's patches are listed under by [`named_files_in`], which reads each name from
/// its own line rather than loading the patch.
fn listed_cheaply(directory: &Path) -> Vec<String> {
    named_files_in(directory)
        .expect("the directory can be listed")
        .into_iter()
        .map(|named| named.shown)
        .collect()
}

/// A bank with one damaged patch in it still opens, in name order, with the good patches intact,
/// and reports the damaged one by name; a file that is not a `.phaisor` file is ignored.
#[test]
fn a_collection_reports_what_it_could_not_read() {
    let directory = scratch("bank");
    let patch = a_patch();
    for name in ["one", "two", "three"] {
        save(
            &patch,
            &directory.join(format!("{name}.phaisor")),
            None,
            None,
        )
        .expect("saving works");
    }
    std::fs::write(
        directory.join("damaged.phaisor"),
        "contents = 1\nmodulates = [",
    )
    .expect("a damaged file can be written");
    // A file that is not a patch file is not part of the bank.
    std::fs::write(directory.join("notes.txt"), "these are not patches")
        .expect("an unrelated file can be written");

    let opened = bank(&directory).expect("the directory can be listed");
    println!(
        "{} patches found, {} refused",
        opened.patches.len(),
        opened.refused.len()
    );
    assert_eq!(
        opened.patches.len(),
        3,
        "one bad file must not lose a session's work"
    );
    assert_eq!(
        opened.refused.len(),
        1,
        "the damaged one must be reported, not hidden"
    );
    assert!(opened.refused[0].to_string().contains("damaged"));
    let names: Vec<&str> = opened
        .patches
        .iter()
        .map(|named| named.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["one", "three", "two"],
        "a bank opens in the same order every time"
    );
    for named in &opened.patches {
        assert_eq!(named.patch, patch);
    }
}

/// [`named_files_in`] gives the same names, in the same order, as opening every patch with
/// [`bank`].
///
/// It exists because building every patch to read its name is about forty times slower. This
/// compares the two on the names a file name cannot hold: a slash, a colon, a quotation mark, a
/// backslash, padding, line breaks and other control characters, and a file that carries no name
/// of its own. It reads the name from its own line alone, so a name written across two lines is
/// the case that separates them.
#[test]
fn the_cheap_listing_names_every_sound_the_same_as_opening_it() {
    let directory = scratch("the cheap listing names every sound");

    for (which, name) in AWKWARD_NAMES.iter().enumerate() {
        save(
            &a_patch(),
            &directory.join(format!("sound-{which}.phaisor")),
            Some(name),
            None,
        )
        .expect("saving to a scratch directory works");
    }

    // A file that carries no name of its own: its name is its file name, and both routes must
    // agree on that too.
    let text = std::fs::read_to_string(directory.join("sound-0.phaisor")).expect("readable");
    std::fs::write(
        directory.join("NO NAME LINE.phaisor"),
        without_lines(&text, "name:"),
    )
    .expect("writing works");

    let by_opening: Vec<String> = bank(&directory)
        .expect("the directory can be listed")
        .patches
        .into_iter()
        .map(|named| named.name)
        .collect();
    let cheaply = listed_cheaply(&directory);

    assert_eq!(
        cheaply, by_opening,
        "the cheap listing and opening every sound must give the same names in the same order"
    );
    for name in AWKWARD_NAMES {
        assert!(
            cheaply.iter().any(|listed| listed == name),
            "{name:?} should be listed, and the listing was {cheaply:?}"
        );
    }
    assert!(
        cheaply.iter().any(|listed| listed == "NO NAME LINE"),
        "a file that carries no name takes its file's name, and the listing was {cheaply:?}"
    );
    println!("{} names agreed between the two routes", cheaply.len());
}

/// A hand-edited file that indents its `name` line is listed by [`named_files_in`] under its file
/// name.
///
/// The cheap listing looks for the name at the start of a line, where the writer always puts it. A
/// person who indents it has not damaged the file, which still loads under its own name, but the
/// patch list shows the file name instead. This test keeps that limit stated.
#[test]
fn an_indented_name_falls_back_to_the_file_name() {
    let directory = scratch("an indented name falls back");
    let file = directory.join("ON THE FILE.phaisor");
    save(&a_patch(), &file, Some("INSIDE THE SOUND"), None).expect("saving works");

    let text = std::fs::read_to_string(&file).expect("readable");
    let indented: String = text
        .lines()
        .map(|line| {
            if line.starts_with("name:") {
                format!("  {line}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&file, indented).expect("writing works");

    let cheaply = listed_cheaply(&directory);
    assert_eq!(
        cheaply,
        vec!["ON THE FILE".to_owned()],
        "an indented name falls back to the file's name, and the listing was {cheaply:?}"
    );
}
