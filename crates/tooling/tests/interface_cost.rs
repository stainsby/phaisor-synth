//! The two tests `CMP.UI`'s specification names as evidence for the condition on the interface.
//!
//! The condition has two parts. Audio rendering has priority over the interface, and the interface
//! must not slow it appreciably, for example by preempting it. And what that priority costs the
//! interface's responsiveness is measured, so that an acceptable bound can be decided. The
//! specification names one test for each.
//!
//! They live here rather than in `crates/ui` because both sides are available here at once: the
//! measurement is `CAP.TOOLING.BENCHMARK` and the thing measured is `CAP.IO.PLAY`. A test spanning
//! components goes in a crate's own `tests` directory, which is also why `renderer_cleanliness.rs`
//! is beside this file.
//!
//! Both record, and neither enforces what it might appear to. Whether a control feels slow is a
//! perceptual question whose bound has not been set, and until it is set that test records and
//! asserts only that the measurement is real, as
//! `folding_stays_below_the_bar_inside_the_clean_range` does for aliasing outside the clean range.
//! Whether a block misses its deadline looks like a property of the machine and so assertable, but
//! real time is required on the machine the instrument is played on, not on whichever machine runs
//! the tests. So that test carries a regression guard instead, at a bound the fault it exists to
//! catch would exceed by a wide margin.

use std::num::NonZeroUsize;

use phaisor_engine::render::{Quality, SampleRate};
use phaisor_tooling::DEVICE_BLOCK;
use phaisor_tooling::benchmark::{Benchmark, Standing};

/// A sample rate audio interfaces offer, in Hz.
const RATE: f64 = 48_000.0;

/// How many timed runs each figure is taken from.
///
/// Fewer than the standalone benchmark's 200, because this runs inside the verification command,
/// which has to finish within a time budget. The worst of 40 runs is enough to catch a block that
/// cannot meet its deadline; it is not enough to publish a performance figure, and this file does
/// not publish one.
const RUNS: NonZeroUsize = NonZeroUsize::new(40).expect("40 is not zero");

/// The polyphony these measurements are taken at.
///
/// Sixteen, the polyphony the instrument opens at, so that the cost measured is the cost a player
/// meets before changing anything.
const NOTES: usize = 16;

/// The largest fraction of a block's time a block may take while a control moves.
///
/// Measured on 2026-08-28 across every setting with the notes spread across the machine's cores:
/// the worst block rendered while a control moved took 13.9 % of the time available, at the finest
/// setting. The bound is about three times that. The fault it exists to catch is not subtle: a full
/// interface redraw landing on the audio thread costs far more than a block's whole time, not a
/// third of it.
///
/// A fraction of the block's time, not a ratio to an undisturbed block. An undisturbed block takes
/// about 0.34 ms, so the roughly fixed cost of moving a control reads as a large multiple of a very
/// small number, and a bound on that ratio fails on noise alone.
const MOST_OF_REAL_TIME: f64 = 0.40;

/// The conditions both tests time under: the block the instrument requests from an audio device,
/// at 48 kHz. The figures are projections: these tests run on whatever machine runs the
/// verification command.
fn benchmark() -> Benchmark {
    Benchmark {
        block: DEVICE_BLOCK,
        rate: SampleRate::new(RATE).expect("48 kHz is a rate"),
        runs: RUNS,
        standing: Standing::Projected,
    }
}

/// No audio block misses its deadline while a control is being moved.
///
/// The audio half of the condition. A block must be rendered in less time than it lasts, or the
/// audio device underruns and the player hears a dropout. Moving a control is the case at issue,
/// because the change is smoothed, which costs extra in the block it lands in.
///
/// It asserts a regression bound, [`MOST_OF_REAL_TIME`], not the deadline: real time is required
/// on the machine the instrument is played on, so a deadline asserted on whichever machine runs
/// the tests would fail on ordinary load with nothing wrong in the code.
///
/// The figures are printed rather than summarised. Nothing here is a guarantee about the machine
/// the instrument is played on; the real deadline check is the benchmark run there.
///
/// It is run on its own, not alongside everything else, so that its bound need not allow for other
/// work. It is a timing measurement: at the cheapest of the five oversampling settings a block takes
/// about 1 ms, so any interruption by other checks on the same machine is a large fraction of it,
/// and run alongside them it fails about one run in ten with nothing slower. On a machine doing
/// nothing else it passes. The verification command's last step runs the tests marked this way, one
/// at a time.
#[test]
#[ignore = "timed, so it is run on its own, one test at a time: see its documentation"]
fn the_interface_does_not_delay_the_sound() {
    println!(
        "setting   notes  worst block (ms)  block lasts (ms)  of real time  extra while moving"
    );
    let mut worst_fraction = 0.0_f64;
    let mut worst_setting = "";

    for quality in Quality::ALL {
        let measured = benchmark().interface_cost(NOTES, quality);
        let fraction = measured.worst_fraction_of_real_time();

        assert!(
            measured.while_moving.is_finite() && measured.while_moving > 0.0,
            "the measurement at {} produced no real time for a block",
            quality.name()
        );
        println!(
            "{:>7}  {NOTES:>5}  {:>16.3}  {:>16.3}  {:>11.1}%  {:>18.2}x",
            quality.name(),
            measured.while_moving * 1e3,
            measured.block_lasts * 1e3,
            fraction * 100.0,
            measured.extra_while_moving()
        );

        // The condition, that the interface must not slow audio rendering appreciably, as a
        // fraction of the time a block has. The ratio to an undisturbed block is printed above
        // for reading; it does not fail the test.
        assert!(
            fraction < MOST_OF_REAL_TIME,
            "at the {} setting with {NOTES} notes sounding, a block produced while a control \
             moves takes {:.1}% of the time that block has ({:.3} ms of {:.3} ms), above the \
             {:.0}% this guard allows. Measured 2026-08-28 the worst setting sat at 13.9%. Past \
             this, interface work is riding on the audio thread itself, which the condition on \
             the interface forbids. For information, the same block cost {:.2}x an undisturbed \
             one ({:.3} ms).",
            quality.name(),
            fraction * 100.0,
            measured.while_moving * 1e3,
            measured.block_lasts * 1e3,
            MOST_OF_REAL_TIME * 100.0,
            measured.extra_while_moving(),
            measured.undisturbed * 1e3
        );

        if fraction > worst_fraction {
            worst_fraction = fraction;
            worst_setting = quality.name();
        }
    }

    println!(
        "the worst case is the {worst_setting} setting at {:.1}% of the time available, on this \
         machine, which may be faster than the machine the instrument is played on",
        worst_fraction * 100.0
    );
    // The last column is not a cost. At the higher oversampling settings it comes out below 1.0,
    // the worst block with a control moving being faster than the worst with nothing moving,
    // which cannot be true of the work itself, since smoothing a change is strictly extra
    // arithmetic. Over only 40 runs the worst block is decided by whatever else the machine is
    // doing, not by the smoothing. The standalone benchmark takes 200 runs and is the figure to
    // quote; the column is printed because a trend across settings is still worth seeing.
    println!(
        "the last column is noise-dominated at {RUNS} runs and is not a cost; \
         `cargo run --release -p phaisor-tooling --bin benchmark` is the figure to quote"
    );
}

/// What the interface's own work costs, recorded against a bound not yet set.
///
/// The interface half of the condition: audio rendering has priority on the processor, and what
/// that costs the screen's responsiveness is measured rather than assumed.
///
/// This test enforces nothing, deliberately, and its name says so. Perceived lag is a perceptual
/// question. `ST.WAVEFORM.04` criterion 7 records the bound as not yet decided, and this project
/// does not propose such a number before there is something to judge. So this records what it
/// measures and asserts only that the measurement happened and is a real number. Once the bound is
/// set, it goes in a constant above and the assertion below becomes real.
///
/// An unenforced test rather than none means the measurement runs on every change, so when the
/// figures move, the printed numbers move with them.
#[test]
fn the_time_to_lay_out_a_control_is_recorded() {
    println!("setting   laying out one control (ms)");
    for quality in Quality::ALL {
        let measured = benchmark().interface_cost(NOTES, quality);
        assert!(
            measured.laying_out_a_control.is_finite() && measured.laying_out_a_control >= 0.0,
            "the measurement at {} produced no real time for laying out a control",
            quality.name()
        );
        println!(
            "{:>7}  {:>26.4}",
            quality.name(),
            measured.laying_out_a_control * 1e3
        );
    }
    println!(
        "no bound is enforced here: what counts as slow under the hand is not yet decided, and \
         ST.WAVEFORM.04 criterion 7 records it as open. The figure measured in the running \
         interface is 20 to 22 ms against a measuring method whose own floor is 21 ms."
    );
}
