//! Tests for what the instrument remembers between sessions. `ST.PLAY.19`.

use std::path::Path;

use super::{
    CONTENTS, Folders, NotSaved, Outcome, Remembered, RememberedSplit, Unusable, load_from,
    patch_file, save_in, settings_file,
};
use crate::run::opening_patch;
use crate::side::{BySide, Side};
use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::op::Key;
use phaisor_engine::render::Quality;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_io::notes::{Glide, GlideMode, GlideTime, Polyphony};
use phaisor_io::perform::{BendRange, BendStep, ModAssign, ModRange, Performance, Tune};
use phaisor_io::sound::{Cutoff, ReleaseCurve, Volume};
use phaisor_patch::{Patch, Transpose};

use crate::scaling::Scale;

/// The key with this number.
fn key(number: u8) -> Key {
    Key::new(number).expect("a key MIDI can send")
}

/// Write what the instrument was left set to, into one directory, as the tests of every module
/// that remembers something do: [`save_in`] with [`Folders::one`].
///
/// # Errors
///
/// As [`save_in`].
pub(crate) fn save(remembered: &Remembered, directory: &Path) -> Result<(), NotSaved> {
    save_in(remembered, &Folders::one(directory))
}

/// Read what the instrument was left set to, from one directory, as the tests of every module that
/// remembers something do: [`load_from`] with [`Folders::one`].
#[must_use]
pub(crate) fn load(directory: &Path, opening: &Remembered) -> (Remembered, Outcome) {
    load_from(&Folders::one(directory), opening)
}

/// The opening values a test passes to `load`, for a missing or unreadable value to fall back to.
/// Close to what the instrument opens with but not the same: here note cutoff is off, the keyboard
/// has no split and stereo spread is off.
fn opening() -> Remembered {
    Remembered {
        volume: Volume::OPENS_AT,
        reverb: ReverbSettings::OFF,
        chorus: ChorusMode::Off,
        spread: Spread::OFF,
        quality: Quality::DEFAULT,
        performance: Performance::OPENS_AT,
        polyphony: Polyphony::OPENS_AT,
        glide: Glide::OFF,
        split_point: None,
        cutoff: Cutoff::OFF,
        scale: Scale::RESTING,
        output: None,
        keyboard: None,
        computer_keys: false,
        splits: BySide::default(),
        editing: Side::Lower,
    }
}

/// Settings quite unlike the opening ones, so that anything not carried across shows up as the
/// opening value rather than matching it.
#[expect(
    clippy::large_types_passed_by_value,
    reason = "the patch given is kept, so a reference would only move the copy inside"
)]
fn set_up(patch: Patch) -> Remembered {
    Remembered {
        volume: Volume::new(1.7).expect("a real gain"),
        reverb: ReverbSettings::nearest(0.4, 0.7).with_width(0.3),
        chorus: ChorusMode::Two,
        spread: Spread::nearest(0.65),
        quality: Quality::ALL[Quality::ALL.len() - 1],
        performance: Performance {
            // Away from its opening value, like everything else here: pitch bend opens switched on.
            bend_on: false,
            bend_range: BendRange::new(7).expect("a real range"),
            bend_step: BendStep::new(4).expect("a real step"),
            mod_range: ModRange::new(63).expect("a real range"),
            mod_assign: ModAssign {
                pitch: false,
                amp: true,
                volume: false,
            },
            tune: Tune::nearest(-31),
        },
        polyphony: Polyphony::new(4).expect("a real choice"),
        // Away from the default factor, like everything else here.
        scale: Scale::read("1.5").expect("a real factor"),
        glide: Glide {
            mode: GlideMode::WhenOverlapping,
            time: GlideTime::new(0.4).expect("a real travel"),
            glissando: true,
        },
        split_point: Some(key(60)),
        // All seven set away from their opening values, both switches included and a curve other
        // than the first in the list, so that any one not carried across shows up rather than
        // matching the opening value by chance.
        cutoff: Cutoff {
            on: true,
            threshold: 35.0,
            mask: true,
            masking_threshold: 45.0,
            release: 25.0,
            hold: 250.0,
            curve: ReleaseCurve::RaisedCosine,
        },
        output: Some("Scarlett Solo USB, USB Audio — 48000 Hz, 2 ch".to_owned()),
        keyboard: Some("KOMPLETE KONTROL M32:KOMPLETE KONTROL M32 MIDI 1 32:0".to_owned()),
        // Away from its opening value, which is off.
        computer_keys: true,
        // Each split unlike the other in every value, so that the round-trip test catches the two
        // being confused.
        splits: BySide {
            lower: RememberedSplit {
                named: Some("Pads/a sound of my own".to_owned()),
                bank: Some("Pads".to_owned()),
                patch: Some(patch),
                // Four waveform dials per operator, deliberately unlike anything the instrument
                // opens with, so that handles not carried across show up as the opening positions
                // rather than matching them.
                handles: Some(vec![[0.11, 0.22, 0.33, 0.44]; 6]),
            },
            upper: RememberedSplit {
                named: Some("MY SOUNDS/something else entirely".to_owned()),
                bank: Some("MY SOUNDS".to_owned()),
                patch: Some(Patch {
                    transpose: Transpose::new(5).expect("within the range"),
                    ..opening_patch()
                }),
                handles: Some(vec![[0.66, 0.17, 0.88, 0.29]; 6]),
            },
        },
        // Deliberately the upper, so that the round-trip test covers which split is being edited,
        // not only the other settings.
        editing: Side::Upper,
    }
}

fn a_directory(named: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("ui-settings-{named}"))
}

/// What the instrument opens with, the patches aside: compared as a whole, which catches a setting
/// added later and not carried across. The patches are compared by a value set in them and not bit
/// for bit, because each operator's headroom is computed on loading rather than stored in the file.
fn without_the_patches(remembered: &Remembered) -> Remembered {
    let mut without = remembered.clone();
    for side in Side::BOTH {
        without.splits[side].patch = None;
    }
    without
}

/// Everything the instrument was left set to comes back, setting for setting.
///
/// `ST.PLAY.19`'s first, second and third criteria. Compared as a whole rather than field by field,
/// so that a setting added later and not carried across fails the test.
#[test]
fn everything_it_was_left_set_to_comes_back() {
    let directory = a_directory("round-trip");
    let patch = Patch {
        transpose: Transpose::new(-7).expect("within the range"),
        ..opening_patch()
    };
    let was = set_up(patch);

    save(&was, &directory).expect("it can be written");
    let (back, trouble) = load(&directory, &opening());

    assert!(
        matches!(trouble, Outcome::Read { lost: 0 }),
        "{}: {trouble:?}",
        "nothing should have been lost"
    );
    // Every setting but the two patches compared as a whole, which catches a setting added later
    // and not carried across.
    assert_eq!(
        without_the_patches(&back),
        without_the_patches(&was),
        "the instrument must open exactly as it was left, and it did not"
    );
    // The upper split's patch is compared as the lower split's is, by the value set in it rather
    // than bit for bit, for the reason given below.
    assert_eq!(
        back.splits.upper.patch.map(|patch| patch.transpose.get()),
        Some(5),
        "the upper side's own patch must come back"
    );
    // The patch being edited is compared by the value set in it and not bit for bit, because each
    // operator's headroom is computed on loading rather than stored in the file. That is why the
    // interface repairs a loaded patch, and why a bit-for-bit comparison would fail for an
    // unrelated reason.
    assert_eq!(
        back.splits.lower.patch.map(|patch| patch.transpose.get()),
        Some(-7),
        "the patch being edited must come back"
    );
}

/// A settings file as this version writes it, `contents-1.yaml`, reads as the settings it holds,
/// and the writer writes exactly those bytes.
#[test]
fn a_settings_file_as_this_version_writes_it_reads_as_the_settings_it_holds() {
    let written = include_str!("contents-1.yaml");
    let was = set_up(opening_patch());
    let directory = a_directory("as-written");
    save(&was, &directory).expect("it can be written");
    assert_eq!(
        std::fs::read_to_string(settings_file(&directory)).expect("it was written"),
        written,
        "the writer writes the file this version has always written"
    );

    std::fs::write(settings_file(&directory), written).expect("it can be written");
    let (back, outcome) = load(&directory, &opening());
    assert!(
        matches!(outcome, Outcome::Read { lost: 0 }),
        "{}: {outcome:?}",
        "nothing was lost"
    );
    assert_eq!(without_the_patches(&back), without_the_patches(&was));
}

/// A settings file that is not YAML, or that is not text at all, is not guessed at: the instrument
/// opens with its opening values and says why. `ST.PLAY.19`'s seventh criterion.
#[test]
fn a_settings_file_that_cannot_be_read_is_left_alone() {
    let directory = a_directory("not-yaml");
    for (text, expected) in [
        (&b"contents: [4\nvolume: 1.7\n"[..], "it is not YAML: "),
        (&[0xff, 0xfe, 0x00][..], "it could not be read: "),
    ] {
        std::fs::write(settings_file(&directory), text).expect("it can be written");
        let (back, outcome) = load(&directory, &opening());
        match outcome {
            Outcome::Unusable(said) => {
                println!("it said: {said}");
                assert!(said.to_string().starts_with(expected), "it said: {said}");
            }
            other => panic!("an unreadable file must be refused, and it gave {other:?}"),
        }
        assert_eq!(back, opening(), "and the instrument opens as it opens");
    }
}

/// A settings file that carries none of the note cutoff's seven settings, as one repaired by hand
/// might, still reads.
///
/// It takes the opening values for the seven and keeps everything else it carries, rather than
/// being refused or losing the rest.
#[test]
fn a_settings_file_without_the_cutoff_settings_still_reads() {
    let directory = a_directory("without-cutoff");
    let was = set_up(opening_patch());
    save(&was, &directory).expect("it can be written");

    let written = std::fs::read_to_string(settings_file(&directory)).expect("it was written");
    let without: String = written
        .lines()
        .filter(|line| !line.starts_with("note cutoff:") && !line.starts_with("cutoff "))
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(
        without,
        written.trim_end(),
        "the cutoff lines must have been removed"
    );
    std::fs::write(settings_file(&directory), without).expect("it can be rewritten");

    let (back, outcome) = load(&directory, &opening());
    assert!(
        matches!(outcome, Outcome::Read { lost: 7 }),
        "{}: {outcome:?}",
        "the seven cutoff settings, and nothing else, are counted as not read"
    );
    assert_eq!(
        back.cutoff,
        opening().cutoff,
        "a file with no cutoff lines must take what the instrument opens with"
    );
    assert_eq!(
        back.volume, was.volume,
        "and must keep everything it did carry"
    );
    assert_eq!(
        back.split_point, was.split_point,
        "including the split point"
    );
}

/// A settings file without `computer keyboard` reads with Computer keys off and counts nothing as
/// lost; one whose line cannot be read counts it.
///
/// `CAP.UI.SETUP.COMPUTER.KEYS`, and the file's own comment above the line: absent, it reads as
/// off. Absence is a value here, not damage. The file is written with the switch on and read with
/// an opening value of on, so that a reader taking either for an absent line is caught.
#[test]
fn a_settings_file_without_computer_keys_reads_as_off_and_loses_nothing() {
    let directory = a_directory("without-computer-keys");
    let was = set_up(opening_patch());
    assert!(was.computer_keys, "written with the switch on");
    save(&was, &directory).expect("it can be written");
    let written = std::fs::read_to_string(settings_file(&directory)).expect("it was written");
    let without = written
        .lines()
        .filter(|line| !line.starts_with("computer keyboard:"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(
        without,
        written.trim_end(),
        "the line must have been removed"
    );
    std::fs::write(settings_file(&directory), without).expect("it can be rewritten");

    let opening_on = Remembered {
        computer_keys: true,
        ..opening()
    };
    let (back, outcome) = load(&directory, &opening_on);
    assert!(
        matches!(outcome, Outcome::Read { lost: 0 }),
        "{}: {outcome:?}",
        "a file without the line has lost nothing"
    );
    assert_eq!(
        without_the_patches(&back),
        without_the_patches(&Remembered {
            computer_keys: false,
            ..was.clone()
        }),
        "Computer keys reads as off, and everything else as written"
    );

    let damaged = written.replace("computer keyboard: true", "computer keyboard: perhaps");
    std::fs::write(settings_file(&directory), damaged).expect("it can be rewritten");
    let (back, outcome) = load(&directory, &opening());
    assert!(
        matches!(outcome, Outcome::Read { lost: 1 }),
        "{}: {outcome:?}",
        "a line that is there and cannot be read is a value lost"
    );
    assert_eq!(
        back.computer_keys,
        opening().computer_keys,
        "and is left at what the instrument opens with"
    );
}

/// A hand-edited settings file cannot put the cutoff where the screen could not.
///
/// The file is readable and repairable by hand, as its first line says, so any value can be typed
/// into it. Values from the screen are held inside their ranges by the instrument rather than by
/// the page; this asserts that the two thresholds read from the file are held the same way.
#[test]
fn a_hand_edited_cutoff_is_held_inside_its_ranges() {
    let directory = a_directory("hand-edited");
    save(&set_up(opening_patch()), &directory).expect("it can be written");
    let written = std::fs::read_to_string(settings_file(&directory)).expect("it was written");
    let silly = written
        .replace("cutoff threshold: 35", "cutoff threshold: 9999")
        .replace(
            "cutoff masking threshold: 45",
            "cutoff masking threshold: -400",
        );
    std::fs::write(settings_file(&directory), silly).expect("it can be rewritten");

    let (back, _) = load(&directory, &opening());
    assert!(
        Cutoff::THRESHOLDS.contains(&back.cutoff.threshold),
        "a threshold typed outside its range must be brought inside it, and was {}",
        back.cutoff.threshold
    );
    assert!(
        Cutoff::THRESHOLDS.contains(&back.cutoff.masking_threshold),
        "and so must the masking threshold, which was {}",
        back.cutoff.masking_threshold
    );
}

/// The first time there is nothing to read, and that is not a fault.
///
/// `ST.PLAY.19`'s sixth criterion: an instrument that has never run on this machine opens with its
/// opening values, nothing missing and nothing reported.
#[test]
fn the_first_time_it_opens_as_it_always_did() {
    let directory = a_directory("nothing-yet");
    let (back, trouble) = load(&directory, &opening());
    assert!(matches!(trouble, Outcome::NoFile), "{trouble:?}");
    assert_eq!(
        back,
        opening(),
        "with nothing remembered the instrument opens with what it opens with"
    );
}

/// A settings file in a format this version does not read is not guessed at, and the reason
/// names both formats.
///
/// `ST.PLAY.19`'s seventh criterion: the instrument opens with its opening values and reports that
/// it could not use the file. The reason never calls the file newer or later, whatever its number.
#[test]
fn a_settings_file_in_a_format_this_version_does_not_read_is_left_alone() {
    let directory = a_directory("another-format");
    for found in [0, CONTENTS + 1, 5, 99_999] {
        std::fs::write(
            settings_file(&directory),
            format!("contents: {found}\nvolume: 1.7\n"),
        )
        .expect("it can be written");
        let (back, trouble) = load(&directory, &opening());
        let Outcome::Unusable(why) = trouble else {
            panic!("a file in format {found} must be refused, and it gave {trouble:?}");
        };
        let said = why.to_string();
        println!("it said: {said}");
        assert!(
            matches!(why, Unusable::FormatNotRead(named) if named == found),
            "it should name the file's format, {found}, and said: {said}"
        );
        assert!(
            said.contains(&format!("is in settings format {found}")),
            "it names the file's format: {said}"
        );
        assert!(
            said.contains(&format!(
                "this version of phaisor-synth reads format {CONTENTS}"
            )),
            "it names the format this version reads: {said}"
        );
        for word in ["newer", "later"] {
            assert!(
                !said.contains(word),
                "a file in another format is never called {word}: {said}"
            );
        }
        assert_eq!(back, opening(), "and the instrument opens as it opens");
    }
}

/// A damaged file loses what was damaged and nothing else.
///
/// The other half of `ST.PLAY.19`'s seventh criterion, and the reason reading is best effort rather
/// than all or nothing: one unreadable line must not cost a session's settings.
#[test]
fn a_damaged_file_loses_only_what_was_damaged() {
    let directory = a_directory("damaged");
    let was = set_up(opening_patch());
    save(&was, &directory).expect("it can be written");

    // Remove two lines and corrupt a third.
    let text = std::fs::read_to_string(settings_file(&directory)).expect("it can be read");
    let damaged: String = text
        .lines()
        .filter(|line| !line.starts_with("reverb amount:") && !line.starts_with("polyphony:"))
        .map(|line| {
            if line.starts_with("tuning:") {
                "tuning: the letter q".to_owned()
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(settings_file(&directory), damaged).expect("it can be written");

    let (back, trouble) = load(&directory, &opening());
    match trouble {
        Outcome::Read { lost } => {
            println!("{lost} value(s) could not be read");
            assert!(
                lost >= 2,
                "the two missing lines must be counted, and {lost} were"
            );
        }
        other => panic!("a damaged file must be read as far as it goes, and it gave {other:?}"),
    }
    // What was damaged fell back to its opening value, and everything else came back.
    assert_eq!(back.reverb.amount, opening().reverb.amount);
    assert_eq!(back.polyphony, opening().polyphony);
    assert_eq!(back.performance.tune, opening().performance.tune);
    assert_eq!(back.volume, was.volume);
    assert_eq!(back.chorus, was.chorus);
    assert_eq!(back.glide, was.glide);
    assert_eq!(back.output, was.output);
    assert!(
        back.splits.lower.patch.is_some(),
        "and the patch itself came back"
    );
}

/// A device or patch name holding a quotation mark, a backslash, a line break or another control
/// character comes back as itself, and the lines after it are unharmed.
///
/// Device names come from the system, not this project: one already carries a comma and a dash,
/// and nothing stops one carrying a quotation mark. A name that does not come back as itself is a
/// device the instrument does not reopen. A quotation mark at the end of a name is the case that
/// separates escaping from trimming quotation marks off the ends.
#[test]
fn an_awkward_device_name_does_not_break_the_file() {
    let directory = a_directory("awkward-name");
    let mut was = Remembered {
        output: Some("a \"clever\" device, mark 2".to_owned()),
        keyboard: Some("back\\slash, \"quoted at the end\"".to_owned()),
        ..set_up(opening_patch())
    };
    was.splits.lower.named = Some("MY SOUNDS/two\nlines\r and a bell\u{7}\\".to_owned());
    save(&was, &directory).expect("it can be written");
    let (back, trouble) = load(&directory, &opening());
    assert!(
        matches!(trouble, Outcome::Read { lost: 0 }),
        "nothing should have been lost: {trouble:?}"
    );
    for (what, came_back, went_in) in [
        ("the sound output", &back.output, &was.output),
        ("the keyboard", &back.keyboard, &was.keyboard),
        (
            "the lower split's patch",
            &back.splits.lower.named,
            &was.splits.lower.named,
        ),
        (
            "the upper split's patch",
            &back.splits.upper.named,
            &was.splits.upper.named,
        ),
    ] {
        assert_eq!(came_back, went_in, "{what} must come back as it was saved");
    }
}

/// The patch being edited comes back whether or not it was ever saved.
///
/// `ST.PLAY.19`'s second criterion, and its boundary: an unsaved patch is remembered so that it is
/// not lost, and remembering it is not saving it. The test asserts that it comes back with no
/// saved name and that its file is written beside the settings; it does not inspect the player's
/// library.
#[test]
fn an_unsaved_patch_comes_back_and_is_still_unsaved() {
    let directory = a_directory("unsaved-patch");
    let patch = Patch {
        transpose: Transpose::new(5).expect("within the range"),
        ..opening_patch()
    };
    let mut was = set_up(opening_patch());
    was.splits.lower.named = None;
    was.splits.lower.patch = Some(patch);
    save(&was, &directory).expect("it can be written");
    let (back, _) = load(&directory, &opening());
    assert_eq!(
        back.splits.lower.patch.map(|patch| patch.transpose.get()),
        Some(5),
        "the patch itself comes back"
    );
    assert_eq!(
        back.splits.lower.named, None,
        "and it is still not one of the saved patches"
    );
    assert!(
        patch_file(&directory, Side::Lower).exists(),
        "it lives beside the settings and not among the player's own patches"
    );
}

/// A chorus setting this instrument does not have is one value lost, and takes the opening value,
/// as every other value the file cannot use does.
///
/// A file can name a chorus setting this instrument does not have, as a word such as `III` or as a
/// number, whether it was written by hand or by another version. The opening value here is not the
/// chorus off, so that a reader that turned an unknown setting into off is caught. The rest of the
/// file is unharmed.
#[test]
fn a_chorus_setting_this_instrument_does_not_have_is_one_value_lost() {
    let directory = a_directory("old-chorus");
    let was = set_up(opening_patch());
    save(&was, &directory).expect("it can be written");
    let text = std::fs::read_to_string(settings_file(&directory)).expect("it can be read");
    let opening_on = Remembered {
        chorus: ChorusMode::One,
        ..opening()
    };
    for unknown in ["III", "2"] {
        let older = text
            .lines()
            .map(|line| {
                if line.starts_with("chorus:") {
                    format!("chorus: {unknown}")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(settings_file(&directory), older).expect("it can be written");

        let (back, outcome) = load(&directory, &opening_on);
        assert!(
            matches!(outcome, Outcome::Read { lost: 1 }),
            "`chorus: {unknown}` is one value lost, and nothing else is: {outcome:?}"
        );
        assert_eq!(
            back.chorus,
            ChorusMode::One,
            "a setting this instrument does not have takes the opening value"
        );
        assert_eq!(
            back.volume, was.volume,
            "and everything else in the file must be unharmed"
        );
    }
}

/// A note cutoff curve this instrument does not have is one value lost, and takes the opening
/// value, as the chorus does.
///
/// A file can hold a number where a curve's name belongs, and a name can be mistyped by hand. The
/// opening curve here is neither the first in the list nor the one at place 2, so that a reader
/// turning an unknown curve into the default, or reading a number as a place in the list, is
/// caught. The rest of the file is unharmed.
#[test]
fn a_cutoff_curve_this_instrument_does_not_have_is_one_value_lost() {
    let directory = a_directory("unknown-curve");
    let was = set_up(opening_patch());
    save(&was, &directory).expect("it can be written");
    let text = std::fs::read_to_string(settings_file(&directory)).expect("it can be read");
    let opening_on = Remembered {
        cutoff: Cutoff {
            curve: ReleaseCurve::QuarterCircle,
            ..opening().cutoff
        },
        ..opening()
    };
    for unknown in ["Raised cosine", "2"] {
        let written = text
            .lines()
            .map(|line| {
                if line.starts_with("cutoff curve:") {
                    format!("cutoff curve: {unknown}")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(written, text.trim_end(), "the line must have been changed");
        std::fs::write(settings_file(&directory), written).expect("it can be written");

        let (back, outcome) = load(&directory, &opening_on);
        assert!(
            matches!(outcome, Outcome::Read { lost: 1 }),
            "`cutoff curve: {unknown}` is one value lost, and nothing else is: {outcome:?}"
        );
        assert_eq!(
            back.cutoff.curve,
            ReleaseCurve::QuarterCircle,
            "a curve this instrument does not have takes the opening value"
        );
        assert_eq!(
            back.volume, was.volume,
            "and everything else in the file must be unharmed"
        );
    }
}

/// A split's section without its `bank` line opens that list on HOME and counts nothing as lost,
/// as the file's comment above the sections says; a `bank` line that cannot be read is one value
/// lost.
///
/// The opening value here names a bank, so that a reader taking an absent line for a lost one,
/// which leaves the opening value, is caught.
#[test]
fn a_split_without_its_bank_opens_on_home_and_loses_nothing() {
    let directory = a_directory("without-bank");
    let was = set_up(opening_patch());
    save(&was, &directory).expect("it can be written");
    let written = std::fs::read_to_string(settings_file(&directory)).expect("it was written");
    let without = written
        .lines()
        .filter(|line| !line.trim_start().starts_with("bank:"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(
        without,
        written.trim_end(),
        "the lines must have been removed"
    );
    std::fs::write(settings_file(&directory), without).expect("it can be rewritten");

    let opening_on = Remembered {
        splits: BySide::from_fn(|_| RememberedSplit {
            bank: Some("Leads".to_owned()),
            ..RememberedSplit::default()
        }),
        ..opening()
    };
    let (back, outcome) = load(&directory, &opening_on);
    assert!(
        matches!(outcome, Outcome::Read { lost: 0 }),
        "a file without the lines has lost nothing: {outcome:?}"
    );
    assert_eq!(
        (&back.splits.lower.bank, &back.splits.upper.bank),
        (&None, &None),
        "both lists open on HOME"
    );
    assert_eq!(
        back.splits.lower.named, was.splits.lower.named,
        "and each split keeps its patch"
    );

    let damaged = written.replacen("bank: \"Pads\"", "bank: 7", 1);
    assert_ne!(damaged, written, "the line must have been damaged");
    std::fs::write(settings_file(&directory), damaged).expect("it can be rewritten");
    let (back, outcome) = load(&directory, &opening_on);
    assert!(
        matches!(outcome, Outcome::Read { lost: 1 }),
        "a line that is there and cannot be read is a value lost: {outcome:?}"
    );
    assert_eq!(
        back.splits.lower.bank.as_deref(),
        Some("Leads"),
        "and is left at what the instrument opens with"
    );
}

/// Every split point survives being written and read back, both ends of the Split slider included.
///
/// The two ends are distinct values: `Some(0)`, upper only, and `None`, lower only. Written as the
/// same number they would read back as each other, and upper only is what a new instrument opens
/// at, so it would be lost at the first restart.
///
/// Values between the ends are checked too, so that a fix for the ends cannot break them unseen.
#[test]
fn every_split_point_survives_a_save_and_a_load() {
    for (which, split_point) in [
        None,
        Some(key(0)),
        Some(key(24)),
        Some(key(60)),
        Some(key(96)),
    ]
    .iter()
    .enumerate()
    {
        let directory = a_directory(&format!("divide-{which}"));
        let was = Remembered {
            split_point: *split_point,
            ..set_up(opening_patch())
        };

        save(&was, &directory).expect("it can be written");
        let (back, trouble) = load(&directory, &opening());

        assert!(
            matches!(trouble, Outcome::Read { lost: 0 }),
            "{}: {trouble:?}",
            "nothing should have been lost"
        );
        assert_eq!(
            back.split_point, *split_point,
            "the split must come back as it was left, and {split_point:?} came back as {:?}",
            back.split_point
        );
    }
}

/// Every choice the portamento control offers survives being written and read back: the glide
/// mode, whether it steps through the notes between, and the time.
///
/// The file writes the glide mode by name and reads it back against the modes the audio crate
/// lists, so a mode missing from that list would be written and then lost on reading.
#[test]
fn every_glide_choice_survives_a_save_and_a_load() {
    let choices = crate::instrument::glide_names().len();
    assert!(
        choices > 1,
        "the portamento control offers no choice to check"
    );
    for place in 0..choices {
        let directory = a_directory(&format!("glide-{place}"));
        let was = Remembered {
            glide: crate::instrument::set_glide(Glide::OFF, place),
            ..set_up(opening_patch())
        };
        assert_eq!(
            crate::instrument::glide_place(was.glide),
            place,
            "place {place} sets the glide it names"
        );

        save(&was, &directory).expect("it can be written");
        let (back, trouble) = load(&directory, &opening());

        assert!(
            matches!(trouble, Outcome::Read { lost: 0 }),
            "place {place}: {trouble:?}; nothing should have been lost"
        );
        assert_eq!(
            back.glide, was.glide,
            "place {place}: the glide must come back as it was left"
        );
    }
}

/// The file holds the glide mode and the glissando switch apart, so it can hold glide off with
/// glissando on, which the portamento control never sets. That glide reads back as it was written,
/// and the control shows it as Off, the place for glide off, rather than having no place for it.
#[test]
fn glide_off_with_glissando_on_reads_back_and_shows_as_off() {
    let directory = a_directory("glide-off-glissando-on");
    let was = Remembered {
        glide: Glide {
            mode: GlideMode::Never,
            time: GlideTime::INSTANT,
            glissando: true,
        },
        ..set_up(opening_patch())
    };
    save(&was, &directory).expect("it can be written");
    let (back, trouble) = load(&directory, &opening());
    assert!(
        matches!(trouble, Outcome::Read { lost: 0 }),
        "{trouble:?}; nothing should have been lost"
    );
    assert_eq!(back.glide, was.glide);
    assert_eq!(
        crate::instrument::glide_names()[crate::instrument::glide_place(back.glide)],
        "Off"
    );
}

/// A split point at a key the Split slider does not offer is one value lost, and the opening split
/// point stands, as an unknown chorus or curve does. Every split point the slider offers reads as
/// itself and loses nothing, and so does any negative number, which is no split.
///
/// The screen shows the split point as a place on the slider, so a key the slider does not offer
/// would be shown at a place it is not, while the keyboard split at that key. Every number from -1
/// to 128 is read. The opening split point here is offered and is neither end of the slider, so a
/// reader that turned an unknown key into either end, or into no split, is caught. The rest of the
/// file is unharmed.
#[test]
fn a_split_point_the_slider_does_not_offer_is_one_value_lost() {
    let directory = a_directory("split-point-not-offered");
    let was = set_up(opening_patch());
    save(&was, &directory).expect("it can be written");
    let text = std::fs::read_to_string(settings_file(&directory)).expect("it can be read");
    let opening_on = Remembered {
        split_point: Some(key(72)),
        ..opening()
    };
    let offered: Vec<Option<Key>> = (0..crate::instrument::split_point_names().len())
        .map(|place| crate::instrument::set_split_point(None, place))
        .collect();

    let mut wrong = Vec::new();
    for number in -1_i64..=128 {
        let written = text
            .lines()
            .map(|line| {
                if line.starts_with("split point:") {
                    format!("split point: {number}")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            written.contains(&format!("\nsplit point: {number}\n")),
            "the line must have been written"
        );
        std::fs::write(settings_file(&directory), written).expect("it can be written");

        let (back, outcome) = load(&directory, &opening_on);
        let (wanted, lost) = match u8::try_from(number).ok().and_then(Key::new) {
            _ if number < 0 => (None, 0),
            Some(written) if offered.contains(&Some(written)) => (Some(written), 0),
            _ => (opening_on.split_point, 1),
        };
        if !matches!(outcome, Outcome::Read { lost: got } if got == lost)
            || back.split_point != wanted
            || back.volume != was.volume
        {
            wrong.push(format!(
                "`split point: {number}` read as {:?} with {outcome:?}; wanted {:?}, {lost} lost, \
                 and the volume unharmed",
                back.split_point.map(Key::get),
                wanted.map(Key::get)
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The standard Linux folders and the three file names: the settings, `settings.yaml`, in the
/// configuration folder, and the two splits' patches, `current-lower.phaisor` and
/// `current-upper.phaisor`, in the state folder.
#[test]
fn the_files_have_their_names_in_the_standard_folders() {
    let home = std::path::Path::new("/home/someone");
    let folders = super::Folders::of(&phaisor_patch::places::Places::under(home, |_| None));
    assert_eq!(folders.settings, home.join(".config/phaisor-synth"));
    assert_eq!(folders.patches, home.join(".local/state/phaisor-synth"));
    assert_eq!(
        settings_file(&folders.settings),
        folders.settings.join("settings.yaml")
    );
    assert_eq!(
        patch_file(&folders.patches, Side::Lower),
        folders.patches.join("current-lower.phaisor")
    );
    assert_eq!(
        patch_file(&folders.patches, Side::Upper),
        folders.patches.join("current-upper.phaisor")
    );
}

/// A whole setting written to the two standard folders comes back from them, and each file is in
/// its own folder: the settings in one, the two current patches in the other.
#[test]
fn a_setting_saved_into_two_folders_comes_back_from_them() {
    let root = a_directory("two-folders");
    let folders = super::Folders {
        settings: root.join("config"),
        patches: root.join("state"),
    };
    let mut was = set_up(opening_patch());
    was.splits.upper.patch = Some(Patch {
        transpose: Transpose::new(-3).expect("within the range"),
        ..opening_patch()
    });
    super::save_in(&was, &folders).expect("it can be written");
    assert!(settings_file(&folders.settings).exists());
    for side in Side::BOTH {
        assert!(patch_file(&folders.patches, side).exists());
    }
    assert!(
        !settings_file(&folders.patches).exists(),
        "the settings belong in their own folder"
    );
    let (back, trouble) = super::load_from(&folders, &opening());
    assert!(
        matches!(trouble, Outcome::Read { lost: 0 }),
        "nothing should have been lost: {trouble:?}"
    );
    assert_eq!(
        back.splits.upper.patch.map(|patch| patch.transpose.get()),
        Some(-3)
    );
}
