//! `phaisor-synth --help` and `-h` print the usage and exit (`ST.PLAY.25`, `CAP.UI.RUN`), and a
//! command line the program cannot make sense of is refused the same way, with the usage.
//!
//! The program itself is run with no display, sound server or session bus reachable: its
//! environment is emptied except for its home folders. A window cannot open without a display, so
//! a run that tried to start the interface would end in a panic rather than with either status
//! asked for here; a run that exits with the status and the words asked for opened nothing. Its
//! home folders point at an empty folder, which is still empty afterwards, so nothing was read into
//! place or written.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

mod common;

/// What the program prints when asked for help.
///
/// It says the factor is kept, not that it applies "for this session": the factor is saved when the
/// window closes and later starts open at it.
const USAGE: &str = "Usage: phaisor-synth [--scale <factor>]\n  --scale <factor>  Sets the window \
                     size, from 0.5 to 4. The factor is saved when the window closes and kept for \
                     later starts.\n";

/// How long a run may take before it is taken to have started the instrument instead.
///
/// A guard, not a measurement: answering help is a few lines of output, and the bound only stops
/// a run that went on to start something from hanging the test.
const GIVE_UP_AFTER: Duration = Duration::from_secs(20);

/// Runs the program with `words`, with its home in `home` and nothing else in its environment.
///
/// Returns the exit status, standard output and standard error.
fn run_with(words: &[&str], home: &Path) -> (Option<i32>, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_phaisor-ui"))
        .args(words)
        .env_clear()
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let started = Instant::now();
    loop {
        if child
            .try_wait()
            .expect("the program can be waited on")
            .is_some()
        {
            break;
        }
        if started.elapsed() > GIVE_UP_AFTER {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{words:?} was still running after {GIVE_UP_AFTER:?}; it did not just answer");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let output = child
        .wait_with_output()
        .expect("the program's output is read");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

/// `--help`, `-h`, and `--help` after another option each print the usage and nothing else, exit
/// with status 0, and leave the home folder untouched.
#[test]
fn asking_for_help_prints_the_usage_and_opens_nothing() {
    for (case, words) in [
        ("long", &["--help"][..]),
        ("short", &["-h"][..]),
        ("after-scale", &["--scale", "2", "--help"][..]),
    ] {
        let home = common::Scratch::new(&format!("asking-for-help-{case}"));

        let (status, out, err) = run_with(words, &home);

        assert_eq!(
            status,
            Some(0),
            "{words:?} exited {status:?}; standard error said: {err}"
        );
        assert_eq!(out, USAGE, "{words:?} printed the wrong usage");
        assert_eq!(err, "", "{words:?} said something on standard error");
        assert_untouched(&home, words);
    }
}

/// An option the program does not have, a word that is not an option, and a measuring option
/// with another option where its path belongs are each refused: what was wrong and the usage on
/// standard error, nothing on standard output, exit status 2, and the home folder left untouched.
#[test]
fn a_command_line_that_makes_no_sense_is_refused_and_opens_nothing() {
    for (case, words, wrong) in [
        (
            "unknown",
            &["--frob"][..],
            "--frob is not an option of phaisor-synth.\n",
        ),
        (
            "stray",
            &["--scale", "2", "bank.syx"][..],
            "phaisor-synth takes options only, and \"bank.syx\" is not one.\n",
        ),
        (
            "no-path",
            &["--measure", "--scale", "2"][..],
            "--measure needs a path after it.\n",
        ),
    ] {
        let home = common::Scratch::new(&format!("refused-{case}"));

        let (status, out, err) = run_with(words, &home);

        assert_eq!(
            status,
            Some(2),
            "{words:?} exited {status:?}; standard error said: {err}"
        );
        assert_eq!(out, "", "{words:?} printed on standard output");
        assert_eq!(
            err,
            format!("{wrong}{USAGE}"),
            "{words:?} said the wrong thing"
        );
        assert_untouched(&home, words);
    }
}

/// Fails where a run wrote anything into its home folder.
fn assert_untouched(home: &Path, words: &[&str]) {
    let left: Vec<_> = std::fs::read_dir(home)
        .expect("the home can be read")
        .map(|entry| entry.expect("an entry can be read").path())
        .collect();
    assert!(
        left.is_empty(),
        "{words:?} wrote into its home folder: {left:?}"
    );
}
