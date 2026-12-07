//! Tests for turning a voice name into a file name.
//!
//! Every input here is one a real bank holds or could hold: names are ten characters padded with
//! spaces, chosen by their authors, and nothing stopped them containing a slash.

use super::*;

#[test]
fn an_ordinary_name_survives_untouched_but_for_its_padding() {
    // Names in a bank are padded to ten characters. The padding is not part of the name.
    assert_eq!(file_stem_for("E.PIANO 1 ", 11), "E.PIANO 1");
    assert_eq!(file_stem_for("BRASS   1 ", 1), "BRASS 1");
    assert_eq!(file_stem_for("HARPSICH 1", 5), "HARPSICH 1");
}

#[test]
fn a_run_of_spaces_inside_a_name_becomes_one() {
    // Authors spaced names out to line them up on the DX7's display. Kept as they were, the file
    // name is hard to type and reads as a mistake.
    assert_eq!(file_stem_for("SYN   LEAD", 14), "SYN LEAD");
}

#[test]
fn a_slash_cannot_reach_the_file_name() {
    // A slash means a directory, so a name holding one would write somewhere nobody asked for, or
    // fail. A backslash is also removed.
    assert_eq!(file_stem_for("BASS/LEAD ", 3), "BASS-LEAD");
    assert!(!file_stem_for("A/B\\C:D", 3).contains('/'));
    assert!(!file_stem_for("A/B\\C:D", 3).contains('\\'));
}

#[test]
fn a_name_that_would_hide_the_file_is_given_something_in_front() {
    // A leading full stop hides a file on this platform. A patch a person cannot see in their own
    // directory is worse than one whose name gained a hyphen. A name of only full stops is unnamed.
    assert_eq!(file_stem_for(".HIDDEN   ", 7), "-.HIDDEN");
    assert_eq!(file_stem_for("..", 7), unnamed(7));
    assert_eq!(file_stem_for(".", 7), unnamed(7));
}

#[test]
fn a_name_with_nothing_in_it_becomes_its_place_in_the_bank() {
    // Numbered rather than shared, so that thirty-two unnamed voices stay thirty-two files.
    assert_eq!(file_stem_for("          ", 12), "sound 12");
    assert_eq!(file_stem_for("", 1), "sound 1");
    assert_ne!(file_stem_for("", 1), file_stem_for("", 2));
}

#[test]
fn a_repeated_name_is_numbered_rather_than_lost() {
    // If this is wrong a patch is lost silently: two patches sharing a file name means the second
    // replaces the first.
    let mut taken = BTreeSet::new();
    taken.insert("BRASS 1".to_owned());
    assert_eq!(made_unique("BRASS 1", &taken), "BRASS 1 (2)");

    taken.insert("BRASS 1 (2)".to_owned());
    assert_eq!(made_unique("BRASS 1", &taken), "BRASS 1 (3)");

    assert_eq!(made_unique("STRINGS", &taken), "STRINGS");
}

#[test]
fn every_name_a_real_bank_can_hold_gives_a_usable_file_name() {
    // A sweep over every byte value between two letters, since nothing in the file format
    // restricts them. For all of them the stem is not empty, holds no slash or backslash, does not
    // begin with a full stop, and has no whitespace at either end.
    for byte in 0u8..=255 {
        let name = format!("A{}B", byte as char);
        let stem = file_stem_for(&name, 1);
        assert!(!stem.is_empty(), "byte {byte} produced nothing");
        assert!(!stem.contains('/'), "byte {byte} produced a path separator");
        assert!(!stem.contains('\\'), "byte {byte} produced a backslash");
        assert!(!stem.starts_with('.'), "byte {byte} produced a hidden file");
        assert_eq!(stem.trim(), stem, "byte {byte} produced padding");
    }
}

/// `ST.PATCH.15` criterion 4: the name shown is the one the DX7's display shows. It differs from
/// ASCII in three characters, a byte with its top bit set is read without it, and trailing spaces
/// and zero bytes are removed.
#[test]
fn a_name_shows_as_the_dx7_shows_it() {
    assert_eq!(as_the_dx7_shows(b"BACK\\SLASH"), "BACK\u{a5}SLASH");
    assert_eq!(as_the_dx7_shows(b"~~~~~~~~~~"), "\u{2192}".repeat(10));
    assert_eq!(
        as_the_dx7_shows(&[b'L', b'E', b'F', b'T', 0x7f]),
        "LEFT\u{2190}"
    );
    // The top bit is spare: 0xC2 is read as 0x42, `B`, and 0xDC as 0x5C, which shows as ¥.
    assert_eq!(
        as_the_dx7_shows(&[0xc2, b'A', b'S', b'S', 0xdc]),
        "BASS\u{a5}"
    );
    // Padding at the end, spaces or the zero bytes some editors wrote, is not part of the name.
    assert_eq!(as_the_dx7_shows(b"PIANO 1   "), "PIANO 1");
    assert_eq!(as_the_dx7_shows(b"PIANO\0\0\0\0\0"), "PIANO");
    // Ordinary ASCII is unchanged.
    assert_eq!(as_the_dx7_shows(b"E.PIANO 1 "), "E.PIANO 1");
}

/// `ST.PATCH.15` criterion 3, for the name rule alone: a slot whose name is empty or only hyphens,
/// once its padding is removed, is a placeholder; anything else is a name.
#[test]
fn a_placeholder_is_a_name_of_nothing_or_only_hyphens() {
    for placeholder in [
        &b"----------"[..],
        b"          ",
        b"\0\0\0\0\0\0\0\0\0\0",
        b"  ---     ",
        b"-----\0\0\0\0\0",
    ] {
        assert!(
            is_a_placeholder(placeholder),
            "{placeholder:?} is a placeholder"
        );
    }
    for name in [
        &b"BRASS 1   "[..],
        b"-- ORGAN -",
        b"~~~~~~~~~~",
        b"-.-.-.-.-.",
    ] {
        assert!(!is_a_placeholder(name), "{name:?} is a name");
    }
}
