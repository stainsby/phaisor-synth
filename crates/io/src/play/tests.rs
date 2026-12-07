//! Tests for `CAP.IO.PLAY`, the block filler, one module per subject.
//!
//! None of these needs an audio device. The block filler takes a buffer the caller owns, so the
//! test supplies the buffer. The tolerance table and the helpers the subjects share are here.

mod changes;
mod chorus;
mod cutoff;
mod dropping;
mod glide;
mod headroom;
mod lfo;
mod osc_key_sync;
mod performance;
mod realtime;
mod sound_path;
mod split;
mod starts_and_endings;
mod stereo;
mod threads;
mod voices;

use std::time::Instant;

use phaisor_engine::op::{Envelope, Rate, RateScaling};
use phaisor_engine::render::{Quality, SampleRate};
use phaisor_engine::wave::{Controls, MOST_LIKE_A_SINE, Unit};
use phaisor_test_support::{larger_or_nan, largest_step};

use crate::convert::{count_to_f64, whole_count as whole};
use crate::events::Events;
use crate::notes::Polyphony;
use crate::play::block::loudest_of as peak;
use crate::play::{FADE_MILLISECONDS, Player, Settings, limiter};
use crate::sound::{Sound, Volume, controls};
use crate::test_support::{note_off, note_on};

/// The tolerance table for the block filler.
///
/// Every measured number these tests hold the player to is here and nowhere else. Each entry says
/// what it bounds, why the bound sits where it does, and what was measured against it, with the
/// date. A bound changed in either direction states the measurement it was changed on.
mod tolerances {
    /// How much a note's ending may add to what the waveform is already doing, in units of the
    /// fade's own slope.
    ///
    /// Stated this way rather than as a fixed size because the sample-to-sample change of a
    /// waveform depends on its frequency: a high note changes a great deal and a low note hardly
    /// at all, over a range of more than a hundred to one. A fixed size would fail high notes and
    /// pass low ones for reasons unrelated to clicks. What matters is whether the ending adds
    /// anything to what the note was doing anyway. The fade necessarily has some slope, going from
    /// the peak to zero over its length, so that slope is the unit.
    ///
    /// The bound is derived, not fitted. For a note `A` fading under a ramp `g` while a note `B`
    /// starts, the sample-to-sample change of `g*A + B` is at most `A`'s own change, plus `B`'s
    /// own change, plus the ramp's slope. So one ramp slope is exactly what an ending may add, and
    /// the bound is 1.0; the gap between it and the measurement is the derivation's, not a margin
    /// chosen for it.
    ///
    /// Measured on 2026-12-01 across all 88 notes of a piano keyboard at each of the five
    /// oversampling settings, for a note stolen by another with room for one note: at most 0.2488,
    /// by `the_wide_sweep_behind_the_tolerance_table`. A released note is held to
    /// [`click_bound`] instead, because its ending is the envelope's own fall.
    pub const EXCESS_AT_A_NOTE_END: f64 = 1.0;

    /// How large a note's first sample may be, as a fraction of its peak.
    ///
    /// At the raw setting it is exactly zero across all 88 notes, which shows directly that a note
    /// starts at phase zero. At the oversampled settings the decimation filter reads a window
    /// either side of each output sample, so the first sample carries a little of the note's
    /// beginning. This is not a step: it is the first sample of a smooth rise, and the assertion
    /// that there is no step at the start is [`EXCESS_AT_A_NOTE_END`] applied to the start.
    ///
    /// Measured on 2026-12-01 over all 88 notes at the five settings: at most 0.000078 of the peak.
    /// The bound is 0.0002, two and a half times the measurement, which leaves room for a change
    /// to the decimation filter's coefficients and no more.
    pub const FIRST_SAMPLE_OF_A_NOTE: f64 = 0.0002;

    /// How much memory a long run may add, in bytes. Zero by design: the audio thread allocates
    /// nothing, and the note keeper holds only fixed-size arrays.
    ///
    /// Measured on 2026-12-01 by comparing every buffer's capacity before and after five thousand
    /// messages and two and a half thousand blocks: 0.
    pub const GROWTH_OVER_A_LONG_RUN: usize = 0;

    /// The largest sudden step a sounding note's level may take, as a fraction of the signal's own
    /// level: the click bound.
    ///
    /// Read from the engine, `phaisor_engine::op::CLICK_BOUND`, rather than copied here: the bound
    /// belongs to the envelope, which is the engine's, and a copy here would drift. It is the DX7's
    /// own steepest envelope step, 0.01562, and its account is beside the constant in
    /// `crates/engine/src/op/envelope.rs`. It is a bound on what is heard, taken from the
    /// instrument this one plays the sounds of, not a figure fitted to the measurements below, so
    /// the margin over them is not narrowed to fit.
    ///
    /// Here it binds the crossfade every patch change is spread over, the step a released note
    /// makes as it ends, and the step note cutoff makes. Measured on 2026-12-01: the guard ramp
    /// moves a full-level signal by 1/144 of full scale per sample, 0.0069, at 48 kHz; a released
    /// note steps at most 0.0120 of its peak beyond its own motion, over all 88 notes at the five
    /// settings; and note cutoff steps at most 0.000297 of the note's level, over every curve,
    /// threshold and ramp `note_cutoff_adds_no_step_at_any_threshold_or_curve` tries.
    pub fn click_bound() -> f64 {
        phaisor_engine::op::CLICK_BOUND
    }

    /// The level, as a fraction of the note's own full level, at or below which a note may stop
    /// dead: the ending bound.
    ///
    /// Set by ear on 2026-08-13: a stop at 0.01 of full was inaudible, and at 0.03 was the first
    /// audible click. The bound sits one step of margin below the inaudible reading. A step into
    /// silence is harder to mask than a step within a continuing tone, which is why this bound is
    /// smaller than the click bound.
    ///
    /// Measured on 2026-12-01 at the four test notes and two release rates: the last sample
    /// rendered is at most 1.5e-6 of the note's peak. The bound is two thousand times that, and
    /// is not narrowed to it, because it is a bound on what is heard: the player stops a note only
    /// once the engine says its envelope has reached exactly zero, so the measurement shows that
    /// arrangement working, and the bound is where a stop would first be heard if it were broken.
    pub const ENDING_BOUND: f64 = 0.003;

    /// The largest step between consecutive samples at a change of oversampling setting while a
    /// chord sounds on the render threads, as a multiple of the largest step in the blocks either
    /// side of the change.
    ///
    /// The measure `CMP.ENGINE.RENDER` holds one voice to in
    /// `changing_quality_mid_note_does_not_click`. At 1 the step at the change is no larger than
    /// the largest step the chord takes anyway, which is what no click means here. The engine's
    /// bound is 3, because it must hold on material it does not choose; this test plays fixed
    /// material, chosen so that the measure can see a click, so the tighter bound holds.
    ///
    /// Measured on 2026-12-01: 0.434 at every change from one setting to the next. With faults put
    /// into the render threads at the change, the same test measured 28.9 for a block of silence,
    /// 3.28 for the level dropping by a tenth, 1.63 for the voices moved eight samples later, the
    /// decimation filter's delay, and 1.67 for the filter's coefficients left as they were; each
    /// fails.
    pub const STEP_AT_A_CHANGE_OF_OVERSAMPLING: f64 = 1.0;

    /// The largest pan position, as `(R - L) / (R + L)` of the two channels' RMS levels, of a note
    /// at either end of the keyboard at the opening keyboard spread.
    ///
    /// The design's figure: no more than a third of the way to a side, with 1e-9 for rounding.
    /// Measured on 2026-12-01: -0.3333 at the lowest key of a piano and +0.3333 at the highest.
    pub const FURTHEST_FROM_CENTRE: f64 = 1.0 / 3.0 + 1e-9;

    /// The largest share of the opposite channel in the total level of a note at either end of the
    /// keyboard at full spread.
    ///
    /// The top of the dial pans the ends hard to each side, and by the pan law the opposite
    /// channel is then exactly zero; 1e-9 is for rounding. Measured on 2026-12-01: the opposite
    /// channel's RMS level reads 0.000000 at both ends, against 0.113 on the near side.
    pub const FAR_SIDE_AT_FULL_WIDTH: f64 = 1e-9;

    /// The largest step between consecutive samples while the spread is switched between off and
    /// its opening value every block, relative to the largest step of the same notes with spread
    /// off.
    ///
    /// Each channel is the signal times at most 4/3, ramped, so its steps are at most 4/3 of the
    /// signal's own; the bound is that with 5% for the ramp. Measured on 2026-12-01: 1.327.
    pub const SWEEP_STEP_AGAINST_THE_SOUND: f64 = 1.4;

    /// As [`SWEEP_STEP_AGAINST_THE_SOUND`], switched to full spread, where one channel reaches
    /// twice a note's level, so its steps are at most twice the signal's own; the bound is that
    /// with 5% for the ramp. Measured on 2026-12-01: 1.989.
    pub const FULL_SWEEP_STEP_AGAINST_THE_SOUND: f64 = 2.1;

    /// The largest difference between the mono sum of the two channels, halved, and the output with
    /// spread off, as a fraction of its peak.
    ///
    /// Rounding only. Measured on 2026-12-01: at most 5.9e-17. The bound is 1e-15, about four
    /// rounding steps of a full-scale sample, so that a change in the order of the arithmetic does
    /// not fail it while any difference in level does.
    pub const MONO_SUM_DIFFERS_BY: f64 = 1e-15;

    /// The largest interaural cross-correlation of the two reverb tails through the whole path at
    /// full width, for a four-note chord on a near-sine tone.
    ///
    /// Measured on 2026-12-01: 0.132 at full width, 0.260 at the opening width and 1.000 at zero
    /// width. The bound lies between the first two, so it tells full width from the opening width;
    /// that gap is its margin. A held chord correlates more than the click the engine's reverb
    /// tests measure with.
    pub const ROOM_SIDES_CORRELATE_AT_MOST: f64 = 0.2;

    /// The largest extra cost of a stereo effect, as a fraction of the block's duration, over the
    /// same block without it, with sixteen notes sounding: the chorus, and keyboard spread at its
    /// widest with the reverb on.
    ///
    /// A regression guard, not a guarantee about any host: the tests that hold an effect to it
    /// are timed on whatever machine runs them, where other work moves the figure by several
    /// times, so the bound is wide on purpose. Measured on 2026-12-01 over three runs, the fastest
    /// block of thirty at each oversampling setting: the chorus at most 0.11% to 0.45% of a block's
    /// duration, spread at its widest and the room at most 0.36% to 0.61%.
    pub const AN_EFFECT_COSTS_AT_MOST_OF_A_BLOCK: f64 = 0.02;
}

/// The sample rate these tests run at, as a whole number of samples a second.
const SAMPLES_A_SECOND: usize = 48_000;

/// The same sample rate, for arithmetic in seconds. An audio device offers it.
const RATE: f64 = count_to_f64(SAMPLES_A_SECOND);

/// A block size an audio device offers.
const BLOCK: usize = 512;

/// The polyphony a new instrument opens at, which is what these tests mean by a full chord. The
/// voices reserved, `ROOM_FOR_NOTES`, are deliberately a different figure.
const MOST_NOTES: usize = Polyphony::OPENS_AT.get();

/// How long one block lasts, in seconds: the time the instrument has to fill it.
const A_BLOCK_LASTS: f64 = count_to_f64(BLOCK) / RATE;

/// A peak below this shows that the output peak limiter never acted: whenever it acts, it brings
/// the peak it acts on to its ceiling, to within the rounding of its running average.
const UNTOUCHED_BY_THE_LIMITER: f64 = limiter::CEILING - 1e-9;

/// A span in seconds as a whole count of samples at [`RATE`], truncated towards zero.
fn samples_in(seconds: f64) -> usize {
    whole(seconds * RATE)
}

/// How many whole blocks fit in a span in seconds.
fn blocks_in(seconds: f64) -> usize {
    samples_in(seconds) / BLOCK
}

/// A count of samples at [`RATE`] as seconds.
fn seconds_of(samples: usize) -> f64 {
    count_to_f64(samples) / RATE
}

/// A pitch wheel position computed as `f64`, truncated towards zero to the wheel's own whole
/// steps, from 0 to 16,383.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers compute positions within 0 to 16,383, and truncation is the rounding wanted"
)]
fn bend_position(position: f64) -> u16 {
    position as u16
}

/// The player's settings at an oversampling setting, at the rate and block size these tests use.
fn settings(quality: Quality) -> Settings {
    Settings {
        quality,
        rate: SampleRate::new(RATE).expect("a real rate"),
        largest_block: BLOCK,
    }
}

/// A player built at an oversampling setting, for one patch.
fn built_at(quality: Quality, sound: &Sound) -> Player {
    Player::new(settings(quality), sound)
}

/// A player for one patch, at the raw oversampling setting.
///
/// Raw deliberately, as `shaped_at_raw` in the tests of changes explains: a decimation filter
/// across the block would smooth whatever is being measured. A patch handed to it afterwards
/// through [`Player::change_sound`] carries its own oversampling setting, so the tests that change
/// the patch give it `Quality::Raw` as well, or the change would move the notes to another setting.
fn player_for(sound: &Sound) -> Player {
    built_at(Quality::Raw, sound)
}

/// A player for the ordinary one-operator patch at an oversampling setting, at the opening volume.
fn player_at(quality: Quality) -> Player {
    player_at_volume(quality, Volume::default())
}

/// The same, at a stated volume, for the tests about the signal path's own headroom rather than
/// about the master volume.
fn player_at_volume(quality: Quality, volume: Volume) -> Player {
    built_at(
        quality,
        &Sound {
            volume,
            ..Sound::one_operator(ordinary_tone())
        },
    )
}

/// The waveform most of these tests play: an ordinary one, neither a sine nor especially bright.
fn ordinary_tone() -> Controls {
    controls(0.35, [0.8, 0.4, 0.6])
}

/// A waveform as near a sine as this engine offers, so that a test can measure frequency by
/// counting zero crossings.
fn plain_tone() -> Controls {
    let [interior, first, second, third] = MOST_LIKE_A_SINE;
    controls(interior, [first, second, third])
}

/// A bright waveform whose first shape control is `first`: at 0.9 it has almost none of its energy
/// at the fundamental and plenty high up, and moving `first` changes it as far as one control can.
fn shaped(first: f64) -> Controls {
    controls(0.05, [first, 0.1, 0.6])
}

/// An envelope that reaches full level at once, holds, and on note-off falls to a stated level
/// at a stated rate.
///
/// Built here rather than taken from a saved patch, so that the cases that use it differ in
/// exactly one thing: where the release ends.
fn falling_to(level: f64, speed: u8) -> Envelope {
    let full = Unit::new(1.0).expect("full strength is a fraction");
    let fastest = Rate::new(99).expect("99 is a setting");
    Envelope {
        levels: [
            full,
            full,
            full,
            Unit::new(level).expect("a level is a fraction"),
        ],
        rates: [
            fastest,
            fastest,
            fastest,
            Rate::new(speed).expect("a speed under 100 is a setting"),
        ],
        scaling: RateScaling::NONE,
    }
}

/// The largest absolute difference between two runs of samples, sample by sample.
fn largest_difference(one: &[f64], other: &[f64]) -> f64 {
    one.iter()
        .zip(other)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f64, f64::max)
}

/// Runs of samples of the same length added sample by sample: what notes played alone make
/// together.
fn sum_of(runs: &[Vec<f64>]) -> Vec<f64> {
    let mut sum = vec![0.0; runs.first().map_or(0, Vec::len)];
    for run in runs {
        for (into, value) in sum.iter_mut().zip(run) {
            *into += value;
        }
    }
    sum
}

/// How many samples the fade lasts, at the sample rate these tests use.
fn fade_samples() -> usize {
    whole((FADE_MILLISECONDS / 1000.0 * RATE).round())
}

/// Renders a run of blocks into one buffer, so a test can examine the whole of it, running
/// `before_each` with the player and the block's stream position before each block.
fn play(
    player: &mut Player,
    blocks: usize,
    mut before_each: impl FnMut(&mut Player, u64),
) -> Vec<f64> {
    let mut all = Vec::with_capacity(blocks * BLOCK);
    let mut block = vec![0.0; BLOCK];
    for index in 0..blocks {
        let at = (index * BLOCK) as u64;
        before_each(player, at);
        player.fill_without_reading_messages(&mut block, at);
        all.extend_from_slice(&block);
    }
    all
}

/// As [`play`], with the output peak limiter's delay taken off, so that sample `n` is what the
/// instrument made at stream position `n`.
///
/// For the tests that relate a sample to the moment a message was applied. One more block is
/// rendered, with no message, to supply the samples the delay holds back; nothing applied in it
/// could reach them, because they left the delay line before it began.
fn play_in_time(
    player: &mut Player,
    blocks: usize,
    before_each: impl FnMut(&mut Player, u64),
) -> Vec<f64> {
    let delay = player.limiter.delay_in_samples();
    let mut all = play(player, blocks, before_each);
    let mut block = vec![0.0; BLOCK];
    player.fill_without_reading_messages(&mut block, (blocks * BLOCK) as u64);
    all.extend_from_slice(&block[..delay]);
    all.drain(..delay);
    all
}

/// Fills blocks through the message ring, from the stream's start, until the stream reaches
/// `wait` samples, and gives back where it reached: the block boundary at or after `wait`.
fn run_until(player: &mut Player, events: &Events, wait: u64) -> u64 {
    let mut out = vec![0.0; BLOCK];
    let mut at = 0u64;
    while at < wait {
        player.fill(&mut out, at, events);
        at += BLOCK as u64;
    }
    at
}

/// The time the fastest of thirty blocks took the player to fill, in seconds, after five blocks
/// to warm it.
///
/// The fastest single block, not the mean of a batch. A single scheduling event anywhere in a
/// batch inflates its mean; the fastest block is the one least affected by whatever else the
/// machine was doing, which is how the performance benchmark in `crates/tooling` measures too.
fn fastest_block(player: &mut Player) -> f64 {
    let mut block = vec![0.0; BLOCK];
    for index in 0..5 {
        player.fill_without_reading_messages(&mut block, (index * BLOCK) as u64);
    }
    (5..35)
        .map(|index| {
            let began = Instant::now();
            player.fill_without_reading_messages(&mut block, (index * BLOCK) as u64);
            began.elapsed().as_secs_f64()
        })
        .fold(f64::INFINITY, f64::min)
}

/// The frequency of a stretch of a near-sine, in Hz.
///
/// Counted from upward zero crossings, each interpolated so that the answer does not depend on
/// where a sample lands. A sine crosses zero upwards once a cycle, so the number of upward
/// crossings less one, over the time between the first and the last, is the frequency. Good to a
/// small fraction of a cent over a few thousand samples, far finer than anything this is asked to
/// distinguish.
fn cycles_per_second(samples: &[f64]) -> f64 {
    let mut crossings = Vec::new();
    for (index, pair) in samples.windows(2).enumerate() {
        if pair[0] <= 0.0 && pair[1] > 0.0 {
            let across = pair[1] - pair[0];
            let part = if across == 0.0 {
                0.0
            } else {
                -pair[0] / across
            };
            crossings.push(count_to_f64(index) + part);
        }
    }
    assert!(
        crossings.len() >= 3,
        "a stretch too short to measure a pitch in: {} crossings",
        crossings.len()
    );
    let first = crossings[0];
    let last = crossings[crossings.len() - 1];
    count_to_f64(crossings.len() - 1) * RATE / (last - first)
}

/// Plays a note through a fresh player and returns `blocks` blocks of it, after `settle` blocks.
fn tone_of(sound: &Sound, note: u8, settle: usize, blocks: usize) -> Vec<f64> {
    let mut player = player_for(sound);
    player.apply(note_on(note, 100), 0);
    play(&mut player, settle + blocks, |_, _| {}).split_off(settle * BLOCK)
}

/// How much more a sample at a block boundary departs from the signal's own course than a sample
/// elsewhere does, over `span` of `all`: the worst departure at a boundary against the median one
/// away from any boundary.
///
/// A sample's departure is how far it sits from where the four before it were heading. A cubic
/// through four points predicts the fifth exactly for any cubic, closely for a smooth signal and
/// badly at a discontinuity, and needs to know nothing about the patch. A block is an arrangement
/// for the audio device, not a property of the signal, so its boundaries must not be special.
///
/// Not-a-number where any departure is, as [`largest_step`] is where any step is, so that a signal
/// gone to not-a-number anywhere in `span` fails a bound on this. Without that, `f64::max` would
/// drop a not-a-number departure at a boundary, and the median would pass over one elsewhere.
fn irregularity_at_block_boundaries(all: &[f64], span: std::ops::Range<usize>) -> f64 {
    let out_of_line = |index: usize| {
        let expected =
            4.0 * all[index - 1] - 6.0 * all[index - 2] + 4.0 * all[index - 3] - all[index - 4];
        (all[index] - expected).abs()
    };
    let mut worst = 0.0_f64;
    let mut elsewhere = Vec::new();
    for index in span {
        let departure = out_of_line(index);
        if departure.is_nan() {
            return f64::NAN;
        }
        if index % BLOCK == 0 {
            worst = worst.max(departure);
        } else {
            elsewhere.push(departure);
        }
    }
    elsewhere.sort_by(f64::total_cmp);
    worst / elsewhere[elsewhere.len() / 2].max(f64::MIN_POSITIVE)
}
