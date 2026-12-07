//! Tests for `CAP.TOOLING.BENCHMARK`.
//!
//! A timing test does not assert a time. Wall-clock figures on a shared machine vary by more than
//! any bound worth writing, and a test that fails whenever another build is running gets ignored.
//! These tests assert what is stable: that the work figure is exact, that it scales as the
//! arithmetic says, that every figure is labelled measured or projected, and that the machine is
//! read from the system rather than assumed.

use std::num::NonZeroUsize;

use super::{Benchmark, Machine, Sound, Standing};
use crate::DEVICE_BLOCK;
use phaisor_engine::render::{Quality, SampleRate};

/// A benchmark at 48 kHz and the device block, timing each figure `runs` times, with the given
/// standing.
fn benchmark(runs: usize, standing: Standing) -> Benchmark {
    Benchmark {
        block: DEVICE_BLOCK,
        rate: SampleRate::new(48_000.0).expect("48 kHz is a rate"),
        runs: NonZeroUsize::new(runs).expect("every test times at least once"),
        standing,
    }
}

/// A projected benchmark timing each figure `runs` times.
fn projected(runs: usize) -> Benchmark {
    benchmark(runs, Standing::Projected)
}

/// The work figure is exact, independent of the machine, and proportional to the number of notes.
///
/// It is the half of the measurement that holds on another computer, so it is the half asserted
/// exactly.
#[test]
fn the_work_per_block_is_exact_and_grows_with_the_notes() {
    let one = projected(1).time_block(1, Sound::Cheap, Quality::Balanced);
    let four = projected(1).time_block(4, Sound::Cheap, Quality::Balanced);
    assert_eq!(
        four.work_per_block,
        one.work_per_block * 4,
        "four notes must cost exactly four times one note's operator values; the renderer \
         produces one algorithm per call, so there is no saving to be had by asking for more"
    );
    // 512 samples, four times oversampling, two operators per note.
    assert_eq!(one.work_per_block, 512 * 4 * 2);
}

/// Each of the six-operator patches counts six operator values per output sample, three times the
/// two-operator patch's. The played patch was once counted as two.
#[test]
fn a_six_operator_patch_counts_six_operators() {
    let reading = |sound| {
        projected(1)
            .time_block(1, sound, Quality::Balanced)
            .work_per_block
    };
    assert_eq!(reading(Sound::Cheap), 512 * 4 * 2);
    assert_eq!(reading(Sound::Full), 512 * 4 * 6);
    assert_eq!(reading(Sound::Played), 512 * 4 * 6);
}

/// A higher oversampling setting costs exactly its oversampling factor more.
#[test]
fn a_finer_setting_costs_exactly_what_its_factor_says() {
    let raw = projected(1).time_block(1, Sound::Cheap, Quality::Raw);
    let finest = projected(1).time_block(1, Sound::Cheap, Quality::Finest);
    assert_eq!(
        finest.work_per_block,
        raw.work_per_block * 16,
        "sixteen times oversampling must ask for exactly sixteen times the operator values"
    );
}

/// Every reading is labelled measured or projected, as the benchmark it was taken under says, and
/// a projection cannot be read as a measurement.
///
/// This is required without exception, and it is the rule most easily lost: a figure taken on any
/// machine but the one the instrument is played on describes that machine and nothing else.
#[test]
fn every_reading_says_whether_it_was_measured_or_projected() {
    let reading = projected(1).time_block(2, Sound::Cheap, Quality::Balanced);
    assert_eq!(reading.standing, Standing::Projected);
    assert_eq!(reading.standing.word(), "projected");
    assert_eq!(Standing::Measured.word(), "measured");
    let measured = benchmark(1, Standing::Measured).time_block(2, Sound::Cheap, Quality::Balanced);
    assert_eq!(measured.standing, Standing::Measured);
}

/// A block's duration is computed from its size and the sample rate, not from the clock.
#[test]
fn a_block_lasts_what_its_size_and_rate_say() {
    let reading = projected(1).time_block(1, Sound::Cheap, Quality::Raw);
    let expected = 512.0 / 48_000.0;
    assert!(
        (reading.block_lasts() - expected).abs() < 1e-12,
        "512 samples at 48,000 a second is {expected} seconds, and the reading said {}",
        reading.block_lasts()
    );
}

/// The machine is read from the system, not typed in.
///
/// Every report carries the host, processor and kernel, gathered automatically. This asserts that
/// each field is non-blank, either read or "unknown"; what they say differs on every machine, so it
/// is not asserted.
#[test]
fn the_machine_names_itself() {
    let machine = Machine::here();
    println!(
        "benchmark figures on this run come from: host {}, processor {}, kernel {}",
        machine.host, machine.processor, machine.kernel
    );
    for (field, value) in [
        ("host", &machine.host),
        ("processor", &machine.processor),
        ("kernel", &machine.kernel),
    ] {
        assert!(
            !value.trim().is_empty(),
            "the {field} was blank rather than named or unknown"
        );
    }
}

/// Timing produces a positive figure and a positive fraction of real time, and the fastest run is
/// never slower than the slowest.
///
/// This is deliberately the weakest assertion about time, that the arithmetic is consistent: any
/// bound on the duration itself would measure the load on the machine running the test.
#[test]
fn timing_produces_a_coherent_figure() {
    let reading = projected(3).time_block(2, Sound::Cheap, Quality::Balanced);
    assert!(
        reading.fastest > 0.0,
        "producing a block took no measurable time at all"
    );
    assert!(
        reading.fastest <= reading.slowest,
        "the fastest run was reported as slower than the slowest"
    );
    assert!(
        reading.fraction_of_real_time() > 0.0,
        "the fraction of real time must be a positive figure"
    );
    println!(
        "one block of {DEVICE_BLOCK} samples, 2 notes, four times oversampling: {:.3} ms fastest, \
         {:.3} ms slowest, {:.1}% of real time — PROJECTED on this machine, not measured on the \
         machine the instrument is played on",
        reading.fastest * 1e3,
        reading.slowest * 1e3,
        reading.fraction_of_real_time() * 100.0
    );
}

/// A request for no notes measures one note rather than failing.
#[test]
fn asking_for_no_notes_measures_one() {
    let none = projected(1).time_block(0, Sound::Cheap, Quality::Raw);
    assert_eq!(
        none.notes, 1,
        "a benchmark of nothing is not a useful answer; one note is"
    );
}
