//! The DX7's envelope arithmetic: its scale, its rate steps, and how long it holds a stage between
//! two equal levels.

use super::Rate;

/// The top of the envelope scale, in doublings.
///
/// The DX7 holds its envelope as a number in which 2^24 is one doubling of amplitude. Everything
/// here works in that number divided by 2^24, called doublings, so a linear function of
/// doublings is linear in decibels.
///
/// This is the value at full level. Sixty doublings above silence would be a range of 360 dB;
/// fifteen is what the DX7 has.
pub(super) const FULL: f64 = 15.0;

/// The bottom of the DX7's envelope, in doublings above absolute silence.
///
/// Its envelope does not reach zero. It bottoms out here, 89.933 dB below full, where its level
/// setting 0 sits: measured, the envelope value stops at 1,048,576, which is this figure times
/// 2^24.
///
/// At or below this, this engine returns exactly zero. The DX7 leaves a residue of about three
/// parts in a hundred thousand where this engine gives silence, deliberately: a note that never
/// quite ends leaves an operator running for the life of the program, which
/// `a_released_note_reaches_silence_and_stays_there` refuses. Three parts in a hundred thousand is
/// about a five-hundredth of the click bound, so the join is inaudible.
pub(super) const FLOOR: f64 = 0.0625;

/// The target of a rise, in doublings: above full level, which is why a rise arrives at all.
///
/// The DX7 moves a rising envelope by an amount proportional to the distance remaining, measured
/// towards this point rather than towards the target level. Measured.
pub(super) const RISE_TARGET: f64 = 17.0;

/// Where a rise starts, in doublings, however low the envelope was before it.
///
/// The DX7 jumps up to here before rising, so an attack always begins about 50 dB below full
/// rather than from silence. This is part of why a rise is not a decay in reverse. Measured: the
/// value is 1,716 × 2^16, divided by 2^24.
pub(super) const RISE_START: f64 = 1716.0 * 65536.0 / 16_777_216.0;

/// The reference renderer's envelope update rate, in hertz: once every 64 samples at 44.1 kHz.
///
/// The reference renderer's rate, not the DX7 hardware's. The hardware runs at 49,096 samples a
/// second, so its envelopes are about 11% faster than everything measured here. The renderer
/// produced every figure in `docs/reference/dx7-comparison.md` and is what this engine is
/// compared against, so it is what this engine matches.
pub(super) const BLOCKS_PER_SECOND: f64 = 44_100.0 / 64.0;

/// One doubling of amplitude, in the DX7's envelope units.
pub(super) const UNITS_PER_DOUBLING: f64 = 16_777_216.0;

/// How far the DX7 moves a decaying envelope in one block at each rate setting, in its envelope
/// units.
///
/// Measured one setting at a time, on 2026-08-14. Each figure is the difference between two
/// consecutive blocks of a decay, which the DX7 holds constant for the whole decay; that constancy
/// is what makes its decays exactly linear in decibels. Re-running the measurement reproduces
/// these hundred numbers exactly.
///
/// The ladder is close to geometric, doubling in speed about every six settings, over a range of
/// about 57,000 to one from slowest to fastest.
///
/// Test-only, kept as evidence. The engine works in the DX7's own rate steps ([`step_of`]), of
/// which there are 64 with a hundred settings spread across them, because rate scaling moves a
/// rate between this table's entries rather than onto one.
/// `the_speed_steps_reproduce_the_measured_ladder` asserts that the step arithmetic reproduces all
/// hundred measured figures exactly; that test is why the table is kept.
#[cfg(test)]
const FALL_UNITS_PER_BLOCK: [u32; 100] = [
    1024, 1024, 1280, 1280, 1536, 1792, 1792, 2048, 2560, 2560, //
    3072, 3584, 3584, 4096, 4096, 5120, 6144, 6144, 7168, 8192, //
    8192, 10240, 12288, 12288, 14336, 16384, 16384, 20480, 20480, 24576, //
    28672, 28672, 32768, 40960, 40960, 49152, 57344, 57344, 65536, 65536, //
    81920, 98304, 98304, 114_688, 131_072, 131_072, 163_840, 196_608, 196_608, 229_376, //
    262_144, 262_144, 327_680, 327_680, 393_216, 458_752, 458_752, 524_288, 655_360,
    655_360, //
    786_432, 917_504, 917_504, 1_048_576, 1_310_720, 1_310_720, 1_572_864, 1_572_864, 1_835_008,
    2_097_152, //
    2_097_152, 2_621_440, 3_145_728, 3_145_728, 3_670_016, 4_194_304, 4_194_304, 5_242_880,
    5_242_880, 6_291_456, //
    7_340_032, 7_340_032, 8_388_608, 10_485_760, 10_485_760, 12_582_912, 14_680_064, 14_680_064,
    16_777_216, 20_971_520, //
    20_971_520, 25_165_824, 25_165_824, 29_360_128, 33_554_432, 33_554_432, 41_943_040, 50_331_648,
    50_331_648, 58_720_256,
];

/// The DX7's measured decay per block at a rate.
///
/// Exposed to this component's tests so that what the engine is checked against and what the
/// tests compare against cannot be two different tables.
#[cfg(test)]
pub(in crate::op) fn fall_units_per_block(rate: Rate) -> u32 {
    FALL_UNITS_PER_BLOCK[usize::from(rate.setting)]
}

/// The same figure as the engine computes it, from the rate step a rate's setting sits at.
///
/// Exposed so that `the_speed_steps_reproduce_the_measured_ladder` can compare the engine's rule
/// with the measured ladder, which is what justifies using the rule.
#[cfg(test)]
pub(in crate::op) fn units_at_setting(rate: Rate) -> u32 {
    units_per_block(step_of(rate.setting))
}

/// How long the DX7 holds a stage whose two levels are equal, in samples at 44.1 kHz, for rate
/// settings 0 to 76.
///
/// A stage that does not move still takes time on the DX7. Levels 99, 99 with rate 2 at 36 hold
/// full level for 0.71 seconds before stage 3 starts. Skipping such a stage makes the patch decay
/// early and sit quieter than on the DX7.
///
/// Read from msfa's `env.cc` in the reference renderer (`statics`, under `ACCURATE_ENVELOPE`, which
/// its `env.h` defines), whose comment says it was measured from two hardware modules of the DX7
/// family. Above setting 76 the hold is twenty samples for each setting below 99. Checked against
/// the reference's own traces by `the_reference_envelope_is_matched_within_tolerance`. msfa is
/// under the Apache License 2.0; its copyright notices are in `THIRD-PARTY-NOTICES`.
const HOLD_SAMPLES: [u32; 77] = [
    1_764_000, 1_764_000, 1_411_200, 1_411_200, 1_190_700, 1_014_300, 992_250, 882_000, 705_600,
    705_600, 584_325, 507_150, 502_740, 441_000, 418_950, 352_800, 308_700, 286_650, 253_575,
    220_500, 220_500, 176_400, 145_530, 145_530, 125_685, 110_250, 110_250, 88200, 88200, 74970,
    61740, 61740, 55125, 48510, 44100, 37485, 31311, 30870, 27562, 27562, 22050, 18522, 17640,
    15435, 14112, 13230, 11025, 9261, 9261, 7717, 6615, 6615, 5512, 5512, 4410, 3969, 3969, 3439,
    2866, 2690, 2249, 1984, 1896, 1808, 1411, 1367, 1234, 1146, 926, 837, 837, 705, 573, 573, 529,
    441, 441,
];

/// How long a stage between two equal levels is held, in seconds.
///
/// `first_from_silence` marks the first stage of a note whose level 1 is zero, which the DX7 holds
/// for a twentieth as long at settings below 77: the "attack is scaled faster", in its source's
/// words. It adds the rate scaling contribution as though it were settings rather than rate steps,
/// because the DX7 does; its source marks this as unchecked, and it is reproduced rather than
/// corrected because the reference is what is matched. The DX7 counts down 64 samples at a time,
/// so the hold is a whole number of blocks.
pub(super) fn hold_seconds(rate: Rate, first_from_silence: bool) -> f64 {
    let setting = u32::from(rate.setting) + u32::from(rate.added);
    let samples = match HOLD_SAMPLES.get(setting as usize) {
        Some(&samples) if first_from_silence => samples / 20,
        Some(&samples) => samples,
        None => 20 * 99u32.saturating_sub(setting),
    };
    f64::from(samples.div_ceil(64)) / BLOCKS_PER_SECOND
}

/// The DX7's block size, as a power of two: it updates an envelope once every 64 samples.
const LOG_BLOCK: u32 = 6;

/// The fastest rate step. Asking for more gives no more.
pub(super) const FASTEST_STEP: u8 = 63;

/// The rate step a setting sits at, before rate scaling.
///
/// Sixty-four steps, a hundred settings. The DX7 holds envelope rate as a step from 0 to 63 and
/// converts a patch's setting into one by the fraction 41/64, close to but not exactly three
/// steps for every five settings. Read from `Env::advance` in the reference's `env.cc`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "at most 255 × 41 / 64, which is 163"
)]
pub(super) const fn step_of(setting: u8) -> u8 {
    ((setting as u32 * 41) >> 6) as u8
}

/// How far a decaying envelope moves in one block at a given rate step, in the DX7's envelope
/// units.
///
/// The DX7's own arithmetic, not a fit to it. Every fourth step doubles the speed exactly, and
/// within each group of four the speeds are in the ratio 4 : 5 : 6 : 7. Read from `Env::advance`
/// in `env.cc`, and checked against all hundred measured figures in the test-only
/// `FALL_UNITS_PER_BLOCK` by `the_speed_steps_reproduce_the_measured_ladder`.
pub(super) const fn units_per_block(step: u8) -> u32 {
    let step = step as u32;
    (4 + (step & 3)) << (2 + LOG_BLOCK + (step >> 2))
}
