//! `CAP.UI.RUN`, end to end: the interface closes when told to, and releases its devices.
//!
//! `CMP.UI` names `closing_the_window_gives_back_every_device` as the evidence for that guarantee;
//! this is that test.
//!
//! The close button is worth testing in its own right. It depends on the Tauri capabilities file:
//! without it every call from the page into the window is refused silently, and the buttons the
//! interface draws do nothing.
//!
//! Its virtual display is its own, requested from the X server by `CAP.TOOLING.DEMO.CAPTURE`, so
//! two tests cannot share a display and interfere.

mod screen;

use std::time::Duration;

use phaisor_io::audio::{Output, outputs};
use phaisor_io::midi::{Keyboard, keyboards};
use phaisor_io::run::start;
use phaisor_io::sound::Sound;
use phaisor_test_support::Scratch;
use phaisor_test_support::every_sound_device_taken_exclusively;
use phaisor_tooling::capture::close_the_window;

/// The window size the interface is given.
const SIZE: (u32, u32) = (1280, 820);

/// How long to wait for the window to appear, and then to close.
const PATIENCE: Duration = Duration::from_secs(40);

/// Closing the window stops the instrument and releases the audio output and the MIDI input.
///
/// It asserts that clicking the close button makes the program exit by itself, not because
/// something killed it, which is the distinction `close_the_window` exists to make, and that
/// afterwards an audio output and a MIDI input both open again. On a machine where the interface
/// opened no audio device, the second half is weaker than it looks: it would pass whether or not
/// anything was released. On a machine whose only output that opens is ALSA's null output, the
/// interface opens with no output open, so there only the first half is strong.
///
/// It fails where the machine lacks what it needs: the built program, `Xvfb` or `xdotool`, an
/// audio output that opens, or a MIDI input. An interface that does not start, or whose window
/// never appears or never draws, fails it too.
#[test]
#[ignore = "needs the release build of the interface, Xvfb, xdotool, an audio output and a MIDI input"]
fn closing_the_window_gives_back_every_device() {
    // Taken before anything opens and held to the end, because the interface this test starts
    // holds an audio device for seconds at a time, long enough to make any concurrently running
    // device test of this project fail.
    let _devices = every_sound_device_taken_exclusively();
    let program = screen::the_built_interface().unwrap_or_else(|why| panic!("{why}"));

    // The baseline is taken before the interface runs. A machine's system default output need not
    // open at all, so asking for it afterwards could report that the interface failed to release a
    // device it never held, and a test that cannot tell a missing device from an unreleased one
    // does not test the release. So an output that opens is found first, and the same output is
    // requested again afterwards.
    let output = an_openable_output()
        .expect("an audio output on this machine opens before the interface runs");
    assert!(
        !keyboards().is_empty(),
        "this machine has a MIDI input for the instrument to open"
    );
    println!("before the interface ran, this output opened: {output:?}");

    // The interface is given a home directory of its own, with no saved patches. It reads every
    // patch saved in the user's home before its window responds, so running it against the real
    // one would make this test's result depend on what is on the machine rather than on the
    // instrument; see the note on `close_the_window`. The name includes the process ID, so a
    // concurrent run of the suite has its own.
    let home = Scratch::new("interface-closing-home");
    let patches = phaisor_patch::places::Places::under(&home, |_| None).patches();
    std::fs::create_dir_all(&patches).expect("a home for the interface can be made");
    let closed = close_the_window(&program, "phaisor-synth", SIZE, PATIENCE, &home)
        .unwrap_or_else(|fault| panic!("the interface could not be started and closed: {fault}"));
    assert!(
        closed,
        "the interface was still running after its close button was clicked; without the Tauri \
         capabilities file every call into the window is refused without saying so, and this is \
         what that looks like"
    );
    println!("the interface exited of its own accord after its close button was clicked");

    match start(
        &output,
        &Keyboard::First,
        &Sound::default(),
        &Sound::default(),
    ) {
        Ok(instrument) => {
            println!("the sound output and the keyboard both opened again after the window closed");
            instrument.stop();
        }
        Err(fault) => panic!(
            "after the window closed, the instrument could not open {output:?} again, though it \
             opened before the interface ran: {fault}. Either the interface did not give it back, \
             or something else on this machine took it in between."
        ),
    }
}

/// An output that opens on this machine, or `None`.
///
/// Tries the system default first and then every output the machine lists, stopping at the first
/// that opens. A machine's system default need not open at all, which is why this searches rather
/// than trying once.
fn an_openable_output() -> Option<Output> {
    let candidates =
        std::iter::once(Output::SystemDefault).chain(outputs().into_iter().map(Output::Named));
    for candidate in candidates {
        if let Ok(instrument) = start(
            &candidate,
            &Keyboard::First,
            &Sound::default(),
            &Sound::default(),
        ) {
            instrument.stop();
            return Some(candidate);
        }
    }
    None
}
