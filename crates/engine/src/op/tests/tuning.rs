//! An operator's frequency: ratio, fixed frequency and detune.

use crate::op::{Detune, Frequency, FrequencyRatio, Tuning};

/// Operator detune follows the DX7's rule at every note.
///
/// Checked against the rule as written in the reference source, not against a figure copied from
/// a run. The reference's `osc_freq` detunes an operator by `0.0209 × exp(-0.396 × L) ÷ 7` of the
/// note's own log frequency per step, where `L` is that logarithm, so this recomputes the rule from
/// the two constants in the source and asks whether the engine agrees. It is the same arithmetic
/// twice: what it pins is that the rule cannot be changed on one side without the other, and that
/// it is applied to the note's frequency rather than to the operator's own.
#[test]
fn a_shift_either_side_follows_the_reference_rule_at_every_note() {
    for note_number in [21u8, 36, 48, 60, 72, 84, 96, 108] {
        let hertz = 440.0 * 2.0_f64.powf((f64::from(note_number) - 69.0) / 12.0);
        let note = Frequency::new(hertz).expect("a real note");
        let ell = hertz.log2();
        for steps in -7i8..=7 {
            let expected_octaves = 0.0209 / 7.0 * f64::from(steps) * ell * (-0.396 * ell).exp();
            let shifted = Detune::new(steps).expect("within range");
            let octaves = shifted.factor_at(note).log2();
            assert!(
                (octaves - expected_octaves).abs() < 1e-12,
                "note {note_number}, {steps} steps: the engine shifts by {octaves} octaves where \
                 the reference's own rule gives {expected_octaves}"
            );
        }
    }
}

/// Detune in cents shrinks as the note rises: one step is 2.579 cents at note 21 and 0.501 at note
/// 96, smaller at every note than at the one below.
///
/// A flat 1.7 cents per step is the DX7's value only near note 44, the second G♯ on a piano; it is
/// 88% too large an octave above middle C and three and a half times too large near the top.
#[test]
fn a_shift_either_side_shrinks_as_the_note_rises() {
    let at = |note_number: u8| {
        let hertz = 440.0 * 2.0_f64.powf((f64::from(note_number) - 69.0) / 12.0);
        Detune::new(1)
            .expect("one step")
            .cents_at(Frequency::new(hertz).expect("a real note"))
    };
    for (note_number, expected) in [
        (21u8, 2.579),
        (48, 1.556),
        (60, 1.196),
        (72, 0.905),
        (96, 0.501),
    ] {
        let cents = at(note_number);
        assert!(
            (cents - expected).abs() < 0.005,
            "at note {note_number} one step should shift {expected} cents and shifts {cents}"
        );
    }
    // Detune per step is larger at every note than at the note above, with no flat region.
    for note_number in 21u8..108 {
        assert!(
            at(note_number) > at(note_number + 1),
            "the shift did not shrink between notes {note_number} and {}",
            note_number + 1
        );
    }
    // The flat 1.7 cents matches the DX7's value at one place, low on the keyboard.
    let flat_is_right_at = (21u8..=108)
        .min_by(|a, b| (at(*a) - 1.7).abs().total_cmp(&(at(*b) - 1.7).abs()))
        .expect("a keyboard has notes");
    assert!(
        (43..=45).contains(&flat_is_right_at),
        "a flat 1.7 cents a step should match the reference around note 44, and matches at note \
         {flat_is_right_at}"
    );
}

/// With no detune, an operator's frequency is exactly its ratio times the note's, to the bit.
///
/// `Detune::NONE` must change nothing, so that an operator without detune sounds at exactly its
/// ratio.
#[test]
#[expect(clippy::float_cmp, reason = "the guarantee is the multiple to the bit")]
fn an_operator_with_no_shift_sounds_at_exactly_its_multiple() {
    for hertz in [27.5, 261.625_565, 440.0, 4186.009] {
        let note = Frequency::new(hertz).expect("a real note");
        for ratio in [0.5, 1.0, 2.0, 7.96, 19.8] {
            let plain = Tuning::from_ratio(FrequencyRatio::new(ratio).expect("a positive ratio"))
                .sounding_at(note)
                .expect("a real pitch");
            assert_eq!(
                plain.get(),
                hertz * ratio,
                "a multiple with no shift must be exactly the multiple"
            );
            assert_eq!(Detune::NONE.factor_at(note), 1.0);
        }
    }
}

/// Two operators at ratio 1, detuned −7 and +7, beat at the difference of their frequencies:
/// 1.646 Hz at note 48, 2.531 Hz at note 60 and 3.830 Hz at note 72.
///
/// The beat rate is what a listener hears, the beating in a vibraphone patch. The figures are the
/// predictions for the ±7 pair that `VIBE 2` uses; the rates measured from rendered audio, by an
/// independent route, were 1.715, 3.589 and 7.178 Hz.
#[test]
fn a_pair_shifted_opposite_ways_beats_at_the_right_speed() {
    for (note_number, expected) in [(48u8, 1.646), (60, 2.531), (72, 3.830)] {
        let hertz = 440.0 * 2.0_f64.powf((f64::from(note_number) - 69.0) / 12.0);
        let note = Frequency::new(hertz).expect("a real note");
        let below = Tuning::Ratio {
            ratio: FrequencyRatio::ONE,
            detune: Detune::new(-7).expect("in range"),
        }
        .sounding_at(note)
        .expect("a real pitch");
        let above = Tuning::Ratio {
            ratio: FrequencyRatio::ONE,
            detune: Detune::new(7).expect("in range"),
        }
        .sounding_at(note)
        .expect("a real pitch");
        let beats = above.get() - below.get();
        assert!(
            (beats - expected).abs() < 0.005,
            "at note {note_number} a seven-either-way pair should beat {expected} times a second \
             and beats {beats}"
        );
    }
}

/// Detune accepts −7 to 7, the DX7's range, and refuses anything outside it.
#[test]
fn a_shift_either_side_stops_at_seven() {
    assert!(Detune::new(7).is_some() && Detune::new(-7).is_some());
    assert!(Detune::new(8).is_none() && Detune::new(-8).is_none());
    assert!(Detune::NONE.is_none());
}

/// A fixed-frequency operator is detuned upwards and never downwards, by the DX7's ratio.
///
/// The figures are the DX7's arithmetic, `13457 * (detune - 7)` in units where an octave is 2^24,
/// confirmed by measuring the reference renderer through all fifteen settings at two frequencies a
/// decade apart on 2026-08-20, which read 6.7365 cents at the furthest setting against the 6.7376
/// this arithmetic gives.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "no detune is the fixed frequency to the bit"
)]
fn a_fixed_operator_is_shifted_above_its_pitch_and_never_below_it() {
    let note = Frequency::new(261.63).expect("a real pitch");
    let at = Frequency::new(1000.0).expect("a real pitch");
    let sounding = |steps: i8| -> f64 {
        Tuning::Fixed {
            at,
            detune: Detune::new(steps).expect("within the range"),
        }
        .sounding_at(note)
        .expect("a fixed pitch is always real")
        .get()
    };

    // At or below the centre setting, no detune at all, to the bit rather than to a tolerance: a
    // fixed-frequency operator detuned downwards sounds at exactly its frequency.
    for steps in -Detune::FURTHEST..=0 {
        assert_eq!(
            sounding(steps),
            at.get(),
            "a fixed part shifted {steps} steps must sound at exactly its own pitch"
        );
    }

    // Above it, a plain ratio: the same number of cents at any frequency, rather than a fixed
    // offset in hertz, as the measurement at two frequencies a decade apart established.
    let cents = |steps: i8| 1200.0 * (sounding(steps) / at.get()).log2();
    for steps in 1..=Detune::FURTHEST {
        let expected = f64::from(steps) * 13457.0 / 16_777_216.0 * 1200.0;
        assert!(
            (cents(steps) - expected).abs() < 1e-9,
            "a fixed part shifted {steps} steps sounds {} cents above its pitch, against {expected}",
            cents(steps)
        );
    }
    let furthest = cents(Detune::FURTHEST);
    assert!(
        (furthest - 6.737_637).abs() < 1e-5,
        "the furthest setting should sit 6.7376 cents above the pitch and sits {furthest}"
    );

    // The same at a frequency a decade away, which no reading of the source establishes.
    let lower = Frequency::new(100.0).expect("a real pitch");
    let there = Tuning::Fixed {
        at: lower,
        detune: Detune::new(Detune::FURTHEST).expect("within the range"),
    }
    .sounding_at(note)
    .expect("a fixed pitch is always real");
    let there_cents = 1200.0 * (there.get() / lower.get()).log2();
    assert!(
        (there_cents - furthest).abs() < 1e-9,
        "the shift must be the same in cents at every pitch: {there_cents} against {furthest}"
    );
    println!(
        "nothing at or below neutral; {furthest:.4} cents at the furthest setting, at any pitch"
    );
}

/// A pitch is any positive, finite frequency, and nothing else.
#[test]
fn a_pitch_is_positive_and_finite() {
    assert!(Frequency::new(f64::MIN_POSITIVE).is_some());
    assert!(Frequency::new(0.0).is_none() && Frequency::new(-1.0).is_none());
    assert!(Frequency::new(f64::INFINITY).is_none() && Frequency::new(f64::NAN).is_none());
}
