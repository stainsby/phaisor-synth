//! The oversampling settings, the decimation filter, and the output's ceiling.

use super::{CLICK_RATIO_BOUND, CLIPPING_CEILING, PASSBAND_BOUND, level, render_fresh, voice};
use crate::graph::FeedbackState;
use crate::lfo::LfoClock;
use crate::render::{Level, Quality, Renderer};
use crate::test_support::{
    count_to_f64, larger_or_nan, largest_step, moment, root_mean_square, sample_rate, shape_of,
    shapes,
};
use crate::wave::{Phase, Waveform};

/// There is more than one oversampling setting, with a default among them; the factors are 1, 2,
/// 4, 8 and 16; the default is neither the cheapest nor the best; and every setting has a distinct
/// name.
///
/// Criterion 1 of story `ST.TONE.02`.
#[test]
fn there_is_more_than_one_setting_and_a_default() {
    assert!(
        Quality::ALL.len() > 1,
        "a choice of one is not a choice at all"
    );
    assert!(
        Quality::ALL.contains(&Quality::DEFAULT),
        "the default must be one of the settings on offer"
    );
    assert_eq!(Quality::default(), Quality::DEFAULT);

    let factors: Vec<usize> = Quality::ALL.iter().map(|q| q.factor()).collect();
    assert_eq!(
        factors,
        vec![1, 2, 4, 8, 16],
        "the factors are structural: they say what this component is"
    );

    // The default is a middle setting rather than the best or the cheapest, so the instrument
    // sounds right before a setting is chosen.
    let cheapest = Quality::ALL.first().expect("there is at least one setting");
    let best = Quality::ALL.last().expect("there is at least one setting");
    assert_ne!(Quality::DEFAULT, *cheapest);
    assert_ne!(Quality::DEFAULT, *best);

    // Every setting has a name, and no two the same.
    for (position, setting) in Quality::ALL.iter().enumerate() {
        assert!(!setting.name().is_empty());
        for other in &Quality::ALL[position + 1..] {
            assert_ne!(setting.name(), other.name());
        }
    }
}

/// The setting with no oversampling exists, is not the default, and renders at an RMS level within
/// a factor of two of the cleanest setting.
///
/// Criterion 4 of story `ST.TONE.01`. At 1× there is no oversampling and a bright patch aliases
/// audibly. That is a legitimate choice, the sound of the instruments this design descends from,
/// and this test keeps the setting on offer.
#[test]
fn the_roughest_setting_is_named_as_a_character_choice() {
    let rough = Quality::ALL
        .iter()
        .find(|q| q.factor() == 1)
        .copied()
        .expect("a setting with no oversampling at all must remain on offer");
    assert_ne!(rough, Quality::DEFAULT);

    // Its RMS level is comparable to the cleanest setting's, not degraded or silent. A setting
    // kept only as a stub would fail here.
    let shapes = shapes();
    let voice = voice(&shapes[1], &shapes[0], 3.0);
    let cleanest = *Quality::ALL.last().expect("there is at least one setting");

    let mut rough_block = [0.0_f64; 512];
    let mut clean_block = [0.0_f64; 512];
    render_fresh(rough, &voice, 48_000.0, 0.5, &mut rough_block);
    render_fresh(cleanest, &voice, 48_000.0, 0.5, &mut clean_block);

    let rough_loudness = root_mean_square(&rough_block);
    let clean_loudness = root_mean_square(&clean_block);
    println!("rough {rough_loudness}, cleanest {clean_loudness}");
    assert!(
        rough_loudness > 0.5 * clean_loudness && rough_loudness < 2.0 * clean_loudness,
        "the roughest setting must be a real sound, not a quiet or empty one"
    );
}

/// Changing the oversampling setting between blocks introduces no click.
///
/// Criterion 5 of story `ST.TONE.02`. A click is a discontinuity in the samples, so this is
/// checkable by machine: the step between consecutive samples across the change must be no larger
/// than a small multiple of the largest step within the blocks either side.
///
/// This does not cover criterion 4 of `ST.WAVEFORM.01`, which concerns moving the waveform's
/// shape controls quickly. Those are different controls, and the renderer takes one fixed waveform
/// per operator per call. The specification records that gap as open.
#[test]
fn changing_quality_mid_note_does_not_click() {
    let shapes = shapes();
    let rate = sample_rate(48_000.0);
    let mut worst: f64 = 0.0;

    for index in [0.0, 1.0, 4.0] {
        let voice = voice(&shapes[1], &shapes[0], index);
        for (position, quality) in Quality::ALL.iter().enumerate() {
            let next = Quality::ALL[(position + 1) % Quality::ALL.len()];

            let mut before = [0.0_f64; 256];
            let mut after = [0.0_f64; 256];
            let mut remembered = FeedbackState::new();
            Renderer::new(*quality, 256).render(
                &voice,
                rate,
                moment(0.5),
                LfoClock::alone(moment(0.5)),
                &mut remembered,
                &mut before,
            );
            Renderer::new(next, 256).render(
                &voice,
                rate,
                moment(0.5 + 256.0 / 48_000.0),
                LfoClock::alone(moment(0.5 + 256.0 / 48_000.0)),
                &mut remembered,
                &mut after,
            );

            let at_the_change = (after[0] - before[before.len() - 1]).abs();
            let ordinary = larger_or_nan(largest_step(&before), largest_step(&after));
            let ratio = at_the_change / ordinary;
            worst = worst.max(ratio);
            assert!(
                ratio <= CLICK_RATIO_BOUND,
                "changing from factor {} to factor {} at modulation index {index} gave a jump \
                 {ratio} times the largest ordinary one",
                quality.factor(),
                next.factor()
            );
        }
    }
    println!("worst jump at a setting change, as a ratio: {worst}");
}

/// No sample exceeds full scale, at any setting, at three modulation indices and with three
/// waveforms, at Level 1.
///
/// The waveform layer guarantees a bounded ratio of peak to RMS level, so a level exists below
/// which nothing can clip. The renderer's gain at Level 1 allows for that bound and for the
/// decimation filter's overshoot, and this test checks it rather than assuming it.
#[test]
fn no_setting_and_no_amount_can_clip() {
    let shapes = shapes();
    let mut worst: f64 = 0.0;
    for carrier in &shapes {
        for index in [0.0, 1.0, 4.0] {
            let voice = voice(carrier, &shapes[1], index);
            for quality in Quality::ALL.iter().copied() {
                let mut block = [0.0_f64; 1024];
                render_fresh(quality, &voice, 48_000.0, 0.125, &mut block);
                for sample in block {
                    worst = worst.max(sample.abs());
                    assert!(
                        sample.abs() <= CLIPPING_CEILING,
                        "a sample of {sample} at factor {} clips",
                        quality.factor()
                    );
                }
            }
        }
    }
    println!("largest sample produced: {worst}");
}

/// Above Level 1 nothing adds gain beyond the Level: at the top of the Level dial, with the
/// highest-crest waveform a grid of settings finds, no sample exceeds full scale times the Level.
///
/// The renderer's gain allows for the crest bound at Level 1, so above it a sample can exceed full
/// scale: measured on 2026-11-30 at 1.5133 at Level 1.834. That is the renderer's output, not the
/// device's; `CMP.IO`'s output peak limiter keeps what the device receives inside full scale. What
/// this guards is that nothing between the Level and the output adds gain of its own.
///
/// The grid takes the interior control at the ends of its travel, where the waveform layer's peak
/// is highest, and through the middle, against eleven steps of each shape control. The waveform
/// with the largest ratio of peak to RMS level is then played as the carrier, under the same
/// modulator, at the same three modulation indices and every oversampling setting.
#[test]
fn at_the_top_of_the_level_dial_nothing_adds_gain_beyond_the_level() {
    let points = 4_000_u32;
    let crest_of = |shape: &Waveform| {
        let peak = (0..points)
            .map(|index| {
                let at =
                    Phase::new(f64::from(index) / f64::from(points)).expect("within the cycle");
                shape.evaluate(at).abs()
            })
            .fold(0.0_f64, f64::max);
        peak / shape.measure().mean_square.sqrt()
    };
    let steps: Vec<f64> = (0..=10).map(|step| f64::from(step) / 10.0).collect();
    let mut highest = (0.0_f64, [0.0_f64; 4]);
    for interior in [
        0.0, 0.001, 0.01, 0.05, 0.25, 0.5, 0.75, 0.95, 0.99, 0.999, 1.0,
    ] {
        for &a in &steps {
            for &b in &steps {
                for &c in &steps {
                    let crest = crest_of(&shape_of(interior, a, b, c));
                    if crest > highest.0 {
                        highest = (crest, [interior, a, b, c]);
                    }
                }
            }
        }
    }
    let [interior, a, b, c] = highest.1;
    println!(
        "highest crest factor on the grid: {:.3}, at controls {:?}",
        highest.0, highest.1
    );
    let carrier = shape_of(interior, a, b, c);
    let shapes = shapes();
    let top = Level::LOUDEST.get();
    let mut worst = (0.0_f64, String::new());
    for index in [0.0, 1.0, 4.0] {
        let mut voice = voice(&carrier, &shapes[1], index);
        // The carrier at the top of the Level dial.
        voice.operators[0].level = level(top);
        for quality in Quality::ALL.iter().copied() {
            let mut block = [0.0_f64; 1024];
            render_fresh(quality, &voice, 48_000.0, 0.125, &mut block);
            let loudest = block
                .iter()
                .fold(0.0_f64, |most, sample| most.max(sample.abs()));
            println!(
                "Level {top:.3}, modulation index {index}, factor {}: largest sample {loudest:.4}",
                quality.factor()
            );
            if loudest > worst.0 {
                worst = (
                    loudest,
                    format!("modulation index {index}, factor {}", quality.factor()),
                );
            }
        }
    }
    println!("largest sample produced: {:.4} ({})", worst.0, worst.1);
    assert!(
        worst.0 <= CLIPPING_CEILING * top,
        "a sample of {:.4} at {} exceeds full scale times the Level of {top:.3}",
        worst.0,
        worst.1
    );
}

/// A block of no samples needs no operator values, at every oversampling setting.
///
/// The count is a public function, called from outside the engine as well as before every render,
/// so it answers for a length of zero rather than relying on its callers to ask only about
/// others. Above the raw setting the count is worked out from one less than the length.
#[test]
fn a_block_of_no_samples_needs_no_values() {
    for quality in Quality::ALL.iter().copied() {
        let renderer = Renderer::new(quality, 512);
        assert_eq!(
            renderer.values_per_block(0),
            0,
            "at factor {} a block of no samples must need no values",
            quality.factor()
        );
    }
}

/// A higher oversampling setting needs more operator values per block than the one below it.
///
/// Criterion 3 of story `ST.TONE.02`. The assertion is on the work rather than the clock: the
/// number of operator values a block needs depends only on the setting and the block length, and
/// gives the same answer on every machine and every run. A wall-clock figure is printed beside it,
/// labelled as a projection, because it is measured on whatever machine runs the test and not on
/// the machine the instrument is meant for.
#[test]
fn a_cleaner_setting_costs_more_time() {
    let shapes = shapes();
    let voice = voice(&shapes[0], &shapes[1], 2.0);
    let block = 512_usize;

    let mut previous_work = 0_usize;
    for quality in Quality::ALL.iter().copied() {
        let mut renderer = Renderer::new(quality, block);
        let work = renderer.values_per_block(block);
        assert!(
            work > previous_work,
            "factor {} needs {work} operator values, no more than the setting below it",
            quality.factor()
        );
        previous_work = work;

        let mut out = vec![0.0_f64; block];
        let mut remembered = FeedbackState::new();
        let started = std::time::Instant::now();
        for repeat in 0..20 {
            let from = moment(0.5 + f64::from(repeat) * count_to_f64(block) / 48_000.0);
            renderer.render(
                &voice,
                sample_rate(48_000.0),
                from,
                LfoClock::alone(from),
                &mut remembered,
                &mut out,
            );
        }
        let taken = started.elapsed();
        println!(
            "factor {:>2}: {work:>6} operator values per block of {block}; \
             {taken:?} for 20 blocks — a projection on this machine, not a measurement on the \
             machine the instrument is played on",
            quality.factor()
        );
    }
}

/// The decimation filter does not dull the passband.
///
/// A frequency well inside the passband passes with its amplitude unchanged, to within the bound.
/// A filter that dulls the signal it protects has traded one fault for another.
///
/// This uses a plain sine rather than an operator, because the question concerns the filter alone.
/// The sine is at a twentieth of the output sample rate, well inside the passband at every
/// setting.
#[test]
fn the_reducer_passes_what_it_should_keep() {
    let samples = 4096_usize;
    let cycles_per_output_sample = 1.0 / 20.0;
    let mut worst: f64 = 0.0;

    for quality in Quality::ALL.iter().copied() {
        let factor = quality.factor();
        let renderer = Renderer::new(quality, samples);
        let oversampled_len = renderer.values_per_block(samples);
        let half = (oversampled_len - (samples - 1) * factor - 1) / 2;

        // The oversampled values, laid out exactly as the renderer lays them out: the window
        // for output sample j is centred on index j*factor + half.
        let values: Vec<f64> = (0..oversampled_len)
            .map(|i| {
                let position = (count_to_f64(i) - count_to_f64(half)) / count_to_f64(factor);
                (std::f64::consts::TAU * cycles_per_output_sample * position).sin()
            })
            .collect();

        let mut out = vec![0.0_f64; samples];
        renderer.reduce(&values, &mut out);

        // Away from the ends, where the window runs off the data supplied.
        let margin = 64;
        let mut difference: f64 = 0.0;
        for (j, got) in out.iter().enumerate().take(samples - margin).skip(margin) {
            let expected =
                (std::f64::consts::TAU * cycles_per_output_sample * count_to_f64(j)).sin();
            difference = difference.max((got - expected).abs());
        }
        println!("factor {factor:>2}: passband error {difference:e}");
        worst = worst.max(difference);
        assert!(
            difference <= PASSBAND_BOUND,
            "at factor {factor} a tone well inside the range changed by {difference:e}"
        );
    }
    println!("worst passband error: {worst:e}");
}

/// At 1× the decimation step passes the values through untouched, bit for bit.
///
/// The cheapest setting must be the raw signal, not a filtered approximation of it.
#[test]
fn a_factor_of_one_changes_nothing() {
    let rough = Quality::ALL
        .iter()
        .find(|q| q.factor() == 1)
        .copied()
        .expect("a setting with no oversampling at all must remain on offer");
    let renderer = Renderer::new(rough, 64);

    let values: Vec<f64> = (0..64).map(|i| (f64::from(i) * 0.37).sin() * 0.8).collect();
    let mut out = vec![0.0_f64; 64];
    renderer.reduce(&values, &mut out);

    for (index, value) in values.iter().enumerate() {
        assert_eq!(
            out[index].to_bits(),
            value.to_bits(),
            "value {index} was altered by a reducer that must pass it through"
        );
    }
}
