//! Evaluation: what the routed operators produce, and how the carriers are summed.

use super::{
    EVERY_OPERATOR, Settings, a_note, a_shape, at_sample, block_settings, by_their_levels, op,
    ratio, settings_for, value, value_at,
};
use crate::graph::{
    Algorithm, CHUNK, CLASSIC_ALGORITHMS, Chunk, Divisor, FeedbackState, LongLoop, OPERATORS,
    Operator, OperatorLevels, PreparedAlgorithm, classic,
};
use crate::op::{Frequency, FrequencyRatio, Moment, Tuning};
use crate::render::Level;
use crate::test_support::{amount, count_to_f64, moment, pitch, shape_of};
use crate::wave::{Phase, Waveform};

/// The same algorithm, settings and moment give the same value, bit for bit, when computed twice.
#[test]
fn the_same_algorithm_gives_the_same_value() {
    let shape = a_shape();
    let settings = settings_for(&shape);
    let algorithm = Algorithm::empty()
        .connect(op(6), op(1))
        .expect("one connection cannot loop")
        .connect(op(5), op(1))
        .expect("a second connection into the same operator cannot loop")
        .set_carrier(op(2), true);

    let mut remembered = FeedbackState::new();
    for step in 0..512 {
        let when = at_sample(step);
        let once = value_at(&algorithm, &settings, when, &mut remembered);
        let twice = value_at(&algorithm, &settings, when, &mut remembered);
        assert_eq!(
            once.to_bits(),
            twice.to_bits(),
            "the same inputs gave different values at step {step}"
        );
    }
}

/// Whatever the carriers, an algorithm's peak is no higher than that of one operator alone at full
/// Level.
///
/// The bound is not 1. A single operator reaches about 2.5 with the waveform used here, as the test
/// prints: the waveform layer is not bounded to 1, and this project carries a measured headroom
/// figure for that reason rather than assuming one.
///
/// Dividing the carrier sum by the total of the carriers' Levels gives this guarantee: no set of
/// carriers, at any Levels, peaks higher than one operator at full Level. So the headroom one
/// operator needs is all any algorithm needs, and the 32 algorithms cannot differ in how close to
/// clipping they run. Every set of carriers is played twice: every operator at full Level, and at
/// uneven Levels from a tenth to above full.
#[test]
fn every_classic_algorithm_stays_within_headroom() {
    let shape = a_shape();
    let settings = settings_for(&shape);
    let mut uneven = settings;
    for (setting, level) in uneven.iter_mut().zip([0.25, 0.5, 0.9, 1.3, 1.8, 0.1]) {
        setting.level = level;
    }

    let peak_played = |algorithm: &Algorithm, settings: &[Settings<'_>; OPERATORS]| -> f64 {
        let mut remembered = FeedbackState::new();
        (0..1024)
            .map(|step| value_at(algorithm, settings, at_sample(step), &mut remembered).abs())
            .fold(0.0f64, f64::max)
    };

    // The highest peak of any single operator alone as the carrier, with nothing modulating it.
    let mut alone = 0.0f64;
    for which in 1..=6u8 {
        let one = Algorithm::empty()
            .set_carrier(op(1), which == 1)
            .set_carrier(op(which), true);
        alone = alone.max(peak_played(&one, &settings));
    }
    println!("the loudest a single operator reaches is {alone}");

    // Every set of carriers, from one to all six: 63 in all, which covers every set of carriers
    // the 32 DX7 algorithms have.
    let mut worst = 0.0f64;
    for mask in 1..64u8 {
        let mut algorithm = Algorithm::empty();
        for which in 1..=6u8 {
            algorithm = algorithm.set_carrier(op(which), mask & (1 << (which - 1)) != 0);
        }
        for (levels, played) in [("full", &settings), ("uneven", &uneven)] {
            let peak = peak_played(&algorithm, played);
            worst = worst.max(peak);
            assert!(
                peak <= alone * (1.0 + 1e-12),
                "with operators {mask:06b} heard at {levels} Levels, the peak reached {peak}, \
                 above the {alone} a single operator at full Level reaches. No set of carriers \
                 may be louder than that."
            );
        }
    }
    println!(
        "the loudest across all 63 combinations at both sets of Levels was {worst}, against \
         {alone} for one alone"
    );
}

/// Adding a carrier at full Level to identical carriers at full Level leaves the output unchanged.
///
/// The carriers are summed and divided by the total of their Levels, never by less than one, so
/// carriers at full Level are divided by how many there are. Every operator here is the same
/// carrier, with the same waveform, ratio, starting phase and full Level, so one to six carriers
/// must give the same value at every moment. Divided by six instead, two would be twice as loud as
/// one and six six times as loud. At Levels below full this does not hold, and is not meant to:
/// carriers are summed undivided until their Levels total one full carrier.
#[test]
fn adding_a_carrier_at_the_same_level_leaves_the_loudness_unchanged() {
    let shape = a_shape();
    let mut settings = settings_for(&shape);
    for setting in &mut settings {
        setting.tuning = Tuning::from_ratio(FrequencyRatio::ONE);
    }
    let render = |algorithm: &Algorithm, step: u32| {
        value_at(
            algorithm,
            &settings,
            at_sample(step),
            &mut FeedbackState::new(),
        )
    };
    let one = Algorithm::empty().set_carrier(op(1), true);
    let mut more = one;
    for added in 2..=6u8 {
        more = more.set_carrier(op(added), true);
        for step in 0..256 {
            let alone = render(&one, step);
            let together = render(&more, step);
            assert!(
                (together - alone).abs() <= 1e-12 * alone.abs().max(1.0),
                "at step {step}, {added} carriers at the same level gave {together} where one \
                 gave {alone}: adding a carrier changed how loud the sound is"
            );
        }
    }
}

/// An algorithm with no carrier outputs exactly zero.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "an algorithm with nothing heard must output exactly zero"
)]
fn an_algorithm_with_nothing_heard_is_silent() {
    let shape = a_shape();
    let settings = settings_for(&shape);
    let silent = Algorithm::empty().set_carrier(op(1), false);
    for step in 0..64 {
        let produced = value_at(
            &silent,
            &settings,
            at_sample(step),
            &mut FeedbackState::new(),
        );
        assert_eq!(produced, 0.0, "nothing is heard, so nothing may come out");
    }
}

/// A fixed-frequency operator is unaffected by the pitch modulation passed to `value`, the LFO's
/// and the pitch envelope's.
///
/// The DX7 takes a fixed operator's frequency from its own setting and the pitch bend, and never
/// applies the LFO or the pitch envelope to it. Compared bit for bit: a fixed operator's value must
/// be exactly its value with no pitch modulation, not merely close to it.
#[test]
fn an_operator_fixed_to_a_pitch_is_not_moved() {
    let shape = a_shape();
    let mut settings = settings_for(&shape);
    for setting in &mut settings {
        setting.tuning = Tuning::fixed(pitch(220.0));
    }
    let algorithm = Algorithm::empty();

    for lfo_offset in [0.0, 1e-4, -3e-4, 0.02] {
        for step in 0..256 {
            let when = at_sample(step);
            let unmoved = value_at(&algorithm, &settings, when, &mut FeedbackState::new());
            let disturbed = value(
                &algorithm,
                &settings,
                by_their_levels(&algorithm, &settings),
                a_note(),
                when,
                lfo_offset,
                EVERY_OPERATOR,
                &mut FeedbackState::new(),
            );
            assert_eq!(
                unmoved.to_bits(),
                disturbed.to_bits(),
                "an operator fixed to a pitch moved when the whole sound's pitch was disturbed \
                 by {lfo_offset}, at {when:?}"
            );
        }
    }
}

/// A key-tracking operator is pitch-modulated by the same input.
///
/// The other half, so that the test above cannot pass because the pitch modulation reaches
/// nothing at all.
#[test]
fn an_operator_that_follows_the_note_is_moved() {
    let shape = a_shape();
    let settings = settings_for(&shape);
    let algorithm = Algorithm::empty();
    let when = moment(0.003);
    let unmoved = value_at(&algorithm, &settings, when, &mut FeedbackState::new());
    let disturbed = value(
        &algorithm,
        &settings,
        by_their_levels(&algorithm, &settings),
        a_note(),
        when,
        0.01,
        EVERY_OPERATOR,
        &mut FeedbackState::new(),
    );
    assert!(
        (unmoved - disturbed).abs() > 1e-6,
        "an operator that follows the note must be moved by a disturbance to the whole sound's \
         pitch, and it moved by {}",
        (unmoved - disturbed).abs()
    );
}

/// The algorithm's output at one moment, computed independently of [`PreparedAlgorithm::values`]:
/// all six operators at one moment, in the settled order, each operator's modulation index, level
/// and feedback amount taken from its settings. The oracle for
/// `a_chunk_of_moments_gives_what_one_moment_at_a_time_gives`.
#[expect(
    clippy::too_many_arguments,
    reason = "the same description of one moment that `value` takes"
)]
fn reference_value(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    divisor: Divisor,
    note: Frequency,
    at: Moment,
    pitch_offset: f64,
    working: [bool; OPERATORS],
    history: &mut FeedbackState,
) -> f64 {
    let mut produced = [0.0f64; OPERATORS];
    let grid = at.get() / crate::op::REFERENCE_PERIOD;
    for here in algorithm.order() {
        if !working[here.index()] {
            continue;
        }
        let mut modulation = 0.0;
        for other in Operator::ALL {
            if algorithm.modulates(other, here) {
                modulation +=
                    crate::op::modulate(produced[other.index()], settings[other.index()].amount);
            }
        }
        let own = &settings[here.index()];
        let Some(frequency) = own.tuning.sounding_at(note) else {
            continue;
        };
        if pitch_offset != 0.0 && own.tuning.ratio().is_some() {
            modulation += frequency.get() * pitch_offset;
        }
        produced[here.index()] = match algorithm.long_loop() {
            Some(LongLoop { tapped, into }) if into == here => {
                let strength = settings[tapped.index()].feedback.get();
                let mean = history.histories[tapped.index()].delayed_mean_at(grid);
                crate::op::value(
                    own.shape,
                    frequency,
                    own.start,
                    at,
                    modulation + strength * mean,
                )
            }
            Some(LongLoop { tapped, .. }) if tapped == here => {
                let made = crate::op::value(own.shape, frequency, own.start, at, modulation);
                history.histories[here.index()]
                    .record(crate::convert::step_number(grid.floor()), made);
                made
            }
            _ => crate::op::feedback_value(
                own.shape,
                frequency,
                own.start,
                at,
                modulation,
                own.feedback,
                &mut history.histories[here.index()],
            ),
        };
    }
    let mut total = 0.0;
    let mut heard = false;
    for which in Operator::ALL {
        if algorithm.is_carrier(which) {
            total += produced[which.index()] * settings[which.index()].level;
            heard = true;
        }
    }
    if heard { total / divisor.get() } else { 0.0 }
}

/// Six different waveforms, one per operator, for the chunk test.
fn six_shapes() -> Vec<Waveform> {
    (0..OPERATORS)
        .map(|which| {
            let control = |n: usize| 0.1 + 0.13 * count_to_f64((which + n) % 6);
            shape_of(control(1), control(2), control(3), control(4))
        })
        .collect()
}

/// The settings for one case of the chunk test: operator 3 at a fixed frequency where
/// `fixed_pitch`, the rest at ratios from 1 in steps of a half, and every operator with feedback
/// where `feedback_on`.
fn chunk_settings(
    shapes: &[Waveform],
    fixed_pitch: bool,
    feedback_on: bool,
) -> [Settings<'_>; OPERATORS] {
    core::array::from_fn(|which| Settings {
        shape: &shapes[which],
        tuning: if fixed_pitch && which == 2 {
            Tuning::fixed(pitch(440.0))
        } else {
            Tuning::from_ratio(ratio(1.0 + 0.5 * count_to_f64(which)))
        },
        start: Phase::new(0.05 * count_to_f64(which)).expect("inside the cycle"),
        amount: amount(0.7),
        level: 1.0,
        feedback: amount(if feedback_on { 0.4 } else { 0.0 }),
    })
}

/// Each operator's levels over a chunk, changing from one sample to the next as an envelope's do.
///
/// Where `some_silent`, operators 2 and 5 are at exactly zero for the whole chunk, as when a note's
/// envelope has decayed, the case the silence skip exists for. Leaving them out would leave that
/// skip unchecked.
fn chunk_levels(feedback_on: bool, some_silent: bool) -> [OperatorLevels; OPERATORS] {
    core::array::from_fn(|which| {
        let mut entry = OperatorLevels::SILENT;
        for slot in 0..CHUNK {
            let along = if some_silent && (which == 1 || which == 4) {
                0.0
            } else {
                0.3 + 0.6 * count_to_f64((which + slot) % 7) / 7.0
            };
            entry.level[slot] = along;
            entry.amount[slot] = amount(0.7 * along);
            entry.feedback[slot] = amount(if feedback_on { 0.4 * along } else { 0.0 });
        }
        entry
    })
}

/// The chunk computed by [`PreparedAlgorithm::values`] in one pass, from a fresh feedback state.
fn in_one_pass(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    levels: &[OperatorLevels; OPERATORS],
    divisor: Divisor,
    note: Frequency,
    at: &[Moment],
    pitch_offset: &[f64],
) -> Vec<f64> {
    let mut out = vec![0.0; at.len()];
    PreparedAlgorithm::new(
        algorithm,
        block_settings(settings),
        note,
        divisor,
        EVERY_OPERATOR,
    )
    .values(
        &Chunk {
            at,
            levels,
            pitch_offset,
            own_pitch_offset: None,
        },
        &mut FeedbackState::new(),
        &mut out,
    );
    out
}

/// The same chunk computed by [`reference_value`] one moment at a time, from a fresh feedback
/// state, with each operator's modulation index, level and feedback amount at that moment.
fn a_moment_at_a_time(
    algorithm: &Algorithm,
    settings: &[Settings<'_>; OPERATORS],
    levels: &[OperatorLevels; OPERATORS],
    divisor: Divisor,
    note: Frequency,
    at: &[Moment],
    pitch_offset: &[f64],
) -> Vec<f64> {
    let mut history = FeedbackState::new();
    (0..at.len())
        .map(|slot| {
            let at_this_moment: [Settings<'_>; OPERATORS] =
                core::array::from_fn(|which| Settings {
                    amount: levels[which].amount[slot],
                    level: levels[which].level[slot],
                    feedback: levels[which].feedback[slot],
                    ..settings[which]
                });
            reference_value(
                algorithm,
                &at_this_moment,
                divisor,
                note,
                at[slot],
                pitch_offset[slot],
                EVERY_OPERATOR,
                &mut history,
            )
        })
        .collect()
}

/// Computing each operator over a chunk of sample times, `values`, gives bit for bit what computing
/// all six operators one moment at a time, `reference_value`, gives.
///
/// `values` is compared with `reference_value`, an independent computation, not with itself at a
/// chunk of one, which could find a fault only in the chunking. It covers all 32 DX7 algorithms,
/// with and without feedback, with and without a fixed-frequency operator, and with and without two
/// operators silent for the whole chunk.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the two are the same arithmetic in a different order of loops, so the largest \
              difference must be exactly zero"
)]
fn a_chunk_of_moments_gives_what_one_moment_at_a_time_gives() {
    let shapes = six_shapes();
    let note = pitch(220.0);
    let mut worst = 0.0f64;
    let mut worst_where = String::new();
    let mut compared = 0usize;
    let mut with_a_long_loop = 0usize;
    for number in 1..=CLASSIC_ALGORITHMS {
        let algorithm =
            classic(u8::try_from(number).expect("a small number")).expect("a DX7 algorithm");
        // An algorithm with a feedback loop through more than one operator gets a chunk of one,
        // as the renderer gives it and as `values` requires: the operator the loop returns into
        // reads what the tapped operator recorded a moment earlier, so a whole chunk computed in
        // one pass would read a history that does not yet exist. It is still compared, at the size
        // it is used at, rather than left out of the test.
        let long = algorithm.long_loop().is_some();
        if long {
            with_a_long_loop += 1;
        }
        // One divisor for both, from Levels that are not all full, so that across the 32
        // algorithms it is sometimes one (algorithm 16's carrier totals 0.2) and sometimes above
        // one (algorithm 32's carriers total 3.45 against a full Level of 1.83).
        let divisor = Divisor::of(
            &algorithm,
            &core::array::from_fn(|which| 0.2 + 0.15 * count_to_f64(which)),
            Level::LOUDEST.get(),
        );
        let span = if long { 1 } else { CHUNK };
        let at: Vec<Moment> = (0..span)
            .map(|slot| moment(0.25 + count_to_f64(slot) / 48_000.0))
            .collect();
        let lfo_pitch: Vec<f64> = (0..span)
            .map(|slot| {
                if slot % 3 == 0 {
                    0.0
                } else {
                    1e-4 * count_to_f64(slot)
                }
            })
            .collect();
        for fixed_pitch in [false, true] {
            for feedback_on in [false, true] {
                for some_silent in [false, true] {
                    let settings = chunk_settings(&shapes, fixed_pitch, feedback_on);
                    let levels = chunk_levels(feedback_on, some_silent);
                    let together = in_one_pass(
                        &algorithm, &settings, &levels, divisor, note, &at, &lfo_pitch,
                    );
                    let separately = a_moment_at_a_time(
                        &algorithm, &settings, &levels, divisor, note, &at, &lfo_pitch,
                    );
                    for (slot, (a, b)) in together.iter().zip(separately.iter()).enumerate() {
                        compared += 1;
                        let apart = (a - b).abs();
                        if apart > worst {
                            worst = apart;
                            worst_where = format!(
                                "algorithm {number}, fixed pitch {fixed_pitch}, feedback \
                                 {feedback_on}, some silent {some_silent}, sample {slot}: {a} \
                                 against {b}"
                            );
                        }
                    }
                }
            }
        }
    }
    println!(
        "{compared} samples compared across all {CLASSIC_ALGORITHMS} DX7 algorithms, of which \
         {with_a_long_loop} have a loop through more than one operator and were compared a moment \
         at a time; worst difference {worst}, at {worst_where}"
    );
    assert!(
        with_a_long_loop > 0,
        "no algorithm with a long loop was found, so the moment-at-a-time case is untested and \
         this test is quietly claiming more coverage than it has"
    );
    assert_eq!(
        worst, 0.0,
        "a chunk of sample times and a moment at a time are meant to be the same arithmetic in a \
         different order of loops, so any difference at all means a term has moved. Worst {worst} \
         at {worst_where}"
    );
}
