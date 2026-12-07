//! Stereo other than the chorus, through the whole signal path: keyboard spread and the stereo
//! reverb, `ST.PLAY.26`.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::op::Key;
use phaisor_engine::render::Quality;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::{Controls, Unit};

use super::{
    A_BLOCK_LASTS, BLOCK, built_at, fastest_block, largest_step, note_off, note_on, peak,
    plain_tone, player_for, samples_in, tolerances,
};
use crate::convert::count_to_f64;
use crate::play::Player;
use crate::sound::Sound;

const LOWEST_KEY: u8 = Key::LOWEST_ON_A_PIANO.get();
const HIGHEST_KEY: u8 = Key::HIGHEST_ON_A_PIANO.get();

/// A chord spread across the keyboard, so that the reverb's input is not one narrow-band tone.
const CHORD: [u8; 4] = [36, 55, 64, 83];

/// The near-sine with the stereo settings given, at the raw setting `player_for` builds at, so
/// that a change of patch to it changes the stereo settings and nothing else.
fn a_sound(spread: Spread, reverb: ReverbSettings, chorus: ChorusMode) -> Sound {
    Sound {
        reverb,
        quality: Quality::Raw,
        chorus,
        spread,
        ..Sound::one_operator(plain_tone())
    }
}

/// The left and right channels a player produced, block by block, with a hook run before each
/// block, and the count of mono blocks. Where the player produced mono, the right channel is a copy
/// of the left, as the device makes it.
fn both_sides(
    player: &mut Player,
    blocks: u64,
    mut before: impl FnMut(u64, &mut Player),
) -> (Vec<f64>, Vec<f64>, usize) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut one_channel = 0;
    let mut block = vec![0.0; BLOCK];
    for index in 0..blocks {
        before(index, player);
        player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
        left.extend_from_slice(&block);
        if let Some(other) = player.right_side() {
            right.extend_from_slice(&other[..BLOCK]);
        } else {
            right.extend_from_slice(&block);
            one_channel += 1;
        }
    }
    (left, right, one_channel)
}

/// Strikes `note` at velocity 100.
fn press(player: &mut Player, note: u8, at: u64) {
    player.apply(note_on(note, 100), at);
}

/// The root mean square of a run of samples.
fn rms(samples: &[f64]) -> f64 {
    (samples.iter().map(|v| v * v).sum::<f64>() / count_to_f64(samples.len())).sqrt()
}

/// The pan position of a left and right channel, `(R - L) / (R + L)` of their RMS levels: -1 hard
/// left, 0 the centre, +1 hard right.
fn place(left: &[f64], right: &[f64]) -> f64 {
    let (l, r) = (rms(left), rms(right));
    (r - l) / (r + l)
}

/// The interaural cross-correlation of two channels: the largest absolute normalised correlation
/// over every lag of one against the other up to 1 ms either way, as in `CMP.ENGINE.REVERB`'s
/// tests.
fn interaural(left: &[f64], right: &[f64]) -> f64 {
    let reach = samples_in(0.001);
    let size =
        (left.iter().map(|v| v * v).sum::<f64>() * right.iter().map(|v| v * v).sum::<f64>()).sqrt();
    // The later channel's samples from `lag` on, against the earlier one's from its start.
    let lagged = |early: &[f64], late: &[f64], lag: usize| {
        let sum: f64 = early.iter().zip(&late[lag..]).map(|(a, b)| a * b).sum();
        (sum / size).abs()
    };
    (0..=reach)
        .map(|lag| lagged(left, right, lag))
        .chain((1..=reach).map(|lag| lagged(right, left, lag)))
        .fold(0.0_f64, f64::max)
}

/// With keyboard spread, the reverb and the chorus all off, the output is mono, copied by the
/// device to both its channels, so the two are identical, and bit for bit the mono output the
/// instrument produces without them.
#[test]
fn with_spread_off_and_the_room_dry_both_channels_are_the_same() {
    let mut plain = player_for(&Sound::one_operator(plain_tone()));
    let mut set = player_for(&a_sound(Spread::OFF, ReverbSettings::OFF, ChorusMode::Off));
    let chord = |_: u64, _: &mut Player| {};
    for player in [&mut plain, &mut set] {
        for note in [LOWEST_KEY, 60, HIGHEST_KEY] {
            press(player, note, 0);
        }
    }
    let (was, _, _) = both_sides(&mut plain, 20, chord);
    let (left, right, one_channel) = both_sides(&mut set, 20, chord);
    assert_eq!(one_channel, 20, "nothing on: one channel in every block");
    assert!(left == right && left == was);

    // Switched on and back off, the output returns to mono once the spread has ramped back to the
    // centre and the output peak limiter's delay has played out the right channel's last samples.
    let mut moved = player_for(&a_sound(
        Spread::WIDEST,
        ReverbSettings::OFF,
        ChorusMode::Off,
    ));
    press(&mut moved, LOWEST_KEY, 0);
    let off = a_sound(Spread::OFF, ReverbSettings::OFF, ChorusMode::Off);
    let (_, _, one_channel) = both_sides(&mut moved, 6, |index, player| {
        if index == 2 {
            player.change_sound(&off, index * BLOCK as u64);
        }
    });
    assert_eq!(
        one_channel, 2,
        "two sides while on and easing off, one more while the limiter's delay empties, then one"
    );
}

/// The left and right RMS levels of a note at one key, measured on the output, and its pan
/// position.
fn measured_place(key: u8, spread: Spread) -> (f64, f64, f64) {
    let mut player = player_for(&a_sound(spread, ReverbSettings::OFF, ChorusMode::Off));
    press(&mut player, key, 0);
    let (left, right, _) = both_sides(&mut player, 40, |_, _| {});
    let (left, right) = (&left[10 * BLOCK..], &right[10 * BLOCK..]);
    (rms(left), rms(right), place(left, right))
}

/// At the opening keyboard spread, the ends of the keyboard stay near the centre, measured on the
/// output: the lowest key to the left and the highest to the right, each within the bound. At full
/// spread the ends are hard to each side. The levels are printed in dBFS for the record.
#[test]
fn spread_at_its_widest_keeps_the_ends_near_the_middle() {
    for key in [LOWEST_KEY, 36, 60, 84, HIGHEST_KEY] {
        let (l, r, place) = measured_place(key, Spread::OPENS_AT);
        println!(
            "key {key:>3}: left {:+.2} dBFS, right {:+.2} dBFS, {:.2} dB apart, place {place:+.4}",
            20.0 * l.log10(),
            20.0 * r.log10(),
            20.0 * (r / l).log10()
        );
        assert!(place.abs() <= tolerances::FURTHEST_FROM_CENTRE);
        if key == LOWEST_KEY {
            assert!(place < -0.3, "the lowest key is to the left where it opens");
        }
        if key == HIGHEST_KEY {
            assert!(
                place > 0.3,
                "the highest key is to the right where it opens"
            );
        }
    }
    for key in [LOWEST_KEY, HIGHEST_KEY] {
        let (l, r, place) = measured_place(key, Spread::WIDEST);
        println!("key {key:>3} at the full width: left {l:.6}, right {r:.6}, place {place:+.4}");
        let far = if key == LOWEST_KEY { r } else { l };
        assert!(
            far / (l + r) <= tolerances::FAR_SIDE_AT_FULL_WIDTH,
            "key {key} is not hard to its side"
        );
    }
}

/// The mono sum of the two channels, halved, is the output with spread off: across a chord
/// spanning the keyboard, a change of patch part-way that crossfades one setting to another, and
/// the release, so the fades are covered too.
#[test]
fn the_mono_sum_of_a_spread_chord_is_the_sound_it_always_was() {
    let other = Controls {
        interior: Unit::new(0.35).expect("a control setting from 0 to 1"),
        ..plain_tone()
    };
    let keys = [LOWEST_KEY, 40, 60, 67, 88, HIGHEST_KEY];
    let run = |spread: Spread| {
        let mut player = player_for(&a_sound(spread, ReverbSettings::OFF, ChorusMode::Off));
        for key in keys {
            press(&mut player, key, 0);
        }
        let changed = Sound {
            quality: Quality::Raw,
            spread,
            ..Sound::one_operator(other)
        };
        both_sides(&mut player, 40, |index, player| {
            let at = index * BLOCK as u64;
            if index == 8 {
                player.change_sound(&changed, at);
            }
            if index == 20 {
                for key in keys {
                    player.apply(note_off(key), at);
                }
            }
        })
    };
    let (mono, _, _) = run(Spread::OFF);
    for spread in [Spread::nearest(0.5), Spread::WIDEST] {
        let (left, right, _) = run(spread);
        assert!(left != right, "spread on, the two sides must differ");
        let worst = left
            .iter()
            .zip(&right)
            .zip(&mono)
            .map(|((l, r), m)| ((l + r) / 2.0 - m).abs())
            .fold(0.0_f64, f64::max);
        println!(
            "spread {}: the mono sum differs from the output with it off by at most {:e} of its \
             peak",
            spread.get(),
            worst / peak(&mono)
        );
        assert!(worst <= tolerances::MONO_SUM_DIFFERS_BY * peak(&mono));
    }
}

/// Moving the spread while notes sound makes no click: switched between off and its opening value
/// every block, and between off and full spread, on a low and a high note held together.
#[test]
fn moving_the_spread_while_notes_sound_makes_no_click() {
    for (top, bound) in [
        (Spread::OPENS_AT, tolerances::SWEEP_STEP_AGAINST_THE_SOUND),
        (
            Spread::WIDEST,
            tolerances::FULL_SWEEP_STEP_AGAINST_THE_SOUND,
        ),
    ] {
        thrown_while_notes_sound(top, bound);
    }
}

fn thrown_while_notes_sound(top: Spread, bound: f64) {
    let held = |player: &mut Player| {
        press(player, LOWEST_KEY, 0);
        press(player, HIGHEST_KEY, 0);
    };
    let mut still = player_for(&a_sound(Spread::OFF, ReverbSettings::OFF, ChorusMode::Off));
    held(&mut still);
    let (sound, _, _) = both_sides(&mut still, 40, |_, _| {});
    let own = largest_step(&sound[4 * BLOCK..]);
    let mut moved = player_for(&a_sound(Spread::OFF, ReverbSettings::OFF, ChorusMode::Off));
    held(&mut moved);
    let (left, right, _) = both_sides(&mut moved, 40, |index, player| {
        let spread = if index % 2 == 0 { top } else { Spread::OFF };
        player.change_sound(
            &a_sound(spread, ReverbSettings::OFF, ChorusMode::Off),
            index * BLOCK as u64,
        );
    });
    for (name, side) in [("left", &left), ("right", &right)] {
        let step = largest_step(&side[4 * BLOCK..]);
        println!(
            "spread to {:.3}, {name}: largest step {step:.5} against {own:.5} with the spread \
             still, {:.3} times",
            top.get(),
            step / own
        );
        assert!(step <= own * bound);
    }
}

/// The reverb through the signal path is stereo according to its width, and its mono sum is never
/// louder than the mono reverb: with spread and chorus off and the reverb on, there are two
/// channels; the left is the mono reverb; at zero width the right is the same, bit for bit; the
/// tails' correlation falls as the width grows and is lowest at full width; and at every width the
/// two tails summed and halved have no more energy, and no higher peak, than the left's.
#[test]
fn the_room_through_the_sound_path_is_stereo_and_no_louder_in_mono() {
    let mut was = f64::INFINITY;
    for width in [0.0, 0.5, 1.0] {
        let correlation = the_room_at_a_width(width);
        assert!(
            correlation < was,
            "the correlation must fall as the width grows"
        );
        was = correlation;
    }
    assert!(was.abs() <= tolerances::ROOM_SIDES_CORRELATE_AT_MOST);
}

/// One run of the reverb at a width, its assertions, and the correlation of its two tails.
fn the_room_at_a_width(width: f64) -> f64 {
    let room = ReverbSettings::nearest(1.0, 0.7).with_width(width);
    let play = |reverb: ReverbSettings| {
        let mut player = player_for(&a_sound(Spread::OFF, reverb, ChorusMode::Off));
        for key in CHORD {
            press(&mut player, key, 0);
        }
        both_sides(&mut player, 120, |index, player| {
            if index == 10 {
                for key in CHORD {
                    player.apply(note_off(key), index * BLOCK as u64);
                }
            }
        })
    };
    let (dry, _, _) = play(ReverbSettings::OFF);
    let (left, right, one_channel) = play(room);
    assert_eq!(one_channel, 0, "the room on makes two sides in every block");
    let wet_left: Vec<f64> = left.iter().zip(&dry).map(|(w, d)| w - d).collect();
    let wet_right: Vec<f64> = right.iter().zip(&dry).map(|(w, d)| w - d).collect();
    let wet_mono: Vec<f64> = wet_left
        .iter()
        .zip(&wet_right)
        .map(|(l, r)| (l + r) / 2.0)
        .collect();
    if width == 0.0 {
        assert!(left == right, "at no width both channels are identical");
    }
    // The left channel is the mono reverb, at every width.
    let (mono_room, _, _) = play(room.with_width(0.0));
    assert!(left == mono_room, "the left side is the room it always was");
    let correlation = interaural(&wet_left, &wet_right);
    println!(
        "width {width}: the room's two sides correlate at {correlation:.3}; the mono sum of the \
         room is {:+.2} dB against one room",
        20.0 * (rms(&wet_mono) / rms(&wet_left)).log10()
    );
    assert!(rms(&wet_mono) <= rms(&wet_left));
    assert!(peak(&wet_mono) <= peak(&wet_left));
    correlation
}

/// Spread and chorus together keep both: the chorus still modulates the two channels against each
/// other, and the lowest key is still to the left.
#[test]
fn spread_and_the_chorus_together_keep_both() {
    for chorus in [ChorusMode::One, ChorusMode::Two] {
        let play = |spread: Spread| {
            let mut player = player_for(&a_sound(spread, ReverbSettings::OFF, chorus));
            press(&mut player, LOWEST_KEY, 0);
            both_sides(&mut player, 80, |_, _| {})
        };
        let (left, right, _) = play(Spread::OPENS_AT);
        let (chorus_left, chorus_right, _) = play(Spread::OFF);
        let held = 40 * BLOCK..left.len();
        let spread = place(&left[held.clone()], &right[held.clone()]);
        let unspread = place(&chorus_left[held.clone()], &chorus_right[held]);
        println!(
            "chorus {} with the lowest key: place {spread:+.4} spread, {unspread:+.4} not spread",
            chorus.name()
        );
        assert!(
            spread < unspread - 0.2,
            "the spread is kept under the chorus"
        );
        assert!(spread.abs() <= tolerances::FURTHEST_FROM_CENTRE + 0.05);
        assert!(left.iter().chain(&right).all(|v| v.is_finite()));
    }
}

/// The CPU cost of keyboard spread and the stereo reverb, as a fraction of the block's duration,
/// with sixteen notes sounding at every oversampling setting.
///
/// Timed, so it is run on its own with `--ignored --test-threads=1`, beside the chorus's own cost
/// test, whose name it begins with so that one filter selects both. It measures as that test
/// does, by [`fastest_block`].
#[test]
#[ignore = "timed, so run alone: --ignored --test-threads=1"]
fn what_the_chorus_costs_beside_the_spread_and_the_stereo_room() {
    let mut worst = 0.0_f64;
    println!("setting   both off (ms)   spread widest and room on (ms)   of a block's time");
    for quality in Quality::ALL {
        let built = |spread: Spread, reverb: ReverbSettings| {
            let mut player = built_at(
                quality,
                &Sound {
                    quality,
                    ..a_sound(spread, reverb, ChorusMode::Off)
                },
            );
            for note in 60..76u8 {
                press(&mut player, note, 0);
            }
            player
        };
        let without = fastest_block(&mut built(Spread::OFF, ReverbSettings::OFF));
        let with = fastest_block(&mut built(
            Spread::WIDEST,
            ReverbSettings::nearest(0.5, 0.5),
        ));
        let share = (with - without) / A_BLOCK_LASTS;
        println!(
            "{:>7}  {:>13.3}  {:>31.3}  {:>16.3}%",
            quality.name(),
            without * 1e3,
            with * 1e3,
            share * 100.0
        );
        worst = worst.max(share);
    }
    println!(
        "the spread and the stereo room cost at most {:.3}% of the time a block lasts",
        worst * 100.0
    );
    assert!(worst < tolerances::AN_EFFECT_COSTS_AT_MOST_OF_A_BLOCK);
}
