//! Blocks and chunks: how the samples of a note are divided into work changes no sample.

use super::{render_fresh, voice};
use crate::graph::{FeedbackState, Operator};
use crate::lfo::{Lfo, LfoClock, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity};
use crate::op::{FrequencyRatio, Tuning};
use crate::render::{Quality, Renderer, Voice};
use crate::test_support::{amount, count_to_f64, moment, sample_rate, shape_of, shapes};

/// `two_blocks_join_exactly_as_one` while the LFO's delay is climbing: one block of twice the
/// length gives bit for bit the same samples as two, at every setting, on a note whose pitch
/// modulation depth is rising across both. The climb's running sums are worked out per block, and
/// this shows they do not depend on where the block starts.
#[test]
fn two_blocks_join_exactly_as_one_while_the_lfo_delay_climbs() {
    let shapes = shapes();
    let mut voice = voice(&shapes[1], &shapes[2], 2.5);
    // The shortest delay climbs from 0.036 s to 0.073 s into the note; the blocks start at 0.05 s.
    voice.lfo = Lfo {
        rate: LfoRate::FASTEST,
        delay: LfoDelay::new(1).expect("a delay at or below 99"),
        pitch_depth: LfoDepth::LARGEST,
        amp_depth: LfoDepth::NONE,
        pitch_sensitivity: PitchSensitivity::STRONGEST,
        waveform: LfoWaveform::Sine,
        key_sync: false,
    };
    let rate = sample_rate(44_100.0);
    let from = 0.05;
    let note_began = |at: f64| LfoClock {
        delay: at,
        phase: 12.5 + at,
    };

    for quality in Quality::ALL.iter().copied() {
        let mut whole = [0.0_f64; 256];
        Renderer::new(quality, 256).render(
            &voice,
            rate,
            moment(from),
            note_began(from),
            &mut FeedbackState::new(),
            &mut whole,
        );
        let mut first = [0.0_f64; 128];
        let mut second = [0.0_f64; 128];
        let mut renderer = Renderer::new(quality, 128);
        let mut remembered = FeedbackState::new();
        let later = from + 128.0 / 44_100.0;
        renderer.render(
            &voice,
            rate,
            moment(from),
            note_began(from),
            &mut remembered,
            &mut first,
        );
        renderer.render(
            &voice,
            rate,
            moment(later),
            note_began(later),
            &mut remembered,
            &mut second,
        );
        for (index, sample) in first.iter().chain(second.iter()).enumerate() {
            assert_eq!(
                sample.to_bits(),
                whole[index].to_bits(),
                "sample {index} differs at factor {}",
                quality.factor()
            );
        }
    }
}

/// One block of twice the length gives bit for bit the same samples as two blocks, the second
/// starting where the first ended, at every setting.
///
/// This makes a click at a block boundary impossible rather than unlikely: no state is carried
/// from block to block that could be wrong, except the feedback state, which this test covers.
#[test]
fn two_blocks_join_exactly_as_one() {
    let shapes = shapes();
    let voice = voice(&shapes[1], &shapes[2], 2.5);
    let rate = sample_rate(44_100.0);

    for quality in Quality::ALL.iter().copied() {
        let mut whole = [0.0_f64; 256];
        Renderer::new(quality, 256).render(
            &voice,
            rate,
            moment(0.25),
            LfoClock::alone(moment(0.25)),
            &mut FeedbackState::new(),
            &mut whole,
        );

        // The two short blocks share one feedback state and the long block has its own, because
        // the guarantee concerns two blocks of one note against one block of the same note.
        // Feedback is the only thing that carries state across a block boundary, and this test
        // checks that it carries it correctly.
        let mut first = [0.0_f64; 128];
        let mut second = [0.0_f64; 128];
        let mut renderer = Renderer::new(quality, 128);
        let mut remembered = FeedbackState::new();
        renderer.render(
            &voice,
            rate,
            moment(0.25),
            LfoClock::alone(moment(0.25)),
            &mut remembered,
            &mut first,
        );
        renderer.render(
            &voice,
            rate,
            moment(0.25 + 128.0 / 44_100.0),
            LfoClock::alone(moment(0.25 + 128.0 / 44_100.0)),
            &mut remembered,
            &mut second,
        );

        for (index, sample) in first.iter().chain(second.iter()).enumerate() {
            assert_eq!(
                sample.to_bits(),
                whole[index].to_bits(),
                "sample {index} differs at factor {}",
                quality.factor()
            );
        }
    }
}

/// The same settings give the same samples, bit for bit, at every oversampling setting.
///
/// Criterion 4 of story `ST.TONE.02`, inheriting `ST.WAVEFORM.03`. This is what allows a
/// recording to be rendered again and compared byte for byte.
#[test]
fn the_same_settings_give_the_same_samples() {
    let shapes = shapes();
    let voice = voice(&shapes[2], &shapes[0], 1.5);
    for quality in Quality::ALL.iter().copied() {
        let mut first = [0.0_f64; 300];
        let mut second = [0.0_f64; 300];
        render_fresh(quality, &voice, 44_100.0, 1.0, &mut first);
        render_fresh(quality, &voice, 44_100.0, 1.0, &mut second);
        for (index, sample) in first.iter().enumerate() {
            assert_eq!(
                sample.to_bits(),
                second[index].to_bits(),
                "sample {index} differed between two identical renders at factor {}",
                quality.factor()
            );
        }
    }
}

/// Rendering in chunks of sample times gives bit for bit what rendering one moment at a time gives.
///
/// The renderer computes one operator over many sample times rather than every operator at one
/// moment. The arithmetic is the same and every sum runs over the same terms in the same order, so
/// the samples must be identical to the bit; any difference means a term has moved.
///
/// It renders through the whole path, including the decimation filter, at every oversampling
/// setting and three modulation indices, and across a block boundary, because the chunk is 64 and
/// a block is longer than that.
#[test]
fn a_chunk_gives_what_one_moment_at_a_time_gives() {
    let carrier = shape_of(0.42, 0.3, 0.7, 0.55);
    let modulator = shape_of(0.61, 0.8, 0.2, 0.45);

    for quality in Quality::ALL.iter().copied() {
        for index in [0.0, 0.9, 3.4] {
            let voice = voice(&carrier, &modulator, index);
            let rate = sample_rate(48_000.0);
            let block = 200;

            let mut chunked = Renderer::new(quality, block);
            let mut one_at_a_time = Renderer::new(quality, block);
            one_at_a_time.one_moment_at_a_time_for_checking();

            let mut here = vec![0.0; block];
            let mut there = vec![0.0; block];
            let (mut mine, mut theirs) = (FeedbackState::new(), FeedbackState::new());

            // Two blocks in a row, so that a chunk boundary and a block boundary both fall inside
            // the comparison.
            for which in 0..2_u32 {
                let from = moment(f64::from(which) * count_to_f64(block) / 48_000.0);
                let clock = LfoClock::alone(from);
                chunked.render(&voice, rate, from, clock, &mut mine, &mut here);
                one_at_a_time.render(&voice, rate, from, clock, &mut theirs, &mut there);
                for (sample, (a, b)) in here.iter().zip(there.iter()).enumerate() {
                    assert_eq!(
                        a.to_bits(),
                        b.to_bits(),
                        "at the {quality:?} setting with a modulation index of {index}, block \
                         {which} sample {sample} came out {a} in chunks and {b} a moment at a \
                         time. The two are meant to be the same arithmetic in a different order \
                         of loops, so a difference means a term has moved."
                    );
                }
            }
        }
    }
}

/// A voice renders identically whether or not a modulator with a modulation index of zero is
/// computed.
///
/// The graph's tests assert the rule over every algorithm of one connection; this one goes through
/// the renderer, with envelopes, oversampling and the decimation filter in play, because that is
/// the path that produces the output and the one on which the saving must be free.
///
/// The comparison is bit for bit, not within a tolerance: adding exactly zero to a phase offset
/// changes nothing, so any difference would mean the rule is wrong rather than imprecise.
#[test]
fn an_operator_that_carries_nothing_changes_no_sample() {
    let carrier = shape_of(0.5, 0.2, 0.3, 0.7);
    let modulator = shape_of(0.4, 0.6, 0.2, 0.5);

    let render_it = |index: f64, wired: bool| -> Vec<f64> {
        let mut voice = voice(&carrier, &modulator, index);
        if !wired {
            let from = Operator::new(2).expect("operator two exists");
            let to = Operator::new(1).expect("operator one exists");
            voice.algorithm = voice.algorithm.disconnect(from, to);
        }
        let mut renderer = Renderer::new(Quality::DEFAULT, 512);
        let mut remembered = FeedbackState::new();
        let mut out = vec![0.0; 512];
        renderer.render(
            &voice,
            sample_rate(48_000.0),
            moment(0.0),
            LfoClock::AT_THE_BEGINNING,
            &mut remembered,
            &mut out,
        );
        out
    };

    // Connected with a modulation index of zero, against not connected: the renderer skips the
    // modulator in the first case, and there is nothing to skip in the second. The samples must
    // agree exactly.
    assert_eq!(
        render_it(0.0, true),
        render_it(0.0, false),
        "a modulator sending nothing changed the sound by being wired up"
    );

    // The test must be able to fail: a modulator with a non-zero index must change the output.
    assert_ne!(
        render_it(0.0, true),
        render_it(1.0, true),
        "the material is not modulated at all, so this test could not detect a fault"
    );
}

/// An operator's feedback state advances with its modulator computed, even when the operator sends
/// nothing to a carrier.
///
/// The renderer keeps every operator that modulates an operator with feedback, so that the
/// feedback state cannot advance as though its modulator were silent. This test drives the
/// renderer, not the algorithm, so that it fails if the renderer walks only from the carriers.
///
/// The two renders differ only in whether the operator with feedback sends anything onward, which
/// decides whether the routing alone reaches it, and so whether a walk from the carriers keeps its
/// modulator. Everything that decides its feedback state is identical: an operator's own modulation
/// index scales what it sends and has no part in what it receives or in its own loop, so the two
/// feedback states must agree exactly. With a walk from the carriers only, one render would keep
/// the modulator and the other would not, and the states would differ.
#[test]
fn a_feedback_loop_is_stepped_with_its_modulator_even_when_nothing_is_heard() {
    let carrier = shape_of(0.5, 0.2, 0.3, 0.7);
    let modulator = shape_of(0.4, 0.6, 0.2, 0.5);

    // Operator 1 is the carrier. Operator 2 has feedback and is modulated by operator 3. Whether
    // operator 2 sends anything to operator 1 is the only difference between the two renders.
    let voice_of = |sends: f64| {
        let mut voice = voice(&carrier, &modulator, 1.0);
        voice.operators[1].feedback = amount(0.4);
        voice.operators[1].amount = amount(sends);
        voice.operators[2].shape = &modulator;
        voice.operators[2].amount = amount(0.9);
        voice.operators[2].tuning =
            Tuning::from_ratio(FrequencyRatio::new(1.5).expect("a positive ratio"));
        voice.algorithm = voice
            .algorithm
            .connect(
                Operator::new(2).expect("operator two exists"),
                Operator::new(1).expect("operator one exists"),
            )
            .expect("one connection cannot loop")
            .connect(
                Operator::new(3).expect("operator three exists"),
                Operator::new(2).expect("operator two exists"),
            )
            .expect("a chain cannot loop");
        voice
    };

    let state_after = |voice: &Voice<'_>| -> FeedbackState {
        let mut renderer = Renderer::new(Quality::DEFAULT, 512);
        let mut remembered = FeedbackState::new();
        let mut out = vec![0.0; 512];
        renderer.render(
            voice,
            sample_rate(48_000.0),
            moment(0.0),
            LfoClock::AT_THE_BEGINNING,
            &mut remembered,
            &mut out,
        );
        remembered
    };

    // Operator 2 sends something onward, so the routing alone reaches it and its modulator is kept
    // whichever walk the renderer uses. This is the correct feedback state.
    let sending = state_after(&voice_of(0.5));
    // Operator 2 sends nothing, so only the walk that starts at the operators with feedback keeps
    // its modulator.
    let silent = state_after(&voice_of(0.0));

    assert_eq!(
        sending, silent,
        "an operator with feedback stepped a different history when it stopped sending anything \
         onward, which means its own modulator was skipped. Its feedback state does not depend on \
         what it sends to others, so the two must agree exactly, and keeping that true is the \
         whole reason an operator with feedback is never skipped"
    );
}
