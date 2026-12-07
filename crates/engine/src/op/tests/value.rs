//! The operator's value: phase modulation, the phase computed from the moment, and the freedom to
//! ask for moments in any order (`CAP.ENGINE.OP.VALUE`, `CAP.ENGINE.OP.MODULATE`).

use super::{
    LOUDNESS_AT_THE_LARGEST_AMOUNT_BOUND, LOUDNESS_UNDER_MODULATION_BOUND,
    POSITION_BOUND_AT_ONE_HOUR, PROPORTIONALITY_RELATIVE_BOUND,
};
use crate::op::{ModulationIndex, modulate, position, value};
use crate::test_support::{amount, count_to_f64, moment, pitch, shape_of, shapes, zero_phase};
use crate::wave::Waveform;

/// The two waveforms the power measurement sweeps: one mild, one at the extreme of the interior
/// control, where the waveform is richest and the effect measured is largest.
///
/// Two rather than three, deliberately. This measurement is the most expensive part of the
/// project's verification command, the third waveform was measured and lies between the other
/// two, and a command run on every change has to stay quick enough to keep being run.
fn carriers() -> [Waveform; 2] {
    [shape_of(0.5, 0.3, 0.7, 0.2), shape_of(0.05, 0.9, 0.1, 0.6)]
}

/// The carrier and modulator frequencies these measurements use.
///
/// Their shortest common period is one second, so one second is a whole number of periods of
/// both. That makes the mean square below a measurement of the signal rather than of where the
/// window falls.
const CARRIER_HZ: f64 = 100.0;
const MODULATOR_HZ: f64 = 61.0;

/// A modulator frequency whose common period with the carrier is short, 1/50 s, used only to show
/// what happens when the two frequencies have a short common period.
const CLOSE_MODULATOR_HZ: f64 = 50.0;

/// One second of an unmodulated operator, sampled at `count` evenly spaced moments.
fn one_second_of(shape: &Waveform, hz: f64, count: usize) -> Vec<f64> {
    (0..count)
        .map(|k| {
            let at = moment(count_to_f64(k) / count_to_f64(count));
            value(shape, pitch(hz), zero_phase(), at, 0.0)
        })
        .collect()
}

/// One second of a carrier phase-modulated by precomputed modulator values.
///
/// The modulator's values depend on neither the carrier nor the amount, so they are computed once
/// and passed in. That halves the work of a test that would otherwise dominate the project's
/// verification command.
fn modulated_second(carrier: &Waveform, modulator_values: &[f64], index: f64) -> Vec<f64> {
    let carrier_pitch = pitch(CARRIER_HZ);
    let index = amount(index);
    let count = modulator_values.len();
    modulator_values
        .iter()
        .enumerate()
        .map(|(k, &m)| {
            let at = moment(count_to_f64(k) / count_to_f64(count));
            value(carrier, carrier_pitch, zero_phase(), at, modulate(m, index))
        })
        .collect()
}

/// The mean square of a run of samples.
fn mean_square(values: &[f64]) -> f64 {
    values.iter().map(|v| v * v).sum::<f64>() / count_to_f64(values.len())
}

/// Phase modulation does not change the carrier's mean square: within the bound for modulation
/// amounts up to 2, and within a looser bound at 8.
///
/// This guarantee lets the modulation amount be set independently of level. It is not exactly
/// true in every case: the power of a phase-modulated signal is preserved exactly when carrier
/// and modulator have no common period, and only approximately when they do. 100 Hz and 61 Hz
/// have one, but it is a whole second, so the only components that can exchange energy are
/// carrier harmonics 61 apart, whose amplitudes in a smooth waveform are vanishingly small. The
/// measured figure in the component's tolerance table says how small.
#[test]
fn modulation_does_not_change_loudness() {
    const COUNT: usize = 100_000;
    let modulator = shape_of(0.5, 0.6, 0.4, 0.8);
    let modulator_values = one_second_of(&modulator, MODULATOR_HZ, COUNT);

    let mut worst: f64 = 0.0;
    let mut worst_at_the_largest_amount: f64 = 0.0;
    for carrier in carriers() {
        let expected = carrier.measure().mean_square;
        for index in [0.0, 0.5, 1.0, 2.0, 8.0] {
            let samples = modulated_second(&carrier, &modulator_values, index);
            let difference = (mean_square(&samples) - expected).abs();
            println!("amount {index}: difference {difference:e}");
            if index >= 8.0 {
                worst_at_the_largest_amount = worst_at_the_largest_amount.max(difference);
            } else {
                worst = worst.max(difference);
            }
        }
    }
    println!("worst up to an amount of 2:  {worst:e}");
    println!("worst at an amount of 8:     {worst_at_the_largest_amount:e}");

    // The discriminating experiment. An implementation fault would not depend on the frequencies
    // used. If the deviation is energy exchanged between components that fall on the same
    // frequency, then frequencies with a short common period (100 Hz and 50 Hz have one of 1/50 s,
    // so carrier harmonics one apart can exchange energy) must deviate far more than frequencies
    // whose common period is a whole second.
    let carrier = carriers()[1];
    let expected = carrier.measure().mean_square;
    let close_values = one_second_of(&modulator, CLOSE_MODULATOR_HZ, COUNT);
    let close = mean_square(&modulated_second(&carrier, &close_values, 2.0));
    let far = mean_square(&modulated_second(&carrier, &modulator_values, 2.0));
    println!(
        "sharing a hundredth of a second: {:e}; sharing only a second: {:e}",
        (close - expected).abs(),
        (far - expected).abs()
    );
    assert!(
        (close - expected).abs() > (far - expected).abs() * 100.0,
        "the deviation should grow sharply when the two pitches share a shorter period; if it \
         does not, the cause is not energy trading and this test's reasoning is wrong"
    );

    assert!(
        worst <= LOUDNESS_UNDER_MODULATION_BOUND,
        "worst deviation {worst:e} exceeds {LOUDNESS_UNDER_MODULATION_BOUND:e}"
    );
    assert!(
        worst_at_the_largest_amount <= LOUDNESS_AT_THE_LARGEST_AMOUNT_BOUND,
        "worst deviation at an amount of 8 was {worst_at_the_largest_amount:e}, over \
         {LOUDNESS_AT_THE_LARGEST_AMOUNT_BOUND:e}"
    );
}

/// A modulation amount of zero gives a phase offset of exactly zero, for any modulator value.
///
/// Asserted exactly rather than to a tolerance. An unmodulated operator must be its waveform at
/// its frequency and nothing else, and a nearly zero offset would make the modulation path itself
/// audible.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the guarantee is an offset of exactly zero"
)]
fn no_modulation_means_no_disturbance() {
    for step in 0..=200 {
        let modulator_value = f64::from(step - 100) / 10.0;
        assert_eq!(
            modulate(modulator_value, ModulationIndex::NONE),
            0.0,
            "a zero amount must give exactly zero, at modulator value {modulator_value}"
        );
        assert_eq!(modulate(modulator_value, amount(0.0)), 0.0);
    }
}

/// Doubling the modulation amount doubles the phase offset exactly, and tripling it triples the
/// offset to within rounding, across the usable range.
///
/// Scaling by a power of two only shifts an exponent, so doubling must be exact and is asserted as
/// such. Scaling by anything else costs at most one rounding step; the tolerance table records the
/// measured worst case.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "doubling is exact, and an exactly zero product has no relative error"
)]
fn the_amount_scales_the_disturbance_evenly() {
    let mut worst: f64 = 0.0;
    for step in 0..=40 {
        let modulator_value = f64::from(step - 20) / 4.0;
        for base in [0.125, 0.5, 1.0, 3.0, 7.0] {
            let single = modulate(modulator_value, amount(base));
            let doubled = modulate(modulator_value, amount(base * 2.0));
            assert_eq!(
                doubled,
                single * 2.0,
                "doubling the amount only shifts an exponent, so it must be exact"
            );

            let tripled = modulate(modulator_value, amount(base * 3.0));
            let expected = single * 3.0;
            if expected != 0.0 {
                let relative = (tripled - expected).abs() / expected.abs();
                worst = worst.max(relative);
                assert!(
                    relative <= PROPORTIONALITY_RELATIVE_BOUND,
                    "tripling the amount gave {tripled} against {expected}, a relative error \
                     of {relative:e}"
                );
            }
        }
    }
    println!("worst proportionality error: {worst:e}");
}

/// The same inputs give the same value, bit for bit.
#[test]
fn the_same_inputs_give_the_same_value() {
    let shape = shape_of(0.35, 0.15, 0.85, 0.55);
    let modulator = shape_of(0.5, 0.6, 0.4, 0.8);
    for step in 0..500 {
        let at = moment(f64::from(step) / 997.0);
        let modulation = modulate(
            value(&modulator, pitch(61.0), zero_phase(), at, 0.0),
            amount(2.0),
        );
        let first = value(&shape, pitch(100.0), zero_phase(), at, modulation);
        let second = value(&shape, pitch(100.0), zero_phase(), at, modulation);
        assert_eq!(
            first.to_bits(),
            second.to_bits(),
            "the same inputs gave two different values at moment {}",
            at.get()
        );
    }
}

/// Moments queried in a shuffled order give the same values as the same moments in order.
///
/// This property makes block computation possible, and it is the one feedback breaks. The shuffle
/// is a fixed permutation rather than a random one, so a failure reproduces exactly.
#[test]
fn moments_may_be_asked_for_in_any_order() {
    let shape = shape_of(0.42, 0.7, 0.25, 0.9);
    let count = 512_usize;
    let in_order: Vec<f64> = (0..count)
        .map(|k| {
            let at = moment(count_to_f64(k) / 48_000.0);
            value(&shape, pitch(220.0), zero_phase(), at, 0.0)
        })
        .collect();

    // A fixed permutation: step through the indices in strides of 137, which is coprime with
    // 512 and so visits every index exactly once in an order unrelated to the natural one.
    for step in 0..count {
        let k = (step * 137) % count;
        let at = moment(count_to_f64(k) / 48_000.0);
        let out_of_order = value(&shape, pitch(220.0), zero_phase(), at, 0.0);
        assert_eq!(
            out_of_order.to_bits(),
            in_order[k].to_bits(),
            "asking for index {k} out of order gave a different value"
        );
    }
}

/// Phase computed from the moment stays accurate over an hour.
///
/// The reference is exact. At 440 Hz and 48 kHz, the phase after sample k is the fractional part
/// of 440k/48000, which is (11k mod 1200)/1200 in integers, with no rounding anywhere. The
/// computed phase is compared with that, so this test measures error against exact arithmetic
/// rather than against a second approximation.
///
/// The second half accumulates the same phase one step at a time for one second and prints its
/// drift beside the computed form's drift over the hour, to show why the phase is computed rather
/// than accumulated. It prints rather than asserts: the accumulated drift grows with every sample,
/// and walked through the whole hour it reaches 1.28e-9, beyond the bound, but an hour of steps
/// is too slow a walk for every run.
#[test]
fn position_does_not_drift_over_an_hour() {
    let samples_per_second = 48_000_u64;
    let one_hour = samples_per_second * 3600;
    let stride = 7919_u64; // a prime, so the sampled moments are not aligned to anything

    let mut worst_computed: f64 = 0.0;
    let mut k = 0_u64;
    while k <= one_hour {
        #[expect(
            clippy::cast_precision_loss,
            reason = "k is at most 1.73e8, far inside the exactly representable range"
        )]
        let at = moment(k as f64 / samples_per_second as f64);
        let computed = position(pitch(440.0), zero_phase(), at, 0.0).get();

        #[expect(
            clippy::cast_precision_loss,
            reason = "the numerator is below 1200 and the denominator is exact"
        )]
        let exact = ((11 * k) % 1200) as f64 / 1200.0;

        // The comparison is circular: a phase just below 1 and a phase just above 0 are
        // neighbours, not opposites.
        let raw = (computed - exact).abs();
        let difference = raw.min(1.0 - raw);
        worst_computed = worst_computed.max(difference);
        k += stride;
    }
    assert!(
        worst_computed <= POSITION_BOUND_AT_ONE_HOUR,
        "position computed from the moment drifted by {worst_computed:e} over an hour"
    );

    // The form this implementation avoids, walked for one second.
    let step = 440.0 / 48_000.0;
    let mut accumulated = 0.0_f64;
    for n in 1..=samples_per_second {
        accumulated += step;
        if accumulated >= 1.0 {
            accumulated -= 1.0;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "the numerator is below 1200 and the denominator is exact"
        )]
        let exact = ((11 * n) % 1200) as f64 / 1200.0;
        let raw = (accumulated - exact).abs();
        let drift = raw.min(1.0 - raw);
        if n == samples_per_second {
            println!("accumulated drift after one second: {drift:e}");
            println!("computed drift over one hour:       {worst_computed:e}");
        }
    }
}

/// With no modulation, the operator's values are exactly the waveform's values at the
/// corresponding phases.
///
/// Asserted bit for bit. There is no arithmetic between the phase and the waveform, so a
/// tolerance here would hide something rather than allow for something.
#[test]
fn an_unmodulated_operator_is_the_waveform() {
    for shape in shapes() {
        for step in 0..1000 {
            let at = moment(f64::from(step) / 3001.0);
            let here = position(pitch(330.0), zero_phase(), at, 0.0);
            assert_eq!(
                value(&shape, pitch(330.0), zero_phase(), at, 0.0).to_bits(),
                shape.evaluate(here).to_bits(),
                "the operator is not the waveform at position {}",
                here.get()
            );
        }
    }
}

/// A non-finite phase offset is treated as no phase offset, and the output stays finite.
///
/// Not one of the tests the specification names. It is here because the specification says this
/// component does not fail, and a capability that cannot fail has to say what it does with an
/// input that would otherwise make it fail. The choice is recorded in [`position`].
#[test]
fn an_impossible_disturbance_is_treated_as_none() {
    let shape = shape_of(0.5, 0.3, 0.7, 0.2);
    let at = moment(0.25);
    let undisturbed = value(&shape, pitch(440.0), zero_phase(), at, 0.0);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let got = value(&shape, pitch(440.0), zero_phase(), at, bad);
        assert_eq!(
            got.to_bits(),
            undisturbed.to_bits(),
            "a disturbance of {bad} should behave as no disturbance at all"
        );
        assert!(got.is_finite());
    }
}
