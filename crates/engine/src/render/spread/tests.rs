//! Tests for keyboard spread.

use super::{Spread, apply, place_of};
use crate::op::Key;
use crate::test_support::{count_to_f64, largest_step, peak_of, root_mean_square as rms};

/// The tolerance table for keyboard spread.
///
/// Each entry carries the date of the measurement or reasoning it came from.
mod bounds {
    /// The furthest from the centre the keyboard's ends may sit at the default spread, as
    /// `(R - L) / (R + L)` of the two channels' RMS levels.
    ///
    /// A chosen figure (2026-11-04): no more than a third of the way from the centre to a side,
    /// where the default places the keyboard's ends, with rounding allowed.
    pub(super) const FURTHEST_FROM_CENTRE_WHERE_IT_OPENS: f64 = 1.0 / 3.0 + 1e-12;

    /// The most a note at either end of the keyboard may rise in power through two loudspeakers
    /// against the centre, in dB, at the default spread.
    ///
    /// Reasoned from the pan law on 2026-11-04 as 0.458 dB; the test measures it.
    pub(super) const LOUDER_AT_THE_ENDS_WHERE_IT_OPENS_DB: f64 = 0.46;

    /// The same at full width. Reasoned from the pan law on 2026-11-04 as 3.010 dB.
    pub(super) const LOUDER_AT_THE_ENDS_AT_FULL_WIDTH_DB: f64 = 3.02;

    /// The most the two channels, summed and halved, may differ from the mono sum, as a fraction of
    /// the mono sum's peak.
    ///
    /// Rounding only (reasoned on 2026-11-04): `(m - d) + (m + d)` is `2m` to within the last bit
    /// of each addition. It is not bit for bit, so the guarantee is equality to within rounding.
    pub(super) const MONO_SUM_DIFFERS_BY: f64 = 1e-15;

    /// The largest step between consecutive samples while the spread is switched between off and
    /// the default every block, as a multiple of the mono signal's own largest step.
    ///
    /// Reasoned on 2026-11-04: between off and the default, each channel is the mono signal times
    /// at most 4/3, so its steps can be at most 4/3 of the mono signal's, plus the ramp across the
    /// block.
    pub(super) const SWEEP_STEP_AGAINST_THE_SOUND: f64 = 1.4;

    /// The same, switched between off and full width, where a channel reaches twice the mono
    /// signal. Reasoned the same way, on 2026-11-04.
    pub(super) const FULL_SWEEP_STEP_AGAINST_THE_SOUND: f64 = 2.05;
}

/// A steady sine at 0.3 of full scale, as a block of the mono sum.
fn a_tone(samples: usize) -> Vec<f64> {
    (0..samples)
        .map(|index| (count_to_f64(index) * 0.05).sin() * 0.3)
        .collect()
}

/// A key from its MIDI number.
fn key(number: u8) -> Key {
    Key::new(number).expect("key numbers in these tests are within 0 to 127")
}

/// One note at a key, through the spread at a fixed setting: the left and right channels.
fn one_note(key: Key, spread: Spread) -> (Vec<f64>, Vec<f64>) {
    let mono = a_tone(4_096);
    let weighted: Vec<f64> = mono.iter().map(|value| value * place_of(key)).collect();
    let mut left = mono;
    let mut right = vec![0.0; left.len()];
    apply(&mut left, &mut right, &weighted, spread, spread);
    (left, right)
}

/// At the default spread, keys sampled from 0 to 127 sit within a third of the way from the centre
/// to a side, measured on the two channels' RMS levels, with the rise in power within its bound;
/// keys below the middle sit left and keys above it right.
#[test]
fn the_ends_of_the_keyboard_stay_near_the_middle() {
    let (lowest, highest) = (Key::LOWEST_ON_A_PIANO, Key::HIGHEST_ON_A_PIANO);
    for key in [key(0), lowest, key(36), key(60), key(84), highest, key(127)] {
        let (left, right) = one_note(key, Spread::OPENS_AT);
        let key = key.get();
        let (l, r) = (rms(&left), rms(&right));
        let place = (r - l) / (r + l);
        let centre = rms(&a_tone(4_096));
        let louder = 10.0 * ((l * l + r * r) / (2.0 * centre * centre)).log10();
        println!(
            "key {key:>3}: left {l:.4}, right {r:.4}, place {place:+.4}, louder by {louder:.3} dB"
        );
        assert!(
            place.abs() <= bounds::FURTHEST_FROM_CENTRE_WHERE_IT_OPENS,
            "key {key} sits {place:+.4} from the centre, past the bound"
        );
        assert!(
            louder <= bounds::LOUDER_AT_THE_ENDS_WHERE_IT_OPENS_DB,
            "key {key} is {louder:.3} dB louder through two loudspeakers than in the centre"
        );
        if key < 64 {
            assert!(place < 0.0, "key {key} is low and must sit to the left");
        } else if key > 65 {
            assert!(place > 0.0, "key {key} is high and must sit to the right");
        }
    }
    // The lowest key reaches the bound exactly, so the test is not passed by a spread that does
    // nothing.
    let (left, right) = one_note(lowest, Spread::OPENS_AT);
    let place = (rms(&right) - rms(&left)) / (rms(&right) + rms(&left));
    assert!(
        (place + 1.0 / 3.0).abs() < 1e-9,
        "the lowest key sits a third to the left"
    );
}

/// At full width the keyboard's ends are hard left and right: the lowest key is silent on the right
/// and the highest silent on the left, and the rise in power through two loudspeakers is within its
/// bound.
#[test]
fn at_the_full_width_the_ends_are_hard_to_each_side() {
    let centre = rms(&a_tone(4_096));
    for (key, silent_side) in [
        (Key::LOWEST_ON_A_PIANO, "right"),
        (Key::HIGHEST_ON_A_PIANO, "left"),
    ] {
        let (left, right) = one_note(key, Spread::WIDEST);
        let key = key.get();
        let (l, r) = (rms(&left), rms(&right));
        let louder = 10.0 * ((l * l + r * r) / (2.0 * centre * centre)).log10();
        println!(
            "key {key:>3} at the full width: left {l:.4}, right {r:.4}, louder by {louder:.3} dB"
        );
        let silent = if silent_side == "right" {
            &right
        } else {
            &left
        };
        assert!(
            silent.iter().all(|v| v.abs() < 1e-15),
            "key {key} at the full width must leave the {silent_side} side silent"
        );
        assert!(louder <= bounds::LOUDER_AT_THE_ENDS_AT_FULL_WIDTH_DB);
    }
}

/// The two channels summed and halved equal the mono sum to within rounding, for a chord across the
/// keyboard, at fixed spreads of 0, 0.5 and 1 and over ramps between settings.
#[test]
fn the_two_sides_sum_to_the_mono_sound() {
    let samples = 4_096;
    let keys = [24, 43, 60, 67, 79, 100].map(key);
    let mut mono = vec![0.0; samples];
    let mut weighted = vec![0.0; samples];
    for (number, key) in keys.into_iter().enumerate() {
        for (index, (mono, weighted)) in mono.iter_mut().zip(&mut weighted).enumerate() {
            let value = (count_to_f64(index) * 0.013 * count_to_f64(number + 1)).sin() * 0.2;
            *mono += value;
            *weighted += value * place_of(key);
        }
    }
    let peak = peak_of(&mono);
    for (from, to) in [(0.0, 0.0), (0.0, 1.0), (0.5, 0.5), (1.0, 1.0), (1.0, 0.2)] {
        let mut left = mono.clone();
        let mut right = vec![0.0; samples];
        apply(
            &mut left,
            &mut right,
            &weighted,
            Spread::nearest(from),
            Spread::nearest(to),
        );
        let worst = (0..samples)
            .map(|index| (f64::midpoint(left[index], right[index]) - mono[index]).abs())
            .fold(0.0_f64, f64::max);
        println!("spread {from} to {to}: the mono sum differs by at most {worst:e}");
        assert!(worst <= bounds::MONO_SUM_DIFFERS_BY * peak);
    }
}

/// Off, both channels equal the mono sum bit for bit, here for a note at the lowest key.
#[test]
fn off_puts_every_note_in_the_centre() {
    let (left, right) = one_note(Key::LOWEST_ON_A_PIANO, Spread::OFF);
    let mono = a_tone(4_096);
    for index in 0..mono.len() {
        assert_eq!(left[index].to_bits(), mono[index].to_bits());
        assert_eq!(right[index].to_bits(), mono[index].to_bits());
    }
}

/// Changing the spread while a note sounds produces no click. The spread is switched between off
/// and the default, and between off and full width, at every 64-sample block, on a note at the
/// lowest key, and each channel's largest step is bounded against the mono signal's own.
#[test]
fn moving_the_spread_makes_no_click() {
    for (top, bound) in [
        (Spread::OPENS_AT, bounds::SWEEP_STEP_AGAINST_THE_SOUND),
        (Spread::WIDEST, bounds::FULL_SWEEP_STEP_AGAINST_THE_SOUND),
    ] {
        thrown_between_nothing_and(top, bound);
    }
}

fn thrown_between_nothing_and(top: Spread, bound: f64) {
    let block = 64;
    let blocks = 64;
    let mono = a_tone(block * blocks);
    let own_step = largest_step(&mono);
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut was = Spread::OFF;
    for number in 0..blocks {
        let now = if number % 2 == 0 { top } else { Spread::OFF };
        let part = &mono[number * block..(number + 1) * block];
        let weighted: Vec<f64> = part
            .iter()
            .map(|v| v * place_of(Key::LOWEST_ON_A_PIANO))
            .collect();
        let mut l = part.to_vec();
        let mut r = vec![0.0; block];
        apply(&mut l, &mut r, &weighted, was, now);
        left.extend(l);
        right.extend(r);
        was = now;
    }
    for (name, side) in [("left", &left), ("right", &right)] {
        let step = largest_step(side);
        println!(
            "spread to {:.3}, {name}: largest step {step:.5} against the sound's own {own_step:.5}, \
             {:.3} times",
            top.get(),
            step / own_step
        );
        assert!(step <= own_step * bound);
    }
}

/// A non-finite spread is off, and one outside 0 to 1 is clamped to the nearer end.
#[test]
fn a_spread_that_is_not_a_number_is_off() {
    assert_eq!(Spread::nearest(f64::NAN), Spread::OFF);
    assert_eq!(Spread::nearest(f64::INFINITY), Spread::OFF);
    assert_eq!(Spread::nearest(-3.0), Spread::OFF);
    assert_eq!(Spread::nearest(7.0), Spread::WIDEST);
    assert!(Spread::OFF.changes_nothing());
    assert!(!Spread::nearest(0.01).changes_nothing());
}
