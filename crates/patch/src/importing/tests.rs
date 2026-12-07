//! Tests for importing whole banks as patch files.
//!
//! The banks these build are synthetic, deliberately: the factory banks are Yamaha's and are not
//! part of this project, and a bank built from bytes here also lets a name be repeated on purpose.
//! Each is imported as the program imports one, through [`banks`], from a file.

use super::*;
use crate::load;
use crate::tests::support::{Voice, bank_of, distinct, imported, write_making_folders};
use phaisor_engine::graph::OPERATORS;
use phaisor_test_support::permissions::set_mode;

/// One voice in the packed form a bank file holds, complete enough to import, and different from
/// every other this returns ([`distinct`]): the tests here that repeat a name are about names, and
/// two calls with one name are two different voices sharing it. A test about a repeated patch
/// repeats the bytes this returns.
///
/// `fixed` is given for operators 1 to 6; the file stores operator 6 first, and the reversal is
/// what would catch a wrong reversal in the code under test.
fn packed(name: &str, fixed: [bool; OPERATORS]) -> Vec<u8> {
    distinct(
        Voice {
            feedback: 7,
            output: [85; OPERATORS],
            fixed,
            ..Voice::named(name)
        }
        .packed(),
    )
}

/// One voice of this name with every operator at a ratio.
fn named(name: &str) -> Vec<u8> {
    packed(name, [false; OPERATORS])
}

/// What came of each voice of a bank imported into `into`, which nothing refuses.
fn import_of(
    bank: &[u8],
    into: &Path,
    only: Option<usize>,
    existing: Existing,
) -> Vec<(usize, Outcome)> {
    imported(bank, into, only, existing).expect("the bank is imported")
}

/// A directory of this test's own, emptied first so that a run never depends on the last one.
fn somewhere(named: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("import-bank-{named}"))
}

/// How many entries a directory holds.
fn entries_in(directory: &Path) -> usize {
    std::fs::read_dir(directory)
        .expect("the directory can be read")
        .count()
}

/// The stems an import wrote, in the order it wrote them.
fn stems_written<'a>(outcomes: impl IntoIterator<Item = &'a (usize, Outcome)>) -> Vec<String> {
    outcomes
        .into_iter()
        .filter_map(|(_, outcome)| match outcome {
            Outcome::Written { stem, .. } => Some(stem.clone()),
            Outcome::Refused(_) | Outcome::Skipped | Outcome::Repeated { .. } => None,
        })
        .collect()
}

/// All thirty-two voices of the bank are written, and every patch written loads.
///
/// The instrument's own loader reads them back, not a copy of its rules written for the test,
/// which would pass while the instrument failed.
#[test]
fn every_sound_written_is_one_the_instrument_can_load() {
    let into = somewhere("loadable");
    let bank = bank_of(&[named("BRASS 1"), named("STRINGS")]);

    let outcomes = import_of(&bank, &into, None, Existing::Kept);
    assert_eq!(outcomes.len(), VOICES, "a bank holds thirty-two sounds");

    let mut written = 0;
    for (voice, outcome) in &outcomes {
        if let Outcome::Written { file, .. } = outcome {
            load(file).unwrap_or_else(|fault| {
                panic!("sound {voice} was written and the instrument cannot load it: {fault}")
            });
            written += 1;
        }
    }
    assert_eq!(
        written, VOICES,
        "every sound in this bank is importable, so every one must be written"
    );
}

/// No voice of a well-formed bank is refused, a voice with a fixed-frequency operator included,
/// and every one of the thirty-two is written, one file each.
///
/// Nothing about a voice's contents can refuse it; every remaining fault is about the file. The
/// machinery for reporting a refusal is kept, because the next thing this importer cannot read
/// will need it; this test pins that it is not used. Every voice of the bank is a different patch
/// with a name, so none is a skip or a repeat either.
#[test]
fn every_sound_in_a_bank_is_written_including_the_ones_once_refused() {
    let into = somewhere("no refusals");
    let mut fixed = [false; OPERATORS];
    fixed[4] = true; // operator 5, as a person numbers them
    let bank = bank_of(&[named("PLAYABLE"), packed("TUB BELLS", fixed)]);

    let outcomes = import_of(&bank, &into, None, Existing::Kept);
    let refused: Vec<&Outcome> = outcomes
        .iter()
        .map(|(_, outcome)| outcome)
        .filter(|outcome| matches!(outcome, Outcome::Refused(_)))
        .collect();

    assert!(
        refused.is_empty(),
        "nothing about a sound's contents can refuse it now, and {} were refused",
        refused.len()
    );
    let written = Counts::of(&outcomes).written;
    assert_eq!(
        (outcomes.len(), written),
        (VOICES, VOICES),
        "every sound in the bank must be written, and of {} outcomes {written} were",
        outcomes.len()
    );
    assert_eq!(
        entries_in(&into),
        VOICES,
        "there must be one file for every sound"
    );
}

/// Voices sharing a name become separate files, each under its own stem, one file per patch
/// written.
///
/// If this failed, the second would silently overwrite the first.
#[test]
fn two_sounds_with_the_same_name_both_survive() {
    let into = somewhere("repeats");
    let bank = bank_of(&[named("BRASS 1"), named("BRASS 1"), named("BRASS 1")]);

    let outcomes = import_of(&bank, &into, None, Existing::Kept);
    let stems = stems_written(&outcomes);

    let different: BTreeSet<&String> = stems.iter().collect();
    assert_eq!(
        different.len(),
        stems.len(),
        "every written sound must have its own name, and these did not: {stems:?}"
    );
    assert_eq!(
        entries_in(&into),
        stems.len(),
        "there must be one file for every sound written"
    );
}

/// Importing twice without asking to replace leaves the first import's file unchanged, and the
/// second is written under another name.
///
/// The second import is a different voice of the same name, which is the case this guards: the
/// same voice imported again is a repeat and writes nothing
/// (`a_sound_already_in_the_bank_is_not_imported_again`).
#[test]
fn a_second_import_does_not_quietly_replace_the_first() {
    let into = somewhere("twice");
    let bank = bank_of(&[named("PIANO 1")]);
    let another = bank_of(&[named("PIANO 1")]);

    let first = import_of(&bank, &into, Some(1), Existing::Kept);
    let Some((_, Outcome::Written { file, stem, .. })) = first.first() else {
        panic!("the first import must write something")
    };
    let was = std::fs::read_to_string(file).expect("the file was written");
    let first_stem = stem.clone();

    let second = import_of(&another, &into, Some(1), Existing::Kept);
    let Some((_, Outcome::Written { stem, .. })) = second.first() else {
        panic!("the second import must also write something, under another name")
    };
    assert_ne!(
        *stem, first_stem,
        "a second import must not take the first one's name"
    );
    assert_eq!(
        std::fs::read_to_string(file).expect("the first file is still there"),
        was,
        "the first import's file must be untouched"
    );
}

/// Asking to replace writes over the file under the same stem, leaving one file, not two.
#[test]
fn asking_to_replace_replaces() {
    let into = somewhere("replace");
    let bank = bank_of(&[named("PIANO 1")]);

    let first = import_of(&bank, &into, Some(1), Existing::Kept);
    let Some((_, Outcome::Written { stem, .. })) = first.first() else {
        panic!("the first import must write something")
    };
    let first_stem = stem.clone();

    let again = import_of(&bank, &into, Some(1), Existing::Replaced);
    let Some((_, Outcome::Written { stem, .. })) = again.first() else {
        panic!("replacing must write something")
    };
    assert_eq!(*stem, first_stem, "replacing must keep the same name");
    assert_eq!(
        entries_in(&into),
        1,
        "replacing must leave one file, not two"
    );
}

/// A directory that does not exist yet is made rather than refused.
#[test]
fn a_directory_that_is_not_there_yet_is_made() {
    let place = somewhere("fresh");
    let into = place.join("deeper").join("still-deeper");
    let bank = bank_of(&[named("FLUTE 1")]);

    let outcomes = import_of(&bank, &into, Some(1), Existing::Kept);
    let Some((_, Outcome::Written { file, .. })) = outcomes.first() else {
        panic!("a missing directory must not stop an import")
    };
    assert!(file.exists(), "the sound must actually be on disk");
}

/// What could not be reproduced exactly is named on a real import: something is approximated, every
/// item is named in words, and the grouped list names the one voice against every item.
#[test]
fn what_was_not_honoured_is_counted_and_reported() {
    let into = somewhere("losses");
    let bank = bank_of(&[named("BRASS 1")]);

    let outcomes = import_of(&bank, &into, Some(1), Existing::Kept);
    let Some((_, Outcome::Written { lost, .. })) = outcomes.first() else {
        panic!("this sound imports")
    };
    assert!(
        !lost.is_empty(),
        "this voice's fastest envelope rates are approximated, so this can never be empty"
    );

    // The names, on a real import rather than a hand-built one: this is the only test that covers
    // `what_was_lost`'s answer reaching `Outcome::Written`, since the two below build their
    // outcomes by hand.
    assert!(
        lost.iter().all(|item| !item.what.trim().is_empty()),
        "an item named with an empty description tells a person nothing"
    );
    // The grouping a person reads is built from these, on this same real import.
    let shared = shared_across(&outcomes);
    assert_eq!(
        shared.len(),
        lost.len(),
        "one sound's items must each appear once in the grouped list"
    );
    for item in &shared {
        assert_eq!(
            item.sounds,
            vec![1],
            "a one-sound import must name that sound against every item"
        );
    }
    assert_eq!(
        Counts::of(&outcomes).written,
        1,
        "one sound was written and the report says so from this same expression"
    );
    assert_eq!(affected_in_words(&[1], 1), "voice 1");
}

/// "Every" is said only when more than one patch was written and the item affects all of them.
///
/// A single-voice import writes one patch, so comparing the affected voices with the number
/// written would claim that an item affects the whole bank.
#[test]
fn a_single_sound_import_never_claims_to_speak_for_the_bank() {
    // One patch written, one voice affected.
    assert_eq!(
        affected_in_words(&[11], 1),
        "voice 11",
        "a single-voice import must name the voice, not claim to speak for a bank"
    );

    // A whole-bank import where an item affects every patch.
    let all: Vec<usize> = (1..=32).collect();
    assert_eq!(affected_in_words(&all, 32), "every voice imported");

    // A whole-bank import where it does not.
    assert_eq!(affected_in_words(&[1, 3, 7], 32), "voices 1, 3, 7");

    // Two written, both affected: "every" is true here and is said.
    assert_eq!(affected_in_words(&[1, 2], 2), "every voice imported");

    // Two written, one affected.
    assert_eq!(affected_in_words(&[2], 2), "voice 2");
}

/// What could not be reproduced exactly is gathered once per item, naming every voice it affects
/// and no other, and each voice's counts equal the items naming it.
///
/// The counts in the report's table and the names below it are two views of one list, so a test
/// of the grouping checks both.
#[test]
fn every_item_is_gathered_once_with_the_sounds_it_affects() {
    use crate::dx7::Loss;

    let written = |voice: usize, lost: Vec<Loss>| {
        (
            voice,
            Outcome::Written {
                stem: format!("sound {voice}"),
                file: PathBuf::from(format!("{voice}.phaisor")),
                lost,
            },
        )
    };
    let sync = || Loss {
        what: "a slower envelope".to_owned(),
    };
    let detune = || Loss {
        what: "a slight detuning".to_owned(),
    };

    let outcomes = vec![
        written(1, vec![sync(), detune()]),
        written(2, vec![sync()]),
        (
            3,
            Outcome::Refused(Refusal::NotConverted {
                name: "NOT A SOUND".to_owned(),
                because: dx7::Error::NoSuchAlgorithm { asked: 33 },
            }),
        ),
        written(4, vec![detune()]),
    ];

    assert_eq!(
        Counts::of(&outcomes).written,
        3,
        "a refused sound is not a written one"
    );
    assert_eq!(
        shared_across(&outcomes),
        vec![
            Shared {
                what: "a slower envelope".to_owned(),
                sounds: vec![1, 2],
            },
            Shared {
                what: "a slight detuning".to_owned(),
                sounds: vec![1, 4],
            },
        ],
        "each item must appear once, naming every sound that carries it and no others"
    );

    // The counts in the table must equal the names below it, for every voice.
    for (voice, outcome) in &outcomes {
        let Outcome::Written { lost, .. } = outcome else {
            continue;
        };
        let named = shared_across(&outcomes)
            .iter()
            .filter(|item| item.sounds.contains(voice))
            .count();
        assert_eq!(
            lost.len(),
            named,
            "sound {voice}'s count and the items naming it disagree"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// Importing more than one bank at a time.
// ---------------------------------------------------------------------------------------------

/// Writes a bank holding these voices into a directory of the test's own, making the directories
/// above it as needed.
fn bank_file_at(place: &Path, relative: &str, sounds: &[Vec<u8>]) -> PathBuf {
    let path = place.join(relative);
    write_making_folders(&path, bank_of(sounds));
    path
}

/// Two banks in a directory, `ROM1A` holding BRASS 1 and `ROM1B` holding STRINGS.
fn two_banks_at(place: &Path) {
    bank_file_at(place, "ROM1A.syx", &[named("BRASS 1")]);
    bank_file_at(place, "ROM1B.syx", &[named("STRINGS")]);
}

/// A named file that is not a bank stops the whole import, naming that file, before any patch is
/// written.
///
/// The good bank is named first, so an import that checked one file at a time would have written
/// all thirty-two of its patches before reaching the second name. Naming a file is a claim that it
/// is a bank, and a wrong claim is worth stopping for, which is useful only before anything has
/// been written.
#[test]
fn a_named_file_that_is_not_a_bank_stops_the_whole_import_before_anything_is_written() {
    let place = somewhere("named-not-a-bank");
    let into = somewhere("named-not-a-bank-into");
    let good = bank_file_at(&place, "ROM1A.syx", &[named("BRASS 1")]);
    let rubbish = place.join("ROM1B.syx");
    std::fs::write(&rubbish, b"this is not a bank").expect("a test file can be written");

    let outcome = banks(&[good, rubbish.clone()], &into, None, Existing::Kept);

    let Err(NothingImported { refused }) = outcome else {
        panic!("an import naming a file that is not a bank must refuse")
    };
    assert_eq!(refused.len(), 1, "one file was refused: {refused:?}");
    assert_eq!(refused[0].0, rubbish);
    assert!(
        matches!(refused[0].1, Refusal::NotABank(_)),
        "refused as not a bank: {:?}",
        refused[0].1
    );
    assert!(
        refused[0].1.to_string().contains("not a bank"),
        "the reason says what was wrong: {}",
        refused[0].1
    );
    assert_eq!(
        entries_in(&into),
        0,
        "nothing may be written when a named file is refused, not even from the bank named first"
    );
}

/// A stray file under a directory is passed over by name with the reason, and every real bank
/// still imports.
///
/// The opposite rule to the test above, deliberately. Naming a directory is not a claim about any
/// file in it, and a real collection holds files that end in `.syx` and are not banks; refusing
/// four hundred banks over one of them would refuse what was asked for.
#[test]
fn a_stray_file_in_a_directory_is_passed_over_and_the_rest_are_imported() {
    let place = somewhere("stray");
    let into = somewhere("stray-into");
    two_banks_at(&place);
    let stray = place.join("half-a-voice.syx");
    std::fs::write(&stray, b"too short to be a bank").expect("a test file can be written");

    let import = banks(std::slice::from_ref(&place), &into, None, Existing::Kept)
        .expect("no named file was refused");

    assert_eq!(import.banks.len(), 2, "both real banks were imported");
    assert_eq!(
        import.counts().written,
        VOICES * 2,
        "every sound of both banks is written"
    );
    assert_eq!(
        import.passed_over.len(),
        1,
        "one file was passed over: {:?}",
        import.passed_over
    );
    assert_eq!(import.passed_over[0].0, stray);
    assert!(
        matches!(import.passed_over[0].1, Refusal::NotABank(_)),
        "passed over as not a bank: {:?}",
        import.passed_over[0].1
    );
    assert!(
        import.passed_over[0].1.to_string().contains("not a bank"),
        "the reason says what was wrong: {}",
        import.passed_over[0].1
    );
}

/// A name that appears in seventy banks of one import gives seventy patches, each under its own
/// stem, not some patches and refusals.
///
/// A directory tree of cartridges repeats a name like `BRASS 1` many times, so `CAP.PATCH.NAME`'s
/// numbering of a repeat has no fixed ceiling: it derives from how many names are taken.
#[test]
fn a_name_in_two_banks_of_one_import_gives_two_sounds() {
    let place = somewhere("repeated-name");
    let into = somewhere("repeated-name-into");
    // Seventy banks, each holding a voice of the same name: more than sixty-four, so a fixed
    // ceiling of that size would refuse the last six.
    let banks_wanted = 70;
    for number in 0..banks_wanted {
        bank_file_at(
            &place,
            &format!("bank-{number:03}.syx"),
            &[named("BRASS 1")],
        );
    }

    let import = banks(std::slice::from_ref(&place), &into, Some(1), Existing::Kept)
        .expect("no named file was refused");

    assert_eq!(import.banks.len(), banks_wanted);
    assert_eq!(
        import.counts().written,
        banks_wanted,
        "every one of the seventy sounds called BRASS 1 must be written"
    );
    let stems: BTreeSet<String> =
        stems_written(import.banks.iter().flat_map(|bank| &bank.outcomes))
            .into_iter()
            .collect();
    assert_eq!(
        stems.len(),
        banks_wanted,
        "and each must have a name of its own, or one has silently replaced another"
    );
}

/// An item that could not be reproduced exactly names every bank it appears in, once each, with
/// the count of patches carrying it, and the whole-import summary holds exactly the items the banks
/// hold separately.
///
/// Across many banks the grouping is by bank rather than by patch, because naming every patch of a
/// tree of several hundred banks is tens of thousands of names. This asserts that the narrowing is
/// to banks and not to nothing.
#[test]
fn an_item_across_banks_names_every_bank_it_appears_in() {
    let place = somewhere("across-banks");
    let into = somewhere("across-banks-into");
    two_banks_at(&place);

    let import = banks(std::slice::from_ref(&place), &into, Some(1), Existing::Kept)
        .expect("no named file was refused");
    let across = shared_across_banks(&import);

    assert!(
        !across.is_empty(),
        "some parameters are approximated on import, so something is reported"
    );
    for item in &across {
        assert!(!item.what.trim().is_empty(), "every item is named in words");
        assert_eq!(
            item.banks,
            vec!["ROM1A".to_owned(), "ROM1B".to_owned()],
            "both banks carry the same synthetic sound, so every item is in both, named once each"
        );
        assert_eq!(item.sounds, 2, "one sound from each bank carries it");
    }
    // Every item of every bank reaches the summary, or the summary is silently short.
    let separately: BTreeSet<String> = import
        .banks
        .iter()
        .flat_map(|bank| shared_across(&bank.outcomes))
        .map(|item| item.what)
        .collect();
    let together: BTreeSet<String> = across.iter().map(|item| item.what.clone()).collect();
    assert_eq!(
        separately, together,
        "the whole-import summary must hold exactly the items the banks hold separately"
    );
}

/// The same directory imported twice into empty directories writes the same names in the same
/// order.
///
/// `ST.PATCH.02`'s sixth criterion, for a tree of banks rather than one. The names depend on the
/// order the banks are read in, because a name already taken is numbered; if that order came from
/// the file system rather than a rule, the same command could write different names on different
/// days.
#[test]
fn importing_a_directory_twice_writes_the_same_names_in_the_same_order() {
    let place = somewhere("repeatable");
    for number in 0..5 {
        bank_file_at(
            &place,
            &format!("under/bank-{number}.syx"),
            &[named("BRASS 1"), named("STRINGS")],
        );
    }

    let names = |into: &Path| -> Vec<String> {
        let import = banks(std::slice::from_ref(&place), into, None, Existing::Kept)
            .expect("nothing is refused");
        stems_written(import.banks.iter().flat_map(|bank| &bank.outcomes))
    };

    let once = names(&somewhere("repeatable-into-1"));
    let again = names(&somewhere("repeatable-into-2"));
    assert!(!once.is_empty(), "something was written");
    assert_eq!(
        once, again,
        "two runs of the same import must write the same names in the same order"
    );
}

/// Asking to replace never lets one bank of the same import overwrite another's patches: three
/// banks with one name give three files, and the count reported is the count on disk.
///
/// `--replace` means "you may write over what was already here", not "later banks may write over
/// earlier ones". Without the distinction, importing 41 cartridges with `--replace` would report
/// 1,312 patches written and leave 1,206 files.
#[test]
fn replacing_never_lets_one_bank_overwrite_another_in_the_same_import() {
    let place = somewhere("replace-across");
    let into = somewhere("replace-across-into");
    // Three banks, each holding a voice of the same name.
    for number in 0..3 {
        bank_file_at(&place, &format!("bank-{number}.syx"), &[named("BRASS 1")]);
    }

    let import = banks(
        std::slice::from_ref(&place),
        &into,
        Some(1),
        Existing::Replaced,
    )
    .expect("nothing is refused");

    let written = import.counts().written;
    assert_eq!(written, 3, "all three were reported written");
    assert_eq!(
        entries_in(&into),
        written,
        "and the count reported must be the count on disk, or the report flatters the import"
    );
}

/// Asking to replace still writes over what was already there: a directory already holding a patch
/// of that name ends with one file, not two.
///
/// The guard tested above must not make `--replace` behave like an import without it.
#[test]
fn replacing_still_writes_over_what_was_already_there() {
    let place = somewhere("replace-existing");
    let into = somewhere("replace-existing-into");
    bank_file_at(&place, "bank.syx", &[named("BRASS 1")]);

    banks(std::slice::from_ref(&place), &into, Some(1), Existing::Kept)
        .expect("nothing is refused");
    assert_eq!(entries_in(&into), 1, "the first import wrote one sound");

    banks(
        std::slice::from_ref(&place),
        &into,
        Some(1),
        Existing::Replaced,
    )
    .expect("nothing is refused");
    assert_eq!(
        entries_in(&into),
        1,
        "replacing must leave one file, not two"
    );
}

// ---------------------------------------------------------------------------------------------
// Placeholder slots, files that are not voice banks, the DX7's own characters in names, HOME
// refused, and a report for each file.
// ---------------------------------------------------------------------------------------------

/// `ST.PATCH.15` criterion 3: a slot named with only hyphens, spaces, zero bytes or nothing is
/// skipped and counted, and no file is written for it.
#[test]
fn a_placeholder_slot_is_skipped_and_counted() {
    let into = somewhere("placeholders");
    let bank = bank_of(&[
        named("REAL ONE"),
        named("----------"),
        named(""),
        named("\0\0\0\0\0\0\0\0\0\0"),
        named("   ---    "),
        named("REAL TWO"),
    ]);
    let outcomes = import_of(&bank, &into, None, Existing::Kept);
    let skipped: Vec<usize> = outcomes
        .iter()
        .filter(|(_, outcome)| matches!(outcome, Outcome::Skipped))
        .map(|(voice, _)| *voice)
        .collect();
    assert_eq!(skipped, vec![2, 3, 4, 5]);
    assert_eq!(Counts::of(&outcomes).skipped, 4);
    assert_eq!(Counts::of(&outcomes).written, VOICES - 4);
    assert_eq!(
        entries_in(&into),
        VOICES - 4,
        "no file is written for an empty slot"
    );
}

/// A bank whose given names hold a control character in `holding` of its slots.
fn bank_with_control_characters(holding: usize) -> Vec<u8> {
    let sounds: Vec<Vec<u8>> = (0..VOICES)
        .map(|slot| {
            let name = if slot < holding {
                format!("BAD\u{1}{slot}")
            } else {
                format!("GOOD {slot}")
            };
            named(&name)
        })
        .collect();
    bank_of(&sounds)
}

/// `ST.PATCH.15` criterion 5: a file of a bank's size with five names holding control characters is
/// not a voice bank. Nothing from it is written, and the refusal says so; named, it stops the whole
/// import before anything is written, and found under a directory, it is passed over. Four such
/// names are taken as typing slips and the bank is imported.
#[test]
fn a_file_whose_names_are_not_text_is_refused_before_anything_is_written() {
    let into = somewhere("not-voices");
    let refused = imported(
        &bank_with_control_characters(5),
        &into,
        None,
        Existing::Kept,
    )
    .expect_err("a file whose names are not text is refused");
    let [(_, why)] = refused.as_slice() else {
        panic!("the one file named is refused, and nothing else: {refused:?}");
    };
    assert!(
        matches!(why, Refusal::NotVoices { holding: 5 }),
        "refused as not voices, five names holding control characters: {why:?}"
    );
    assert!(why.to_string().contains("not a DX7 voice bank"), "{why}");
    assert_eq!(entries_in(&into), 0);

    let slips = import_of(
        &bank_with_control_characters(4),
        &into,
        None,
        Existing::Kept,
    );
    assert_eq!(
        Counts::of(&slips).written,
        VOICES,
        "four slips leave a voice bank"
    );

    // Named, it stops the whole import; found under a directory, it is passed over.
    let place = somewhere("not-voices-tree");
    let bad = bank_file_at(&place, "dumps/perf.syx", &[]);
    std::fs::write(&bad, bank_with_control_characters(7)).expect("written");
    let good = bank_file_at(&place, "dumps/voices.syx", &[named("FINE")]);
    let elsewhere = somewhere("not-voices-into");
    let stopped = banks(&[bad.clone(), good], &elsewhere, None, Existing::Kept)
        .expect_err("a named file that is not a voice bank stops the import");
    assert!(
        stopped
            .refused
            .iter()
            .any(|(file, why)| *file == bad && why.to_string().contains("not a DX7"))
    );
    assert_eq!(entries_in(&elsewhere), 0);
    let found = banks(&[place.join("dumps")], &elsewhere, None, Existing::Kept)
        .expect("a directory's stray file is passed over");
    assert_eq!(found.banks.len(), 1);
    assert!(found.passed_over.iter().any(|(file, _)| *file == bad));
}

/// `ST.PATCH.15` criterion 4, through the import: the name kept inside the patch is the one the DX7
/// shows, with `~` as → and `\` as ¥.
#[test]
fn an_imported_name_is_kept_as_the_dx7_shows_it() {
    let into = somewhere("dx7-characters");
    let bank = bank_of(&[named("A~B\\C")]);
    let outcomes = import_of(&bank, &into, Some(1), Existing::Kept);
    let Some((_, Outcome::Written { file, .. })) = outcomes.first() else {
        panic!("the sound should be written: {outcomes:?}");
    };
    let called = crate::load_whole(file).expect("it loads").name;
    assert_eq!(called.as_deref(), Some("A\u{2192}B\u{a5}C"));
}

/// HOME is refused as a destination before anything is read or written, and nothing is written
/// into it.
#[test]
fn importing_into_home_is_refused() {
    let place = somewhere("into-home");
    let home = place.join(crate::banks::HOME);
    std::fs::create_dir_all(&home).expect("made");
    let bank = bank_file_at(&place, "one.syx", &[named("ONE")]);
    let refused = banks(&[bank], &home, None, Existing::Kept)
        .expect_err("HOME is refused")
        .refused;
    assert!(
        matches!(refused.as_slice(), [(into, Refusal::Home)] if *into == home),
        "refused as HOME, once: {refused:?}"
    );
    assert!(refused[0].1.to_string().contains("HOME is read-only"));
    assert_eq!(entries_in(&home), 0);
}

/// A destination that is there and cannot be read stops the whole import before anything is
/// written, and says so. Taken as empty, it would hide every patch already in it: a repeat would be
/// written again, and a voice whose name is taken refused as in the way rather than numbered.
///
/// The folder can be written and its names looked up but not listed (mode 300), so an import that
/// went ahead would write into it.
#[test]
fn a_destination_that_cannot_be_read_stops_the_whole_import_before_anything_is_written() {
    let place = somewhere("unreadable-destination");
    let into = place.join("Pads");
    let bank = bank_file_at(&place, "bank.syx", &[named("BRASS 1"), named("STRINGS")]);
    banks(std::slice::from_ref(&bank), &into, Some(1), Existing::Kept).expect("imported once");
    let before = crate::tests::support::names_in(&into);

    set_mode(&into, 0o300);
    let outcome = banks(std::slice::from_ref(&bank), &into, None, Existing::Kept);
    set_mode(&into, 0o755);

    let refused = match outcome {
        Err(NothingImported { refused }) => refused,
        Ok(import) => panic!(
            "an import into a folder it cannot read must refuse, and it went ahead: {:?}",
            import.counts()
        ),
    };
    assert!(
        matches!(refused.as_slice(), [(path, Refusal::DestinationUnreadable(_))] if *path == into),
        "refused as a destination that cannot be read, once: {refused:?}"
    );
    assert!(
        refused[0].1.to_string().starts_with(
            "it cannot be read, so the patches already in it cannot be checked for repeats or for \
             names in use: "
        ),
        "{}",
        refused[0].1
    );
    assert_eq!(
        crate::tests::support::names_in(&into),
        before,
        "nothing is written"
    );
}

/// `ST.PATCH.15` criterion 2: a folder of several banks is imported, and what came of each file,
/// patches written and empty slots skipped, is reported for that file; a file that is not a bank
/// is passed over.
#[test]
fn each_file_of_a_folder_is_reported_with_what_came_of_it() {
    let place = somewhere("per-file");
    bank_file_at(&place, "folder/first.syx", &[named("ONE")]);
    bank_file_at(
        &place,
        "folder/deeper/second.syx",
        &[named("TWO"), named("----------")],
    );
    let stray = place.join("folder").join("not-a-bank.syx");
    std::fs::write(&stray, b"rubbish").expect("written");
    let into = somewhere("per-file-into");
    let import = banks(&[place.join("folder")], &into, None, Existing::Kept).expect("imported");
    let report: Vec<(String, usize, usize)> = import
        .banks
        .iter()
        .map(|bank| {
            (
                bank.name(),
                Counts::of(&bank.outcomes).written,
                Counts::of(&bank.outcomes).skipped,
            )
        })
        .collect();
    assert_eq!(
        report,
        vec![
            ("second".to_owned(), VOICES - 1, 1),
            ("first".to_owned(), VOICES, 0)
        ]
    );
    assert_eq!(import.passed_over.len(), 1);
    assert_eq!(import.passed_over[0].0, stray);
}

// ---------------------------------------------------------------------------------------------
// A repeated patch is skipped and counted, whatever it is called.
// ---------------------------------------------------------------------------------------------

/// The same voice three times in one bank, the second time under another name, is written once,
/// under the first name, and the others are counted as repeats of it.
#[test]
fn a_repeated_sound_is_skipped_whatever_its_name() {
    let into = somewhere("repeat-in-bank");
    let sound = named("STRINGS 1");
    let mut renamed = sound.clone();
    renamed[118..128].copy_from_slice(b"STRINGS 2 ");
    let bank = bank_of(&[sound.clone(), renamed, sound]);

    let outcomes = import_of(&bank, &into, None, Existing::Kept);

    assert_eq!(Counts::of(&outcomes).repeated, 2, "{outcomes:?}");
    assert!(
        matches!(&outcomes[1].1, Outcome::Repeated { of } if of == "STRINGS 1"),
        "the second is a repeat of the first, whatever its own name: {:?}",
        outcomes[1].1
    );
    assert!(matches!(&outcomes[2].1, Outcome::Repeated { .. }));
    let stems = stems_written(&outcomes);
    assert_eq!(stems.first().map(String::as_str), Some("STRINGS 1"));
    assert!(
        !stems.iter().any(|stem| stem.starts_with("STRINGS 2")),
        "the repeat is not written under its own name: {stems:?}"
    );
    assert_eq!(Counts::of(&outcomes).written, VOICES - 2);
    assert_eq!(
        entries_in(&into),
        VOICES - 2,
        "no file is written for a repeat"
    );
}

/// A voice in two banks of one import is written once and counted once as a repeat.
#[test]
fn a_repeat_across_banks_of_one_import_is_skipped() {
    let place = somewhere("repeat-across");
    let into = somewhere("repeat-across-into");
    let sound = named("E.PIANO 1");
    bank_file_at(&place, "bank-a.syx", std::slice::from_ref(&sound));
    bank_file_at(&place, "bank-b.syx", std::slice::from_ref(&sound));

    let import = banks(std::slice::from_ref(&place), &into, Some(1), Existing::Kept)
        .expect("nothing is refused");

    let Counts {
        written, repeated, ..
    } = import.counts();
    assert_eq!((written, repeated), (1, 1));
    assert_eq!(entries_in(&into), 1);
}

/// Importing a bank again into the bank it was imported into writes nothing and leaves what was
/// there unchanged; a patch saved there by hand is compared the same way.
#[test]
fn a_sound_already_in_the_bank_is_not_imported_again() {
    let into = somewhere("repeat-in-place");
    let bank = bank_of(&[named("PIANO 1")]);
    let first = import_of(&bank, &into, None, Existing::Kept);
    assert_eq!(Counts::of(&first).written, VOICES);
    let listed = || -> BTreeSet<PathBuf> {
        std::fs::read_dir(&into)
            .expect("listed")
            .map(|entry| entry.expect("an entry").path())
            .collect()
    };
    let before = listed();

    let again = import_of(&bank, &into, None, Existing::Kept);

    assert_eq!(Counts::of(&again).written, 0, "{again:?}");
    assert_eq!(Counts::of(&again).repeated, VOICES);
    assert_eq!(before, listed(), "nothing is added and nothing taken away");

    // Saved by hand: a patch written by the instrument's own save, under a name of its own, is the
    // same patch as the voice it came from.
    let by_hand = somewhere("repeat-by-hand");
    let sound = named("ORGAN");
    let patch = dx7::import(&bank_of(std::slice::from_ref(&sound)), 1).expect("imported");
    crate::save(
        &patch,
        &by_hand.join("My organ.phaisor"),
        Some("My organ"),
        None,
    )
    .expect("saved");
    let outcomes = import_of(&bank_of(&[sound]), &by_hand, Some(1), Existing::Kept);
    assert!(
        matches!(&outcomes[0].1, Outcome::Repeated { of } if of == "My organ"),
        "{outcomes:?}"
    );
}

/// A voice differing from another by one step of one operator's output level is not a repeat.
#[test]
fn a_sound_differing_in_one_setting_is_not_a_repeat() {
    let into = somewhere("repeat-one-setting");
    let sound = named("BASS");
    let mut louder = sound.clone();
    louder[14] = 86; // operator 6's output level, one step up
    let outcomes = import_of(&bank_of(&[sound, louder]), &into, None, Existing::Kept);
    assert_eq!(Counts::of(&outcomes).repeated, 0, "{outcomes:?}");
    assert_eq!(Counts::of(&outcomes).written, VOICES);
}

/// The count so far is reported as the import goes: after each bank, the number of patches written
/// so far, rising to the import's total.
#[test]
fn the_number_of_sounds_written_so_far_is_told_after_each_bank() {
    let place = somewhere("counting");
    bank_file_at(&place, "folder/first.syx", &[]);
    bank_file_at(&place, "folder/second.syx", &[]);
    bank_file_at(&place, "folder/third.syx", &[]);
    let into = somewhere("counting-into");
    let mut told = Vec::new();
    let import = banks_counting(
        &[place.join("folder")],
        &into,
        None,
        Existing::Kept,
        &mut |so_far| {
            told.push(so_far);
        },
    )
    .expect("imported");
    let whole = import.counts().written;
    assert_eq!(
        told,
        vec![VOICES, 2 * VOICES, 3 * VOICES],
        "one telling per bank, rising"
    );
    assert_eq!(
        told.last(),
        Some(&whole),
        "the last count told is the import's whole count"
    );
}
