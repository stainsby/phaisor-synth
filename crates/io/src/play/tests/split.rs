//! The split keyboard, `ST.PLAY.15`: each side plays its own patch exactly as that patch alone,
//! with no seam, at any split point, through the handover, and while the point moves.

use phaisor_engine::graph::Operator;
use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoRate, PitchSensitivity};
use phaisor_engine::op::{Frequency, ModulationIndex, Tuning};
use phaisor_engine::render::{Level, Quality};

use super::{
    BLOCK, fade_samples, largest_difference, note_off, note_on, peak, plain_tone, play, player_for,
    settings, sum_of,
};
use crate::notes::{Message, Split};
use crate::perform::{BendRange, BendStep, ModAssign, ModRange, Performance, Tune};
use crate::play::Player;
use crate::sound::Sound;
use crate::test_support::{key, semitones};

/// The first sample at which two runs differ, with the two values there, for a failure message.
#[expect(
    clippy::float_cmp,
    reason = "it finds where an exact comparison failed, so it compares exactly"
)]
fn first_difference(one: &[f64], other: &[f64]) -> Option<(usize, f64, f64)> {
    one.iter()
        .zip(other)
        .position(|(a, b)| a != b)
        .map(|at| (at, one[at], other[at]))
}

/// Two plainly different patches: the near-sine, and the same an octave up.
fn two_sounds() -> (Sound, Sound) {
    // Both name the oversampling setting the players are built at. A patch naming one setting
    // handed to a player built at another makes the next patch change alter the oversampling as a
    // side effect, a difference of a few parts in a million and enough to fail a comparison meant
    // to be about something else.
    let lower = Sound {
        quality: Quality::Raw,
        ..Sound::one_operator(plain_tone())
    };
    // A transpose of an octave shows in the samples and needs no measurement to tell apart.
    let upper = Sound {
        transpose: semitones(12),
        ..lower
    };
    (lower, upper)
}

/// `sound` with the keyboard split at the key numbered `split_point`.
fn split_at(split_point: u8, sound: &Sound) -> Sound {
    Sound {
        split_point: Some(key(split_point)),
        ..*sound
    }
}

/// A player for a split keyboard, with a patch on each split and neither being crossfaded in.
fn split_player(lower: &Sound, upper: &Sound) -> Player {
    Player::with_splits(settings(lower.quality), lower, upper)
}

/// Plays one note and returns the samples.
fn one_key(player: &mut Player, note: u8, blocks: usize) -> Vec<f64> {
    player.apply(note_on(note, 100), 0);
    play(player, blocks, |_, _| {})
}

/// A key struck in the same block as `change` is made to `player`, and the same key struck on a
/// player built with `alone` by itself: the eight blocks from the key on, from each, for a test
/// that requires the two to be the same.
///
/// Both runs start with one silent block and strike the key at the same stream position. A note
/// started a block later is the same note, but comparing bit for bit requires the same start.
fn struck_after_a_change(
    player: &mut Player,
    change: impl FnOnce(&mut Player, u64),
    note: u8,
    alone: &Sound,
) -> (Vec<f64>, Vec<f64>) {
    let struck_at = BLOCK as u64;
    let mut change = Some(change);
    let mut changed = play(player, 9, |player, at| {
        if at == struck_at {
            if let Some(change) = change.take() {
                change(player, at);
            }
            player.apply(note_on(note, 100), at);
        }
    });
    let mut by_itself = play(&mut player_for(alone), 9, |player, at| {
        if at == struck_at {
            player.apply(note_on(note, 100), at);
        }
    });
    (changed.split_off(BLOCK), by_itself.split_off(BLOCK))
}

/// With the keyboard not split, every key plays the lower patch bit for bit as a player with that
/// patch alone does, whatever the upper patch is.
///
/// `ST.PLAY.15`'s first criterion, the regression case, which matters most here because the
/// split reaches further into the instrument than any other story.
#[test]
fn an_unsplit_keyboard_plays_what_it_played_before() {
    let (lower, upper) = two_sounds();
    for note in [24_u8, 48, 60, 96] {
        let mut plain = player_for(&lower);
        let alone = one_key(&mut plain, note, 8);

        // The same instrument with an upper patch and no split: the upper patch is set and must
        // reach nothing.
        let mut split = split_player(&lower, &upper);
        let together = one_key(&mut split, note, 8);
        assert!(
            alone == together,
            "with no split, key {note} must play exactly what it played before"
        );
    }
}

/// Each split plays its own patch, bit for bit as that patch alone, and a note on each split at
/// once is the sum of the two, to within 1e-12.
///
/// `ST.PLAY.15`'s second, third and fourth criteria. Compared bit for bit, because a note on one
/// split must be exactly the note that patch would play by itself.
#[test]
fn each_side_of_a_split_keyboard_plays_its_own_sound() {
    let (lower, upper) = two_sounds();
    let split_point = 60_u8;

    for (note, patch) in [(48_u8, &lower), (72_u8, &upper)] {
        let mut alone = player_for(patch);
        let by_itself = one_key(&mut alone, note, 8);
        let mut split = split_player(&split_at(split_point, &lower), &upper);
        let in_the_split = one_key(&mut split, note, 8);
        assert!(
            by_itself == in_the_split,
            "with the split point at {split_point}, key {note} must sound exactly as its own patch \
             would sound alone"
        );
    }

    // And both at once are the sum of the two, which is what "each as it would sound alone" means.
    let mut both = split_player(&split_at(split_point, &lower), &upper);
    both.apply(note_on(48, 100), 0);
    both.apply(note_on(72, 100), 0);
    let together = play(&mut both, 8, |_, _| {});
    let low = one_key(&mut player_for(&lower), 48, 8);
    let high = one_key(&mut player_for(&upper), 72, 8);
    let worst = largest_difference(&together, &sum_of(&[low, high]));
    assert!(
        worst < 1e-12,
        "a key on each side at once must be the two added, and they differ by {worst}"
    );
}

/// The same patch on both splits has no seam at the split point: keys 59, 60 and 61 are bit for
/// bit as with the split off.
///
/// `ST.PLAY.15`'s seventh criterion, its unwanted case, and what catches a split that alters the
/// sound.
#[test]
fn the_same_sound_on_both_sides_has_no_seam() {
    let sound = Sound {
        quality: Quality::Raw,
        ..Sound::one_operator(plain_tone())
    };
    for note in [59_u8, 60, 61] {
        let mut plain = player_for(&sound);
        let unsplit = one_key(&mut plain, note, 8);
        let mut split = split_player(&split_at(60, &sound), &sound);
        let across = one_key(&mut split, note, 8);
        assert!(
            unsplit == across,
            "with the same patch on both splits, key {note} must sound exactly as it does with no \
             split"
        );
    }
}

/// A split point at the very bottom or top gives one split the whole keyboard and the other none,
/// and nothing fails: at split points 0, 1 and 127, the lowest and highest keys each play their own
/// split's patch bit for bit.
///
/// `ST.PLAY.15`'s sixth criterion, its boundary case. A split point of 0 is what the split
/// control's left-hand end produces: it sits below the lowest key, so every key is upper.
#[test]
fn a_split_at_either_end_of_the_keyboard_does_not_fail() {
    let (lower, upper) = two_sounds();
    for (split_point, note, patch) in [
        (0_u8, 0_u8, &upper),
        (0, 127, &upper),
        (1, 0, &lower),
        (1, 127, &upper),
        (127, 126, &lower),
        (127, 127, &upper),
    ] {
        let mut alone = player_for(patch);
        let by_itself = one_key(&mut alone, note, 4);
        let mut split = split_player(&split_at(split_point, &lower), &upper);
        let in_the_split = one_key(&mut split, note, 4);
        assert!(
            by_itself == in_the_split,
            "with the split point at {split_point}, key {note} must sound as its own patch does \
             alone"
        );
    }
}

/// The split reaches the audio thread by the route the running instrument uses, and the right
/// split still plays: both patches, carrying the split point, are sent through the handover, and
/// each key is compared bit for bit against its split's patch played alone.
///
/// The interface's own state is not where the split is decided. Between it and the notes lies the
/// lock-free handover, which must distinguish a split point below the lowest key from no split at
/// all; confusing the two plays every key on the lower patch while the interface shows the upper
/// one. A check that stops one layer above the handover would report that as correct.
///
/// Both patches make the journey, because that is how the interface sends them.
#[test]
fn a_split_carried_over_the_handover_still_plays_the_side_it_names() {
    use crate::run::handover::carried;

    let (lower, upper) = two_sounds();
    // The split points the control offers at its two ends, and one in the middle: below the
    // lowest key, so every key is upper; at a key, so the keys either side of it differ; and no
    // split.
    for (split_point, note, patch) in [
        (Some(0_u8), 0_u8, &upper),
        (Some(0), 60, &upper),
        (Some(0), 127, &upper),
        (Some(60), 59, &lower),
        (Some(60), 60, &upper),
        (None, 60, &lower),
        (None, 127, &lower),
    ] {
        let mut alone = player_for(patch);
        let by_itself = one_key(&mut alone, note, 4);
        let received = carried(
            &Sound {
                split_point: split_point.map(key),
                ..lower
            },
            &Sound {
                split_point: split_point.map(key),
                ..upper
            },
        );
        let mut split = split_player(&received[Split::Lower], &received[Split::Upper]);
        let in_the_split = one_key(&mut split, note, 4);
        assert!(
            by_itself == in_the_split,
            "with the split point at {split_point:?} as the audio thread received it, key {note} \
             must sound as its own patch does alone"
        );
    }
}

/// Moving the split point while a note sounds leaves it bit for bit as it was, and the next key
/// obeys the new split point.
///
/// `ST.PLAY.15`'s fifth criterion, which the story calls the case that decides whether the control
/// is usable while playing. The new split point reaches the player with both splits' patches, as
/// the running instrument delivers it.
#[test]
fn moving_the_split_point_does_not_interrupt_what_is_sounding() {
    let (lower, upper) = two_sounds();
    let held = 48_u8;
    let moved_lower = split_at(36, &lower);

    // A note below the split point, then the split point moved below it: the note goes on as it
    // was.
    let run = |move_it: bool| {
        let mut player = split_player(&split_at(60, &lower), &upper);
        player.apply(note_on(held, 100), 0);
        let mut all = Vec::new();
        let mut block = vec![0.0; BLOCK];
        for index in 0..10u64 {
            let at = index * BLOCK as u64;
            if move_it && index == 4 {
                player.change_sounds(&moved_lower, &upper, at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        all
    };
    let moved = run(true);
    let still = run(false);
    let first = first_difference(&moved, &still);
    assert!(
        moved == still,
        "moving the split point must not disturb a note already sounding: first difference \
         {first:?}"
    );

    // And a key pressed afterwards obeys the new split point: the same key, now above it.
    let (after, by_the_upper) = struck_after_a_change(
        &mut split_player(&split_at(60, &lower), &upper),
        |player, at| player.change_sounds(&moved_lower, &upper, at),
        held,
        &upper,
    );
    let differs = first_difference(&after, &by_the_upper);
    assert!(
        after == by_the_upper,
        "a key pressed after the division moved must obey the new division: {differs:?}"
    );
}

/// Turning the split off while a note on the upper split sounds leaves that note bit for bit as it
/// was, held and then through its release: it goes on with the upper split's patch, and is never
/// crossfaded through the lower split's.
///
/// `ST.PLAY.15`'s fifth criterion at the end of the split control that turns the split off. The
/// setting reaches the player as the running instrument delivers it: both splits, each with its
/// own patch and the split point gone, carried over the handover and taken in one block.
#[test]
fn turning_the_split_off_does_not_interrupt_a_note_on_the_upper_split() {
    use crate::run::handover::carried;

    // Neither patch is split until it is given a split point.
    let (whole_lower, whole_upper) = two_sounds();
    let held = 72_u8;
    let (split_lower, split_upper) = (split_at(60, &whole_lower), split_at(60, &whole_upper));
    let run = |turn_off: bool| {
        let mut player = split_player(&split_lower, &split_upper);
        player.apply(note_on(held, 100), 0);
        play(&mut player, 16, |player, at| {
            if turn_off && at == 4 * BLOCK as u64 {
                let received = carried(&whole_lower, &whole_upper);
                player.change_sounds(&received[Split::Lower], &received[Split::Upper], at);
            }
            if at == 8 * BLOCK as u64 {
                player.apply(note_off(held), at);
            }
        })
    };
    let turned_off = run(true);
    let left_split = run(false);
    let first = first_difference(&turned_off, &left_split);
    assert!(
        turned_off == left_split,
        "turning the split off must not disturb a note sounding on the upper split: first \
         difference (sample, turned off, left split) {first:?}, largest {}",
        largest_difference(&turned_off, &left_split)
    );
}

/// A key struck after the split is turned off plays the lower patch, bit for bit as that patch
/// alone plays it, though the key was above the split point.
///
/// The other half of `ST.PLAY.15`'s fifth criterion at the end of the split control that turns the
/// split off: the next key obeys the new split. Delivered as the running instrument delivers it,
/// both splits carried over the handover together.
#[test]
fn a_key_struck_after_the_split_is_turned_off_plays_the_lower_patch() {
    use crate::run::handover::carried;

    let (lower, upper) = two_sounds();
    let (after, by_the_lower) = struck_after_a_change(
        &mut split_player(&split_at(60, &lower), &split_at(60, &upper)),
        |player, at| {
            let received = carried(&lower, &upper);
            player.change_sounds(&received[Split::Lower], &received[Split::Upper], at);
        },
        72,
        &lower,
    );
    assert!(
        peak(&by_the_lower) > 0.01,
        "the struck key must sound for the comparison to mean anything"
    );
    let first = first_difference(&after, &by_the_lower);
    assert!(
        after == by_the_lower,
        "a key struck after the split is turned off must play the lower patch: first difference \
         (sample, played, lower patch alone) {first:?}"
    );
}

/// A change of patch on one split while the other split's change is still crossfading leaves the
/// other split's notes as they were: a held lower note crossfading to a new lower patch is bit for
/// bit the same whether or not the upper patch changes one block into that crossfade.
///
/// Reachable only where a crossfade outlasts a block: at 48 kHz the crossfade is 144 samples, so
/// these blocks are 64 samples, as a host delivering shorter buffers than it asked for sends them.
/// The lower note has feedback, whose state is what each patch's half of a crossfade carries from
/// block to block.
#[test]
fn a_change_on_one_split_leaves_the_other_splits_crossfade_alone() {
    const SHORT: usize = 64;
    let mut lower = split_at(
        60,
        &Sound {
            quality: Quality::Raw,
            ..Sound::one_operator(plain_tone())
        },
    );
    lower.operators[0].feedback = ModulationIndex::new(0.6).expect("a real amount");
    let changed_lower = Sound {
        transpose: semitones(7),
        ..lower
    };
    let upper = Sound {
        transpose: semitones(12),
        ..lower
    };
    let changed_upper = Sound {
        transpose: semitones(19),
        ..lower
    };
    // The lower patch changes at block 20 and the upper at block 21, inside the lower crossfade.
    assert!(
        fade_samples() > SHORT,
        "the crossfade must outlast a block for the upper change to land inside it"
    );
    let run = |upper_too: bool| {
        let mut player = split_player(&lower, &upper);
        player.apply(note_on(48, 100), 0);
        let mut all = Vec::new();
        let mut block = vec![0.0; SHORT];
        for index in 0..40_u64 {
            let at = index * SHORT as u64;
            if index == 20 {
                player.change_sounds(&changed_lower, &upper, at);
            }
            if index == 21 {
                assert!(
                    player.is_easing_a_change(),
                    "the lower crossfade must still be running when the upper patch changes"
                );
                let upper_now = if upper_too { &changed_upper } else { &upper };
                player.change_sounds(&changed_lower, upper_now, at);
            }
            player.fill_without_reading_messages(&mut block, at);
            all.extend_from_slice(&block);
        }
        all
    };
    let with_upper_change = run(true);
    let without = run(false);
    let first = first_difference(&with_upper_change, &without);
    assert!(
        with_upper_change == without,
        "a change of the upper patch must leave a lower note's crossfade alone: first difference \
         (sample, with the upper change, without) {first:?}, largest {}",
        largest_difference(&with_upper_change, &without)
    );
}

/// `sound` with a second carrier at a fixed frequency, which master tuning moves and pitch bend
/// does not, and an LFO with no depth of its own, which the mod wheel opens.
fn with_a_fixed_carrier_and_an_lfo(mut sound: Sound) -> Sound {
    let second = Operator::new(2).expect("operators one to six");
    sound.algorithm = sound.algorithm.set_carrier(second, true);
    sound.operators[1].tuning = Tuning::fixed(Frequency::new(330.0).expect("a real frequency"));
    sound.operators[1].level = Level::DX7_FULL;
    sound.operators[0].amp_mod_sensitivity = AmpModSensitivity::new(2).expect("a sensitivity");
    sound.lfo = Lfo {
        rate: LfoRate::new(35).expect("a real speed"),
        pitch_sensitivity: PitchSensitivity::new(4).expect("a real sensitivity"),
        ..Lfo::STILL
    };
    sound
}

/// `sound` with these performance settings, and master tuning at `cents`.
fn tuned_to(sound: &Sound, performance: Performance, cents: i16) -> Sound {
    Sound {
        performance: Performance {
            tune: Tune::nearest(cents),
            ..performance
        },
        ..*sound
    }
}

/// `keys` struck; pitch bend and the mod wheel moved while they sound; the patches changed to
/// `lower` and `upper` in one handover, master tuning with them; the keys released.
fn bent_and_retuned(player: &mut Player, keys: &[u8], lower: &Sound, upper: &Sound) -> Vec<f64> {
    play(player, 14, |player, at| match at / BLOCK as u64 {
        0 => {
            for &key in keys {
                player.apply(note_on(key, 100), at);
            }
        }
        2 => player.apply(Message::Bend { position: 12_000 }, at),
        3 => player.apply(Message::Modulation { position: 100 }, at),
        5 => player.change_sounds(lower, upper, at),
        10 => {
            for &key in keys {
                player.apply(note_off(key), at);
            }
        }
        _ => {}
    })
}

/// The performance control settings are the instrument's, read from the lower patch: a note on
/// the upper split plays bit for bit the same whatever performance settings the upper patch
/// carries, from the player's building and through a change of setting while it sounds, with
/// pitch bend, the mod wheel and master tuning all acting on it. And it plays as the upper patch
/// does by itself under the lower patch's settings, so a split that gave the upper side some third
/// setting, the same whatever the upper patch carries, would not pass.
///
/// The interface sends the same settings on both splits; this holds the player to the rule for
/// any other caller. The upper patch has a carrier that tracks the key, which pitch bend and
/// master tuning move through the note; a carrier at a fixed frequency, which master tuning moves
/// through its phase correction; and an LFO the mod wheel opens. The two sets of settings differ
/// in every one of them, and are first shown to sound different on the upper patch by itself, so
/// that the comparison is not between two settings that change nothing. The reference for the
/// second comparison is the upper patch unsplit, so that it does not pass through the upper split.
#[test]
fn the_upper_split_plays_with_the_lower_patchs_performance_settings() {
    let instrument = Performance {
        bend_range: BendRange::new(7).expect("a real range"),
        mod_assign: ModAssign {
            pitch: true,
            amp: true,
            volume: false,
        },
        tune: Tune::nearest(30),
        ..Performance::OPENS_AT
    };
    let its_own = Performance {
        bend_on: false,
        bend_step: BendStep::new(1).expect("a real step"),
        mod_range: ModRange::new(40).expect("a real range"),
        mod_assign: ModAssign::NOTHING,
        tune: Tune::nearest(-55),
        ..Performance::OPENS_AT
    };
    let (lower, upper) = two_sounds();
    let (lower, upper) = (
        split_at(60, &lower),
        split_at(60, &with_a_fixed_carrier_and_an_lfo(upper)),
    );
    let by_itself = |performance: Performance, then: i16| {
        let sound = tuned_to(&upper, performance, performance.tune.get());
        let changed = tuned_to(&upper, performance, then);
        bent_and_retuned(&mut player_for(&sound), &[48, 72], &changed, &changed)
    };
    assert!(
        by_itself(instrument, -20) != by_itself(its_own, 65),
        "the two sets of performance settings must sound different on the upper patch for this \
         comparison to mean anything"
    );

    // The lower patch carries the instrument's settings throughout; the upper patch carries
    // `upper_performance`, and both are retuned in the change.
    let split = |upper_performance: Performance, then: i16, keys: &[u8]| {
        let mut player = split_player(
            &tuned_to(&lower, instrument, 30),
            &tuned_to(&upper, upper_performance, upper_performance.tune.get()),
        );
        bent_and_retuned(
            &mut player,
            keys,
            &tuned_to(&lower, instrument, -20),
            &tuned_to(&upper, upper_performance, then),
        )
    };
    let the_instruments = split(instrument, -20, &[48, 72]);
    let its_owns = split(its_own, 65, &[48, 72]);
    assert!(
        peak(&the_instruments) > 0.01,
        "the keys must sound for the comparison to mean anything"
    );
    let first = first_difference(&the_instruments, &its_owns);
    assert!(
        the_instruments == its_owns,
        "a note on the upper split must take the lower patch's performance settings, not the upper \
         patch's own: first difference (sample, with the lower patch's on both, with the upper \
         patch's own) {first:?}, largest {}",
        largest_difference(&the_instruments, &its_owns)
    );

    // And it plays them as the lower patch has them, at the build and after the change, not some
    // third setting the same whatever the upper patch carries: the upper key alone, with the upper
    // patch carrying its own settings, against the upper patch by itself under the lower patch's,
    // unsplit, so that the reference does not pass through the upper split.
    let under_the_lower_patchs = {
        let unsplit = Sound {
            split_point: None,
            ..upper
        };
        let changed = tuned_to(&unsplit, instrument, -20);
        bent_and_retuned(
            &mut player_for(&tuned_to(&unsplit, instrument, 30)),
            &[72],
            &changed,
            &changed,
        )
    };
    let upper_key_through_the_split = split(its_own, 65, &[72]);
    let first = first_difference(&under_the_lower_patchs, &upper_key_through_the_split);
    assert!(
        under_the_lower_patchs == upper_key_through_the_split,
        "a note on the upper split must play as the upper patch does under the lower patch's \
         performance settings: first difference (sample, by itself under the lower patch's, on \
         the upper split) {first:?}, largest {}",
        largest_difference(&under_the_lower_patchs, &upper_key_through_the_split)
    );
}
