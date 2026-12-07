//! The level of what reaches the device: the headroom a chord is given, the opening volume, and
//! the output peak limiter that keeps everything inside full scale.

use phaisor_engine::graph::Operator;
use phaisor_engine::render::{Level, Quality};
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::Controls;

use super::{
    BLOCK, MOST_NOTES, UNTOUCHED_BY_THE_LIMITER, built_at, controls, note_off, note_on,
    ordinary_tone, peak, play,
};
use crate::play::{HEADROOM, limiter};
use crate::sound::{Sound, Volume};

/// The patch [`many_notes_together_stay_in_range`] measures the headroom on: one carrier of the
/// ordinary waveform at unity volume.
fn one_carrier_at_unity() -> Sound {
    Sound {
        volume: Volume::UNITY,
        ..Sound::one_operator(ordinary_tone())
    }
}

/// Six carriers in unison at the DX7's full output, on any waveform, at a stated volume: the
/// loudest set of Level settings there can be, which the engine divides to exactly one carrier at
/// the top of the Level dial.
fn six_in_unison(controls: Controls, volume: Volume) -> Sound {
    let mut sound = Sound {
        volume,
        ..Sound::one_operator(controls)
    };
    for which in 1..=6u8 {
        let operator = Operator::new(which).expect("operators one to six");
        sound.algorithm = sound.algorithm.set_carrier(operator, true);
        sound.operators[usize::from(which - 1)].level = Level::DX7_FULL;
    }
    sound
}

/// `notes` keys from `first`, `step` semitones apart, stopping at the top key.
fn keys_from(first: u8, step: u8, notes: usize) -> Vec<u8> {
    (0..=u8::MAX)
        .take(notes)
        .map(|offset| first.saturating_add(offset.saturating_mul(step)))
        .collect()
}

/// What these keys held at velocity 127 for this many blocks produce, both channels.
struct Held {
    /// The loudest sample the device receives.
    out: f64,
    /// The loudest sample going into the output peak limiter: the level before it.
    taken: f64,
    /// How many samples the limiter's final clamp brought back by more than rounding. Zero means
    /// the limiter's gain, not a clip, kept the output inside full scale.
    clamped: usize,
    /// Whether any block had a right channel, so that the limiter took both channels rather than
    /// one.
    two_sides: bool,
}

/// The loudest sample of either channel while these keys are held at velocity 127, over this many
/// blocks.
fn loudest_while_held(sound: &Sound, quality: Quality, keys: &[u8], blocks: u64) -> f64 {
    held(sound, quality, keys, blocks).out
}

/// [`loudest_while_held`], with the level going into the limiter and whether its clamp acted.
fn held(sound: &Sound, quality: Quality, keys: &[u8], blocks: u64) -> Held {
    let mut player = built_at(quality, sound);
    for &note in keys {
        player.apply(note_on(note, 127), 0);
    }
    let mut block = vec![0.0; BLOCK];
    let mut worst: f64 = 0.0;
    let mut two_sides = false;
    for index in 0..blocks {
        player.fill_without_reading_messages(&mut block, index * BLOCK as u64);
        worst = worst.max(peak(&block));
        if let Some(right) = player.right_side() {
            worst = worst.max(peak(&right[..BLOCK]));
            two_sides = true;
        }
    }
    Held {
        out: worst,
        taken: player.limiter.loudest_taken,
        clamped: player.limiter.overs,
        two_sides,
    }
}

/// A full chord at the opening polyphony, every note at maximum velocity, peaks within full
/// scale at unity volume without the output peak limiter acting.
///
/// The headroom decision, measured. Notes sum, so a chord reaches a level a single note never
/// does. Headroom was chosen over dividing by the number of notes, which would make a chord no
/// louder than one note. The limiter keeps whatever headroom does not catch inside full scale;
/// this asserts that a full chord at the opening polyphony, briefly held, does not need it.
///
/// Measured at `Volume::UNITY`, unity gain, which is also where the Volume control opens. It
/// checks the signal path's own headroom rule, a property of this component, not of the master
/// volume.
#[test]
fn many_notes_together_stay_in_range() {
    // Every voice of the opening polyphony filled, every note at velocity 127, over several
    // blocks, because the notes drift in and out of phase with one another and the peak is not
    // necessarily in the first one.
    let keys = keys_from(48, 1, MOST_NOTES);
    let worst = loudest_while_held(&one_carrier_at_unity(), Quality::DEFAULT, &keys, 40);
    println!(
        "a full chord at the opening polyphony ({MOST_NOTES} notes at full velocity) peaks at \
         {worst:.4} of what the sound system accepts"
    );
    assert!(
        worst < UNTOUCHED_BY_THE_LIMITER,
        "a full chord peaked at {worst}, so the output peak limiter had to act on it"
    );
}

/// The sweep behind the headroom figure, kept so the number can be checked rather than taken on
/// trust.
///
/// Notes at different pitches do not sum coherently: they drift in and out of phase, so a chord
/// is far quieter than the arithmetic worst case of every note peaking together. Scaling by one
/// over the number of voices assumes that worst case and gives up most of the available range
/// for it.
///
/// This measures what a full chord reaches, unscaled, across three voicings at the raw and the
/// default oversampling settings, reports the largest, and asserts that it stays within full
/// scale once `HEADROOM` is applied. `HEADROOM` is set from it with margin.
#[test]
fn the_sweep_behind_the_headroom_figure() {
    let mut worst: f64 = 0.0;
    let mut worst_where = String::new();

    // Raw and the default only, and few blocks each: the worst case was found at Raw, and three
    // settings by three voicings at thirty blocks cost 84 s alone, most of the suite's 90-second
    // budget. At unity volume, for the reason given on `many_notes_together_stay_in_range`.
    for quality in [Quality::Raw, Quality::DEFAULT] {
        for (name, first, step) in [
            ("a cluster", 48u8, 1u8),
            ("spread wide", 24u8, 5u8),
            ("high and close", 84u8, 1u8),
        ] {
            let keys = keys_from(first, step, MOST_NOTES);
            // Undo the headroom to read what the sum itself reaches.
            let raw = loudest_while_held(&one_carrier_at_unity(), quality, &keys, 6) / HEADROOM;
            if raw > worst {
                worst = raw;
                worst_where = format!("{name} at {quality:?}");
            }
        }
    }

    println!(
        "the largest unscaled peak a full chord reached was {worst:.3} ({worst_where}); \
         HEADROOM is {HEADROOM:.3}, which leaves the loudest chord at {:.3} of what the device \
         accepts",
        worst * HEADROOM
    );
    assert!(
        worst * HEADROOM <= 1.0,
        "with HEADROOM at {HEADROOM}, the loudest chord measured here reaches {} and would be \
         clipped even at the volume that changes nothing",
        worst * HEADROOM
    );
}

/// At the opening volume, one note and a full chord at velocity 127, briefly held, stay within
/// full scale without the output peak limiter acting, and the single note reaches at least a
/// fifth of full scale.
///
/// The mark on the Volume dial is a safe line. Across the patches in HOME, the instrument's
/// read-only bank of presets, it is asserted for six keys by
/// `six_keys_at_the_opening_volume_stay_inside_the_range` in `CMP.TOOLING`'s tests; this asserts it
/// for the signal path's own worst case.
///
/// Played on the loudest set of Level settings there can be, six carriers in unison at the DX7's
/// full output, which the engine divides to exactly one carrier at the top of the Level dial.
/// Keyboard level scaling can raise a note further, and this does not play it: its raise is not
/// divided. The single note is loud rather than faint: it peaks at 0.227 of full scale against the
/// lower bound of 0.2.
#[test]
fn the_opening_volume_keeps_a_note_and_a_full_chord_inside_the_range() {
    let loudest = |notes: usize| {
        let sound = six_in_unison(ordinary_tone(), Volume::OPENS_AT);
        loudest_while_held(&sound, Quality::DEFAULT, &keys_from(48, 1, notes), 40)
    };
    let one = loudest(1);
    println!("one note at the opening volume peaks at {one:.4} of what the device accepts");
    assert!(
        (0.2..UNTOUCHED_BY_THE_LIMITER).contains(&one),
        "a single note peaked at {one} at the opening volume"
    );
    let full = loudest(MOST_NOTES);
    println!("a full chord at the opening volume peaks at {full:.4}");
    assert!(
        full < UNTOUCHED_BY_THE_LIMITER,
        "a full chord peaked at {full} at the opening volume, so the output peak limiter had to \
         act on it"
    );
}

/// A player built at a master volume plays every block at that volume: at half, every sample of
/// a chord, held and released, is bit for bit half of what the same chord gives at unity.
///
/// A player opens at its patch's volume and ramps each block from where the last one ended, so a
/// player built with the volume setting left at unity would still start at the patch's volume and
/// only then ramp away from it, which a test of the volume's first effect passes. Half is exact in
/// binary and the volume is one multiplication, so the comparison is exact; the chord stays inside
/// the output peak limiter's ceiling, where the limiter changes nothing but the timing.
#[test]
fn a_player_built_at_a_master_volume_plays_every_block_at_it() {
    let chord = |volume: Volume| {
        let mut player = built_at(
            Quality::Raw,
            &Sound {
                volume,
                ..one_carrier_at_unity()
            },
        );
        play(&mut player, 16, |player, at| {
            for note in [48, 55, 64] {
                if at == 0 {
                    player.apply(note_on(note, 100), at);
                } else if at == 8 * BLOCK as u64 {
                    player.apply(note_off(note), at);
                }
            }
        })
    };
    let at_unity = chord(Volume::UNITY);
    let at_half = chord(Volume::new(0.5).expect("half is within the control's range"));
    assert!(
        (0.01..UNTOUCHED_BY_THE_LIMITER).contains(&peak(&at_unity)),
        "the chord at unity must sound and stay below the limiter's ceiling: it peaked at {}",
        peak(&at_unity)
    );
    let differs = at_unity
        .iter()
        .zip(&at_half)
        .position(|(unity, half)| (unity * 0.5).to_bits() != half.to_bits());
    assert!(
        differs.is_none(),
        "at half the master volume every sample must be half the sample at unity: the first that \
         is not is sample {differs:?}, block {:?}",
        differs.map(|sample| sample / BLOCK)
    );
}

/// Nothing the device receives exceeds full scale, whatever the controls are set to: the output
/// peak limiter holds it there, on two channels and on one.
///
/// Played where the output is loudest: sixteen keys in a close cluster from C3 on the loudest set
/// of Level settings, six carriers in unison, with the Volume at the top of its travel, held for a
/// second. Twice: with the reverb at its largest wet mix and room size and at full width, so the
/// limiter takes two channels; and dry with no keyboard spread, so the output is one channel and
/// the limiter takes it by its own path. In each, the level going into the limiter is past full
/// scale, which shows the limiter was needed; the output goes no further than full scale; and the
/// limiter's gain held it there, not its final clamp. The same cluster at the opening volume with
/// the reverb off reached 1.480 by one second before the limiter, measured on 2026-11-30.
#[test]
fn nothing_the_device_receives_exceeds_full_scale() {
    let loudest = six_in_unison(
        ordinary_tone(),
        Volume::new(Volume::LOUDEST).expect("the top of the Volume control"),
    );
    let keys: Vec<u8> = (48..64).collect();
    for (what, reverb, two_sides) in [
        (
            "with the reverb at its largest",
            ReverbSettings::nearest(1.0, 1.0).with_width(1.0),
            true,
        ),
        ("dry, on one channel", ReverbSettings::OFF, false),
    ] {
        let sound = Sound { reverb, ..loudest };
        // A second at 48 kHz in blocks of 512.
        let held = held(&sound, Quality::DEFAULT, &keys, 94);
        println!(
            "sixteen keys at the top of every level control, {what}, go into the limiter at {:.3} \
             and leave it at {:.12}",
            held.taken, held.out
        );
        assert_eq!(
            held.two_sides, two_sides,
            "{what}: the output was not on the number of channels this case is for"
        );
        assert!(
            held.taken > limiter::CEILING,
            "{what}: only {} went into the limiter, so it was never needed and this proves nothing",
            held.taken
        );
        assert!(
            held.out <= limiter::CEILING,
            "{what}: the device would receive {}, past full scale",
            held.out
        );
        assert_eq!(
            held.clamped, 0,
            "{what}: the limiter's final clamp did its gain's work"
        );
    }
}

/// The waveform with the highest crest factor found, at the top of the Level dial, stays within
/// full scale at the opening volume as one note at every key of an 88-key keyboard, without the
/// output peak limiter acting.
///
/// The renderer's own output exceeds full scale here. The engine's
/// `at_the_top_of_the_level_dial_nothing_adds_gain_beyond_the_level` measures it,
/// and found these controls, crest factor 5.747 on its grid. This measures what reaches the
/// device after this component's `HEADROOM`, on the loudest set of Level settings, at the raw and
/// the default oversampling settings. A chord at the top of the Level dial goes past full scale,
/// and the output peak limiter holds it there: `nothing_the_device_receives_exceeds_full_scale`.
#[test]
fn the_highest_crest_waveform_at_the_top_of_the_level_dial_stays_inside_the_range_on_one_note() {
    let sound = six_in_unison(controls(0.0, [0.9, 0.3, 0.9]), Volume::OPENS_AT);
    let mut worst = (0.0_f64, String::new());
    for key in 21_u8..=108 {
        for quality in [Quality::Raw, Quality::DEFAULT] {
            let loudest = loudest_while_held(&sound, quality, &[key], 40);
            if loudest > worst.0 {
                worst = (loudest, format!("key {key}, {quality:?}"));
            }
        }
    }
    println!(
        "one note of the highest-crest waveform at the top of the Level dial peaks at {:.4} ({})",
        worst.0, worst.1
    );
    assert!(
        worst.0 < UNTOUCHED_BY_THE_LIMITER,
        "one note peaked at {:.4} ({}), so the output peak limiter had to act on it",
        worst.0,
        worst.1
    );
}
