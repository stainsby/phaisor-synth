//! The chorus through the whole signal path, `ST.PLAY.18`: absent when off, two channels when
//! on, reached through a change of patch, cheap, and never louder.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::render::Quality;

use super::{
    A_BLOCK_LASTS, BLOCK, built_at, fastest_block, note_on, peak, plain_tone, player_for,
    tolerances,
};
use crate::play::Player;
use crate::sound::Sound;

/// The near-sine at the raw setting `player_for` builds at, so that a change of patch carrying it
/// changes nothing but what the test changes.
fn plain_at_raw() -> Sound {
    Sound {
        quality: Quality::Raw,
        ..Sound::one_operator(plain_tone())
    }
}

/// How far apart the two channels get once the delayed copy has arrived: the largest difference
/// between them past the first half second of a note played at the stream's start, over sixty
/// blocks. A player with no second channel fails, because a chorus switched on must make one.
fn how_far_the_sides_differ(player: &mut Player) -> f64 {
    player.apply(note_on(60, 100), 0);
    let mut block = vec![0.0; BLOCK];
    let mut widest = 0.0_f64;
    for index in 0..60u64 {
        player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
        let right = player
            .right_side()
            .expect("switched on, there is a second channel");
        // Past the first half second, so the delayed copy has arrived and this measures the
        // effect rather than its onset.
        if index > 47 {
            for (one, other) in block.iter().zip(right.iter()) {
                widest = widest.max((one - other).abs());
            }
        }
    }
    widest
}

/// With the chorus off the signal path produces one channel, and the output the path produces
/// with no chorus in it: a chorus switched on and then off again, once its own ramp and the
/// limiter's delay have passed, leaves the output bit for bit what it is on an instrument whose
/// chorus was never on, with no second channel.
///
/// `ST.PLAY.18`'s first criterion, through the whole signal path. A build without the chorus cannot
/// be compared against, so the instrument is compared with itself: had switching the chorus off
/// left anything in the path, a delay, a filter or a gain, the two would differ. Two players that
/// both had the chorus off throughout would show only that the player is deterministic.
#[test]
fn with_the_chorus_off_the_sound_path_is_what_it_always_was() {
    // At the setting `player_for` builds at, so that switching the chorus is the only change: a
    // change of sound carries its oversampling setting, and the one player changed would otherwise
    // move to the default setting and differ from the other for that reason alone.
    let sound = plain_at_raw();
    let on = Sound {
        chorus: ChorusMode::Two,
        ..sound
    };
    let mut plain = player_for(&sound);
    let mut switched = player_for(&sound);
    plain.apply(note_on(60, 100), 0);
    switched.apply(note_on(60, 100), 0);
    let mut block = vec![0.0; BLOCK];
    let (mut was, mut now) = (Vec::new(), Vec::new());
    let mut differed = false;
    for index in 0..48u64 {
        let at = index * BLOCK as u64;
        if index == 4 {
            switched.change_sound(&on, at);
        } else if index == 12 {
            switched.change_sound(&sound, at);
        }
        plain.fill_without_reading_messages(&mut block, at);
        was.extend_from_slice(&block);
        switched.fill_without_reading_messages(&mut block, at);
        now.extend_from_slice(&block);
        differed |= was.last() != now.last();
    }
    assert!(
        differed,
        "switched on, the chorus changed nothing, so this compares nothing"
    );
    // The chorus eases off over about a fifth of a second and then leaves the path exactly: from
    // block 31 here, nineteen blocks after it was switched off. Compared from block 32.
    let settled = 32 * BLOCK;
    assert!(
        was[settled..] == now[settled..],
        "with the chorus switched off again not one sample may differ, and some did"
    );
    assert!(
        switched.right_side().is_none(),
        "with the chorus off there is no second channel at all"
    );
}

/// Switched on, the chorus gives two channels that differ: at both chorus settings, after the
/// first half second, left and right differ by more than 0.001.
///
/// `ST.PLAY.18`'s third criterion through the whole signal path rather than through the effect
/// alone, and the check that the setting reaches the output, a recurring class of defect.
#[test]
fn switched_on_the_sound_path_produces_two_sides() {
    for setting in [ChorusMode::One, ChorusMode::Two] {
        let widest = how_far_the_sides_differ(&mut player_for(&Sound {
            chorus: setting,
            ..Sound::one_operator(plain_tone())
        }));
        println!(
            "through the whole signal path, chorus {}: the two sides differ by up to {widest:.4}",
            setting.name()
        );
        assert!(
            widest > 0.001,
            "at chorus {} the two sides must differ, and the most they differed by was {widest}",
            setting.name()
        );
    }
}

/// The chorus works when turned on through a patch change, the only way a player turns it on.
///
/// The instrument opens with it off and the interface hands over a whole new patch whenever a
/// control moves, so every chorus a player hears arrives this way and never through the
/// constructor. A setting can work through the constructor and fail on this path, so it is
/// asserted here rather than assumed.
#[test]
fn a_chorus_turned_on_after_the_instrument_opened_still_chorused() {
    let sound = plain_at_raw();
    let mut player = player_for(&sound);
    player.change_sound(
        &Sound {
            chorus: ChorusMode::Two,
            ..sound
        },
        0,
    );
    let widest = how_far_the_sides_differ(&mut player);
    println!("chorus turned on after the instrument opened: the sides differ by up to {widest:.4}");
    assert!(
        widest > 0.001,
        "a chorus turned on after the instrument opened must chorus, and the sides differed by \
         {widest}"
    );
}

/// The chorus costs less than 2% of a block's duration at every oversampling setting, with sixteen
/// notes sounding.
///
/// `ST.PLAY.18`'s sixth criterion, a chorus that is cheap in CPU. It compares a block rendered
/// with the chorus on against the same block with it off, at every oversampling setting, with
/// sixteen notes sounding, the arrangement every other cost in this project is measured at.
///
/// The bound, [`tolerances::AN_EFFECT_COSTS_AT_MOST_OF_A_BLOCK`], is a regression guard, not a
/// guarantee about any host: real-time performance is measured by the benchmark in
/// `crates/tooling`, on the machine the instrument is to play on.
///
/// It bounds the chorus's cost as a share of the block's duration, which decides whether the
/// instrument keeps up: a block of 512 samples at 48 kHz lasts 10.7 ms. A ratio against the
/// unchorused block is the wrong measure: the chorus costs about the same per block whatever else
/// is happening, so as a ratio it looks worst where the rest of the signal path is cheapest and the
/// instrument has most time to spare; at the raw setting an unchorused block takes about 50 µs,
/// where ordinary timing noise is large in relative terms. The ratio is printed beside the share
/// for information and not asserted. Each side is timed by [`fastest_block`].
///
/// It is timed, so it is run on its own with `--ignored --test-threads=1`: run among the other
/// tests, it times contention for the CPU rather than the chorus.
#[test]
#[ignore = "timed, so run alone: --ignored --test-threads=1"]
fn what_the_chorus_costs() {
    println!(
        "setting   with the chorus off (ms)   with it on (ms)   what it costs   of a block's time"
    );
    let mut worst = 0.0_f64;
    let mut worst_setting = "";
    for quality in Quality::ALL {
        // Built with the oversampling setting in hand, not merely written into the patch:
        // `player_for` fixes the renderer at the raw setting, so players from it would measure
        // the same setting five times under five labels.
        let built = |chorus| {
            let mut player = built_at(
                quality,
                &Sound {
                    quality,
                    chorus,
                    ..Sound::one_operator(plain_tone())
                },
            );
            for note in 60..76u8 {
                player.apply(note_on(note, 100), 0);
            }
            player
        };
        let without = fastest_block(&mut built(ChorusMode::Off));
        let with = fastest_block(&mut built(ChorusMode::Two));
        let ratio = with / without;
        // What the chorus costs as a share of the block's duration, the figure this test bounds.
        let share = (with - without) / A_BLOCK_LASTS;
        println!(
            "{:>7}  {:>23.3}  {:>16.3}  {:>13.2}x  {:>16.3}%",
            quality.name(),
            without * 1e3,
            with * 1e3,
            ratio,
            share * 100.0
        );
        if share > worst {
            worst = share;
            worst_setting = quality.name();
        }
    }
    println!(
        "the chorus costs at most {:.3}% of the time a block lasts, at the {worst_setting} setting",
        worst * 100.0
    );
    assert!(
        worst < tolerances::AN_EFFECT_COSTS_AT_MOST_OF_A_BLOCK,
        "the chorus must be cheap, and at the {worst_setting} setting it took {:.3}% of the time a \
         block lasts",
        worst * 100.0
    );
}

/// The chorus does not raise the instrument's peak: on an eight-note chord, the peak of either
/// channel with the chorus on is no higher than with it off.
///
/// A delayed copy added at the same level as the original doubles the peaks where the two agree,
/// and past full scale the device clips, heard as crackling. A delayed copy reinforces some
/// frequencies and cancels others, so a pitch bend sweeps the signal through the reinforcing ones
/// and walks the peaks through any that clip.
///
/// What is asserted is a comparison, not an absolute: the chorus must not raise the peak. At the
/// opening volume this chord peaks at about 0.50 with the chorus off, inside full scale.
#[test]
fn the_chorus_does_not_make_the_instrument_louder() {
    let base = Sound::one_operator(plain_tone());
    let mut without = 0.0_f64;
    for setting in [ChorusMode::Off, ChorusMode::One, ChorusMode::Two] {
        let sound = Sound {
            chorus: setting,
            ..base
        };
        let mut player = player_for(&sound);
        for note in [48_u8, 55, 60, 64, 67, 72, 76, 79] {
            player.apply(note_on(note, 100), 0);
        }
        let mut block = vec![0.0; BLOCK];
        let mut loudest = 0.0_f64;
        for index in 0..200u64 {
            player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
            loudest = loudest.max(peak(&block));
            if let Some(right) = player.right_side() {
                loudest = loudest.max(peak(&right[..block.len()]));
            }
        }
        println!(
            "chorus {:>6}: the loudest sample is {loudest:.3}",
            setting.name()
        );
        if setting.changes_nothing() {
            without = loudest;
        } else {
            assert!(
                loudest <= without,
                "the chorus at {} made the instrument louder — {loudest:.3} against {without:.3} \
                 with it off — and past what a device carries is heard as crackling",
                setting.name()
            );
        }
    }
}
