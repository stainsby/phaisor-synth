//! Tests for the pitch envelope, part of `CMP.ENGINE.LFO`.

use super::{
    LARGEST, LEVEL_TABLE, PitchEnvelope, PreparedPitchEnvelope, RATE_TABLE, RESTING_LEVEL, STAGES,
};
use crate::op::Moment;
use crate::test_support::moment;

/// Both DX7 tables have 100 entries with the end points the reference source gives, level 50 is a
/// zero offset, and the level table rises monotonically.
///
/// A transcription check: the two tables are 200 numbers copied from the reference source, and a
/// dropped entry would shift every entry after it.
#[test]
fn the_reference_tables_are_the_length_they_should_be() {
    assert_eq!(LEVEL_TABLE.len(), 100);
    assert_eq!(RATE_TABLE.len(), 100);
    assert_eq!(
        LEVEL_TABLE[usize::from(RESTING_LEVEL)],
        0,
        "the resting level must move the pitch nowhere at all"
    );
    assert_eq!(LEVEL_TABLE[0], -128, "the bottom of the level table");
    assert_eq!(
        LEVEL_TABLE[usize::from(LARGEST)],
        127,
        "the top of the level table"
    );
    assert_eq!(RATE_TABLE[0], 1, "the slowest rate");
    assert_eq!(RATE_TABLE[usize::from(LARGEST)], 255, "the fastest rate");
    // The level table must rise throughout: a level with a smaller pitch offset than the one below
    // it would be a transcription error.
    for pair in LEVEL_TABLE.windows(2) {
        assert!(
            pair[1] > pair[0],
            "the level table must rise everywhere, and {} follows {}",
            pair[1],
            pair[0]
        );
    }
}

/// A flat pitch envelope gives a pitch offset and a phase offset of exactly zero at every moment,
/// held or released, and both `FLAT` and the default report that they modulate nothing.
///
/// This keeps a patch with a flat pitch envelope bit-identical to the same patch without one. Exact
/// equality, not a tolerance: the renderer adds the phase offset to the operator's phase, so any
/// non-zero value would change a sample.
#[test]
fn a_sound_with_no_pitch_envelope_is_unchanged_to_the_bit() {
    let flat = PreparedPitchEnvelope::of(&PitchEnvelope::FLAT, None);
    let released = PreparedPitchEnvelope::of(&PitchEnvelope::FLAT, Some(moment(0.5)));
    for step in 0..2000 {
        let when = moment(f64::from(step) / 1000.0);
        for prepared in [&flat, &released] {
            assert_eq!(
                prepared.octaves(when).to_bits(),
                0.0f64.to_bits(),
                "a flat pitch envelope must move the pitch nowhere at {when:?}"
            );
            assert_eq!(
                prepared.phase_offset_per_hz(when).to_bits(),
                0.0f64.to_bits(),
                "a flat pitch envelope must disturb no position at {when:?}"
            );
        }
    }
    assert!(PitchEnvelope::FLAT.moves_nothing());
    assert!(PitchEnvelope::default().moves_nothing());
}

/// An envelope with every level at the resting level is flat, whatever its rates.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "flat means a pitch offset of exactly zero"
)]
fn an_envelope_that_goes_nowhere_is_flat_whatever_its_rates() {
    let envelope = PitchEnvelope::new([0, 20, 60, 99], [RESTING_LEVEL; STAGES])
        .expect("rates and levels within range are real settings");
    assert!(envelope.moves_nothing());
    assert_eq!(
        PreparedPitchEnvelope::of(&envelope, None).octaves(moment(1.0)),
        0.0
    );
}

/// A note's pitch starts at level 4, not at the resting level.
///
/// This is the DX7's behaviour, and easily missed: level 4 is both where a released note goes and
/// where a note begins. A bell patch with level 4 high starts sharp and falls.
#[test]
fn a_note_begins_where_the_last_stage_says() {
    // Level 4 two octaves up; the other levels at rest.
    let high = level_at_octaves(2.0);
    let envelope = PitchEnvelope::new(
        [0, 99, 99, 99],
        [RESTING_LEVEL, RESTING_LEVEL, RESTING_LEVEL, high],
    )
    .expect("rates and levels within range are real settings");
    let prepared = PreparedPitchEnvelope::of(&envelope, None);
    let opening = prepared.octaves(moment(0.0));
    assert!(
        (opening - super::octaves_of(high)).abs() < 1e-12,
        "a note must begin at the fourth level, and it began at {opening} octaves"
    );
}

/// The pitch reaches each segment's level and stops there without overshoot: it holds at level 3
/// and never leaves the range its levels span.
#[test]
fn each_stage_arrives_at_its_level_and_stops() {
    let up = level_at_octaves(1.0);
    let envelope = PitchEnvelope::new([70, 70, 70, 70], [up, RESTING_LEVEL, up, RESTING_LEVEL])
        .expect("rates and levels within range are real settings");
    let prepared = PreparedPitchEnvelope::of(&envelope, None);
    let target = super::octaves_of(up);

    // Long after every segment is complete, the pitch holds at level 3.
    let settled = prepared.octaves(moment(60.0));
    assert!(
        (settled - target).abs() < 1e-12,
        "the pitch must settle at the third stage's level, and it sat at {settled} octaves"
    );
    assert!(
        (prepared.octaves(moment(600.0)) - settled).abs() < 1e-12,
        "a settled pitch must not drift"
    );

    // At no point in the note does the pitch leave the range its levels span.
    for step in 0..4000 {
        let here = prepared.octaves(moment(f64::from(step) / 200.0));
        assert!(
            here >= -1e-12 && here <= target + 1e-12,
            "the pitch left the range its levels describe, reaching {here} octaves"
        );
    }
}

/// The closed-form phase offset equals the integral of the frequency ratio minus one,
/// 2^octaves − 1, to within one part in a million, with the key held and released.
///
/// The phase offset is what reaches the signal: the renderer adds it to the operator's phase, so an
/// error in it is a pitch error. The closed form is compared with a 100,000-slice numerical
/// integral of the same curve, over an envelope that rises and falls, with and without a release
/// part-way through.
///
/// A sum of this many slices of a curve this smooth is accurate to about one part in 10^10, so the
/// bound is far above the sum's own error and still tight enough to show that the two agree.
#[test]
fn the_area_it_hands_the_engine_is_the_area_under_the_pitch() {
    let up = level_at_octaves(1.5);
    let down = level_at_octaves(-2.0);
    let envelope = PitchEnvelope::new([60, 55, 65, 58], [up, down, RESTING_LEVEL, down])
        .expect("rates and levels within range are real settings");

    for released in [None, Some(moment(0.35))] {
        let prepared = PreparedPitchEnvelope::of(&envelope, released);
        let last = 2.0;
        let slices = 100_000;
        let width = last / f64::from(slices);
        // The midpoint rule, whose error is of the order of the slice width squared where no slice
        // contains a corner.
        let mut summed = 0.0;
        for slice in 0..slices {
            let middle = (f64::from(slice) + 0.5) * width;
            summed += (prepared.octaves(moment(middle)).exp2() - 1.0) * width;
        }
        let claimed = prepared.phase_offset_per_hz(moment(last));
        assert!(
            (claimed - summed).abs() <= 1e-6 * summed.abs().max(1e-6),
            "the area it hands the engine, {claimed}, is not the area under its own pitch, \
             {summed}, with the key {}",
            if released.is_some() {
                "released"
            } else {
                "held"
            }
        );
    }
}

/// The phase offset is zero at the note's onset, and moves the way the pitch offset points: it
/// rises while the pitch is above rest and falls while it is below.
///
/// Asserted on an envelope that only raises the pitch, one that only lowers it, and one that goes
/// above rest and then below, each held and released part-way. Where the pitch is within a
/// millionth of an octave of rest, either way is allowed.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the phase offset at the onset is promised to be exactly zero"
)]
fn the_area_starts_at_nothing_and_follows_the_pitch() {
    let up = level_at_octaves(1.0);
    let down = level_at_octaves(-1.5);
    let envelopes = [
        ("raises", [50, 99, 99, 99], [up, up, up, RESTING_LEVEL]),
        (
            "lowers",
            [50, 99, 99, 99],
            [down, down, down, RESTING_LEVEL],
        ),
        (
            "raises then lowers",
            [60, 55, 65, 58],
            [up, down, RESTING_LEVEL, down],
        ),
    ];
    for (name, rates, levels) in envelopes {
        let envelope = PitchEnvelope::new(rates, levels)
            .expect("rates and levels within range are real settings");
        let mut moved = [false; 2];
        for released in [None, Some(moment(0.35))] {
            let prepared = PreparedPitchEnvelope::of(&envelope, released);
            assert_eq!(prepared.phase_offset_per_hz(moment(0.0)), 0.0);
            let mut last = 0.0;
            for step in 1..2000 {
                let when = moment(f64::from(step) / 1000.0);
                let area = prepared.phase_offset_per_hz(when);
                let pitch = prepared.octaves(moment((f64::from(step) - 0.5) / 1000.0));
                if pitch > 1e-6 {
                    assert!(
                        area >= last,
                        "{name}: above rest the area must not fall, and it fell from {last} to \
                         {area} at {step} ms"
                    );
                    moved[0] = true;
                } else if pitch < -1e-6 {
                    assert!(
                        area <= last,
                        "{name}: below rest the area must not rise, and it rose from {last} to \
                         {area} at {step} ms"
                    );
                    moved[1] = true;
                }
                last = area;
            }
        }
        match name {
            "raises" => assert!(moved[0] && !moved[1], "{name} did not only rise"),
            "lowers" => assert!(moved[1] && !moved[0], "{name} did not only fall"),
            _ => assert!(moved[0] && moved[1], "{name} did not go both ways"),
        }
    }
}

/// A release part-way through a segment starts the release segment from the pitch reached, not
/// from level 3; before the release the pitch matches the held note's, and after it the pitch
/// reaches level 4.
///
/// Short notes produce this case, and a segment-by-segment envelope commonly gets it wrong: the
/// release segment does not wait for the held segments to finish.
#[test]
fn releasing_early_leaves_from_where_the_pitch_had_reached() {
    let up = level_at_octaves(2.0);
    let envelope = PitchEnvelope::new([40, 99, 99, 40], [up, up, up, RESTING_LEVEL])
        .expect("rates and levels within range are real settings");
    let held = PreparedPitchEnvelope::of(&envelope, None);
    let when = 0.2;
    let early = PreparedPitchEnvelope::of(&envelope, Some(moment(when)));

    let at_release = held.octaves(moment(when));
    assert!(
        at_release > 0.0 && at_release < super::octaves_of(up),
        "the test needs a release part-way up, and the pitch was at {at_release} octaves"
    );
    assert!(
        (early.octaves(moment(when)) - at_release).abs() < 1e-9,
        "the released note must leave from where the held one had reached"
    );
    // Up to the release, the released and held envelopes agree.
    for step in 0..200 {
        let before = moment(f64::from(step) / 1000.0);
        assert!((early.octaves(before) - held.octaves(before)).abs() < 1e-12);
    }
    // After the release, the pitch returns to level 4, here the resting level, rather than
    // continuing up.
    assert!(
        early.octaves(moment(when + 30.0)).abs() < 1e-9,
        "a released note must reach the fourth level, which here is rest"
    );
}

/// The pitch offset and phase offset at each moment are bit-identical whether moments are queried
/// forwards or backwards.
///
/// The engine computes every value from the moment alone, with no state carried between calls;
/// this asserts it for the pitch envelope.
#[test]
fn any_moment_answers_the_same_in_any_order() {
    let envelope = PitchEnvelope::new([45, 60, 30, 55], [80, 20, 60, 45])
        .expect("rates and levels within range are real settings");
    let prepared = PreparedPitchEnvelope::of(&envelope, Some(moment(0.7)));
    let moments: Vec<Moment> = (0..500)
        .map(|step| moment(f64::from(step) / 250.0))
        .collect();

    let forwards: Vec<(u64, u64)> = moments
        .iter()
        .map(|when| {
            (
                prepared.octaves(*when).to_bits(),
                prepared.phase_offset_per_hz(*when).to_bits(),
            )
        })
        .collect();
    let backwards: Vec<(u64, u64)> = moments
        .iter()
        .rev()
        .map(|when| {
            (
                prepared.octaves(*when).to_bits(),
                prepared.phase_offset_per_hz(*when).to_bits(),
            )
        })
        .collect();

    assert_eq!(
        forwards,
        backwards.into_iter().rev().collect::<Vec<_>>(),
        "asking backwards must give exactly what asking forwards gave, to the bit"
    );
}

/// A segment of no length, asked about before its start, gives the integral at its start, which is
/// nothing, rather than panicking; asked about after its start, it gives the integral of its held
/// pitch. No caller asks before a segment's start today.
#[test]
fn a_still_segment_asked_about_before_its_start_gives_nothing() {
    let held = super::Stage::of(0.5, 0.5, 40, 1.0, 0.0);
    assert_eq!(held.area_at(-0.25).to_bits(), 0.0f64.to_bits());
    assert_eq!(
        held.area_at(2.0).to_bits(),
        2.0f64.mul_add(0.5f64.exp2(), -2.0).to_bits()
    );
}

/// A rate or level above 99 is refused rather than clamped, and 99 is accepted.
#[test]
fn a_setting_outside_the_range_is_refused() {
    assert!(PitchEnvelope::new([100, 0, 0, 0], [50; STAGES]).is_none());
    assert!(PitchEnvelope::new([0; STAGES], [50, 50, 50, 200]).is_none());
    assert!(PitchEnvelope::new([99; STAGES], [99; STAGES]).is_some());
}

/// The level whose table entry is nearest a pitch offset in octaves, so that tests can state
/// offsets in octaves.
fn level_at_octaves(octaves: f64) -> u8 {
    let wanted = octaves * super::UNITS_PER_OCTAVE;
    let mut best = 0u8;
    let mut distance = f64::INFINITY;
    for level in 0..=LARGEST {
        let here = (f64::from(LEVEL_TABLE[usize::from(level)]) - wanted).abs();
        if here < distance {
            distance = here;
            best = level;
        }
    }
    best
}
