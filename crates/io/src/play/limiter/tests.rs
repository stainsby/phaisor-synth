//! The output peak limiter's own guarantees, on signals built to break them. The player's tests
//! show the same guarantees through the whole instrument.

use super::{CEILING, LOOKAHEAD_MILLISECONDS, Limiter, RELEASE_MILLISECONDS};
use crate::convert::{count_to_f64, whole_count as whole};
use phaisor_engine::render::SampleRate;

const RATE: f64 = 48_000.0;
const BLOCK: usize = 512;

fn limiter() -> Limiter {
    Limiter::new(SampleRate::new(RATE).expect("a positive rate"))
}

/// A repeatable pseudo-random sequence in -1 to 1, so that every run tests the same signal.
fn noise(seed: u64, samples: usize) -> Vec<f64> {
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (0..samples)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            #[expect(
                clippy::cast_precision_loss,
                reason = "the top 53 bits are exactly representable"
            )]
            let unit = (state >> 11) as f64 / (1u64 << 53) as f64;
            unit.mul_add(2.0, -1.0)
        })
        .collect()
}

/// A test signal that tries every way of passing the ceiling: sines at several pitches whose level
/// jumps without warning, single-sample spikes, a full-scale square, silence, and noise far past
/// full scale.
fn hostile(samples: usize) -> Vec<f64> {
    let random = noise(7, samples);
    (0..samples)
        .map(|index| {
            let time = count_to_f64(index) / RATE;
            let section = (index / 4_000) % 8;
            let level = [0.3, 4.0, 0.9, 1.0, 20.0, 0.0, 1.7, 0.99][section];
            let pitch = [41.0, 110.0, 997.0, 3_000.0, 55.0, 440.0, 8_000.0, 61.0][section];
            let tone = level * (std::f64::consts::TAU * pitch * time).sin();
            let spike = if index % 1_237 == 0 { 9.0 } else { 0.0 };
            let square = if section == 3 && (index / 30) % 2 == 0 {
                -1.0
            } else {
                0.0
            };
            tone + spike + square + random[index] * if section == 4 { 50.0 } else { 0.01 }
        })
        .collect()
}

fn in_blocks(signal: &mut [f64], mut each: impl FnMut(&mut [f64])) {
    for block in signal.chunks_mut(BLOCK) {
        each(block);
    }
}

/// No sample leaves the limiter above full scale, in mono or in stereo, on a signal built to pass
/// it: levels jumping up to twenty times full scale without warning, single-sample spikes, and
/// noise at fifty times full scale. The input is checked to go past full scale, so that the test
/// cannot pass on a signal that never needed limiting.
#[test]
fn nothing_leaves_above_full_scale() {
    let input = hostile(96_000);
    let loudest_in = input.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
    assert!(
        loudest_in > 20.0,
        "the test signal reached only {loudest_in}"
    );

    let mut mono = input.clone();
    let mut limiting = limiter();
    in_blocks(&mut mono, |block| limiting.apply(block));
    let loudest = mono.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
    assert!(loudest <= CEILING, "mono reached {loudest}");
    assert_eq!(limiting.overs, 0, "the final clamp did the gain's work");

    // And it is the gain that holds it there, not the clamp behind it: the gain applied to each
    // sample moves by at most one window's share of full gain from one sample to the next. A
    // clipped peak would show as a gain far below its neighbours'.
    let delay = limiting.delay_in_samples();
    let most_per_sample = 1.0 / count_to_f64(delay + 1);
    let gain = |index: usize| {
        let source = input[index - delay];
        (source.abs() > 1e-3).then(|| mono[index] / source)
    };
    let mut lowest = 1.0_f64;
    for index in delay + 1..input.len() {
        if let (Some(before), Some(now)) = (gain(index - 1), gain(index)) {
            lowest = lowest.min(now);
            assert!(
                (now - before).abs() <= most_per_sample + 1e-9,
                "the gain jumped from {before} to {now} at sample {index}"
            );
        }
    }
    assert!(lowest < 0.1, "the signal was never limited hard: {lowest}");

    let mut left = input.clone();
    let mut right: Vec<f64> = noise(11, input.len()).iter().map(|x| x * 3.0).collect();
    let mut limiting = limiter();
    for (left, right) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
        limiting.apply_to_both(left, right);
    }
    let loudest = left
        .iter()
        .chain(&right)
        .fold(0.0_f64, |most, x| most.max(x.abs()));
    assert!(loudest <= CEILING, "stereo reached {loudest}");
    assert_eq!(limiting.overs, 0, "the final clamp did the gain's work");
}

/// The gain held for each sample is the true minimum of what the window's samples need, checked
/// against the minimum found the slow way, on a signal whose peaks fall steadily for far longer
/// than the window.
///
/// Falling peaks need rising gains, none of which the monotonic queue can discard, so such a
/// stretch fills the queue to the whole window: the case that would overflow a ring sized short.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the window holds one of the values it was given, so its minimum is exact"
)]
fn the_window_holds_the_true_minimum() {
    let mut limiting = limiter();
    let window = limiting.delay_in_samples() + 1;
    // Falling from four times full scale to full scale over 300 samples, a spike, a slow tone well
    // past full scale, then noise.
    let mut peaks: Vec<f64> = (0..300)
        .map(|index| 4.0 - 3.0 * f64::from(index) / 300.0)
        .collect();
    peaks.push(1.5);
    peaks.extend((0..4_000).map(|index| {
        3.0 * (std::f64::consts::TAU * 30.0 * f64::from(index) / RATE)
            .sin()
            .abs()
    }));
    peaks.extend(noise(37, 4_000).iter().map(|x| x.abs() * 6.0));
    let needs: Vec<f64> = peaks
        .iter()
        .map(|peak| if *peak > CEILING { CEILING / peak } else { 1.0 })
        .collect();
    for (index, peak) in peaks.iter().enumerate() {
        limiting.gain_for(*peak);
        let from = (index + 1).saturating_sub(window);
        let slow = needs[from..=index]
            .iter()
            .fold(1.0_f64, |lowest, need| lowest.min(*need));
        assert!(
            limiting.needed[limiting.first] == slow,
            "sample {index}: the window held {} where its minimum is {slow}",
            limiting.needed[limiting.first]
        );
        assert!(limiting.queued <= window, "the queue outgrew its ring");
    }
}

/// Two signals whose peaks fall for far longer than the window, each followed by a peak the gain
/// must still reach: a peak falling over 300 samples from four times full scale to full scale,
/// then 300 ms quiet at a tenth while the gain releases, then a spike of one and a half; and a
/// 30 Hz tone at three times full scale followed by a 220 Hz tone at one and a half. A window that
/// lost a value on such a stretch would leave the final clamp to catch the next peak. Nothing
/// leaves above full scale, and the clamp never acts.
#[test]
fn the_gain_does_the_work_on_long_falling_peaks() {
    let tone = |hz: f64, level: f64, samples: usize| -> Vec<f64> {
        (0..samples)
            .map(|index| {
                let time = count_to_f64(index) / RATE;
                level * (std::f64::consts::TAU * hz * time).sin()
            })
            .collect()
    };
    let mut falling: Vec<f64> = (0..300)
        .map(|index| 4.0 - 3.0 * f64::from(index) / 300.0)
        .collect();
    falling.extend(std::iter::repeat_n(0.1, 14_400));
    falling.push(1.5);
    falling.extend(std::iter::repeat_n(0.0, 4_800));
    let mut low_then_high = tone(30.0, 3.0, 24_000);
    low_then_high.extend(tone(220.0, 1.5, 24_000));
    for (name, signal) in [("falling", falling), ("30 Hz then 220 Hz", low_then_high)] {
        let mut output = signal.clone();
        let mut limiting = limiter();
        in_blocks(&mut output, |block| limiting.apply(block));
        let loudest = output.iter().fold(0.0_f64, |most, x| most.max(x.abs()));
        assert!(loudest <= CEILING, "{name}: reached {loudest}");
        assert_eq!(
            limiting.overs, 0,
            "{name}: the final clamp did the gain's work"
        );
    }
}

/// Below full scale the output is the input delayed by the lookahead, bit for bit: the limiter
/// changes nothing that was already inside full scale.
#[test]
fn below_full_scale_it_is_only_a_delay() {
    let input: Vec<f64> = noise(3, 48_000).iter().map(|x| x * 0.999).collect();
    let mut output = input.clone();
    let mut limiting = limiter();
    in_blocks(&mut output, |block| limiting.apply(block));
    let delay = limiting.delay_in_samples();
    assert!(output[..delay].iter().all(|x| *x == 0.0));
    assert_eq!(&output[delay..], &input[..input.len() - delay]);

    // And at exactly full scale, which is inside it.
    let mut edge = vec![CEILING, -CEILING, 0.5, CEILING];
    edge.resize(BLOCK, 0.0);
    let mut limiting = limiter();
    let mut output = edge.clone();
    limiting.apply(&mut output);
    assert_eq!(&output[delay..], &edge[..BLOCK - delay]);
}

/// The latency is the lookahead, rounded to whole samples.
#[test]
fn the_delay_is_the_lookahead() {
    let limiting = limiter();
    assert_eq!(
        limiting.delay_in_samples(),
        whole((LOOKAHEAD_MILLISECONDS / 1000.0 * RATE).round())
    );
}

/// A peak leaves at exactly full scale, not below it: the gain reaches what the peak needs and no
/// further.
#[test]
fn a_peak_is_brought_to_full_scale_and_no_lower() {
    let mut signal = vec![0.0; BLOCK];
    signal[100] = 2.0;
    signal[300] = -3.5;
    let mut limiting = limiter();
    limiting.apply(&mut signal);
    let delay = limiting.delay_in_samples();
    assert!(
        (signal[100 + delay] - 1.0).abs() < 1e-12,
        "{}",
        signal[100 + delay]
    );
    assert!(
        (signal[300 + delay] + 1.0).abs() < 1e-12,
        "{}",
        signal[300 + delay]
    );
    assert_eq!(limiting.overs, 0, "the final clamp did the gain's work");
}

/// The attack is a ramp as long as the lookahead, not a step: a steady tone that jumps to four
/// times full scale has its gain lowered by at most one window's share of the reduction per
/// sample.
#[test]
fn the_gain_ramps_down_rather_than_stepping() {
    let samples = 9_600;
    let input: Vec<f64> = (0..samples)
        .map(|index| {
            let time = count_to_f64(index) / RATE;
            let level = if index < 4_800 { 0.5 } else { 4.0 };
            // A tone whose peaks are all far from zero crossings would still pass; a slow tone is
            // used so the gain can be read off nearly every sample.
            level * (std::f64::consts::TAU * 50.0 * time).sin() + level * 0.01
        })
        .collect();
    let mut output = input.clone();
    let mut limiting = limiter();
    in_blocks(&mut output, |block| limiting.apply(block));
    let delay = limiting.delay_in_samples();
    let window = delay + 1;
    let mut gains = Vec::new();
    for index in delay..samples {
        let source = input[index - delay];
        if source.abs() > 0.1 {
            gains.push(output[index] / source);
        } else {
            gains.push(f64::NAN);
        }
    }
    let lowest = gains
        .iter()
        .filter(|g| !g.is_nan())
        .fold(1.0_f64, |most, g| most.min(*g));
    assert!(lowest < 0.3, "the tone was never limited: {lowest}");
    let largest_fall = gains
        .windows(2)
        .filter(|pair| !pair[0].is_nan() && !pair[1].is_nan())
        .map(|pair| pair[0] - pair[1])
        .fold(0.0_f64, f64::max);
    let share = (1.0 - lowest) / count_to_f64(window);
    assert!(
        largest_fall <= share * 1.000_001,
        "the gain fell by {largest_fall} in one sample, against {share}"
    );
}

/// Once the peaks stop, the gain comes back at the release time constant, reaches exactly 1, and
/// from then on the output is the input delayed, bit for bit, as if nothing had been limited.
///
/// Sixteen different bursts, because whether rounding in the running average leaves it a hair
/// above or below 1 differs from one signal to the next, and a hair below would never be exact.
#[test]
fn after_the_peaks_it_returns_to_a_plain_delay() {
    for seed in 0..16 {
        one_burst_and_its_release(seed);
    }
}

fn one_burst_and_its_release(seed: u64) {
    let seconds = 3.0;
    let samples = whole(seconds * RATE);
    let mut input: Vec<f64> = noise(seed, samples).iter().map(|x| x * 0.8).collect();
    for sample in &mut input[1_000..2_000] {
        *sample *= 10.0;
    }
    let mut output = input.clone();
    let mut limiting = limiter();
    in_blocks(&mut output, |block| limiting.apply(block));
    let delay = limiting.delay_in_samples();

    // The gain comes back at the release time constant: one time constant after the burst has
    // left the window, the gain's distance below 1 is about 1/e of what it was.
    let gains = |from: usize, to: usize| {
        (from..to)
            .filter(|at| input[at - delay].abs() > 0.2)
            .map(|at| output[at] / input[at - delay])
            .collect::<Vec<f64>>()
    };
    let window = delay + 1;
    let freed = 2_000 + delay + window;
    let deepest = gains(freed - 2 * window, freed)
        .into_iter()
        .fold(1.0_f64, f64::min);
    let constant = whole(RELEASE_MILLISECONDS / 1000.0 * RATE);
    let later = gains(freed + constant, freed + constant + 200);
    let later = later.iter().sum::<f64>() / count_to_f64(later.len());
    let fraction = (1.0 - later) / (1.0 - deepest);
    assert!(
        (fraction - (-1.0_f64).exp()).abs() < 0.05,
        "seed {seed}: one release time constant on, the gain had come back to {fraction:.3} of \
         its reduction"
    );

    // The release falls to within a millionth of 1 in ln(1e7) time constants from a gain of 0.1.
    let settled = 2_000 + delay + whole(RELEASE_MILLISECONDS / 1000.0 * RATE * 1e7_f64.ln());
    assert!(settled + 1_000 < samples);
    assert!(
        output[settled..] == input[settled - delay..samples - delay],
        "seed {seed}: the output was not the delayed input once the release was over"
    );
    // And before that it really was limiting.
    #[expect(
        clippy::float_cmp,
        reason = "any change at all to a sample shows the gain acted on it"
    )]
    let limited = output[2_000..settled]
        .iter()
        .zip(&input[2_000 - delay..settled - delay])
        .any(|(out, source)| out != source);
    assert!(limited, "seed {seed}: the burst was never limited");
}

/// Both channels take one gain, so a peak in one does not move the stereo image: a loud right
/// channel lowers the quiet left by the same factor.
#[test]
fn both_channels_take_one_gain() {
    let mut left: Vec<f64> = noise(13, 4_800).iter().map(|x| x * 0.25).collect();
    let mut right: Vec<f64> = noise(17, 4_800).iter().map(|x| x * 6.0).collect();
    let (left_in, right_in) = (left.clone(), right.clone());
    let mut limiting = limiter();
    for (left, right) in left.chunks_mut(BLOCK).zip(right.chunks_mut(BLOCK)) {
        limiting.apply_to_both(left, right);
    }
    let delay = limiting.delay_in_samples();
    let mut compared = 0;
    for index in delay..left.len() {
        let (l, r) = (left_in[index - delay], right_in[index - delay]);
        if l.abs() > 0.05 && r.abs() > 0.05 && right[index].abs() < CEILING {
            let left_gain = left[index] / l;
            let right_gain = right[index] / r;
            assert!(
                (left_gain - right_gain).abs() < 1e-9,
                "sample {index}: left {left_gain}, right {right_gain}"
            );
            compared += 1;
        }
    }
    assert!(compared > 1_000, "only {compared} samples compared");
    #[expect(
        clippy::float_cmp,
        reason = "any change at all to a sample shows the gain acted on it"
    )]
    let lowered = left.iter().zip(&left_in).any(|(out, source)| out != source);
    assert!(lowered, "the quiet left channel was never lowered");
}

/// Going from stereo back to mono, the right channel's last samples are still in its delay line.
/// The limiter says so until the two channels have been alike for the length of the lookahead,
/// and a mono block after that starts from both lines holding the same samples.
#[test]
fn the_right_channel_is_carried_until_it_matches_the_left() {
    let mut limiting = limiter();
    let delay = limiting.delay_in_samples();
    assert!(
        !limiting.right_differs(),
        "a new limiter has nothing to carry"
    );

    let mut left = noise(19, BLOCK);
    let mut right = noise(23, BLOCK);
    limiting.apply_to_both(&mut left, &mut right);
    assert!(limiting.right_differs());

    // Alike for one sample short of the lookahead: still carried.
    let mut left = noise(29, delay - 1);
    let mut right = left.clone();
    limiting.apply_to_both(&mut left, &mut right);
    assert!(limiting.right_differs());

    // One more alike sample, and the two delay lines hold the same samples.
    let mut left = vec![0.25];
    let mut right = vec![0.25];
    limiting.apply_to_both(&mut left, &mut right);
    assert!(!limiting.right_differs());

    // Mono now, then stereo again: the right line is taken from the left, so the first stereo
    // block's right channel begins with the mono samples still in the delay.
    let mono = noise(31, BLOCK);
    let mut played = mono.clone();
    limiting.apply(&mut played);
    let mut left = vec![0.0; BLOCK];
    let mut right = vec![0.0; BLOCK];
    limiting.apply_to_both(&mut left, &mut right);
    assert_eq!(&left[..delay], &mono[BLOCK - delay..]);
    assert_eq!(&right[..delay], &mono[BLOCK - delay..]);
}
