//! Tests for the chorus. `ST.PLAY.18`.

use super::{Chorus, ChorusMode};
use crate::OutOfRange;
use crate::render::SampleRate;
use crate::test_support::{count_to_f64, largest_step, peak_of, sample_rate};

/// With equal left and right inputs, `apply_to_both` gives bit for bit what `apply` gives for one
/// channel; with different inputs, each side is chorused from its own input, so stereo width
/// already in the block is kept.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "an untouched buffer holds exactly the values written into it"
)]
fn two_sides_are_each_chorused_from_their_own() {
    for setting in [ChorusMode::One, ChorusMode::Two] {
        let mut one = Chorus::new(rate());
        let mut both = Chorus::new(rate());
        let mut apart = Chorus::new(rate());
        for block in 0..40usize {
            let dry = tone(220.0, 512, block * 512);
            let mut left_one = dry.clone();
            let mut right_one = vec![0.0; 512];
            assert!(one.apply(&mut left_one, &mut right_one, setting));
            let mut left_both = dry.clone();
            let mut right_both = dry.clone();
            assert!(both.apply_to_both(&mut left_both, &mut right_both, setting));
            assert!(left_one == left_both && right_one == right_both);
            // A right input twice the left gives a right output exactly twice the single-channel
            // one, because the chorus is linear and each side has its own delay line.
            let mut left_apart = dry.clone();
            let mut right_apart: Vec<f64> = dry.iter().map(|value| value * 2.0).collect();
            assert!(apart.apply_to_both(&mut left_apart, &mut right_apart, setting));
            assert_eq!(left_apart, left_one);
            for (doubled, single) in right_apart.iter().zip(&right_one) {
                assert!((doubled - 2.0 * single).abs() < 1e-12);
            }
        }
        // Off and faded out, both buffers are left untouched.
        let mut quiet = Chorus::new(rate());
        let mut left = vec![1.0; 64];
        let mut right = vec![2.0; 64];
        assert!(!quiet.apply_to_both(&mut left, &mut right, ChorusMode::Off));
        assert!(left.iter().all(|v| *v == 1.0) && right.iter().all(|v| *v == 2.0));
    }
}

const RATE: f64 = 48_000.0;

fn rate() -> SampleRate {
    sample_rate(RATE)
}

/// A full-scale sine, as a block of samples starting at sample `from`.
fn tone(cycles_per_second: f64, samples: usize, from: usize) -> Vec<f64> {
    (0..samples)
        .map(|at| {
            let moment = count_to_f64(from + at) / RATE;
            (std::f64::consts::TAU * cycles_per_second * moment).sin()
        })
        .collect()
}

/// Off, the chorus leaves the block unchanged bit for bit, does not write the second buffer, and
/// reports no second channel.
///
/// `ST.PLAY.18` criterion 1, the regression case.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a buffer not written to holds exactly the value it was filled with"
)]
fn off_the_chorus_changes_nothing_at_all() {
    let mut chorus = Chorus::new(rate());
    for block in 0..8usize {
        let mut left = tone(220.0, 512, block * 512);
        let untouched = left.clone();
        let mut right = vec![7.0; 512];
        let two = chorus.apply(&mut left, &mut right, ChorusMode::Off);
        assert!(!two, "off, there is no second channel to produce");
        assert!(
            left == untouched,
            "off, the block must be untouched bit for bit, and block {block} was not"
        );
        assert!(
            right.iter().all(|sample| *sample == 7.0),
            "off, the second buffer must not be written to at all"
        );
    }
}

/// With the chorus on, a steady sine gains a level modulation that the dry sine does not have: its
/// block peak varies by more than a factor of 1.2.
///
/// `ST.PLAY.18` criterion 2, measured as a varying level. The delayed copy drifts in and out of
/// phase with the dry signal, so the sum alternately reinforces and cancels, where the block peak
/// of a steady sine is constant.
#[test]
fn turned_on_a_steady_note_gains_movement() {
    for setting in [ChorusMode::One, ChorusMode::Two] {
        let mut chorus = Chorus::new(rate());
        // Four seconds: at least two sweep cycles at either setting.
        let mut loudest_over_time = Vec::new();
        let mut quietest = f64::MAX;
        let mut loudest: f64 = 0.0;
        for block in 0..375usize {
            let mut left = tone(440.0, 512, block * 512);
            let mut right = vec![0.0; 512];
            chorus.apply(&mut left, &mut right, setting);
            // The first half second is skipped: the delay lines start empty and the copy fades in,
            // which is onset rather than modulation.
            if block < 47 {
                continue;
            }
            let peak = peak_of(&left);
            loudest_over_time.push(peak);
            quietest = quietest.min(peak);
            loudest = loudest.max(peak);
        }
        let swing = loudest / quietest;
        println!(
            "{}: the sum of the note and its copy swings by {swing:.2} times between its quietest \
             and its loudest",
            setting.name()
        );
        assert!(
            swing > 1.2,
            "at setting {} a steady note must gain movement, and its loudness swung only {swing} \
             times",
            setting.name()
        );
        // The dry sine's block peak is constant, so the swing above is the chorus's and not the
        // input's.
        let steady = tone(440.0, 512 * 300, 0);
        let first = peak_of(&steady[..512]);
        let last = peak_of(&steady[512 * 299..]);
        assert!(
            (first / last - 1.0).abs() < 0.01,
            "the note itself must be steady, or this test measures the note and not the chorus"
        );
    }
}

/// With the chorus on, the left and right outputs differ by more than 0.1 at some sample.
///
/// `ST.PLAY.18` criterion 3, which distinguishes the chorus from LFO modulation. The two channels
/// are compared directly: identical channels would be thicker but not wider. Stereo width from two
/// oppositely swept delay lines is what the Juno-106 chorus is known for, and why it sounds thin
/// summed to mono.
#[test]
fn the_two_sides_are_not_the_same() {
    for setting in [ChorusMode::One, ChorusMode::Two] {
        let mut chorus = Chorus::new(rate());
        let mut widest = 0.0_f64;
        for block in 0..200usize {
            let mut left = tone(440.0, 512, block * 512);
            let mut right = vec![0.0; 512];
            chorus.apply(&mut left, &mut right, setting);
            if block < 47 {
                continue;
            }
            for (one, other) in left.iter().zip(right.iter()) {
                widest = widest.max((one - other).abs());
            }
        }
        println!(
            "{}: the two sides differ by up to {widest:.3}",
            setting.name()
        );
        assert!(
            widest > 0.1,
            "at setting {} the two sides must differ, and the most they differed by was {widest}",
            setting.name()
        );
    }
}

/// Neither any setting nor switching between settings at every block produces a click.
///
/// `ST.PLAY.18` criterion 5, measured as every click in this project is, by [`largest_step`]: the
/// largest step between consecutive samples, here of the left channel across every block.
#[test]
fn switching_between_settings_makes_no_click() {
    let mut chorus = Chorus::new(rate());
    let order = [
        ChorusMode::One,
        ChorusMode::Two,
        ChorusMode::One,
        ChorusMode::Off,
        ChorusMode::Two,
    ];
    let mut left_all = Vec::new();
    for (block, setting) in (0..600usize).zip(order.iter().cycle()) {
        let mut left = tone(220.0, 512, block * 512);
        let mut right = vec![0.0; 512];
        chorus.apply(&mut left, &mut right, *setting);
        left_all.extend(left);
    }
    let worst = largest_step(&left_all);
    // A full-scale 220 Hz sine steps by up to 0.029 per sample at this sample rate, and the sum of
    // dry signal and copy by up to twice that. A step above the bound is a click rather than the
    // signal itself.
    println!("the worst step between one sample and the next is {worst:.4}");
    assert!(
        worst < 0.2,
        "switching settings must not step the sound, and the worst step was {worst}"
    );
}

/// Switched off and on again, the chorus starts from silence rather than from what was left in the
/// delay lines.
///
/// The reverb makes the same guarantee, for the same reason: an effect switched off must leave
/// nothing to be heard when it is switched back on.
#[test]
fn switching_off_empties_the_delays() {
    let mut chorus = Chorus::new(rate());
    let mut right = vec![0.0; 512];
    // Fill the delay lines with a full-scale sine.
    for block in 0..50usize {
        let mut left = tone(440.0, 512, block * 512);
        chorus.apply(&mut left, &mut right, ChorusMode::Two);
    }
    // Switched off, the chorus goes on producing two channels until the copy has faded out, and
    // then stops touching the block. The copy's gain falls with a 20 ms time constant and passes
    // the bypass threshold after 18 blocks, about 190 ms; fifty are allowed so that the test does
    // not measure the fade's length.
    let mut settled = None;
    for block in 0..50usize {
        let mut off = tone(440.0, 512, (50 + block) * 512);
        if !chorus.apply(&mut off, &mut right, ChorusMode::Off) {
            settled = Some(block);
            break;
        }
    }
    let settled = settled.expect("switched off, the chorus must stop touching the block");
    println!("the copy had faded away after {settled} blocks");

    // Switched on again with silence in, the output must be silent, which holds only if the delay
    // lines were flushed.
    let mut quiet = vec![0.0; 512];
    chorus.apply(&mut quiet, &mut right, ChorusMode::Two);
    let loudest = quiet
        .iter()
        .chain(right.iter())
        .fold(0.0_f64, |so_far, s| so_far.max(s.abs()));
    assert!(
        loudest == 0.0,
        "silence in must give silence out after the chorus was switched off, and {loudest} came out"
    );
}

/// A setting's number is its place in `ChorusMode::ALL`: the conversions from and to `u8` are
/// inverse over the list, every setting has a name, and every number past the end is refused.
#[test]
fn every_setting_is_reachable_by_its_place() {
    for (place, setting) in (0_u8..).zip(ChorusMode::ALL) {
        assert_eq!(ChorusMode::try_from(place), Ok(setting));
        assert_eq!(u8::from(setting), place);
        assert!(!setting.name().is_empty());
    }
    for number in 3..=u8::MAX {
        assert_eq!(
            ChorusMode::try_from(number),
            Err(OutOfRange { value: number }),
            "{number} is not in the list"
        );
    }
}

/// Neither setting shifts pitch by more than 25 cents or by less than 1 cent.
///
/// A swept delay shifts pitch in proportion to its rate of change, which is sweep depth times sweep
/// rate, so the shift is computed from the settings rather than measured from the output. It is
/// this proportion that requires a faster setting to have a smaller depth. The test computes the
/// peak shift of a sine sweep, 2π × rate × depth: about 5 cents at I and 16 at II. The sweep is a
/// triangle, whose shift is ±4 × rate × depth, about 3 and 10 cents, so the upper bound is checked
/// conservatively; the triangle's shift also clears the lower bound.
#[test]
fn no_setting_moves_the_pitch_further_than_a_chorus_should() {
    // A chorus detunes slightly. 25 cents, a quarter of a semitone, is more than either setting
    // needs; past it the effect is heard as vibrato rather than chorus.
    const FURTHEST: f64 = 25.0;
    for setting in [ChorusMode::One, ChorusMode::Two] {
        let (_, depth) = setting.centre_and_depth();
        let ratio = std::f64::consts::TAU * setting.sweep_rate() * depth;
        let cents = 1200.0 * (1.0 + ratio).log2();
        println!(
            "{:>7}: the pitch moves by about {cents:.1} cents",
            setting.name()
        );
        assert!(
            cents <= FURTHEST,
            "at {} the pitch moves by {cents:.1} cents, which is a wobble rather than a chorus",
            setting.name()
        );
        assert!(
            cents > 1.0,
            "at {} the pitch barely moves at all — {cents:.1} cents — so nothing would be heard",
            setting.name()
        );
    }
}
