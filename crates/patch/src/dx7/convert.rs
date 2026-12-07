//! Converting an unpacked voice into a patch, and the DX7's level scales it is converted through.
//!
//! The reference renderer named here and elsewhere in this crate is the DX7 engine inside Dexed,
//! its `msfa` core, at the commit `docs/reference/dx7-reference-renderer.md` pins; that document
//! says how it is built. msfa is under the Apache License 2.0; its copyright notices are in
//! `THIRD-PARTY-NOTICES`.
//!
//! implements: CAP.PATCH.IMPORT

use phaisor_engine::graph::{OPERATORS, classic};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{self, AmpModSensitivity, Lfo, LfoRate, LfoWaveform, PitchSensitivity};
use phaisor_engine::op::{
    Curve, Detune, Envelope, Frequency, FrequencyRatio, Key, LevelScaling, ModulationIndex, Rate,
    RateScaling, ScalingDepth, Tuning, Velocity, VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, Phase, Unit};

use super::{Error, Unpacked, UnpackedOperator};
use crate::{OperatorSetting, Patch, Transpose, reading};

/// Converts an unpacked voice into a patch.
///
/// The algorithm is the engine's own classic algorithm of the number the voice names, so an
/// imported patch is routed exactly as the engine routes that algorithm.
///
/// Each operator's Level, Modulation and Feedback are raised by what its Vel sens added at maximum
/// velocity, because here Vel sens only reduces level. The DX7 stores them as they
/// play at a firm velocity and adds level above that; this instrument stores them at maximum
/// velocity, so the patch plays as the DX7 plays it at every velocity. Each is then quantised to
/// the screen's display step from the DX7's own figure, so an imported Level stays within 0.05 dB
/// of the DX7's. The keyboard level scaling headroom is the DX7's, computed before velocity is
/// applied, so an operator at full output is raised by keyboard level scaling no further than on
/// the DX7.
///
/// implements: CAP.PATCH.IMPORT
/// uses: CAP.ENGINE.GRAPH.CLASSIC
///
/// # Errors
///
/// [`Error::NoSuchAlgorithm`] where the voice names an algorithm outside 1 to 32, which a voice
/// read by [`unpack`](super::unpack) never does.
pub fn into_patch(sound: &Unpacked) -> Result<Patch, Error> {
    let mut patch = as_the_dx7_writes_it(sound)?;
    for operator in &mut patch.operators {
        *operator = raised_to_full_velocity(*operator);
    }
    Ok(patch)
}

/// A voice under the DX7's own velocity rule: each operator's Level, Modulation and Feedback as
/// they play at a firm velocity, quantised to the screen's display steps.
///
/// Not what an import returns; [`into_patch`] is. Played with each operator multiplied by the
/// DX7's gain at the note's velocity ([`phaisor_engine::op::VelocitySensitivity::dx7_gain_at`]),
/// it is the patch as the DX7's velocity rule plays it. For tests only, which use it to show that
/// the import plays every voice as that rule plays it: built for this crate's tests and with the
/// `testing` feature.
///
/// implements: CAP.PATCH.IMPORT
/// uses: CAP.ENGINE.GRAPH.CLASSIC
///
/// # Errors
///
/// As [`into_patch`].
#[cfg(any(test, feature = "testing"))]
pub fn under_the_dx7s_rule(sound: &Unpacked) -> Result<Patch, Error> {
    let mut patch = as_the_dx7_writes_it(sound)?;
    for operator in &mut patch.operators {
        *operator = reading::on_the_readings(*operator);
    }
    Ok(patch)
}

/// An operator's Level, Modulation and Feedback, stored under the DX7's velocity rule, raised to
/// maximum velocity, where this instrument stores them, and quantised to the screen's display
/// steps.
///
/// One rule for every patch specified the DX7's way: an import, HOME's designs and the patch the
/// instrument opens with, each raised from its own figures so that it is quantised once.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn raised_to_full_velocity(setting: OperatorSetting) -> OperatorSetting {
    reading::on_the_readings(setting.velocity_folded_in())
}

/// The voice with every figure as the DX7 means it, before quantising, or the fault where it names
/// no algorithm.
fn as_the_dx7_writes_it(sound: &Unpacked) -> Result<Patch, Error> {
    // The mask in `unpack` turns any stored byte into one of the thirty-two, so a voice read from a
    // bank always names one. A voice whose caller set the field can name any number.
    let algorithm = classic(sound.algorithm).ok_or(Error::NoSuchAlgorithm {
        asked: sound.algorithm,
    })?;

    let mut operators = [OperatorSetting::unused(); OPERATORS];
    for (stored, from) in sound.operators.iter().enumerate() {
        // The file stores operator 6 first and operator 1 last.
        let human = OPERATORS - stored;
        let to = &mut operators[human - 1];
        // The most sine-like waveform the four waveform dials can describe, so that each dial's
        // reading typed back gives exactly this waveform (`ST.SCREEN.04` criterion 2). See
        // `reading::SINE_ON_THE_DIALS`.
        let [interior, first, second, third] = reading::SINE_ON_THE_DIALS;
        to.controls = Controls {
            interior: Unit::new(interior).expect("a fixed control point is real"),
            shape: [
                Unit::new(first).expect("a fixed control point is real"),
                Unit::new(second).expect("a fixed control point is real"),
                Unit::new(third).expect("a fixed control point is real"),
            ],
        };
        to.tuning = tuning_of(from);
        to.start = Phase::new(0.0).expect("zero is within the cycle");
        to.level = Level::nearest(loudness_of(from.output));
        to.amount = amount_of(from);
        to.feedback = ModulationIndex::NONE;
        to.velocity = VelocitySensitivity::new(from.velocity & 0x07)
            .expect("three bits cannot exceed the eight settings there are");
        to.level_scaling = level_scaling_of(from);
        to.amp_mod_sensitivity = AmpModSensitivity::new(from.amp_mod_sensitivity & 0x03)
            .expect("two bits cannot exceed the four settings there are");
        to.envelope = envelope_of(from);
    }

    // Feedback belongs to the operator the algorithm puts the feedback loop on.
    //
    // The setting is multiplied by that operator's own Modulation. The DX7 computes one
    // gain-scaled value per operator and passes the same value both to the operators it modulates
    // and to its own feedback path, where the feedback setting is a bit shift on that value. So an
    // operator's output level is part of its loop gain, and an operator below full output feeds
    // back proportionately less. Without the multiplication, patches whose feedback operator is
    // well below full output render far too bright: `CHIME-STRG` by 3.66 octaves, `BRASS 1` by
    // 3.72, measured against the reference renderer on 2026-08-16; the rule is derived from the
    // reference renderer's source.
    //
    // It is done here rather than in the engine because only an imported patch ties the loop gain
    // to the Modulation. A patch built by hand keeps the engine's meaning for feedback, the amount
    // of the operator's own output fed back into its phase, which is what the Feedback control
    // means.
    if sound.feedback > 0
        && let Some(carrying) = feedback_operator(sound.algorithm)
    {
        let carrier = &mut operators[usize::from(carrying) - 1];
        let scaled = feedback_amount(sound.feedback).get() * carrier.amount.get();
        // Quantised to the screen's step, four decimal places, by the caller, so that the
        // Feedback reading typed back gives exactly what was imported (`ST.SCREEN.04` criterion
        // 2). The rounding is at most 0.00005, far below any audible change in a feedback loop.
        carrier.feedback = ModulationIndex::new(scaled).unwrap_or(ModulationIndex::NONE);
    }

    // The DX7 counts transpose from 0 with 24 as no transpose; this instrument holds semitones
    // either way. Measured against the reference renderer at nine settings on three voices on
    // 2026-08-15.
    let transpose = Transpose::nearest(f64::from(sound.transpose) - 24.0);

    // The LFO, carried unchanged. Every setting has the same units on both instruments, the DX7's
    // hundred-step speed table and depths and its six waveforms in its own order, so nothing here
    // is converted. Key sync is carried too: on, the LFO restarts at the first note of a phrase;
    // off, it runs freely (`CMP.ENGINE.LFO`). The differences from the DX7 hardware with key sync
    // on and with a delay are reported by `what_was_lost`.
    let lfo = Lfo {
        rate: LfoRate::new(sound.lfo.rate.min(99)).expect("a setting capped at 99 is real"),
        delay: lfo::LfoDelay::new(sound.lfo.delay.min(99)).expect("a setting capped at 99 is real"),
        pitch_depth: lfo::LfoDepth::new(sound.lfo.pitch_depth.min(99))
            .expect("a setting capped at 99 is real"),
        amp_depth: lfo::LfoDepth::new(sound.lfo.amp_depth.min(99))
            .expect("a setting capped at 99 is real"),
        pitch_sensitivity: PitchSensitivity::new(sound.lfo.pitch_sensitivity & 0x07)
            .expect("three bits cannot exceed the eight settings there are"),
        waveform: LfoWaveform::try_from(sound.lfo.waveform & 0x07).unwrap_or(LfoWaveform::Triangle),
        key_sync: sound.lfo.key_sync,
    };

    // The pitch envelope, carried unchanged: four rates and four levels in the same units on both
    // instruments. A voice whose eight bytes are out of range loads with a flat pitch envelope
    // rather than being refused over a setting most patches leave flat.
    let pitch_envelope = PitchEnvelope::new(
        [
            sound.pitch_envelope[0],
            sound.pitch_envelope[1],
            sound.pitch_envelope[2],
            sound.pitch_envelope[3],
        ],
        [
            sound.pitch_envelope[4],
            sound.pitch_envelope[5],
            sound.pitch_envelope[6],
            sound.pitch_envelope[7],
        ],
    )
    .unwrap_or(PitchEnvelope::FLAT);

    Ok(Patch {
        envelopes_linked: false,
        keyboard_scaling_linked: false,
        own_pitch_envelopes: None,
        algorithm,
        operators,
        lfo,
        pitch_envelope,
        present: [true; OPERATORS],
        transpose,
        osc_key_sync: sound.osc_key_sync,
    })
}

/// An operator's keyboard level scaling, as this instrument holds it.
///
/// The DX7's own rule and numbering, with two conversions.
///
/// 1. The DX7's break point 0 is the note this instrument numbers 17, so its 0 to 99 covers 17 to
///    116. Measured, not read from the documentation: at break point 39 the scaling begins at note
///    56, which an offset of 17 predicts and an offset of 21, from the documented range, does not
///    (measured on 2026-08-15).
/// 2. The headroom: how far the operator's level can rise before it reaches full. The DX7 adds the
///    keyboard level scaling to the operator's output level and clamps the sum at 127, so an
///    operator already at full gains nothing from scaling that would raise it.
///
///    It is computed from the operator's output level by the rule [`headroom_for`] holds, here
///    before the operator is raised by its Vel sens, which is where the DX7 applies it. The rule
///    lives in one place so that a patch built or edited on screen gets the same headroom as an
///    import.
fn level_scaling_of(operator: &UnpackedOperator) -> LevelScaling {
    LevelScaling {
        break_point: Key::new(operator.break_point.min(99).saturating_add(17))
            .unwrap_or(Key::LOWEST_ON_A_PIANO),
        left: ScalingDepth::new(operator.left_depth.min(99)).unwrap_or(ScalingDepth::NONE),
        right: ScalingDepth::new(operator.right_depth.min(99)).unwrap_or(ScalingDepth::NONE),
        left_curve: Curve::try_from(operator.left_curve & 0x03).unwrap_or_default(),
        right_curve: Curve::try_from(operator.right_curve & 0x03).unwrap_or_default(),
        headroom: room_above(loudness_of(operator.output)),
    }
}

/// The highest an operator's level reaches on the DX7, in its internal units.
const CEILING: u8 = 127;

/// The DX7's mapping from an output level of 0 to 99 to the units its envelope works in.
///
/// Read from `Env::scaleoutlevel` in the reference renderer's `env.cc`. It is linear from 20 up,
/// and a short table below 20, where the steps are wider: the DX7's output level is not evenly
/// spaced at the quiet end.
pub(super) fn scaled_output(output: u8) -> u8 {
    /// The DX7's table for output levels below 20.
    const QUIET: [u8; 20] = [
        0, 5, 9, 13, 17, 20, 23, 25, 27, 29, 31, 33, 35, 37, 39, 41, 42, 43, 45, 46,
    ];
    if output >= 20 {
        28u8.saturating_add(output.min(99))
    } else {
        QUIET[usize::from(output)]
    }
}

/// An operator's frequency, as this instrument holds it: a ratio or a fixed frequency, each with
/// its detune.
fn tuning_of(operator: &UnpackedOperator) -> Tuning {
    if operator.fixed {
        // Detune on a fixed-frequency operator is carried: it reaches 6.7 cents, which beats
        // clearly against an operator without detune, and 126 of the 1,312 voices in the collection
        // of 41 DX7 banks have a fixed-frequency operator detuned upward.
        // `Detune::factor_when_fixed` holds the rule.
        Tuning::Fixed {
            at: on_the_reading(fixed_pitch_of(operator)),
            detune: detune_of(operator),
        }
    } else {
        // Quantised to the screen's three frequency rings, so that the ratio read off them and
        // typed back is exactly this one (`ST.SCREEN.04` criterion 2). The change is bounded in
        // `crates/patch/src/reading/tests.rs`, far below a hundredth of a cent.
        Tuning::Ratio {
            ratio: FrequencyRatio::new(reading::ratio_on_the_rings(ratio_of(operator)))
                .expect("a DX7 ratio is at least a half"),
            detune: detune_of(operator),
        }
    }
}

/// A fixed frequency quantised to the step its reading shows, for the same reason as the ratio.
fn on_the_reading(pitch: Frequency) -> Frequency {
    Frequency::new(reading::cycles_on_the_reading(pitch.get())).unwrap_or(pitch)
}

/// An operator's detune.
///
/// The DX7's setting runs 0 to 14 with 7 meaning none; this instrument counts from 0 either way,
/// so 7 is subtracted. A larger byte is clamped rather than allowed to wrap, as with transpose: the
/// field is four bits wide and the range is fifteen values.
///
/// What a step is worth in cents is not decided here. On the DX7 it depends on the note, and
/// [`phaisor_engine::op::Detune`] holds that rule.
fn detune_of(operator: &UnpackedOperator) -> Detune {
    Detune::new(operator.detune.min(14).cast_signed() - 7).expect("-7 to 7 is a detune setting")
}

/// A fixed-frequency operator's frequency, in hertz.
///
/// The coarse setting's lowest two bits give the power of ten, and the fine setting divides the
/// next decade into a hundred logarithmic steps, so the range is 1 Hz to 9,772 Hz. Measured
/// against the reference renderer's output at four settings: three matched to the digit, and the
/// fourth was limited by the analysis window rather than the formula (measured on 2026-08-16).
///
/// Detune is not applied here but carried beside this figure, because the two are separate
/// settings on the DX7, and folding one into the other would make this frequency disagree with
/// what a person reads off a DX7. The detune rule is `Detune::factor_when_fixed`.
pub(crate) fn fixed_pitch_of(operator: &UnpackedOperator) -> Frequency {
    let hundredths = f64::from(u16::from(operator.coarse & 0x03) * 100 + u16::from(operator.fine));
    let cycles = 10.0_f64.powf(hundredths / 100.0);
    Frequency::new(cycles).expect("ten to a power between zero and four is a real pitch")
}

/// A ratio operator's frequency ratio: frequency coarse is a whole number, except that 0 means
/// 0.5, and frequency fine multiplies it by 1 plus fine / 100.
///
/// Detune is not folded in. It moves the frequency a few cents either way by an amount that depends
/// on the note, so it cannot be part of a ratio. It is a setting of its own ([`detune_of`]), and
/// `phaisor_engine::op::Detune` holds the rule.
pub(crate) fn ratio_of(operator: &UnpackedOperator) -> f64 {
    let coarse = if operator.coarse == 0 {
        0.5
    } else {
        f64::from(operator.coarse)
    };
    coarse * (1.0 + f64::from(operator.fine) / 100.0)
}

/// The Modulation this instrument needs to match the DX7's modulation index, for each of the
/// DX7's hundred output levels.
///
/// Measured at every level, not interpolated. For each level, the reference renderer rendered a
/// two-operator patch, one carrier and one modulator, both at ratio 1 with the envelopes held, and
/// this instrument's Modulation was swept until its whole spectrum came closest to that rendering;
/// middle C at velocity 100, on 2026-08-17. The worst mismatch in the table is 0.26 dB, and the
/// table is monotonic.
///
/// The whole spectrum is matched rather than the spectral centroid because the centroid stops
/// rising above about output level 77 (577 Hz at 77, 502 Hz at 83, 1,116 Hz at 89, 976 Hz at 91):
/// a deeper modulation index redistributes energy among the sidebands, so several indices share
/// one centroid.
///
/// An output level is always a whole number from 0 to 99, so this is a lookup, not a curve.
const MEASURED_AMOUNT: [f64; 100] = [
    0.0, 0.0, 0.0, 0.0, 0.0, // 0 to 4
    0.0, 0.0, 0.0, 0.0, 0.0003, // 5 to 9
    0.0003, 0.0003, 0.0006, 0.0006, 0.0006, // 10 to 14
    0.0009, 0.0009, 0.0009, 0.0013, 0.0013, // 15 to 19
    0.0016, 0.0016, 0.0019, 0.0019, 0.0019, // 20 to 24
    0.0025, 0.0025, 0.0025, 0.0031, 0.0031, // 25 to 29
    0.0038, 0.0038, 0.0044, 0.005, 0.005, // 30 to 34
    0.0056, 0.0063, 0.0069, 0.0075, 0.0081, // 35 to 39
    0.0088, 0.0094, 0.01, 0.0112, 0.0119, // 40 to 44
    0.0131, 0.0144, 0.0156, 0.0169, 0.0188, // 45 to 49
    0.0206, 0.0225, 0.0244, 0.0263, 0.0288, // 50 to 54
    0.0312, 0.0344, 0.0375, 0.0406, 0.0444, // 55 to 59
    0.0481, 0.0525, 0.0575, 0.0625, 0.0681, // 60 to 64
    0.0744, 0.0812, 0.0887, 0.0969, 0.1056, // 65 to 69
    0.115, 0.125, 0.1363, 0.1487, 0.1619, // 70 to 74
    0.1769, 0.1925, 0.21, 0.2294, 0.25, // 75 to 79
    0.2725, 0.2969, 0.3237, 0.3525, 0.3844, // 80 to 84
    0.42, 0.4587, 0.5006, 0.5456, 0.595, // 85 to 89
    0.6481, 0.7056, 0.77, 0.8419, 0.9181, // 90 to 94
    1.0, 1.089, 1.191, 1.299, 1.415, // 95 to 99
];

fn amount_of(operator: &UnpackedOperator) -> ModulationIndex {
    let level = usize::from(operator.output).min(MEASURED_AMOUNT.len() - 1);
    ModulationIndex::new(MEASURED_AMOUNT[level]).unwrap_or(ModulationIndex::NONE)
}

/// An operator's envelope generator, carried over from the DX7.
///
/// This instrument describes an envelope as the DX7 does, as four levels and four rates, so the
/// rates pass through unchanged and only the levels are converted, through the measured table
/// [`ENVELOPE_LEVEL`]: this instrument holds a level as a linear amplitude, the DX7 as a number
/// from 0 to 99. Rate scaling is carried unchanged.
fn envelope_of(operator: &UnpackedOperator) -> Envelope {
    let level = |which: usize| {
        Unit::new(envelope_strength(operator.levels[which]))
            .expect("a measured strength is within range")
    };
    let rate_of = |which: usize| {
        Rate::new(operator.rates[which].min(99)).expect("a setting capped at 99 is a real setting")
    };
    Envelope {
        levels: [level(0), level(1), level(2), level(3)],
        rates: [rate_of(0), rate_of(1), rate_of(2), rate_of(3)],
        scaling: RateScaling::new(operator.rate_scaling & 0x07)
            .expect("three bits cannot exceed the seven settings there are"),
    }
}

/// The envelope amplitude at one of the DX7's hundred envelope level settings, relative to full.
/// A setting above 99 is read as 99.
///
/// The one conversion from the DX7's level number, used by the import and by a number typed into
/// an envelope level on the screen, so that the two cannot disagree.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn envelope_strength(setting: u8) -> f64 {
    ENVELOPE_LEVEL[usize::from(setting.min(99))]
}

/// The DX7 envelope level setting nearest an amplitude: the exact inverse of [`envelope_strength`]
/// for every amplitude it returns.
///
/// Nearest on a logarithmic scale, for the reason [`output_for`] gives. Where two settings give the
/// same amplitude, the one nearer the end of the scale is returned: the table holds pairs from 20
/// upward (98 and 99 are both full), and returning the higher of a pair in the upper half and the
/// lower in the lower half makes full read 99 and the floor read 0, as a patch sheet writes them.
/// Zero, a negative amplitude and NaN return 0.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn envelope_setting(strength: f64) -> u8 {
    if strength.is_nan() || strength <= 0.0 {
        return 0;
    }
    nearest_setting(strength, 0..=99, envelope_strength, |setting| setting >= 50)
}

/// The setting of `settings` whose amplitude is nearest `strength`, a positive amplitude, on a
/// logarithmic scale: the one search behind [`envelope_setting`] and [`output_for`]. Of two
/// settings exactly equally near, the later is taken where `later_wins` says so of it, and the
/// earlier otherwise.
fn nearest_setting(
    strength: f64,
    settings: std::ops::RangeInclusive<u8>,
    amplitude: impl Fn(u8) -> f64,
    later_wins: impl Fn(u8) -> bool,
) -> u8 {
    let wanted = strength.log2();
    let mut best = *settings.start();
    let mut closest = f64::INFINITY;
    for setting in settings {
        let apart = (amplitude(setting).log2() - wanted).abs();
        let nearer = match apart.total_cmp(&closest) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Equal => later_wins(setting),
            std::cmp::Ordering::Greater => false,
        };
        if nearer {
            closest = apart;
            best = setting;
        }
    }
    best
}

/// The DX7's envelope amplitude at each of its hundred envelope level settings, relative to full.
///
/// Measured at every setting by holding the envelope at the level and reading the reference
/// renderer's envelope value, on 2026-08-14.
///
/// This is not the same table as [`QUIET_END`], and the difference is measured. That one is the
/// scale for an operator's output level; this one is the scale for an envelope level. They agree
/// except at settings 5, 16 and 19, where the DX7's two tables differ; using either for both would
/// be wrong by up to 1 dB at those three settings.
const ENVELOPE_LEVEL: [f64; 100] = [
    3.186_870_673_91e-5,
    3.186_870_673_91e-5,
    3.629_172_103_89e-5,
    5.132_424_409_51e-5,
    7.258_344_207_78e-5,
    1.026_484_881_90e-4,
    1.220_703_125_00e-4,
    1.451_668_841_56e-4,
    1.726_334_915_01e-4,
    2.052_969_763_80e-4,
    2.441_406_250_00e-4,
    2.903_337_683_11e-4,
    3.452_669_830_01e-4,
    4.105_939_527_61e-4,
    4.882_812_500_00e-4,
    5.806_675_366_22e-4,
    6.905_339_660_02e-4,
    6.905_339_660_02e-4,
    8.211_879_055_21e-4,
    9.765_625_000_00e-4,
    1.161_335_073_24e-3,
    1.161_335_073_24e-3,
    1.381_067_932_00e-3,
    1.381_067_932_00e-3,
    1.642_375_811_04e-3,
    1.642_375_811_04e-3,
    1.953_125_000_00e-3,
    1.953_125_000_00e-3,
    2.322_670_146_49e-3,
    2.322_670_146_49e-3,
    2.762_135_864_01e-3,
    2.762_135_864_01e-3,
    3.284_751_622_08e-3,
    3.284_751_622_08e-3,
    3.906_250_000_00e-3,
    3.906_250_000_00e-3,
    4.645_340_292_98e-3,
    4.645_340_292_98e-3,
    5.524_271_728_02e-3,
    5.524_271_728_02e-3,
    6.569_503_244_17e-3,
    6.569_503_244_17e-3,
    7.812_500_000_00e-3,
    7.812_500_000_00e-3,
    9.290_680_585_96e-3,
    9.290_680_585_96e-3,
    1.104_854_345_60e-2,
    1.104_854_345_60e-2,
    1.313_900_648_83e-2,
    1.313_900_648_83e-2,
    1.562_500_000_00e-2,
    1.562_500_000_00e-2,
    1.858_136_117_19e-2,
    1.858_136_117_19e-2,
    2.209_708_691_21e-2,
    2.209_708_691_21e-2,
    2.627_801_297_67e-2,
    2.627_801_297_67e-2,
    3.125_000_000_00e-2,
    3.125_000_000_00e-2,
    3.716_272_234_38e-2,
    3.716_272_234_38e-2,
    4.419_417_382_42e-2,
    4.419_417_382_42e-2,
    5.255_602_595_34e-2,
    5.255_602_595_34e-2,
    6.250_000_000_00e-2,
    6.250_000_000_00e-2,
    7.432_544_468_77e-2,
    7.432_544_468_77e-2,
    8.838_834_764_83e-2,
    8.838_834_764_83e-2,
    1.051_120_519_07e-1,
    1.051_120_519_07e-1,
    1.250_000_000_00e-1,
    1.250_000_000_00e-1,
    1.486_508_893_75e-1,
    1.486_508_893_75e-1,
    1.767_766_952_97e-1,
    1.767_766_952_97e-1,
    2.102_241_038_13e-1,
    2.102_241_038_13e-1,
    2.500_000_000_00e-1,
    2.500_000_000_00e-1,
    2.973_017_787_51e-1,
    2.973_017_787_51e-1,
    3.535_533_905_93e-1,
    3.535_533_905_93e-1,
    4.204_482_076_27e-1,
    4.204_482_076_27e-1,
    5.000_000_000_00e-1,
    5.000_000_000_00e-1,
    5.946_035_575_01e-1,
    5.946_035_575_01e-1,
    7.071_067_811_87e-1,
    7.071_067_811_87e-1,
    8.408_964_152_54e-1,
    8.408_964_152_54e-1,
    1.0,
    1.0,
];

/// The feedback amount for each of the DX7's eight feedback settings.
///
/// No calibration is needed: the amount is 2 to the power of the setting minus 8, so 0.0078 at
/// setting 1, 0.25 at 6 and 0.5 at 7. It follows directly because both instruments measure phase
/// in cycles, so the reference renderer's coefficient, `scaled_fb = (y0 + y) >> (fb_shift + 1)`
/// in its source, where `fb_shift` is 8 minus the setting, is already in this instrument's units.
///
/// All eight settings are reachable because the feedback operator steps forward in time as the
/// DX7's does. Above the point where the feedback amount times the waveform's steepest slope
/// reaches 1, which is where the DX7's top two settings lie, no value consistent with the moment
/// alone exists, so a closed-form solution cannot reach them.
///
/// Read by [`feedback_amount`], which an import uses for every operator's feedback.
const FEEDBACK_STEPS: [f64; 8] = [
    0.0,
    0.007_812_5,
    0.015_625,
    0.031_25,
    0.062_5,
    0.125,
    0.25,
    0.5,
];

fn feedback_amount(step: u8) -> ModulationIndex {
    let chosen = FEEDBACK_STEPS[usize::from(step.min(7))];
    ModulationIndex::new(chosen).unwrap_or(ModulationIndex::NONE)
}

/// The operator that carries the feedback loop in an algorithm.
///
/// The DX7 puts the loop on one operator per algorithm, which the engine records for all
/// thirty-two.
pub(super) fn feedback_operator(algorithm: u8) -> Option<u8> {
    phaisor_engine::graph::classic_detail(algorithm).map(|detail| detail.feedback().get())
}

/// The bottom of the DX7's output level scale, measured.
///
/// From level 20 up the scale is exact and needs no table: amplitude halves every eight steps, so
/// it is 2 to the power of `(level - 99) / 8`. Below 20 the DX7 bends it through a table of its
/// own, steeply: the five steps from 0 to 5 span about 9.4 dB, where five steps higher up span
/// 3.75 dB, and no continuation of the exponential part comes near it. These twenty figures are
/// that table, read from the reference renderer in August 2026.
const QUIET_END: [f64; 20] = [
    0.000_031_87,
    0.000_031_87,
    0.000_036_29,
    0.000_051_32,
    0.000_072_58,
    0.000_094_13,
    0.000_122_07,
    0.000_145_17,
    0.000_172_63,
    0.000_205_30,
    0.000_244_14,
    0.000_290_33,
    0.000_345_27,
    0.000_410_59,
    0.000_488_28,
    0.000_580_67,
    0.000_633_22,
    0.000_690_53,
    0.000_821_19,
    0.000_895_51,
];

/// The amplitude of an operator at one of the DX7's output levels, relative to full output.
///
/// A linear mapping, `level / 99`, would be wrong by up to 45 dB: it puts output level 20 at a
/// fifth of full output, where the DX7 puts it at about a thousandth. The same byte drives both an
/// operator's Modulation, through the measured `MEASURED_AMOUNT`, and its output level, through
/// this scale; both mappings are measured.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn loudness_of(output: u8) -> f64 {
    // Output level 0 is silence here; on the DX7 it is not quite. The DX7 floors its level rather
    // than zeroing it, so its output level 0 is about -90 dB, which is inaudible. This instrument's
    // contract says an operator at level 0 is silent, and a test asserts it, so keeping that
    // meaning loses nothing audible.
    if output == 0 {
        return 0.0;
    }
    let level = f64::from(output.min(99));
    if output < 20 {
        return QUIET_END[usize::from(output)];
    }
    // Exactly one halving every eight steps, from full output at 99.
    2.0_f64.powf((level - 99.0) / 8.0)
}

/// The keyboard level scaling headroom of an operator at this level: how far keyboard level
/// scaling can raise it before it reaches the DX7's ceiling, in the DX7's internal units.
///
/// The headroom follows entirely from the operator's level, so it is computed here rather than
/// carried as data that can go stale; a patch built on screen and an import get it from the same
/// rule. It uses the exact inverse of [`loudness_of`], so it agrees with the import's own
/// arithmetic: `the_headroom_rule_is_the_imports_own_rule` checks all hundred output levels to the
/// unit. An operator at full output has headroom 0, as on the DX7, which gives such an operator
/// nothing from keyboard level scaling that would raise it.
///
/// An operator's Level includes what its Vel sens added at maximum velocity, while the DX7 clamps
/// level plus keyboard level scaling at its ceiling before velocity is applied. So the headroom is
/// computed from the Level less that raise: an operator at full output has none at any Vel sens,
/// and the most keyboard level scaling raises an operator is to the ceiling raised by what its Vel
/// sens adds, as on the DX7. Asserted at every output level and every Vel sens by
/// `the_headroom_rule_is_the_imports_own_rule`.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn headroom_for(level: f64, velocity: VelocitySensitivity) -> u8 {
    room_above(level / velocity.dx7_gain_at(Velocity::MAX))
}

/// The headroom of an operator at this amplitude under the DX7's velocity rule: how far it can rise
/// before it reaches the DX7's ceiling, in the DX7's internal units.
fn room_above(strength: f64) -> u8 {
    CEILING.saturating_sub(scaled_output(output_for(strength)))
}

/// The DX7 output level nearest an amplitude.
///
/// Nearest on a logarithmic scale rather than a linear one, because the DX7's scale is logarithmic:
/// a step near silence is a thousandth of the size of a step near full, and nearest on a linear
/// scale would put almost everything at the loud end. Zero, a negative amplitude and NaN return
/// output level 0.
///
/// It is how the headroom is found ([`headroom_for`]), so the screen and the import compute it by
/// one rule.
///
/// implements: CAP.PATCH.IMPORT
#[must_use]
pub fn output_for(strength: f64) -> u8 {
    if strength.is_nan() || strength <= 0.0 {
        return 0;
    }
    nearest_setting(strength, 1..=99, loudness_of, |_| false)
}
