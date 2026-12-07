//! Tests for reading the command line, which has to be right before anything is opened, for what
//! the opening takes up from the settings file, and for what the closing writes to it.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use phaisor_io::notes::Polyphony;

use super::{
    Asked, CommandLine, NotRemembered, OptionName, Wrong, remember, take_up_what_was_left,
};
use crate::run::test_support::{opened_on, out_of_reach, shared};
use crate::scaling::{RESTING, Refused};
use crate::settings;

/// The command line, the program's name first, as the system hands it over.
fn words(given: &[&str]) -> Vec<OsString> {
    std::iter::once("phaisor-ui")
        .chain(given.iter().copied())
        .map(OsString::from)
        .collect()
}

/// What the command line asks for.
fn read(given: &[&str]) -> Result<Asked, Wrong> {
    CommandLine::read(words(given))
}

/// The options of a command line that starts the instrument.
fn playing(given: &[&str]) -> CommandLine {
    match read(given) {
        Ok(Asked::Play(line)) => line,
        other => panic!("{given:?} should start the instrument, and gave {other:?}"),
    }
}

/// The factor a command line sets, where it sets one.
fn factor(line: &CommandLine) -> Option<f64> {
    line.scale.map(crate::scaling::Scale::factor)
}

/// A word that is not valid UTF-8: the byte `0xff` appears nowhere in UTF-8 text.
fn not_utf8(before: &str) -> OsString {
    let mut bytes = before.as_bytes().to_vec();
    bytes.extend([0xff, b'x']);
    OsString::from_vec(bytes)
}

#[test]
fn the_scale_is_read_in_both_forms() {
    let line = playing(&["--scale", "2"]);
    assert_eq!(factor(&line), Some(2.0));
    assert_eq!(line.refused, None);

    let line = playing(&["--scale=1.5"]);
    assert_eq!(factor(&line), Some(1.5));
    assert_eq!(line.refused, None);

    // No `--scale`: nothing to override what was remembered, and nothing refused.
    let line = playing(&[]);
    assert_eq!(factor(&line), None);
    assert_eq!(line.refused, None);
    assert_eq!(
        (line.measure, line.drawn, line.pressing),
        (None, None, None)
    );
}

#[test]
fn a_scale_option_with_nothing_after_it_is_refused_rather_than_ignored() {
    // Ignoring it would open at the default size without a word, and leave the player looking for
    // a change that never happened. Refused, it opens at the resting factor and says why; it is
    // not a reason to open nothing. The same holds where another option stands in its value's
    // place, and that option is still read.
    for given in [&["--scale"][..], &["--scale", "--measure", "where.tsv"]] {
        let line = playing(given);
        assert_eq!(factor(&line), Some(RESTING), "{given:?}");
        assert!(
            matches!(line.refused, Some(Refused::NotANumber(_))),
            "{given:?}: `--scale` with nothing after it was not refused"
        );
    }
    let line = playing(&["--scale", "--measure", "where.tsv"]);
    assert_eq!(line.measure, Some(PathBuf::from("where.tsv")));
}

#[test]
fn a_factor_the_instrument_will_not_open_at_is_said_and_the_instrument_opens() {
    // `-1` is a negative factor, not an option: it is the value, and the range refuses it.
    for (given, refused) in [
        (&["--scale", "-1"][..], Refused::OutOfRange(-1.0)),
        (&["--scale=9"], Refused::OutOfRange(9.0)),
        (&["--scale", "big"], Refused::NotANumber("big".to_owned())),
    ] {
        let line = playing(given);
        assert_eq!(factor(&line), Some(RESTING), "{given:?}");
        assert_eq!(line.refused, Some(refused), "{given:?}");
    }
    // What the player is told names the option typed and the factor used instead, so the player
    // knows what the screen is at.
    for silly in [
        "0", "-1", "-0.5", "1000", "4.1", "0.49", "nonsense", "", " ", "1,5", "NaN", "inf",
    ] {
        let told = playing(&["--scale", silly]).refusal().unwrap_or_default();
        assert!(
            told.contains("--scale") && told.ends_with(&format!("; using {RESTING}.")),
            "the refusal of {silly:?} does not name the option or say what the screen is at \
             instead: {told}"
        );
    }
}

#[test]
fn the_measuring_options_are_read_in_both_forms() {
    let line = playing(&[
        "--measure",
        "where.tsv",
        "--drawn=drawn.txt",
        "--pressing",
        "cog,pick:upper-list:BELL LEAD",
    ]);
    assert_eq!(line.measure, Some(PathBuf::from("where.tsv")));
    assert_eq!(line.drawn, Some(PathBuf::from("drawn.txt")));
    assert_eq!(
        line.pressing.as_deref(),
        Some("cog,pick:upper-list:BELL LEAD")
    );

    // An empty list of steps is a list, and the screen tests pass one for a screen as it opens.
    assert_eq!(playing(&["--pressing", ""]).pressing.as_deref(), Some(""));
}

#[test]
fn a_measuring_option_without_its_value_is_refused() {
    for (given, option) in [
        (&["--measure"][..], OptionName::Measure),
        (&["--measure", "--scale", "2"], OptionName::Measure),
        (&["--drawn", "--pressing", "cog"], OptionName::Drawn),
        (&["--pressing"], OptionName::Pressing),
        (&["--measure=--scale"], OptionName::Measure),
    ] {
        assert_eq!(read(given).err(), Some(Wrong::NoValue(option)), "{given:?}");
    }
}

#[test]
fn an_unknown_option_or_a_stray_word_is_refused() {
    for (given, wrong) in [
        (&["--scal", "2"][..], Wrong::Unknown("--scal".to_owned())),
        (&["--scale2"], Wrong::Unknown("--scale2".to_owned())),
        (
            &["--measures=where.tsv"],
            Wrong::Unknown("--measures=where.tsv".to_owned()),
        ),
        (&["-x"], Wrong::Unknown("-x".to_owned())),
        (&["--"], Wrong::Unknown("--".to_owned())),
        (&["bank.syx"], Wrong::Stray("bank.syx".to_owned())),
        (&["--scale", "2", "3"], Wrong::Stray("3".to_owned())),
        (&["-"], Wrong::Stray("-".to_owned())),
    ] {
        assert_eq!(read(given).err(), Some(wrong), "{given:?}");
    }
}

#[test]
fn an_option_given_twice_is_refused() {
    for (given, option) in [
        (&["--scale", "2", "--scale=3"][..], OptionName::Scale),
        (
            &["--measure", "a.tsv", "--measure", "b.tsv"],
            OptionName::Measure,
        ),
    ] {
        assert_eq!(
            read(given).err(),
            Some(Wrong::Repeated(option)),
            "{given:?}"
        );
    }
}

#[test]
fn the_first_mistake_is_the_one_reported() {
    assert_eq!(
        read(&["--frob", "stray"]).err(),
        Some(Wrong::Unknown("--frob".to_owned()))
    );
}

#[test]
fn asking_for_help_anywhere_wins() {
    for given in [
        &["--help"][..],
        &["-h"],
        &["--scale", "2", "--help"],
        &["--scale", "-h"],
        &["--measure", "--help"],
        &["--frob", "--help"],
        &["stray", "-h", "--frob"],
    ] {
        assert!(
            matches!(read(given), Ok(Asked::Help)),
            "{given:?} did not ask for help"
        );
    }
}

#[test]
fn a_word_that_is_not_utf8_is_read_or_refused_without_a_panic() {
    // A path need not be UTF-8, and is kept to the byte in either form.
    let path = not_utf8("where");
    let mut given = words(&["--measure"]);
    given.push(path.clone());
    let Ok(Asked::Play(line)) = CommandLine::read(given) else {
        panic!("a path that is not UTF-8 was refused");
    };
    assert_eq!(line.measure, Some(PathBuf::from(&path)));

    let mut attached = OsString::from("--drawn=");
    attached.push(&path);
    let Ok(Asked::Play(line)) = CommandLine::read([OsString::from("phaisor-ui"), attached]) else {
        panic!("a path after `=` that is not UTF-8 was refused");
    };
    assert_eq!(line.drawn, Some(PathBuf::from(&path)));

    // The steps are read by the page as text.
    let mut given = words(&["--pressing"]);
    given.push(not_utf8("cog"));
    assert_eq!(
        CommandLine::read(given).err(),
        Some(Wrong::NotText(OptionName::Pressing))
    );

    // A factor that is not UTF-8 is not a number, and is refused as one would be.
    let mut given = words(&["--scale"]);
    given.push(not_utf8("2"));
    let Ok(Asked::Play(line)) = CommandLine::read(given) else {
        panic!("a factor that is not UTF-8 stopped the instrument opening");
    };
    assert!(matches!(line.refused, Some(Refused::NotANumber(_))));

    // A word that is no option says so, whatever its bytes.
    let mut given = words(&[]);
    given.push(not_utf8("--frob"));
    assert!(matches!(
        CommandLine::read(given).err(),
        Some(Wrong::Unknown(_))
    ));
}

#[test]
fn each_refusal_is_a_sentence_naming_what_was_wrong() {
    for (wrong, said) in [
        (
            Wrong::Unknown("--frob".to_owned()),
            "--frob is not an option of phaisor-synth.",
        ),
        (
            Wrong::Stray("bank.syx".to_owned()),
            "phaisor-synth takes options only, and \"bank.syx\" is not one.",
        ),
        (
            Wrong::NoValue(OptionName::Measure),
            "--measure needs a path after it.",
        ),
        (
            Wrong::Repeated(OptionName::Scale),
            "--scale is given more than once.",
        ),
        (
            Wrong::NotText(OptionName::Pressing),
            "--pressing was given a list of steps that is not valid UTF-8.",
        ),
    ] {
        assert_eq!(wrong.to_string(), said);
    }
}

/// A settings file the instrument cannot use is kept for the settings menu to say, with the file
/// it is, and nothing of it is taken up; no file, and a file it can use, leave nothing to say.
///
/// `ST.PLAY.19` criterion 7, driven through what the window's opening calls, on a directory of the
/// test's own. That the page says it in the settings menu is asserted on the running screen by
/// `a_settings_file_it_cannot_use_is_said_in_the_setup_menu`.
#[test]
fn a_settings_file_it_cannot_use_is_kept_for_the_settings_menu_to_say() {
    let directory = phaisor_test_support::Scratch::new("ui-start-settings-not-used");
    let folders = settings::Folders::one(&directory.join("settings"));
    std::fs::create_dir_all(&folders.settings).expect("the settings directory can be made");
    let file = settings::settings_file(&folders.settings);
    let opening = || opened_on(&directory.join("patches"));

    let mut state = opening();
    take_up_what_was_left(&mut state, &folders);
    assert_eq!(
        state.settings_not_used, None,
        "with no settings file there is nothing to say"
    );

    std::fs::write(&file, "contents: 5\npolyphony: 4\n").expect("the file can be written");
    let mut state = opening();
    take_up_what_was_left(&mut state, &folders);
    let said = state.settings_not_used.clone().unwrap_or_default();
    println!("it said: {said}");
    assert_eq!(
        said,
        format!(
            "The settings file could not be used, because it is in settings format 5, and this \
             version of phaisor-synth reads format 1.\n{}",
            file.display()
        ),
        "why, on the first line, and the file, on the next"
    );
    assert_eq!(
        state.polyphony,
        Polyphony::OPENS_AT,
        "and nothing of the file is taken up"
    );

    settings::save_in(&opening().remembered(), &folders).expect("a usable file can be written");
    let mut state = opening();
    take_up_what_was_left(&mut state, &folders);
    assert_eq!(
        state.settings_not_used, None,
        "a file it can use leaves nothing to say"
    );
}

/// Where a command panicked while holding the setting, what the instrument is set to cannot be
/// remembered as its window closes. The closing says so, in words naming the cause, rather than
/// closing without a word, and writes nothing. The same setting within reach is written, so that
/// the test cannot pass on a folder nothing can be written to.
#[test]
fn a_closing_that_cannot_reach_the_setting_says_so_and_writes_nothing() {
    let directory = phaisor_test_support::Scratch::new("ui-start-closing-unreached");
    let folders = settings::Folders::one(&directory.join("settings"));
    let file = settings::settings_file(&folders.settings);
    let opening = || opened_on(&directory.join("patches"));

    let said = remember(&out_of_reach(opening()), &folders);
    assert!(
        matches!(said, Err(NotRemembered::Unreached)),
        "the closing must say the setting was out of reach, and gave {said:?}"
    );
    assert_eq!(
        said.map_err(|why| why.to_string()),
        Err("it could not be reached after an internal error".to_owned())
    );
    assert!(!file.exists(), "nothing is written");

    remember(&shared(opening()), &folders).expect("the setting within reach is remembered");
    assert!(file.exists(), "the setting within reach is written");
}
