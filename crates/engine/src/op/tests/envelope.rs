//! The envelope generator, `CAP.ENGINE.OP.STRENGTH`: the DX7's four rates and four levels.

use super::{CLICK_BOUND, REFERENCE_ENVELOPE_BOUND, REFERENCE_FASTEST_FALL_BOUND, envelope, rate};
use crate::convert::whole_count;
use crate::op::envelope::fall_units_per_block;
use crate::op::{
    Envelope, Key, PreparedEnvelope, RateScaling, envelope_level, seconds_between, tail_after,
    time_to_settle,
};
use crate::test_support::{count_to_f64, moment, pitch, unit};

/// Envelopes across the whole range of rates and levels, for sweeping.
fn envelopes_across_the_whole_range() -> Vec<Envelope> {
    let speeds = [0u8, 25, 50, 75, 99];
    let levels = [0.0, 0.25, 0.6, 1.0];
    let mut out = Vec::new();
    for first in speeds {
        for second in speeds {
            for &settled in &levels {
                for last in speeds {
                    out.push(envelope(
                        [1.0, settled, settled, 0.0],
                        [first, second, 99, last],
                    ));
                }
            }
        }
    }
    // A few that do not simply rise to full and fall to zero, so that rising segments in the
    // middle of an envelope are swept too.
    out.push(envelope([0.2, 0.9, 0.5, 0.0], [40, 30, 55, 45]));
    out.push(envelope([0.05, 0.4, 1.0, 0.3], [60, 20, 35, 55]));
    out.push(envelope([1.0, 0.0, 1.0, 0.0], [50, 50, 50, 50]));
    out
}

/// The envelope level stays within 0 to 1 at every moment sampled, held and released, for every
/// envelope swept.
#[test]
fn strength_never_leaves_nothing_to_everything() {
    let envelopes = envelopes_across_the_whole_range();
    let mut checked = 0usize;
    for envelope in &envelopes {
        // Held, and released at several points, including before the first segment finishes.
        let releases = [None, Some(0.0005), Some(0.005), Some(0.5), Some(5.0)];
        for release in releases {
            for step in 0..400 {
                let at = f64::from(step) * 0.05;
                let value = envelope_level(envelope, moment(at), release.map(moment));
                assert!(
                    (0.0..=1.0).contains(&value),
                    "strength was {value} at {at}s for {envelope:?} released at {release:?}"
                );
                checked += 1;
            }
        }
    }
    println!(
        "{checked} strength values checked across {} envelopes",
        envelopes.len()
    );
}

/// After key release the envelope level reaches exactly zero and never rises again, so a note
/// always ends, for every envelope whose level 4 is zero.
///
/// An envelope whose level 4 is above zero holds there, as on the DX7, and such a patch sounds
/// until it is stopped, which is a property of the patch rather than a fault.
#[test]
#[expect(clippy::float_cmp, reason = "silence is a level of exactly zero")]
fn a_released_note_reaches_silence_and_stays_there() {
    for envelope in envelopes_across_the_whole_range() {
        if envelope.levels[3].get() > 0.0 {
            continue;
        }
        let released_at = 3.0;
        let ends_at = released_at + tail_after(&envelope, moment(released_at));
        // Exactly at the end, and well beyond it.
        for at in [ends_at, ends_at + 0.001, ends_at + 60.0, ends_at + 3600.0] {
            let value = envelope_level(&envelope, moment(at), Some(moment(released_at)));
            assert_eq!(
                value, 0.0,
                "a released note must reach exactly silence, and gave {value} at {at}s for \
                 {envelope:?}"
            );
        }
        // It never rises after release.
        let mut previous = f64::INFINITY;
        let mut step = released_at;
        while step <= ends_at {
            let value = envelope_level(&envelope, moment(step), Some(moment(released_at)));
            assert!(
                value <= previous + 1e-12,
                "strength rose after release, from {previous} to {value}, for {envelope:?}"
            );
            previous = value;
            step += (ends_at - released_at).max(1e-6) / 200.0;
        }
    }
}

/// A note released during its attack decays to silence from the level it reached.
///
/// Short notes produce this case, and a segment-by-segment envelope commonly gets it wrong, by
/// waiting for the first segment to finish or by jumping to the sustain level before releasing.
#[test]
#[expect(clippy::float_cmp, reason = "silence is a level of exactly zero")]
fn a_note_cut_short_still_ends_in_silence() {
    // A slow attack, so that there is time to release during it.
    let shape = envelope([1.0, 0.5, 0.5, 0.0], [20, 30, 99, 40]);
    let arrival = seconds_between(unit(0.0), unit(1.0), rate(20));
    let released = arrival * 0.25;
    let reached = envelope_level(&shape, moment(released), Some(moment(released)));
    println!("released {released}s into a {arrival}s arrival, having reached {reached}");
    assert!(
        reached > 0.0 && reached < 1.0,
        "a note cut a quarter of the way into its arrival should be part way up, and was {reached}"
    );

    // It ends, at the moment the engine's own release time gives.
    let tail = tail_after(&shape, moment(released));
    let after = envelope_level(&shape, moment(released + tail), Some(moment(released)));
    assert_eq!(after, 0.0, "a note cut short must still reach silence");

    // It never exceeds the level it reached: it falls from there, not from full level and not
    // from the sustain level.
    let mut step = released;
    while step <= released + tail {
        let value = envelope_level(&shape, moment(step), Some(moment(released)));
        assert!(
            value <= reached + 1e-12,
            "a released note rose above what it had reached: {value} against {reached}"
        );
        step += tail / 500.0;
    }
}

/// No step in envelope level between consecutive samples at 44.1 kHz exceeds the click bound,
/// for every envelope swept, held and released.
///
/// The bound is `CLICK_BOUND` in the tolerance table. A linear segment moves at one rate
/// throughout, so a floor on its time would also be a floor on its step; an exponential decay of
/// the same length steps several times harder at its start. The engine therefore stretches a
/// segment until its steepest point is within the bound, and this test asserts the bound itself.
#[test]
fn strength_moves_smoothly() {
    let samples_per_second = 44_100.0;
    let mut worst = 0.0f64;
    let mut worst_where = String::new();
    for envelope in envelopes_across_the_whole_range() {
        for release in [None, Some(0.5)] {
            let mut previous = envelope_level(&envelope, moment(0.0), release.map(moment));
            for step in 1..4_000 {
                let at = f64::from(step) / samples_per_second;
                let value = envelope_level(&envelope, moment(at), release.map(moment));
                let jump = (value - previous).abs();
                if jump > worst {
                    worst = jump;
                    worst_where = format!("{envelope:?} released at {release:?}, at {at}s");
                }
                previous = value;
            }
        }
    }
    println!("the largest step between samples was {worst}, at {worst_where}");
    assert!(
        worst <= CLICK_BOUND,
        "the largest step between samples was {worst} of the tone's level, above the click \
         bound of {CLICK_BOUND}. A sounding note stepped by enough to be heard as a click."
    );
}

/// The same envelope and moment give the same envelope level, bit for bit.
#[test]
fn the_same_envelope_gives_the_same_strength() {
    for envelope in envelopes_across_the_whole_range() {
        for step in 0..200 {
            let at = moment(f64::from(step) * 0.017);
            let once = envelope_level(&envelope, at, Some(moment(1.0)));
            let twice = envelope_level(&envelope, at, Some(moment(1.0)));
            assert_eq!(once.to_bits(), twice.to_bits());
        }
    }
}

/// A note begins at a level within the click bound, reaches level 1 at the end of its attack,
/// settles at level 3, and does not drift afterwards.
///
/// It does not begin at exact silence, as on the DX7, which jumps a rising envelope to about 50 dB
/// below full before it rises. Reproducing that jump is part of why an attack is not a decay in
/// reverse. The jump is inaudible: about 0.003 of full level, against the click bound of 0.015 62.
#[test]
fn a_note_begins_quietly_and_reaches_full_strength() {
    let shape = envelope([1.0, 0.6, 0.4, 0.0], [45, 40, 35, 50]);
    let opening = envelope_level(&shape, moment(0.0), None);
    println!("a note begins at {opening} of full strength");
    assert!(
        opening <= CLICK_BOUND,
        "a note began at {opening} of full strength, a step that would be heard as a click"
    );
    let arrival = seconds_between(unit(0.0), unit(1.0), rate(45));
    let at_full = envelope_level(&shape, moment(arrival), None);
    assert!(
        (at_full - 1.0).abs() < 1e-9,
        "the first stage should end at full strength, and gave {at_full}"
    );
    let settled = envelope_level(&shape, moment(time_to_settle(&shape)), None);
    assert!(
        (settled - 0.4).abs() < 1e-9,
        "the third stage should end at the settled level, and gave {settled}"
    );
    let later = envelope_level(&shape, moment(30.0), None);
    assert_eq!(
        settled.to_bits(),
        later.to_bits(),
        "a held note must not drift after it has settled"
    );
}

/// Every decay is linear in dB: the envelope level falls by the same factor in each equal
/// interval, and does not fall by the same amount, as a decay linear in amplitude would.
///
/// A decay linear in amplitude cannot do this at any rate. Measured on the DX7 reference, its
/// decays fit a straight line in dB with a coefficient of 1.000000 at every rate tested.
#[test]
fn a_fall_is_straight_in_decibels() {
    for setting in [10u8, 25, 40, 55] {
        let shape = envelope([1.0, 1.0, 1.0, 0.0], [99, 99, 99, setting]);
        let released = 0.5;
        let whole = tail_after(&shape, moment(released));
        let value = |part: f64| {
            envelope_level(
                &shape,
                moment(released + whole * part),
                Some(moment(released)),
            )
        };
        // Three equal intervals of the decay, well clear of both ends.
        let (a, b, c, d) = (value(0.1), value(0.3), value(0.5), value(0.7));
        let (first, second, third) = (a / b, b / c, c / d);
        println!(
            "speed {setting}: the strength fell by factors of {first:.6}, {second:.6}, {third:.6} \
             over three equal stretches"
        );
        assert!(
            (first - second).abs() < 1e-6 && (second - third).abs() < 1e-6,
            "a fall must lose the same fraction in each equal stretch, and lost {first}, {second} \
             and {third} at speed {setting}"
        );
        // And it is not linear in amplitude, which would lose the same amount in each interval.
        let straight = ((a - b) - (c - d)).abs();
        assert!(
            straight > 1e-3,
            "the fall lost nearly the same amount in each stretch: it is linear in amplitude, \
             which a DX7 decay is not"
        );
    }
}

/// An attack is not a decay in reverse, which an implementation is likely to assume.
///
/// Measured on the DX7 reference, its attack fits a straight line in dB with a coefficient of
/// about 0.947 and a straight line in amplitude with about 0.903: close to linear in both and
/// exactly linear in neither.
#[test]
fn a_rise_is_not_a_fall_reversed() {
    let setting = 40u8;
    let rising = envelope([1.0, 1.0, 1.0, 0.0], [setting, 99, 99, setting]);
    let arrival = seconds_between(unit(0.0), unit(1.0), rate(setting));
    let released = 0.5;
    let falling = tail_after(&rising, moment(released));

    let mut worst: f64 = 0.0;
    for step in 1..40 {
        let part = f64::from(step) / 40.0;
        let up = envelope_level(&rising, moment(arrival * part), None);
        // The decay read backwards: its level at the same fraction of its duration from its end.
        let down = envelope_level(
            &rising,
            moment(released + falling * (1.0 - part)),
            Some(moment(released)),
        );
        worst = worst.max((up - down).abs());
    }
    println!("the largest gap between the rise and the fall read backwards was {worst}");
    assert!(
        worst > 0.05,
        "the rise and the reversed fall agreed to within {worst}, which means the rise is being \
         treated as a fall in reverse. The reference instrument's is not."
    );
}

/// One rate table serves decay and release: the same rate takes the same time over the same fall
/// in level, whether the key is held or released.
#[test]
fn one_speed_table_serves_both_falls() {
    for setting in [15u8, 35, 55, 75] {
        // The same fall, from full level to a fifth, in both segments.
        let while_held = seconds_between(unit(1.0), unit(0.2), rate(setting));
        // Released: the same fall, after key release.
        let after = envelope([1.0, 1.0, 1.0, 0.2], [99, 99, 99, setting]);
        let once_up = tail_after(&after, moment(0.5));
        println!("speed {setting}: {while_held:.6}s while held, {once_up:.6}s after release");
        assert!(
            (while_held - once_up).abs() < 1e-12,
            "the same speed must give the same fall in both, and gave {while_held} and {once_up} \
             at setting {setting}"
        );
    }
}

/// The slowest rate takes more than 40 s for a full decay, the fastest no longer than its bound,
/// and no rate is slower than the one below it.
///
/// The rates are the DX7's, so the question is whether the ends of the range still reach as far
/// once the click bound has stretched the fastest.
#[test]
fn the_shortest_and_longest_settings_span_the_reference_range() {
    let whole = |setting: u8| seconds_between(unit(1.0), unit(0.0), rate(setting));
    let slowest = whole(0);
    let fastest = whole(99);
    println!(
        "a full fall takes {slowest:.3}s at the slowest setting and {fastest:.6}s at the fastest"
    );
    assert!(
        slowest > 40.0,
        "the slowest setting should take the better part of a minute to fall, and took {slowest}s"
    );
    assert!(
        fastest <= REFERENCE_FASTEST_FALL_BOUND,
        "the fastest full fall took {fastest}s, above the {REFERENCE_FASTEST_FALL_BOUND}s this \
         engine may take once the click bound has stretched it"
    );
    // The rates are in order: none is slower than the one below it.
    for setting in 1..=99u8 {
        assert!(
            whole(setting) <= whole(setting - 1) + 1e-12,
            "setting {setting} was slower than the one below it, so the ladder is not in order"
        );
    }
}

/// The click bound the engine enforces and the one this table records are the same number.
#[test]
#[expect(clippy::float_cmp, reason = "the two must be one number, to the bit")]
fn the_engine_and_the_tolerance_table_hold_one_click_bound() {
    assert_eq!(
        crate::op::CLICK_BOUND,
        CLICK_BOUND,
        "the engine floors its segments against one click bound and this table asserts another"
    );
}

/// This engine's envelope matches the DX7 reference renderer's to within the bound, in dB, at
/// settings where neither floor applies.
///
/// The envelopes are judged against the DX7 by measurement rather than by ear. The traces are
/// captured output from the reference renderer, kept in `op/reference-envelopes.txt` so that the
/// test needs nothing built.
///
/// The gap is in dB, not in envelope level, because decay is linear in dB: a tenth of a dB matters
/// as much at the quiet end as at the loud end, and a bound on level would be met trivially by
/// anything quiet.
#[test]
fn the_reference_envelope_is_matched_within_tolerance() {
    // One block of the DX7's envelope, by which the comparison is aligned; see below.
    const ONE_BLOCK: f64 = 64.0 / 44_100.0;
    let traces = include_str!("../reference-envelopes.txt");
    // Full level in the DX7 reference's own dB scale, and its floor.
    let top = 90.3090_f64;
    let bottom = 0.3763_f64;
    let held_for = 1.5_f64;

    let mut worst = 0.0f64;
    let mut worst_where = String::new();
    let mut compared = 0usize;
    for line in traces.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        assert!(
            parts.len() == 4 || parts.len() == 5,
            "a trace line has four columns, or five with an output level: {line}"
        );
        // The operator's output level, 99 where a line does not give one. The reference runs its
        // envelope with the output level already included, so the trace is of the operator's
        // output; this engine's envelope level is relative to the operator's own full level, so it
        // is multiplied by the output level's gain to compare. Above 19 that gain halves for every
        // eight steps below 99, as in the DX7's own table.
        let output: u8 = parts
            .get(4)
            .map_or(99, |n| n.parse().expect("an output level"));
        assert!(
            output >= 20,
            "the traces use output levels where the rule above holds"
        );
        let written = (f64::from(output) - 99.0) / 8.0;
        let written = written.exp2();
        let speeds: Vec<u8> = parts[0]
            .split(',')
            .map(|n| n.parse().expect("a speed"))
            .collect();
        let levels: Vec<u8> = parts[1]
            .split(',')
            .map(|n| n.parse().expect("a level"))
            .collect();
        let at: f64 = parts[2].parse().expect("a moment");
        let theirs: f64 = parts[3].parse().expect("a reading in decibels");

        let shape = Envelope {
            levels: [0, 1, 2, 3].map(|which| unit(reference_level(levels[which]))),
            rates: [0, 1, 2, 3].map(|which| rate(speeds[which])),
            // The captured traces were taken with no keyboard rate scaling, so this comparison is
            // against the DX7's unscaled envelope.
            scaling: RateScaling::NONE,
        };
        // Shifted by one DX7 block, as alignment rather than allowance. The DX7 recomputes its
        // envelope once per block and reports the value after stepping, so the reading labelled
        // `at` is its level at `at` plus one block. This engine computes the moment it is asked
        // about. Without the shift, the comparison would measure the difference in when the two
        // are read.
        let read_at = at + ONE_BLOCK;
        let released = if read_at > held_for {
            Some(moment(held_for))
        } else {
            None
        };
        let ours = PreparedEnvelope::with_output_level(&shape, released, written)
            .level_at(moment(read_at))
            * written;
        // Both sides in dB below full level, with the reference's own floor as silence.
        let ours_db = if ours <= 0.0 {
            bottom - top
        } else {
            (20.0 * ours.log10()).max(bottom - top)
        };
        let theirs_db = theirs - top;
        let gap = (ours_db - theirs_db).abs();
        if gap > worst {
            worst = gap;
            worst_where = format!("speeds {} levels {} at {at}s", parts[0], parts[1]);
        }
        compared += 1;
    }
    println!(
        "{compared} moments compared against the reference instrument; the largest gap was \
         {worst:.4} decibels, at {worst_where}"
    );
    assert!(
        worst <= REFERENCE_ENVELOPE_BOUND,
        "the envelope was {worst} decibels from the reference instrument at {worst_where}, above \
         the {REFERENCE_ENVELOPE_BOUND} decibels this engine promises"
    );
}

/// A rate the DX7 plays faster than this engine's floors allow is played at the floor and never
/// faster than the DX7, and the slowdown is printed rather than hidden; at least one and fewer
/// than 60 of the hundred rates are slowed.
///
/// The click bound takes precedence over exact reproduction. Two floors
/// apply: the 3 ms shortest segment, and the click bound, which stretches the fastest rates
/// further because an exponential decay of that length steps far harder at its start than a
/// linear one. The cost is printed so that it is a measured figure rather than a claim.
#[test]
fn a_setting_faster_than_the_floor_is_played_as_the_floor() {
    // The DX7's full-decay time at each rate, from its measured rate table.
    let reference = |setting: u8| {
        const UNITS: f64 = 16_777_216.0;
        const BLOCKS: f64 = 44_100.0 / 64.0;
        let doublings_a_second = f64::from(fall_units_per_block(rate(setting))) / UNITS * BLOCKS;
        (15.0 - 0.0625) / doublings_a_second
    };
    let mut floored = 0usize;
    for setting in 0..=99u8 {
        let ours = seconds_between(unit(1.0), unit(0.0), rate(setting));
        let theirs = reference(setting);
        assert!(
            ours >= theirs - 1e-12,
            "setting {setting} played faster than the reference instrument, which no floor can do"
        );
        if ours > theirs * (1.0 + 1e-9) {
            floored += 1;
            if setting % 10 == 0 || setting == 99 {
                println!(
                    "setting {setting}: the reference falls the whole way in {theirs:.6}s and this \
                     engine takes {ours:.6}s, {:.2} times as long",
                    ours / theirs
                );
            }
        }
    }
    println!("{floored} of the hundred settings are slowed by the floors");
    assert!(
        floored > 0,
        "no setting was floored at all, so this test asserts nothing and the floors are not in use"
    );
    assert!(
        floored < 60,
        "{floored} of the hundred settings were slowed, which is more of the ladder than the \
         floors should ever touch"
    );
}

/// A held note whose envelope dips and then steps back up does so at the moment the DX7 reference
/// does, and by the same amount.
///
/// The case is the first operator of the patch `VOICE 3` in the DX7 factory bank ROM2A: an
/// envelope that rises, decays for a second and a half, and then steps back up, heard as a level
/// jump part-way through a held note.
///
/// It is neither a fault in reading the file nor in this engine. The operator has levels 99, 94
/// and 97 and rates 31, 20 and 53: an attack, a longer decay, and a short rise back, with level 3
/// above level 2 making the step. The DX7 reference's envelope, printed block by block, does the
/// same at the same moment. The figures below come from that printing:
///
/// ```text
/// render envelope 31,20,53,57 99,94,97,0 99 8.0 9.0
/// ```
///
/// which turns at 1.5775 s, reaches its lowest at 3.0621 s and finishes rising by 3.0723 s: a step
/// of about 1.5 dB taken in 10 ms, after three seconds held.
///
/// The bound is the printing's resolution, one block: 64 samples at 44.1 kHz, about 1.45 ms. It
/// cannot place a turning point more finely, and asking this engine to agree more closely than the
/// measurement can resolve would assert a precision nobody has. A moment reached by adding two
/// segments is allowed two blocks, because each of the two boundaries before it is placed only to
/// within one, and the errors add. Measured, this engine differs by 0.8 ms on the first segment and
/// 1.5 ms on the second; their sum of 2.3 ms is what a one-block bound would refuse.
#[test]
fn the_dip_and_step_of_a_held_note_lands_where_the_reference_puts_it() {
    // The four levels as the importer produces them from settings 99, 94, 97 and 0, and the four
    // rates as the file carries them.
    let shape = envelope(
        [
            1.0,
            std::f64::consts::FRAC_1_SQRT_2,
            0.840_896_415_254,
            3.186_870_673_91e-5,
        ],
        [31, 20, 53, 57],
    );

    // One block of the DX7's envelope, the finest resolution at which it places anything.
    let resolution = 64.0 / 44_100.0;

    let climb = seconds_between(unit(3.186_870_673_91e-5), unit(1.0), rate(31));
    let sag = seconds_between(unit(1.0), unit(std::f64::consts::FRAC_1_SQRT_2), rate(20));
    let step = seconds_between(
        unit(std::f64::consts::FRAC_1_SQRT_2),
        unit(0.840_896_415_254),
        rate(53),
    );
    println!(
        "climb {climb:.4}s, sag {sag:.4}s, step {step:.4}s, settled at {:.4}s",
        time_to_settle(&shape)
    );

    assert!(
        (climb - 1.5775).abs() < resolution,
        "the climb takes {climb} seconds where the reference takes 1.5775"
    );
    // No assertion on the decay segment's own length. The printing gives turning points, not
    // segment lengths, so a length is a difference of two turning points and carries both their
    // uncertainties: 1.4846 s would be computed here, not measured. What is measured is asserted;
    // what is derived is not.
    assert!(
        (climb + sag - 3.0621).abs() < 2.0 * resolution,
        "the sag bottoms out at {} seconds where the reference bottoms out at 3.0621",
        climb + sag
    );
    assert!(
        (step - 0.0102).abs() < resolution,
        "the step back up takes {step} seconds where the reference takes 0.0102"
    );

    // The step is part of the patch and is meant to be heard. Asserting its size stops a later
    // change from removing it as though it were a fault.
    let before = envelope_level(&shape, moment(climb + sag), None);
    let after = envelope_level(&shape, moment(climb + sag + step), None);
    let decibels = 20.0 * (after / before).log10();
    println!("the step is {decibels:.2} dB");
    assert!(
        (decibels - 1.5).abs() < 0.2,
        "the step back up is {decibels} decibels where the reference's is about 1.5"
    );
}

/// The envelope level for one of the DX7's hundred level settings.
///
/// The same measured table the importer holds, repeated here because this component may not depend
/// on the one that reads files. `the_two_level_tables_agree` in `CMP.PATCH`'s tests fails if the
/// two diverge.
fn reference_level(setting: u8) -> f64 {
    // In sixteenths of a doubling of amplitude, as the DX7 stores them, measured from the
    // reference.
    const SIXTEENTHS: [u16; 100] = [
        1, 1, 4, 12, 20, 28, 32, 36, 40, 44, //
        48, 52, 56, 60, 64, 68, 72, 72, 76, 80, //
        84, 84, 88, 88, 92, 92, 96, 96, 100, 100, //
        104, 104, 108, 108, 112, 112, 116, 116, 120, 120, //
        124, 124, 128, 128, 132, 132, 136, 136, 140, 140, //
        144, 144, 148, 148, 152, 152, 156, 156, 160, 160, //
        164, 164, 168, 168, 172, 172, 176, 176, 180, 180, //
        184, 184, 188, 188, 192, 192, 196, 196, 200, 200, //
        204, 204, 208, 208, 212, 212, 216, 216, 220, 220, //
        224, 224, 228, 228, 232, 232, 236, 236, 240, 240, //
    ];
    let doublings = f64::from(SIXTEENTHS[usize::from(setting).min(99)]) / 16.0;
    (doublings - 15.0).exp2()
}

/// The fastest attack rates all give one identical attack, as on the DX7.
///
/// Rates 85, 95 and 99 give the same attack to the last decimal. That is faithful, not a defect:
/// the DX7 reference renderer's envelope trace, `render envelope <speed>,50,50,50 99,99,99,0 99 1.5
/// 4.0`, flattens in the same way:
///
/// | Reference's rate 1 | Where its trace reaches full |
/// |---|---|
/// | 70, 75, 80 | still rising after three blocks |
/// | 85 | block 1, 1.45 ms |
/// | 90, 95, 99 | block 0: full before the note has begun |
///
/// Above about 90 the DX7 has no resolution either: its envelope moves once per 64-sample block,
/// and any rate fast enough to arrive within one block is indistinguishable from any faster one.
/// What differs is where the flat region starts and how fast the flat attack is, and that
/// difference is the click bound.
///
/// Asserted: that the flat region exists, includes rates 90, 95 and 99, and excludes rate 70,
/// with where it begins printed; and that no rate steps by more than the click bound, which is the
/// guarantee the bound exists for.
#[test]
fn the_fastest_attacks_are_one_rise_here_as_they_are_on_the_reference() {
    let samples_per_second = 44_100.0;
    // The attack at one rate 1 setting: when it first reaches full level, and its largest step
    // between consecutive samples.
    let rise = |setting: u8| -> (f64, f64) {
        let envelope = Envelope {
            levels: [unit(1.0), unit(1.0), unit(1.0), unit(0.0)],
            rates: [rate(setting), rate(50), rate(50), rate(50)],
            scaling: RateScaling::NONE,
        };
        let shaped = PreparedEnvelope::of(&envelope, None);
        let mut previous = 0.0;
        let mut hardest: f64 = 0.0;
        let mut reached = f64::NAN;
        for sample in 0..whole_count(samples_per_second * 0.05) {
            let at = moment(count_to_f64(sample) / samples_per_second);
            let level = shaped.level_at(at);
            hardest = hardest.max((level - previous).abs());
            if reached.is_nan() && level >= 0.999 {
                reached = count_to_f64(sample) / samples_per_second;
            }
            previous = level;
        }
        (reached * 1000.0, hardest)
    };

    println!(
        "How this instrument's attack rises, by first speed setting.\n\
         The reference instrument is flat from about 90 upward, arriving inside one 64-sample \
         block.\n\
         speed   to full (ms)   hardest step per sample"
    );
    for setting in [70u8, 75, 80, 85, 88, 90, 95, 99] {
        let (to_full, hardest) = rise(setting);
        println!("{setting:>5}   {to_full:>12.2}   {hardest:>23.5}");
    }

    // Where the flat region begins, found rather than stated, so that the figure cannot go stale.
    let fastest = rise(99).0;
    let flat_from = (0u8..=99)
        .find(|setting| (rise(*setting).0 - fastest).abs() < 1e-9)
        .expect("some setting reaches the fastest rise this instrument can give");
    println!(
        "\nEvery setting from {flat_from} upward gives the identical rise, {fastest:.2} ms. The \
         reference does the same from about 90 upward, in 1.45 ms or less."
    );

    assert!(
        flat_from < 99,
        "the fastest settings are expected to share one rise, as the reference's do, and here \
         only setting 99 reached it"
    );
    assert!(
        (rise(95).0 - fastest).abs() < 1e-9 && (rise(90).0 - fastest).abs() < 1e-9,
        "settings 90, 95 and 99 must all give the identical rise, as they do on the reference"
    );
    assert!(
        rise(70).0 > fastest,
        "a setting well below the flat region must still be slower than it, and setting 70 \
         reached full in {:.2} ms against {fastest:.2} ms",
        rise(70).0
    );
    // The guarantee the bound exists for, at every rate, not only the fastest.
    for setting in 0u8..=99 {
        let (_, hardest) = rise(setting);
        assert!(
            hardest <= crate::op::CLICK_BOUND + 1e-9,
            "setting {setting} steps {hardest:.5} between two samples, past the bound of {:.5}",
            crate::op::CLICK_BOUND
        );
    }
}

/// An envelope that reports a moment from which it is silent is exactly zero from then on, one
/// that reports it never goes silent still sounds a minute on, and the sweep includes envelopes of
/// both kinds.
///
/// The renderer stops computing an operator on the strength of this answer, so an envelope that
/// reported silence while not silent would cut off a note. And an envelope that always reported
/// "never silent" would be safe but save nothing, so the sweep must exercise both answers.
#[test]
#[expect(clippy::float_cmp, reason = "silence is a level of exactly zero")]
fn an_envelope_that_says_it_is_quiet_is() {
    let key = Key::nearest_to(pitch(440.0));

    let mut said_quiet = 0usize;
    let mut said_never = 0usize;
    for last in [0u8, 40, 99] {
        for third in [0u8, 55, 99] {
            for speed in [30u8, 70, 99] {
                for released_at in [None, Some(0.05), Some(0.4)] {
                    let envelope = Envelope {
                        levels: [
                            unit(1.0),
                            unit(0.6),
                            unit(f64::from(third) / 99.0),
                            unit(f64::from(last) / 99.0),
                        ],
                        rates: [rate(speed); 4],
                        scaling: RateScaling::NONE,
                    };
                    let shaped =
                        PreparedEnvelope::of(&envelope.played_at(key), released_at.map(moment));
                    if let Some(from) = shaped.silent_from() {
                        said_quiet += 1;
                        // At the moment it reports, and well past it.
                        for after in [0.0, 0.001, 0.5, 5.0] {
                            let level = shaped.modulated_level_at(moment(from + after), 0.0, 0.0);
                            assert_eq!(
                                level,
                                0.0,
                                "the envelope said it was silent from {from}s and at {}s it is \
                                 {level}, not nothing. levels end {third} then {last}, speed \
                                 {speed}, released {released_at:?}",
                                from + after
                            );
                        }
                    } else {
                        said_never += 1;
                        // And one that says it never goes quiet does not: a minute on, past every
                        // release in this sweep, it still sounds.
                        let level = shaped.modulated_level_at(moment(60.0), 0.0, 0.0);
                        assert!(
                            level > 0.0,
                            "the envelope said it never goes quiet and at 60 s it is {level}. \
                             levels end {third} then {last}, speed {speed}, released \
                             {released_at:?}"
                        );
                    }
                }
            }
        }
    }
    println!("{said_quiet} envelopes said they go quiet, {said_never} said they never do");
    assert!(
        said_quiet > 0,
        "no envelope in this sweep said it goes quiet, so the answer is never exercised and this \
         test asserts nothing"
    );
    assert!(
        said_never > 0,
        "every envelope in this sweep said it goes quiet, so the case that must not be skipped is \
         never exercised"
    );
}
