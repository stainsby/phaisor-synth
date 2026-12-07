//! The DX7's figures: the sample-and-hold sequence, the tables built from it, and the rates.

use crate::lfo::LfoRate;
use crate::lfo::dx7::RANDOM_WALK;
use crate::lfo::integral::{RANDOM_POWER_SUMS, RANDOM_POWERS};

/// The sample-and-hold table, `RANDOM_WALK`, is the DX7's counter rule, `x ← (179x + 17) mod 256`,
/// written out, and the sequence returns to its start after the table's 128 steps.
///
/// A wrong sample-and-hold sequence still sounds random, so no other test would catch an error in
/// the table.
#[test]
fn the_random_walk_table_is_the_rule_written_out() {
    let mut counter: u32 = 0;
    for (step, &recorded) in RANDOM_WALK.iter().enumerate() {
        assert_eq!(
            u32::from(recorded),
            counter,
            "step {step} of the random walk is {recorded} and the rule gives {counter}"
        );
        counter = (counter * 179 + 17) & 0xff;
    }
    assert_eq!(
        counter,
        0,
        "the walk must return to where it started after {} steps, or the table is not the whole \
         of it",
        RANDOM_WALK.len()
    );
}

/// Sample-and-hold's running power sums are built by the compiler, and hold exactly what the same
/// arithmetic gives when the program runs.
///
/// Built on first use instead, the first block of a sample-and-hold patch with pitch modulation
/// builds them on the audio thread, or on a render thread, where a second thread reaching them at
/// the same moment waits for the first to finish: a lock on the audio path. Reading them in a
/// constant is the check, because a table built when the program runs cannot be read there.
#[test]
fn the_sample_and_hold_power_sums_are_built_by_the_compiler() {
    const READ_WHEN_COMPILED: f64 = RANDOM_POWER_SUMS[RANDOM_POWERS][RANDOM_WALK.len()];
    let mut by_hand = vec![[0.0; RANDOM_WALK.len() + 1]; RANDOM_POWERS + 1];
    for (step, &value) in RANDOM_WALK.iter().enumerate() {
        let swing = (f64::from(value ^ 0x80) + 1.0) / 128.0 - 1.0;
        let mut power = 1.0;
        for running in &mut by_hand {
            running[step + 1] = running[step] + power;
            power *= swing;
        }
    }
    assert_eq!(
        READ_WHEN_COMPILED.to_bits(),
        by_hand[RANDOM_POWERS][RANDOM_WALK.len()].to_bits(),
        "the last sum, read when compiled"
    );
    for (order, (built, worked)) in RANDOM_POWER_SUMS.iter().zip(&by_hand).enumerate() {
        for (step, (a, b)) in built.iter().zip(worked).enumerate() {
            assert_eq!(
                a.to_bits(),
                b.to_bits(),
                "the sum of power {order} after {step} cycles is {a} built and {b} worked out"
            );
        }
    }
}

/// The Rate table runs from 0.0646 Hz to 50.9 Hz and rises at every setting.
///
/// At the top, about 50 Hz is fast enough to be heard as a trill rather than as vibrato; at the
/// bottom a cycle takes about sixteen seconds.
#[test]
fn the_rates_cover_the_range_the_reference_instrument_covers() {
    let slowest = LfoRate::SLOWEST.cycles_per_second();
    let fastest = LfoRate::FASTEST.cycles_per_second();
    assert!(
        (slowest - 0.0646).abs() < 0.001,
        "the slowest rate is {slowest} cycles a second"
    );
    assert!(
        (fastest - 50.895).abs() < 0.01,
        "the fastest rate is {fastest} cycles a second"
    );
    for setting in 1..=99u8 {
        let below = LfoRate::new(setting - 1)
            .expect("a real rate")
            .cycles_per_second();
        let here = LfoRate::new(setting)
            .expect("a real rate")
            .cycles_per_second();
        assert!(
            here > below,
            "setting {setting} runs at {here} and the one below it at {below}, which is not faster"
        );
    }
}
