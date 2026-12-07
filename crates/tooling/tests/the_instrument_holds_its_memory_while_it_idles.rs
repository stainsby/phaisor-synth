//! `ST.PLAY.02` criterion 5, for an instrument nobody is playing: resident memory after a long
//! stretch is no higher than at the start.
//!
//! A measurement taken by hand says what was true once and nothing the next time the page changes;
//! this makes the criterion a repeatable check.
//!
//! It is run deliberately, apart from the other screen tests: it takes nearly two minutes, and a
//! check that makes the ordinary run slow stops being run. Run it after any change to how often the
//! page queries the instrument:
//!
//! ```text
//! cargo build --release -p phaisor-ui --bin phaisor-ui
//! cargo test -p phaisor-tooling --test the_instrument_holds_its_memory_while_it_idles \
//!     -- --ignored --show-output
//! ```
//!
//! It needs the release build of the interface, `Xvfb`, and `/proc/<id>/status` to read the
//! instrument's memory from, and fails without them.
//!
//! What it cannot show: it watches an idle instrument, the case the leak it exists to catch shows in
//! and the case a player leaves running all afternoon. While a note is sounding the page polls the wheels ten
//! times a second, and each of those calls still leaks about 220 bytes, measured by polling at two
//! rates and comparing. That leak is not checked here and is not fixed.
//!
//! It is taken under software rendering on a virtual display, which is how a machine without
//! graphics hardware runs it. A machine that renders in hardware will not run that way, so this
//! shows whether the growth is present and does not predict its size there.

mod screen;

use std::process::Child;
use std::time::{Duration, Instant};

use phaisor_test_support::Scratch;
use phaisor_tooling::capture::{VirtualDisplay, instrument_command};

/// How long to watch, and how often to read.
///
/// Ninety seconds is chosen, not measured. With the leak this test exists to catch, the idle
/// instrument grows by about 8 MB an hour, which is 205 kB over this stretch, many times the bound
/// below, so the fault is unmistakable in this time. Longer would be better evidence and worse as
/// a check: a test that takes an hour does not get run.
const WATCH_FOR: Duration = Duration::from_secs(90);
const READ_EVERY: Duration = Duration::from_secs(10);

/// How long to let the instrument open and settle before the first reading.
///
/// The first seconds are not a leak and must not be measured as one: opening the window fills
/// caches that fill once. The interface's two processes grew 52 MB an hour over the first quarter
/// of an hour-long run and had stopped growing by the second quarter.
const SETTLES: Duration = Duration::from_secs(20);

/// How much the resident memory may grow over the watch, in kB.
///
/// Measured on 2026-08-30: no growth, with twenty readings of 177,780 kB and four of 177,748,
/// which is a fall. 64 is a bound and not a measurement: an allocator may return or take a page at
/// any moment for reasons that are not a leak, and a bound of zero would fail on that. With the
/// leak, the same stretch grows by about 205.
const MAY_GROW: i64 = 64;

/// The running instrument, killed when this is dropped.
struct Instrument(Child);

impl Drop for Instrument {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The resident set size of a running process, in kB, as the operating system reports it.
///
/// Resident memory is a proxy. It can rise for reasons that are not leaks, such as an allocator
/// holding freed pages or a cache filling to its designed size, which is why the bound above is not
/// zero and why the growth this catches is an order of magnitude larger than the bound.
fn resident(of: u32) -> Option<u32> {
    let status = std::fs::read_to_string(format!("/proc/{of}/status")).ok()?;
    status
        .lines()
        .find(|line| line.starts_with("VmRSS:"))
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|value| value.parse().ok())
}

/// An instrument nobody is playing grows by no more than [`MAY_GROW`] kB over the watch.
#[test]
#[ignore = "needs the release build of the interface and Xvfb, and watches it for ninety seconds; run deliberately"]
fn the_instrument_holds_its_memory_while_it_idles() {
    let program = screen::the_built_interface().unwrap_or_else(|why| panic!("{why}"));
    // A display of its own, requested from the X server; the test fails where it will not start.
    let display = VirtualDisplay::start("1800x1100x24").unwrap_or_else(|fault| panic!("{fault}"));

    // Its own, empty settings directory, so the reading does not depend on what the person running
    // this left the instrument set to. And its own home directory, so the patch directory is this
    // run's: the instrument writes HOME into the user's patch directory when it opens, and must not
    // do that to the real user's.
    let home = Scratch::new("idle");
    let started = instrument_command(&program, display.name(), &home, &home).spawn();
    // An instrument that will not start, or stops part way, fails this.
    let running = Instrument(started.expect("the instrument starts"));
    let which_process = running.0.id();
    std::thread::sleep(SETTLES);

    let first = resident(which_process).expect("the instrument is still running to be read");
    let mut readings = vec![first];
    let until = Instant::now() + WATCH_FOR;
    while Instant::now() < until {
        std::thread::sleep(READ_EVERY);
        readings.push(
            resident(which_process).expect("the instrument is still running part way through"),
        );
    }
    drop(running);

    let last = *readings.last().expect("at least the first reading");
    let grew = i64::from(last) - i64::from(first);
    let seconds = WATCH_FOR.as_secs_f64();
    println!(
        "{} readings over {seconds:.0} seconds: {first} to {last} kB, a change of {grew} kB \
         ({:.2} MB an hour)",
        readings.len(),
        (f64::from(last) - f64::from(first)) / seconds * 3600.0 / 1024.0
    );
    assert!(
        grew <= MAY_GROW,
        "an instrument nobody is playing grew by {grew} kB over {seconds:.0} seconds, and the most \
         it may grow is {MAY_GROW}. Something is being asked for repeatedly and not given back. \
         The readings were {readings:?}"
    );
}
