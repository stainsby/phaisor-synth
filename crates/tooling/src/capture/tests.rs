//! Tests for `CAP.TOOLING.DEMO.CAPTURE`.
//!
//! Capturing starts a real virtual display, which takes a few seconds, so only one test here
//! captures. Everything that can be checked without a display is checked without one.

use std::path::Path;
use std::time::Duration;

use super::{
    Error, State, anything_still_running, photograph_each_state, size_in_geometry, size_reported,
};
use phaisor_test_support::Scratch;

/// The page's report that it has drawn and the display's account of the window are both read as
/// numbers, so the two are compared as sizes, not as text.
///
/// A report that is not two whole numbers is no size at all, so it can never match the window's.
#[test]
fn a_window_size_is_read_as_numbers_from_the_page_and_from_the_display() {
    assert_eq!(size_reported("1288 828"), Some((1288, 828)));
    for not_a_size in [
        "",
        "1288",
        "1288 828 1",
        "1288.5 828",
        "unanswered patches",
        "-1 828",
    ] {
        assert_eq!(
            size_reported(not_a_size),
            None,
            "{not_a_size:?} is not a width and a height"
        );
    }

    let geometry = "WINDOW=4194307\nX=0\nY=0\nWIDTH=1288\nHEIGHT=828\nSCREEN=0\n";
    assert_eq!(size_in_geometry(geometry), Some((1288, 828)));
    assert_eq!(
        size_in_geometry("WINDOW=4194307\nWIDTH=1288\n"),
        None,
        "a window with no height given has no size"
    );
    assert_eq!(
        size_in_geometry("WIDTH=wide\nHEIGHT=828\n"),
        None,
        "a width that is not a whole number is no size"
    );
}

/// Capturing leaves nothing running, whether it succeeded or not.
///
/// This is the guarantee the capability exists for. Both failure paths are exercised, because a
/// failure path is where a process is most likely to be left behind.
///
/// Each capture asks the X server for a display of its own, so this cannot see another run's
/// display; after each capture it asks whether every process this module started in this process
/// has exited. It is the only test in this crate's library that captures, so nothing else here
/// starts a capture while it runs.
#[test]
#[ignore = "needs Xvfb and xdotool"]
fn capturing_leaves_nothing_running() {
    let home = Scratch::new("capture-leaves-nothing");

    // A program that cannot be started at all.
    let nowhere = Path::new("/no/program/of/this/name/exists");
    let fault = photograph_each_state(
        nowhere,
        "phaisor-synth",
        Duration::from_secs(2),
        &home,
        &[State {
            arguments: Vec::new(),
            size: (400, 300),
            to: home.join("never-written.png"),
        }],
    )
    .expect_err("a program that does not exist cannot be photographed");
    assert!(
        matches!(fault, Error::Program { .. }),
        "it should say the program would not start, and it said: {fault}"
    );
    settle();
    assert!(
        !anything_still_running().unwrap_or(false),
        "the virtual display, or something started on it, was still running after a capture \
         whose program would not start"
    );

    // A program that starts and opens no window of the wanted name. `sleep` is found on the path.
    let fault = photograph_each_state(
        Path::new("sleep"),
        "a name no window will ever have",
        // Short, because this half tests the failure path, not how long a real window takes to
        // appear: a real run's 40-second timeout would cost the suite forty seconds to show what
        // two seconds shows.
        Duration::from_secs(2),
        &home,
        &[State {
            arguments: Vec::new(),
            size: (400, 300),
            to: home.join("never-written.png"),
        }],
    )
    .expect_err("nothing on the display has that name");
    assert!(
        matches!(fault, Error::NoWindow { .. }),
        "it should say no window appeared, and it said: {fault}"
    );
    settle();
    assert!(
        !anything_still_running().unwrap_or(false),
        "the virtual display, or something started on it, was still running after a capture \
         that found no window"
    );

    assert!(
        !home.join("never-written.png").exists(),
        "a capture that failed left a file behind, and a file is what a later reader would trust"
    );
}

/// A display number whose socket file already exists is passed over.
///
/// `-displayfd` disables the lock file, so a server given such a number would remove that file and
/// take the number from its owner; only a held abstract socket would refuse it. With a socket file
/// at every number tried, nothing is asked of the X server and the search reports why. That a free
/// number is still found when one exists is tested by every screen test, since each starts a
/// display this way.
#[test]
fn a_display_whose_socket_file_exists_is_passed_over() {
    let sockets = Scratch::new("capture-sockets");
    for number in super::FIRST_DISPLAY..super::FIRST_DISPLAY + super::DISPLAYS_TRIED {
        std::fs::write(sockets.join(format!("X{number}")), b"").expect("a socket file stands in");
    }
    match super::VirtualDisplay::start_beside("640x480x24", &sockets) {
        Ok(display) => panic!(
            "{} was taken although its socket file exists",
            display.name()
        ),
        Err(fault) => assert!(
            fault.to_string().contains("already has a socket file"),
            "the search should say every number had a socket file, and said: {fault}"
        ),
    }
}

/// Gives the operating system a moment to reap the processes just stopped.
fn settle() {
    std::thread::sleep(Duration::from_millis(600));
}
