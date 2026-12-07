//! Choosing a patch does not move the list it was chosen from.
//!
//! The fault this exists to catch: after a patch in the upper selector's list is clicked, the list
//! scrolls so that the patch just clicked moves several rows away from the pointer, and a second
//! click loads a patch nobody chose.
//!
//! How the fault arises, as measured on the running instrument: a list rebuilt whenever the current
//! patch changes is emptied first, which resets the scroll position to the top, and the rule that
//! scrolls the current patch into view then finds it off screen and centres it. In the instrument's
//! own figures, a list scrolled to 1,176 px is then at 1,115 px after the click, which is the
//! chosen row's position less half the box: the centring, from a list reset to the top.
//!
//! What is checked is the position of each row, not the scroll offset. The promise is that the
//! patch under the pointer stays where it is; a row's position on screen states that directly, and
//! the screen can report it from outside. The list is scrolled well down, one patch is clicked by
//! name, and every patch drawn before the click must be in the same place after it.
//!
//! Each test starts a virtual display of its own, requested from the X server (`VirtualDisplay`),
//! because the two tests here run concurrently and must not measure each other's windows.
//!
//! Each writes its own patch library into a directory of its own, so the user's own library is
//! never written to.
//!
//! Both need the release build of the interface and `Xvfb`, and fail without them, as they do
//! where a reading fails or times out.

mod screen;

use std::path::{Path, PathBuf};

use phaisor_patch::{Patch, dx7};
use phaisor_test_support::Scratch;
use phaisor_tooling::capture::{VirtualDisplay, instrument_command};
use screen::{Kind, Measured, PATIENCE};

/// The virtual screen's size. The instrument is measured at its ordinary size here.
const SCREEN: &str = "2200x1500x24";

/// How many patches the library is given.
///
/// Enough that the list is far longer than its box, which is the condition the fault needs: a list
/// scrolled down. A player's library can run to thousands.
const SOUNDS: usize = 300;

/// How far down the list is scrolled before anything is clicked, in rows.
const SCROLLED_BY: usize = 60;

/// The patch clicked: one that is visible once the list is scrolled that far, and neither the
/// first nor the last visible, so that movement in either direction shows.
///
/// The test checks that it is visible, not merely drawn, because clicking a row drawn outside the
/// box brings it into view, which is right and moves the list.
const PRESSED: &str = "SOUND 066";

/// The scaling factor the instrument opens at unless told otherwise.
const RESTING: &str = "1";

/// A scaling factor at which a list row is not a whole number of pixels tall.
///
/// At this factor a row is 22.375 px, measured on the running instrument on 2026-09-20; at the
/// resting factor it is exactly 21 px and the fault the second test catches cannot occur. The
/// instrument can be run at any scaling factor, so a test only at the resting factor would miss
/// it.
const AWKWARD: &str = "1.1";

/// How far a row may move and still count as unmoved, in pixels.
///
/// Zero would be exact, but a browser reports fractional pixels once it has scaled anything. Half a
/// pixel is far below a row, which is more than twenty pixels tall here, so a list that moved by
/// even one row cannot pass.
const STILL_THERE: f64 = 0.5;

/// The release build of the interface, or a failure saying how to build it.
fn the_built_interface() -> PathBuf {
    screen::the_built_interface().unwrap_or_else(|why| panic!("{why}"))
}

/// A home directory of this test's own, holding a library of plainly numbered patches in MY SOUNDS.
///
/// The instrument looks for patches under the home directory it is given, so giving it one of these
/// keeps it away from the user's own library. The patches are one patch with every parameter at its
/// lowest, under three hundred names: what is measured is the list, and one patch is as good as
/// another for that.
///
/// They are written into the bank, not loose in the patch directory. Loose patches would be moved
/// into MY SOUNDS as the instrument opens, each moved file made durable, which costs the first run
/// of each test nearly two seconds and has nothing to do with the list.
///
/// One library per test, named after the test, because the two tests run concurrently and a shared
/// directory would have them overwriting each other's patches.
///
/// A failure here fails the test rather than skipping it: the directory is this run's own and the
/// patch is built here, so neither is something a machine can lack. The directory is removed when
/// the test passes, and left for inspection when it fails.
fn a_library_of_sounds(whose: &str) -> Scratch {
    let home = Scratch::new(&format!("list-{whose}"));
    let patches = phaisor_patch::places::Places::under(&home, |_| None).patches();
    std::fs::create_dir_all(&patches).expect("a directory to write the sounds into can be made");
    let bank = patches.join(
        phaisor_patch::banks::create(&patches, phaisor_patch::banks::MY_SOUNDS)
            .expect("MY SOUNDS can be made"),
    );
    // A patch with every parameter at its lowest, built the way the importer builds one, from a
    // bank of zeros. What is measured is the list, so one patch is as good as another, and this
    // one needs no file from outside the project.
    let sound = a_plain_sound().expect("a sound to fill the library with can be made");
    for number in 1..=SOUNDS {
        let called = format!("SOUND {number:03}");
        let file = bank.join(format!("{called}.phaisor"));
        phaisor_patch::save(&sound, &file, Some(&called), None).expect("the sounds can be written");
    }
    home
}

/// One patch, as plain as the format allows.
///
/// A bank of zeros, imported as its first voice. Every parameter is at its lowest, which gives a
/// patch that loads and draws like any other. It is built rather than kept as a file so that this
/// test depends on nothing outside the project.
fn a_plain_sound() -> Result<Patch, dx7::Error> {
    // A 32-voice bulk dump: a six-byte SysEx header, the voices, and two closing bytes. The four
    // header bytes the format checks identify the message; everything else is zero, which is a
    // valid voice with every parameter at its lowest.
    let mut bank = vec![0_u8; 6 + 128 * 32 + 2];
    bank[0] = 0xf0;
    bank[1] = 0x43;
    bank[3] = 0x09;
    dx7::import(&bank, 1)
}

/// A virtual display of this test's own, running until the value returned is dropped.
fn a_virtual_display() -> VirtualDisplay {
    VirtualDisplay::start(SCREEN).unwrap_or_else(|fault| panic!("{fault}"))
}

/// What the instrument drew, or a test failure saying why it could not be read.
fn reported(reading: Result<Vec<Measured>, String>, which: &str) -> Vec<Measured> {
    reading.unwrap_or_else(|why| {
        panic!("the instrument did not report the screen it drew {which}: {why}")
    })
}

/// Starts the instrument at a given scaling factor, carries out the given actions, and reads back
/// what it drew.
///
/// It gets its own empty settings directory and its own home, so the instrument opens as new every
/// time and the two runs compared start from the same screen.
///
/// The factor is passed explicitly because one of the faults below appears only at a factor where
/// a row is not a whole number of pixels tall; see [`AWKWARD`].
fn measure_after(
    program: &Path,
    home: &Path,
    at: &str,
    doing: &str,
    scale: &str,
    display: &str,
) -> Result<Vec<Measured>, String> {
    let settings = home.join("settings");
    std::fs::create_dir_all(&settings)
        .map_err(|why| format!("its settings directory could not be made: {why}"))?;
    let mut starting = instrument_command(program, display, home, &settings);
    starting.args(["--scale", scale, "--pressing", doing]);
    screen::measure(starting, &home.join(format!("{at}.tsv")), PATIENCE)
}

/// The patches one list drew, each with its vertical position on screen.
fn sounds_in(drawn: &[Measured], list: &str) -> Vec<(String, f64)> {
    drawn
        .iter()
        .filter(|row| row.kind == Kind::Patch && row.within == list)
        .map(|row| (row.label.clone(), row.y))
        .collect()
}

/// The patches a list shows inside its visible box, topmost first.
///
/// The drawn rows are not the visible ones. A list draws a dozen rows either side of its box so
/// that a scroll has something to show; those are outside what anyone can see, and clicking one is
/// not something a player can do. The list's own box gives the visible part. The enclosing group's
/// box would not: it also holds the bank selector and search box above the list, and rows behind
/// them would count as visible.
fn seen_in(drawn: &[Measured], list: &str) -> Vec<(String, f64)> {
    let Some(box_) = drawn
        .iter()
        .find(|row| row.kind == Kind::List && row.label == list)
    else {
        return Vec::new();
    };
    let mut seen: Vec<(String, f64)> = sounds_in(drawn, list)
        .into_iter()
        .filter(|(_, y)| *y > box_.y && *y < box_.y + box_.high)
        .collect();
    seen.sort_by(|one, two| one.1.total_cmp(&two.1));
    seen
}

/// Every patch drawn before that is elsewhere after, and every one that is gone.
fn what_moved(before: &[Measured], after: &[Measured], list: &str) -> (Vec<String>, Vec<String>) {
    let was = sounds_in(before, list);
    let now = sounds_in(after, list);
    let moved = was
        .iter()
        .filter_map(|(name, before_at)| {
            let after_at = now.iter().find(|(each, _)| each == name)?;
            ((after_at.1 - before_at).abs() > STILL_THERE)
                .then(|| format!("{name} was at {before_at} and is at {}", after_at.1))
        })
        .collect();
    let gone = was
        .iter()
        .filter(|(name, _)| !now.iter().any(|(each, _)| each == name))
        .map(|(name, _)| name.clone())
        .collect();
    (moved, gone)
}

/// Choosing a patch leaves every other patch where it was.
///
/// The list is scrolled well down, the screen is measured, the same run is done again with one
/// patch clicked, and the two measurements are compared row by row.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn choosing_a_sound_does_not_move_the_list_it_was_chosen_from() {
    let program = the_built_interface();
    let home = a_library_of_sounds("middle");
    let display = a_virtual_display();

    // The library is in MY SOUNDS and the list opens on HOME, so the run selects MY SOUNDS first,
    // as a player does with the bank selector.
    let scrolling = format!("bank:upper:MY SOUNDS,scroll:upper-list:{SCROLLED_BY}");
    let and_pressing = format!("{scrolling},pick:upper-list:{PRESSED}");

    let before = reported(
        measure_after(
            &program,
            &home,
            "before",
            &scrolling,
            RESTING,
            display.name(),
        ),
        "before the press",
    );
    let after = reported(
        measure_after(
            &program,
            &home,
            "after",
            &and_pressing,
            RESTING,
            display.name(),
        ),
        "after the press",
    );

    let was = seen_in(&before, "upper-list");
    assert!(
        was.iter().any(|(name, _)| name == PRESSED),
        "the test presses {PRESSED}, which must be on the screen before it is pressed; \
         what was drawn was {:?}",
        was.iter().map(|(name, _)| name).collect::<Vec<_>>()
    );

    let (moved, gone) = what_moved(&before, &after, "upper-list");

    assert!(
        moved.is_empty() && gone.is_empty(),
        "pressing {PRESSED} moved the list under the hand that pressed it. \
         {} sound(s) moved: {moved:?}. {} sound(s) left the screen altogether: {gone:?}",
        moved.len(),
        gone.len()
    );
}

/// Choosing one of the top two visible patches leaves every other patch where it was, at a scaling
/// factor where a row is not a whole number of pixels tall.
///
/// The fault this catches: a patch near the top of the box, clicked, jumps to about four rows from
/// the bottom. The test above clicks a patch in the middle of the box at the resting factor, which
/// meets neither condition the fault needs.
///
/// The list computes a row's position by multiplying its index by one row's height. Taking that
/// height as a whole number of pixels while the rows are laid out at a fractional height makes the
/// error, sixty rows down, most of a row, so the list believes the top row or two are above the top
/// edge and brings them into view by centring the box on them. The further down the list is
/// scrolled, the more rows at the top of the box are affected.
///
/// It clicks the topmost visible patch, the strongest case, and the second one down.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn choosing_a_sound_at_the_top_of_the_box_does_not_move_the_list() {
    let program = the_built_interface();
    let home = a_library_of_sounds("top");
    let display = a_virtual_display();

    // The library is in MY SOUNDS and the list opens on HOME, so the run selects MY SOUNDS first,
    // as a player does with the bank selector.
    let scrolling = format!("bank:upper:MY SOUNDS,scroll:upper-list:{SCROLLED_BY}");
    let before = reported(
        measure_after(
            &program,
            &home,
            "top-before",
            &scrolling,
            AWKWARD,
            display.name(),
        ),
        "before the press",
    );

    let seen = seen_in(&before, "upper-list");
    assert!(
        seen.len() > 2,
        "the box must be showing sounds before one of them can be pressed; it showed {seen:?}"
    );

    for (which, (sound, _)) in seen.iter().take(2).enumerate() {
        let doing = format!("{scrolling},pick:upper-list:{sound}");
        let after = reported(
            measure_after(
                &program,
                &home,
                &format!("top-{which}"),
                &doing,
                AWKWARD,
                display.name(),
            ),
            "after the press",
        );
        let (moved, gone) = what_moved(&before, &after, "upper-list");
        assert!(
            moved.is_empty() && gone.is_empty(),
            "pressing {sound}, which is {} in the box, moved the list under the hand that \
             pressed it. {} sound(s) moved: {moved:?}. {} sound(s) left the screen \
             altogether: {gone:?}",
            if which == 0 {
                "the top sound"
            } else {
                "the second sound"
            },
            moved.len(),
            gone.len()
        );
    }
}
