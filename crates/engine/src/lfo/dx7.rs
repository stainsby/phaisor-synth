//! The DX7's figures for the LFO, read from `lfo.cc` and `dx7note.cc` in msfa, the DX7 engine
//! inside Dexed that this project measures against, and expressed in seconds and hertz, so that the
//! sample rate cancels. msfa is under the Apache License 2.0; its copyright notices are in
//! `THIRD-PARTY-NOTICES`.

/// The LFO frequency at each of the hundred Rate settings, in the DX7's own units.
///
/// The DX7's table, not a formula, read from `lfoSource` in `lfo.cc`. The bottom two thirds are
/// almost linear and the top third rises sharply, which is why no formula stands in for it.
pub(super) const RATE_TABLE: [f64; 100] = [
    0.062_541, 0.125_031, 0.312_393, 0.437_120, 0.624_610, //
    0.750_694, 0.936_330, 1.125_302, 1.249_609, 1.436_782, //
    1.560_915, 1.752_081, 1.875_117, 2.062_494, 2.247_191, //
    2.374_451, 2.560_492, 2.686_728, 2.873_976, 2.998_950, //
    3.188_013, 3.369_840, 3.500_175, 3.682_224, 3.812_065, //
    4.000_800, 4.186_202, 4.310_716, 4.501_260, 4.623_209, //
    4.814_636, 4.930_480, 5.121_901, 5.315_191, 5.434_783, //
    5.617_346, 5.750_431, 5.946_717, 6.062_811, 6.248_438, //
    6.431_695, 6.564_264, 6.749_460, 6.868_132, 7.052_186, //
    7.250_580, 7.375_719, 7.556_294, 7.687_577, 7.877_738, //
    7.993_605, 8.181_967, 8.372_405, 8.504_848, 8.685_079, //
    8.810_573, 8.986_341, 9.122_423, 9.300_595, 9.500_285, //
    9.607_994, 9.798_158, 9.950_249, 10.117_361, 11.251_125, //
    11.384_335, 12.562_814, 13.676_149, 13.904_338, 15.092_062, //
    16.366_612, 16.638_935, 17.869_907, 19.193_858, 19.425_019, //
    20.833_333, 21.034_918, 22.502_250, 24.003_841, 24.260_068, //
    25.746_653, 27.173_913, 27.578_599, 29.052_876, 30.693_677, //
    31.191_516, 32.658_393, 34.317_090, 34.674_064, 36.416_606, //
    38.197_097, 38.550_501, 40.387_722, 40.749_796, 42.625_746, //
    44.326_241, 44.883_303, 46.772_685, 48.590_865, 49.261_084,
];

/// One unit of the Rate table, in hertz.
///
/// Derived from the DX7's two constants and its block size, so that the sample rate cancels. It
/// advances its LFO phase once per block by `speed × 4,437,500,000 × block ÷ rate`, in a phase
/// accumulator where 2^32 is one cycle, and does so `rate ÷ block` times a second, so one second
/// advances it by `speed × 4,437,500,000 ÷ 2^32` cycles at any sample rate. The top setting is
/// therefore about 50.9 Hz and the bottom about 0.06 Hz.
pub(super) const CYCLES_PER_SECOND_PER_UNIT: f64 = 4_437_500_000.0 / 4_294_967_296.0;

/// How far the delay counter advances in one second, per unit of its increment.
///
/// The same cancellation as above. The DX7 advances the counter by `unit × step` once per block,
/// where `unit` is `block × 25,190,424 ÷ rate`, so one second is worth `25,190,424 × step` at any
/// sample rate.
pub(super) const DELAY_UNITS_PER_SECOND: f64 = 25_190_424.0;

/// The counter value at which the delay changes from its first rate to its second. The DX7's
/// counter is 32 bits wide and changes rate when the top bit is set.
pub(super) const DELAY_HALF: f64 = 2_147_483_648.0;

/// The LFO phase at a restart with Key sync on, as a fraction of a cycle.
///
/// The DX7's `keydown` sets the phase to one less than half its range, just under half a cycle.
/// Written out rather than rounded to a half, because the two differ and this is the DX7's value.
pub(super) const RESTARTS_AT: f64 = 2_147_483_647.0 / 4_294_967_296.0;

/// The LFO phase at the start of its clock with Key sync off: the beginning of a cycle.
pub(super) const OTHERWISE_STARTS_AT: f64 = 0.0;

/// How far the DX7's LFO runs ahead of real time, in seconds.
///
/// It advances before it reports, once per block, so the value it uses for the first 64 samples
/// is the value one block in, not the value at the start. This engine is continuous and has no
/// blocks, so the same lead is added to the moment instead. It is about 1.5 ms and inaudible; it
/// is here so that a measurement against the reference is not offset by a fixed amount.
pub(super) const LEAD: f64 = 64.0 / 44_100.0;

/// The pitch modulation sensitivity table, one entry per setting from 0 to 7.
///
/// Read from `pitchmodsenstab` in `dx7note.cc`. Not linear: the top two settings cover more than
/// half the range.
pub(super) const PITCH_SENSITIVITY: [f64; 8] = [0.0, 10.0, 20.0, 33.0, 55.0, 92.0, 153.0, 255.0];

/// The amplitude modulation sensitivity table, one entry per setting from 0 to 3.
///
/// Read from `ampmodsenstab` in `dx7note.cc`, in the DX7's units, where 16,777,216 is full scale.
pub(super) const AMP_MOD_SENSITIVITY: [f64; 4] = [0.0, 4_342_338.0, 7_171_437.0, 16_777_216.0];

/// The divisor that converts the pitch modulation product to octaves.
///
/// Derived from the DX7's arithmetic, not measured. It multiplies the scaled depth by the
/// sensitivity, the delay fraction and the LFO value, shifts the result down 39 bits, and its
/// pitch unit is 2^24 to the octave. Those cancel to a division by 65,536, which puts the greatest
/// pitch modulation at 255 × 255 ÷ 65,536 octaves, just under one octave either way. That is an
/// extreme vibrato, and it is what the DX7's top settings give.
pub(super) const OCTAVES_DIVISOR: f64 = 65_536.0;

/// The amplitude modulation curve, `e^(reach ÷ 262,144 × 0.07 + 12.2)`: its divisor, 2^18.
///
/// From `Dx7Note::compute` in `dx7note.cc`, where `reach` is the modulation times the operator's
/// sensitivity, on the scale where 16,777,216 is full. The three constants are fitted, not
/// derived, and the source says the curve needs tuning; they are reproduced unchanged, because the
/// reference's amplitude modulation is what this instrument is measured against.
pub(super) const AMP_MOD_CURVE_DIVISOR: f64 = 262_144.0;

/// The amplitude modulation curve's slope; see [`AMP_MOD_CURVE_DIVISOR`].
pub(super) const AMP_MOD_CURVE_SLOPE: f64 = 0.07;

/// The amplitude modulation curve's offset; see [`AMP_MOD_CURVE_DIVISOR`].
pub(super) const AMP_MOD_CURVE_OFFSET: f64 = 12.2;

/// 2^4: the reference shifts the curve's value up four bits before it multiplies the operator's
/// level by it.
pub(super) const AMP_MOD_CURVE_SHIFT_UP: f64 = 16.0;

/// 2^28: the reference shifts that product down twenty-eight bits, which leaves the attenuation as
/// a fraction of the level.
pub(super) const AMP_MOD_LEVEL_SHIFT_DOWN: f64 = 268_435_456.0;

/// The sample-and-hold sequence, from its value at the start of a note.
///
/// The DX7's sequence. Each step is `179 × previous + 17` modulo 256, and from 0 it returns to 0
/// after exactly 128 steps, so this table is the whole sequence and the value after any number of
/// cycles is `RANDOM_WALK[cycles modulo 128]`. That makes sample-and-hold computable at any moment
/// without stepping.
///
/// Generated from the rule, not typed: `the_random_walk_table_is_the_rule_written_out` regenerates
/// it and fails on any difference. No other test would notice a wrong entry, because a wrong
/// random sequence still sounds random.
pub(super) const RANDOM_WALK: [u8; 128] = [
    0, 17, 244, 173, 8, 169, 60, 5, 144, 193, 4, 221, 152, 89, 76, 53, //
    32, 113, 20, 13, 40, 9, 92, 101, 176, 33, 36, 61, 184, 185, 108, 149, //
    64, 209, 52, 109, 72, 105, 124, 197, 208, 129, 68, 157, 216, 25, 140, 245, //
    96, 49, 84, 205, 104, 201, 156, 37, 240, 225, 100, 253, 248, 121, 172, 85, //
    128, 145, 116, 45, 136, 41, 188, 133, 16, 65, 132, 93, 24, 217, 204, 181, //
    160, 241, 148, 141, 168, 137, 220, 229, 48, 161, 164, 189, 56, 57, 236, 21, //
    192, 81, 180, 237, 200, 233, 252, 69, 80, 1, 196, 29, 88, 153, 12, 117, //
    224, 177, 212, 77, 232, 73, 28, 165, 112, 97, 228, 125, 120, 249, 44, 213, //
];

/// The top of the DX7's level scale, in doublings.
///
/// Its ceiling of 127, in units of a thirty-second of a doubling. An operator at output level 99
/// with its envelope at full sits exactly here, which is also why the DX7's renders peak well
/// above 1 where this instrument's are bounded.
///
/// It is here because the amplitude modulation depth depends on an operator's level on the DX7's
/// scale rather than on this engine's; see [`PreparedLfo::amp_attenuation`] and
/// [`crate::op::PreparedEnvelope::modulated_level_at`], where the two scales meet.
///
/// [`PreparedLfo::amp_attenuation`]: super::PreparedLfo::amp_attenuation
pub(crate) const REFERENCE_CEILING: f64 = 127.0 * 32.0 / 256.0;

/// How far this engine's level scale sits below the DX7's, in doublings.
///
/// The caller adds the operator's output level, velocity scaling and keyboard level scaling, in
/// doublings, to this once per block, and passes the total to
/// [`crate::op::PreparedEnvelope::modulated_level_at`].
pub(crate) const SCALE_OFFSET: f64 = REFERENCE_CEILING - crate::op::ENVELOPE_FULL;
