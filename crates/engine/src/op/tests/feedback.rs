//! Feedback, `CAP.ENGINE.OP.FEEDBACK`, and the solved value it is checked against,
//! `CAP.ENGINE.OP.SETTLED`.

use super::{
    FEEDBACK_CONTINUITY_BOUND, FEEDBACK_RESIDUAL_BOUND, GAP_GROWTH_BOUND, GENTLE_AMOUNT_GAP_BOUND,
    LAG_BOUND_IN_GRID_STEPS, SETTLING_BOUND,
};
use crate::op::settled::settled_feedback_value;
use crate::op::{FeedbackHistory, ModulationIndex, REFERENCE_PERIOD, feedback_value, value};
use crate::test_support::{amount, count_to_f64, moment, pitch, shapes, zero_phase};
use crate::wave::{CREST_BOUND, Phase, Waveform};

/// The feedback amounts most of these tests sweep: from barely on to well past the richest test
/// waveform's stability boundary, so the equation contract is exercised on both sides of it.
const FEEDBACK_AMOUNTS: [f64; 5] = [0.001, 0.01, 0.05, 0.2, 0.5];

/// The moments the feedback tests query: spread across several cycles of every test frequency,
/// none on a cycle boundary except the first.
const FEEDBACK_MOMENTS: [f64; 11] = [
    0.0, 0.0003, 0.0011, 0.0042, 0.0137, 0.05, 0.11, 0.37, 0.61, 1.03, 2.71,
];

/// An estimate of the waveform's steepest slope, in value per cycle.
///
/// Sampled finely and not refined: the tests that use it only need to stay safely inside the
/// stability boundary, so a slight underestimate of the slope, a slight overestimate of the
/// boundary, is covered by the margin the caller applies.
fn steepest_slope_of(shape: &Waveform) -> f64 {
    let count = 20_000;
    let mut steepest = 0.0f64;
    let step = 1.0 / f64::from(count);
    for k in 0..count {
        let here = f64::from(k) * step;
        let there = here + step;
        let a = shape.evaluate(Phase::new(here).expect("within the cycle"));
        let b = shape.evaluate(Phase::new(there - f64::EPSILON).expect("within the cycle"));
        steepest = steepest.max(((b - a) / step).abs());
    }
    steepest
}

/// A feedback amount of exactly zero gives the plain value, bit for bit.
///
/// Not merely close: the guarantee is that an operator without feedback pays nothing for the
/// feedback capability, and only bit identity makes that checkable.
#[test]
fn no_feedback_is_exactly_the_plain_value() {
    for shape in &shapes() {
        for hz in [110.0, 440.0, 1760.5] {
            for t in FEEDBACK_MOMENTS {
                for modulation in [0.0, 0.3, -1.2] {
                    let plain = value(shape, pitch(hz), zero_phase(), moment(t), modulation);
                    let mut memory = FeedbackHistory::new();
                    let with = feedback_value(
                        shape,
                        pitch(hz),
                        zero_phase(),
                        moment(t),
                        modulation,
                        ModulationIndex::NONE,
                        &mut memory,
                    );
                    assert_eq!(
                        plain.to_bits(),
                        with.to_bits(),
                        "zero feedback must be the plain value to the bit, \
                         at {hz} cycles per second, moment {t}, disturbance {modulation}"
                    );
                }
            }
        }
    }
}

/// The solved feedback value satisfies its own equation, v = waveform(phase + amount × v), to
/// within the residual bound, on both sides of the stability boundary.
///
/// That equation is the whole contract. Even where more than one value satisfies it, the one
/// returned must.
#[test]
fn the_settled_value_satisfies_its_own_equation() {
    let mut worst = 0.0f64;
    for shape in &shapes() {
        for f in FEEDBACK_AMOUNTS {
            for hz in [110.0, 440.0, 1760.5] {
                for modulation in [0.0, 0.4] {
                    for t in FEEDBACK_MOMENTS {
                        let v = settled_feedback_value(
                            shape,
                            pitch(hz),
                            zero_phase(),
                            moment(t),
                            modulation,
                            amount(f),
                        );
                        let back = value(
                            shape,
                            pitch(hz),
                            zero_phase(),
                            moment(t),
                            modulation + f * v,
                        );
                        worst = worst.max((back - v).abs());
                    }
                }
            }
        }
    }
    println!("worst feedback residual: {worst:e}");
    assert!(
        worst <= FEEDBACK_RESIDUAL_BOUND,
        "a feedback value must satisfy its own equation to {FEEDBACK_RESIDUAL_BOUND:e}, \
         and the worst residual was {worst:e}"
    );
}

/// The solved feedback value is repeatable bit for bit, as everything else in this component is.
#[test]
fn the_settled_value_is_repeatable_to_the_bit() {
    let run = || -> Vec<u64> {
        let mut bits = Vec::new();
        for shape in &shapes() {
            for f in FEEDBACK_AMOUNTS {
                for t in FEEDBACK_MOMENTS {
                    bits.push(
                        settled_feedback_value(
                            shape,
                            pitch(440.0),
                            zero_phase(),
                            moment(t),
                            0.3,
                            amount(f),
                        )
                        .to_bits(),
                    );
                }
            }
        }
        bits
    };
    assert_eq!(
        run(),
        run(),
        "the same inputs must give the same feedback values to the bit"
    );
}

/// The solved feedback value gives the same values for moments queried backwards as forwards.
///
/// The solved value consults no history, so the order of queries cannot change it.
#[test]
fn the_settled_value_may_be_asked_for_in_any_order() {
    let shape = &shapes()[0];
    let f = amount(0.05);
    let forwards: Vec<u64> = FEEDBACK_MOMENTS
        .iter()
        .map(|&t| {
            settled_feedback_value(shape, pitch(440.0), zero_phase(), moment(t), 0.0, f).to_bits()
        })
        .collect();
    let backwards: Vec<u64> = FEEDBACK_MOMENTS
        .iter()
        .rev()
        .map(|&t| {
            settled_feedback_value(shape, pitch(440.0), zero_phase(), moment(t), 0.0, f).to_bits()
        })
        .collect();
    let backwards_reversed: Vec<u64> = backwards.into_iter().rev().collect();
    assert_eq!(
        forwards, backwards_reversed,
        "moments asked for backwards must give the same feedback values as forwards"
    );
}

/// As the feedback amount rises towards the stability boundary, the solved value changes
/// continuously: no step between adjacent amounts exceeds the bound.
///
/// The sweep stays at or below nine tenths of each waveform's boundary, the amount at which the
/// steepest slope times the amount reaches one, because inside it exactly one value satisfies the
/// equation; a jump would mean the solver changed branch where no second branch exists.
#[test]
fn the_settled_value_brightens_smoothly_toward_the_boundary() {
    let steps = 200;
    let mut worst = 0.0f64;
    for shape in &shapes() {
        let boundary = 0.9 / steepest_slope_of(shape);
        let at = moment(0.137);
        let mut previous = settled_feedback_value(
            shape,
            pitch(220.0),
            zero_phase(),
            at,
            0.0,
            ModulationIndex::NONE,
        );
        for k in 1..=steps {
            let f = boundary * f64::from(k) / f64::from(steps);
            let here =
                settled_feedback_value(shape, pitch(220.0), zero_phase(), at, 0.0, amount(f));
            worst = worst.max((here - previous).abs());
            previous = here;
        }
    }
    println!("worst feedback step on the sweep: {worst:e}");
    assert!(
        worst <= FEEDBACK_CONTINUITY_BOUND,
        "the feedback value must move continuously inside the stability boundary, \
         and the largest step seen was {worst:e} against a bound of {FEEDBACK_CONTINUITY_BOUND:e}"
    );
}

/// A run of feedback values at a given sample rate, from a fresh loop state.
fn stepped(shape: &Waveform, hz: f64, strength: f64, rate: f64, count: usize) -> Vec<f64> {
    let mut memory = FeedbackHistory::new();
    (0..count)
        .map(|k| {
            feedback_value(
                shape,
                pitch(hz),
                zero_phase(),
                moment(count_to_f64(k) / rate),
                0.0,
                amount(strength),
                &mut memory,
            )
        })
        .collect()
}

/// With the phase held still, the stepped feedback loop settles to the solved value, to within the
/// settling bound.
///
/// This is the only check that the stepped loop is numerically correct rather than merely
/// plausible, and it is why the solved value is kept. The frequency is so low that the operator's
/// phase is constant over the run, which isolates the claim: the value the loop settles to is the
/// root of the equation the solver solves. At an audio frequency the phase moves while the loop
/// settles, which the next test measures.
#[test]
fn the_stepped_loop_settles_to_the_solved_value() {
    let mut worst = 0.0f64;
    for shape in &shapes() {
        // Below the boundary at which the equation stops having a unique solution. Above it
        // nothing is expected to settle, which is why the loop, not the solved value, produces
        // the output.
        let boundary = 0.9 / steepest_slope_of(shape);
        for share in [0.05, 0.2, 0.5, 0.9] {
            let strength = boundary * share;
            let held = stepped(shape, 1e-9, strength, 49_096.0, 400);
            let settled = settled_feedback_value(
                shape,
                pitch(1e-9),
                zero_phase(),
                moment(399.0 / 49_096.0),
                0.0,
                amount(strength),
            );
            worst = worst.max((held[399] - settled).abs());
        }
    }
    println!("worst gap between the settled loop and the solved value: {worst:e}");
    assert!(
        worst <= SETTLING_BOUND,
        "a loop that settles must settle to the solved value within {SETTLING_BOUND:e}, \
         and the worst gap was {worst:e}"
    );
}

/// At an audio frequency, the loop differs from the solved value only by its own delay and
/// averaging, and the difference shrinks in proportion to the feedback amount.
///
/// The solved value is the answer for an operator whose phase is still; at an audio frequency the
/// phase moves while the loop settles. The two differ in two ways, both the DX7's own behaviour
/// rather than error:
///
/// 1. The loop lags, by up to about one step of the grid it reaches back along.
/// 2. The loop feeds back the average of two past values, which attenuates high frequencies in the
///    feedback path: barely at the note's own frequency, by a fifth at 10 kHz and by two thirds at
///    20 kHz. A rich waveform has more energy there, which is why the two richer waveforms differ
///    more. The solved value applies the full amount at every frequency.
///
/// So agreement at an audio frequency is not the test. The accuracy of low feedback amounts against
/// the DX7 is measured against the DX7 reference's renders, not here. What is asserted
/// here is the mathematical property: the two converge as the amount goes to zero, in proportion
/// to it. A mechanism error would leave a difference that did not shrink.
#[test]
fn the_loop_and_the_solved_value_converge_as_the_amount_shrinks() {
    let mut worst_lag = 0.0f64;
    let mut worst_gentle = 0.0f64;
    let mut worst_growth = 0.0f64;
    for shape in &shapes() {
        // Each waveform's own stability boundary: the DX7's feedback settings are defined for a
        // sine, and two of these three waveforms are far richer, so the DX7's settings would be
        // past their boundary, where there is no unique solved value.
        let boundary = 1.0 / steepest_slope_of(shape);
        for hz in [110.0, 440.0] {
            let mut gaps = Vec::new();
            for share in [0.1, 0.25, 0.5] {
                let strength = boundary * share;
                let mut memory = FeedbackHistory::new();
                let mut taken = Vec::new();
                for k in 0..2000 {
                    let at = moment(f64::from(k) / 44_100.0);
                    let stepped = feedback_value(
                        shape,
                        pitch(hz),
                        zero_phase(),
                        at,
                        0.0,
                        amount(strength),
                        &mut memory,
                    );
                    // The first values are the loop filling from silence, the defined starting
                    // state, not a disagreement.
                    if k > 100 {
                        taken.push((f64::from(k) / 44_100.0, stepped));
                    }
                }

                // The lag, in steps of the DX7 grid, that brings the solved value closest to the
                // loop's output.
                let gap_at = |lag: f64| -> f64 {
                    taken
                        .iter()
                        .map(|(seconds, stepped)| {
                            let earlier = moment(seconds - lag * REFERENCE_PERIOD);
                            let settled = settled_feedback_value(
                                shape,
                                pitch(hz),
                                zero_phase(),
                                earlier,
                                0.0,
                                amount(strength),
                            );
                            (stepped - settled).abs()
                        })
                        .fold(0.0f64, f64::max)
                };
                let mut best_lag = 0.0;
                let mut best_gap = f64::INFINITY;
                for step in 0..=60 {
                    let lag = f64::from(step) / 20.0;
                    let gap = gap_at(lag);
                    if gap < best_gap {
                        best_gap = gap;
                        best_lag = lag;
                    }
                }
                println!(
                    "  {hz} Hz at {share} of the boundary: lag {best_lag} steps, gap {best_gap:e}"
                );
                worst_lag = worst_lag.max(best_lag);
                gaps.push(best_gap);
            }
            // The amount rises fivefold from the first to the last. If the difference is the
            // delay and the averaging, the gap rises by about the same factor; a mechanism error
            // would not shrink as the amount falls.
            worst_gentle = worst_gentle.max(gaps[0]);
            worst_growth = worst_growth.max(gaps[2] / gaps[0].max(f64::MIN_POSITIVE));
        }
    }
    println!(
        "worst lag {worst_lag} grid steps; worst gap at a gentle amount {worst_gentle:e}; \
         worst growth over a fivefold rise in amount {worst_growth}"
    );
    assert!(
        worst_lag <= LAG_BOUND_IN_GRID_STEPS,
        "the loop must trail the solved value by no more than {LAG_BOUND_IN_GRID_STEPS} steps \
         of the reference grid, and the worst lag was {worst_lag}"
    );
    assert!(
        worst_gentle <= GENTLE_AMOUNT_GAP_BOUND,
        "at a tenth of the stability boundary the loop must sit within \
         {GENTLE_AMOUNT_GAP_BOUND} of the solved value, and the worst gap was {worst_gentle}"
    );
    assert!(
        worst_growth <= GAP_GROWTH_BOUND,
        "a fivefold rise in the amount must raise the gap by no more than {GAP_GROWTH_BOUND} \
         times — more would mean the difference is not the loop's own delay and averaging — \
         and the worst growth was {worst_growth}"
    );
}

/// The feedback loop gives bit for bit the same values at 44.1 kHz and at four times that rate, at
/// the moments the two share.
///
/// The loop runs on the DX7's sample grid, not at the rate it is queried at, so a moment two rates
/// share gives one value, not two close ones. A loop run at the query rate would change timbre
/// with the oversampling setting, so that more oversampling was not better; on the DX7's grid,
/// oversampling does only what it is for.
#[test]
fn the_loop_gives_the_same_values_whatever_rate_it_is_asked_at() {
    for shape in &shapes() {
        for strength in [0.05, 0.25, 0.5] {
            let coarse = stepped(shape, 440.0, strength, 44_100.0, 2000);
            let fine = stepped(shape, 440.0, strength, 44_100.0 * 4.0, 8000);
            for k in 0..2000 {
                assert_eq!(
                    coarse[k].to_bits(),
                    fine[k * 4].to_bits(),
                    "the same moment must give the same value at any rate; \
                     differed at sample {k} with a feedback amount of {strength}"
                );
            }
        }
    }
}

/// A note started from a fresh feedback state is repeatable bit for bit.
///
/// The DX7 cannot do this at its highest feedback setting: its loop starts from whatever its state
/// held, so two of its renders differ. Starting from a defined state costs nothing, and is one of
/// two ways this departs from a faithful copy for the better.
#[test]
fn a_note_started_fresh_is_repeatable_to_the_bit() {
    for shape in &shapes() {
        for strength in [0.01, 0.25, 0.5] {
            let once = stepped(shape, 261.6, strength, 44_100.0, 1000);
            let twice = stepped(shape, 261.6, strength, 44_100.0, 1000);
            assert_eq!(
                once.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                twice.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                "a note started from a fresh memory must repeat to the bit"
            );
        }
    }
}

/// A feedback loop asked for a moment far beyond any note restarts from silence, in bounded time,
/// exactly as at any other jump; so does a loop through more than one operator written to far
/// ahead of what it holds.
///
/// A moment past about 1.9e14 s puts the step on the DX7's grid at the largest value the step
/// counter holds, and the gap from a fresh loop's last step to it does not fit in the counter. A
/// loop written to far ahead must restart without writing silence into every step it skipped, one
/// at a time. Each case runs on a thread of its own, so that one that never finishes is reported
/// rather than taking the test run with it.
#[test]
fn a_moment_far_beyond_any_note_restarts_the_loop_in_bounded_time() {
    fn within_a_minute<T: Send + 'static>(
        what: &str,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (finished, result) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = finished.send(work());
        });
        result
            .recv_timeout(std::time::Duration::from_mins(1))
            .unwrap_or_else(|why| match why {
                std::sync::mpsc::RecvTimeoutError::Disconnected => panic!("{what} panicked"),
                std::sync::mpsc::RecvTimeoutError::Timeout => {
                    panic!("{what} did not finish within a minute")
                }
            })
    }

    for (which, shape) in shapes().into_iter().enumerate() {
        for history in [0usize, 64] {
            let value = within_a_minute(
                &format!("shape {which}, after {history} ordinary values, at 1e15 s"),
                move || {
                    let mut memory = FeedbackHistory::new();
                    for k in 0..history {
                        let _ = feedback_value(
                            &shape,
                            pitch(261.6),
                            zero_phase(),
                            moment(count_to_f64(k) / 44_100.0),
                            0.0,
                            amount(0.25),
                            &mut memory,
                        );
                    }
                    feedback_value(
                        &shape,
                        pitch(261.6),
                        zero_phase(),
                        moment(1.0e15),
                        0.0,
                        amount(0.25),
                        &mut memory,
                    )
                },
            );
            assert!(
                value.is_finite() && value.abs() <= CREST_BOUND,
                "at 1e15 s the loop must give a real value in the waveform's range, and gave \
                 {value}"
            );
        }
    }

    // Written to far ahead, from fresh and from a loop holding a history, the loop holds what a
    // fresh loop written to at that step holds: the one value, and silence before it.
    for far in [1_000_000_000_000_i64, i64::MAX] {
        for history in [false, true] {
            let (held, fresh) = within_a_minute(
                &format!("a loop written to at step {far}, with a history {history}"),
                move || {
                    let mut memory = FeedbackHistory::new();
                    if history {
                        for step in 0..40 {
                            memory.record(step, 0.1);
                        }
                    }
                    memory.record(far, 0.5);
                    let mut fresh = FeedbackHistory::new();
                    fresh.record(far, 0.5);
                    (memory, fresh)
                },
            );
            assert_eq!(
                held, fresh,
                "a loop written to at step {far} must hold what a fresh loop written to there holds"
            );
        }
    }
}

/// Past the stability boundary the loop's values are finite and within the waveform's range.
///
/// The solved value has no meaningful answer past the boundary, and 63.3% of the DX7's factory
/// patches play beyond it, so the loop must give a usable value there. The values must be finite
/// and within the waveform's range because everything downstream, the decimation filter and the
/// headroom, relies on that.
#[test]
fn past_the_boundary_the_loop_is_bounded_and_real() {
    for shape in &shapes() {
        // The DX7's feedback settings 5, 6 and 7, all far past the boundary of 0.111.
        for strength in [0.125, 0.25, 0.5] {
            let values = stepped(shape, 261.6, strength, 44_100.0 * 4.0, 20_000);
            let largest = values.iter().fold(0.0f64, |most, v| most.max(v.abs()));
            assert!(
                values.iter().all(|v| v.is_finite()),
                "every value past the boundary must be a real number, at amount {strength}"
            );
            assert!(
                largest <= CREST_BOUND,
                "values past the boundary must stay inside the waveform's own range of \
                 {CREST_BOUND}, and the largest was {largest} at amount {strength}"
            );
        }
    }
}

/// Past the stability boundary the output is dense and varied: at the highest feedback amount the
/// mean step between samples is more than 1.5 times that at a low amount.
///
/// A test that only checked boundedness would pass on a loop that had collapsed to silence or stuck
/// at one value, which is what the solved value gives past the boundary, and which makes an
/// imported patch sound much duller than on the DX7. So this asserts the opposite of stuck.
#[test]
fn past_the_boundary_the_sound_is_dense_rather_than_stuck() {
    for shape in &shapes() {
        let gentle = spread_of(&stepped(shape, 261.6, 0.01, 44_100.0 * 4.0, 20_000));
        let fierce = spread_of(&stepped(shape, 261.6, 0.5, 44_100.0 * 4.0, 20_000));
        assert!(
            fierce > gentle * 1.5,
            "the top feedback setting must move over far more of its range than a gentle one; \
             gentle {gentle}, fierce {fierce}"
        );
    }
}

/// The mean absolute step between consecutive values: a simple measure of a signal's activity
/// that needs no spectrum.
fn spread_of(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    values
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .sum::<f64>()
        / count_to_f64(values.len() - 1)
}

/// `REFERENCE_PERIOD`, the delay the feedback loop reaches back by, is a duration: one sample at
/// the DX7's 49,096 Hz.
///
/// A guard on the constant the design depends on. Expressed as a count of this engine's samples,
/// it would make the timbre change with the sample rate.
#[test]
fn the_reference_period_is_the_instrument_it_copies() {
    let rate = 1.0 / REFERENCE_PERIOD;
    assert!(
        (rate - 49_096.0).abs() < 1e-6,
        "the loop must step at the reference instrument's own rate, and it steps at {rate}"
    );
}
