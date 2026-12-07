//! What the Instrument panel's settings guarantee, checked without a screen.

use crate::convert::count_to_f64;
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{Lfo, LfoWaveform};
use phaisor_engine::op::Key;

use phaisor_io::perform::{BendRange, BendStep, ModRange, Performance, Tune};

use super::{
    LfoPart, ModDestination, PITCH_ENVELOPE_RESTING, PITCH_ENVELOPE_TOP, PerformPart,
    pitch_envelope_at, point_the_mod_wheel, set_lfo, set_performance, set_pitch_envelope_part,
    set_shape, set_split_point, set_sync, split_point_names, tuning_reads,
};
use crate::envelope::{Part, Stage};

/// Each of the LFO's five settings reaches its own top and bottom, and no other setting moves with
/// it.
///
/// The second half matters most. Four of the five are the same kind of number in the same range,
/// so a setting written into the wrong field would still read back correctly through the dial it
/// was set from, and only the other fields show the fault.
#[test]
fn each_of_the_oscillators_five_settings_moves_only_itself() {
    for part in LfoPart::ALL {
        for asked in [0u8, 1, part.top()] {
            let moved = set_lfo(Lfo::STILL, part, f64::from(asked));
            assert_eq!(part.at(moved), asked, "{part:?} did not take {asked}");
            for other in LfoPart::ALL {
                if other != part {
                    assert_eq!(
                        other.at(moved),
                        other.at(Lfo::STILL),
                        "setting {part:?} moved {other:?} as well"
                    );
                }
            }
            assert_eq!(
                moved.waveform,
                Lfo::STILL.waveform,
                "{part:?} moved the shape"
            );
            assert_eq!(
                moved.key_sync,
                Lfo::STILL.key_sync,
                "{part:?} moved the restart"
            );
        }
    }
}

/// Pitch modulation sensitivity tops out at 7 where the other four LFO settings top out at 99, the
/// one way the five differ.
#[test]
fn the_pitch_sensitivity_stops_at_seven_where_the_others_stop_at_ninety_nine() {
    assert_eq!(LfoPart::PitchSensitivity.top(), 7);
    for part in LfoPart::ALL {
        if part != LfoPart::PitchSensitivity {
            assert_eq!(part.top(), 99, "{part:?}");
        }
    }
    let moved = set_lfo(Lfo::STILL, LfoPart::PitchSensitivity, 99.0);
    assert_eq!(LfoPart::PitchSensitivity.at(moved), 7);
}

/// A dial dragged past either end gives the value at that end, and a NaN sets the setting to 0
/// rather than reaching the audio.
#[test]
fn a_dial_taken_past_its_end_gives_the_value_at_that_end() {
    for part in LfoPart::ALL {
        let top = f64::from(part.top());
        assert_eq!(part.at(set_lfo(Lfo::STILL, part, -40.0)), 0, "{part:?}");
        assert_eq!(
            part.at(set_lfo(Lfo::STILL, part, top + 40.0)),
            part.top(),
            "{part:?}"
        );
        assert_eq!(part.at(set_lfo(Lfo::STILL, part, f64::NAN)), 0, "{part:?}");
        assert_eq!(
            part.at(set_lfo(Lfo::STILL, part, f64::INFINITY)),
            part.top(),
            "{part:?}"
        );
    }
}

/// A value between two settings rounds to the nearer one, and a value just under the top still
/// reaches the top.
#[test]
fn a_value_between_two_settings_goes_to_the_nearer_one() {
    let at = |value: f64| LfoPart::Rate.at(set_lfo(Lfo::STILL, LfoPart::Rate, value));
    assert_eq!(at(34.4), 34);
    assert_eq!(at(34.6), 35);
    assert_eq!(at(98.6), 99);
    assert_eq!(at(0.4), 0);
}

/// Each of the LFO's six waveforms can be selected, and a position beyond them changes nothing.
///
/// Six, so that every one of the DX7's LFO waveforms is reachable from the screen.
#[test]
fn all_six_shapes_can_be_chosen_and_a_seventh_changes_nothing() {
    for (place, shape) in LfoWaveform::ALL.iter().enumerate() {
        assert_eq!(set_shape(Lfo::STILL, place).waveform, *shape);
    }
    let square = set_shape(Lfo::STILL, 3);
    assert_eq!(set_shape(square, 6).waveform, LfoWaveform::Square);
    assert_eq!(set_shape(square, usize::MAX).waveform, LfoWaveform::Square);
}

/// LFO key sync switches on and off and moves no other LFO setting.
#[test]
fn the_restart_toggle_goes_both_ways() {
    let on = set_sync(Lfo::STILL, true);
    assert!(on.key_sync);
    assert!(!set_sync(on, false).key_sync);
    for part in LfoPart::ALL {
        assert_eq!(part.at(on), part.at(Lfo::STILL), "{part:?}");
    }
}

/// Each of the pitch envelope's eight settings moves only itself.
///
/// The four rates and the four levels share a range and a type, so a rate written into a level
/// would pass any test that only read back what it wrote.
#[test]
fn each_of_the_pitch_envelopes_eight_settings_moves_only_itself() {
    for part in Part::ALL {
        for asked in [0u8, PITCH_ENVELOPE_RESTING, PITCH_ENVELOPE_TOP] {
            let moved = set_pitch_envelope_part(PitchEnvelope::FLAT, part, f64::from(asked));
            assert_eq!(
                pitch_envelope_at(moved, part),
                asked,
                "{part:?} did not take {asked}"
            );
            for other in Part::ALL {
                if other != part {
                    assert_eq!(
                        pitch_envelope_at(moved, other),
                        pitch_envelope_at(PitchEnvelope::FLAT, other),
                        "setting {part:?} moved {other:?} as well"
                    );
                }
            }
        }
    }
}

/// A pitch envelope dial dragged past either end gives the value at that end, and a NaN sets the
/// setting to 0 rather than reaching the audio, as an LFO dial does.
#[test]
fn a_pitch_envelope_dial_taken_past_its_end_gives_the_value_at_that_end() {
    for part in Part::ALL {
        let at = |value: f64| {
            pitch_envelope_at(
                set_pitch_envelope_part(PitchEnvelope::FLAT, part, value),
                part,
            )
        };
        let top = f64::from(PITCH_ENVELOPE_TOP);
        assert_eq!(at(-40.0), 0, "{part:?}");
        assert_eq!(at(top + 40.0), PITCH_ENVELOPE_TOP, "{part:?}");
        assert_eq!(at(f64::NAN), 0, "{part:?}");
        assert_eq!(at(f64::INFINITY), PITCH_ENVELOPE_TOP, "{part:?}");
    }
}

/// The flat pitch envelope shifts nothing, a level at 50 shifts nothing, and a level moved away
/// from 50 shifts the pitch.
///
/// Level 1's hover text says "50 is no shift", so that is asserted here.
#[test]
fn fifty_is_where_the_pitch_envelope_shifts_nothing() {
    assert!(PitchEnvelope::FLAT.moves_nothing());
    for stage in Stage::ALL {
        let moved = set_pitch_envelope_part(
            PitchEnvelope::FLAT,
            Part::Level(stage),
            f64::from(PITCH_ENVELOPE_RESTING),
        );
        assert!(
            moved.moves_nothing(),
            "level {stage:?} at fifty should be flat"
        );
        let shifted = set_pitch_envelope_part(PitchEnvelope::FLAT, Part::Level(stage), 60.0);
        assert!(
            !shifted.moves_nothing(),
            "level {stage:?} at sixty should move"
        );
    }
    // A rate on its own shifts nothing, however fast: an envelope whose levels are all at 50 is
    // flat whatever its rates.
    for stage in Stage::ALL {
        let moved = set_pitch_envelope_part(PitchEnvelope::FLAT, Part::Rate(stage), 0.0);
        assert!(
            moved.moves_nothing(),
            "rate {stage:?} alone should not move the pitch"
        );
    }
}

/// The LFO modulates pitch only when both Pitch (pitch modulation depth) and Pitch sens are above
/// 0, since the engine scales pitch modulation by the two together.
#[test]
fn the_pitch_moves_only_where_both_the_depth_and_the_sensitivity_are_up() {
    let depth_only = set_lfo(Lfo::STILL, LfoPart::PitchDepth, 60.0);
    assert!(
        depth_only.moves_nothing(),
        "depth with no sensitivity moves nothing"
    );
    let sensitivity_only = set_lfo(Lfo::STILL, LfoPart::PitchSensitivity, 7.0);
    assert!(
        sensitivity_only.moves_nothing(),
        "sensitivity with no depth moves nothing"
    );
    let both = set_lfo(depth_only, LfoPart::PitchSensitivity, 7.0);
    assert!(!both.moves_nothing(), "both up should move the pitch");
}

/// The pitch envelope drawn is the pitch envelope played, point for point.
///
/// The same guarantee the operator envelope's graph carries, for the same reason: a drawing can
/// differ from what is played while every other test passes. So the line is read back out of the
/// drawing and compared against the pitch the engine gives at each moment.
///
/// Long because the drawing's own arithmetic for placing a point is worked again here from the
/// engine, step by step, so that the comparison is not a restatement.
#[test]
fn the_pitch_envelope_drawn_is_the_pitch_envelope_played() {
    use phaisor_engine::lfo::pitch_envelope::PreparedPitchEnvelope;
    use phaisor_engine::op::Moment;

    use super::{PITCH_ENVELOPE_LEAST_OCTAVES, draw_pitch_envelope};
    use crate::envelope::POINTS;

    let (width, height) = (320.0_f64, 70.0_f64);
    // A pitch envelope that rises, holds, falls and settles at another pitch: each of the four
    // segments differs, so a drawing that flattened any of them would show.
    let envelope =
        PitchEnvelope::new([70, 55, 45, 60], [88, 40, 62, 50]).expect("settings in range");

    let drawing = draw_pitch_envelope(envelope, width, height);
    let points = line_points(&drawing, "pitch-envelope-line");
    // One point per step, and one more at the right-hand edge. The axis always shows at least ten
    // seconds, so that a fast envelope and a slow one can be compared, so a shorter envelope
    // finishes part-way across and the line continues flat to the edge. This envelope is far
    // shorter than ten seconds, so the extra point is always there; the two assertions below check
    // its position and its level.
    assert_eq!(
        points.len(),
        POINTS + 1,
        "the line should carry one point per step, plus one at the right-hand edge"
    );
    let carried_on = points[POINTS];
    assert!(
        (carried_on.0 - (width - 8.0)).abs() < 0.02,
        "the line should be carried on to the right-hand edge and stops at {}",
        carried_on.0
    );
    assert!(
        (carried_on.1 - points[POINTS - 1].1).abs() < 0.02,
        "the carried-on part should be flat at the level the shape settles to, and is at {} \
         against {}",
        carried_on.1,
        points[POINTS - 1].1
    );

    // The arithmetic the drawing uses to place a point, computed here from the engine rather than
    // from the drawing, which makes this a comparison and not a restatement.
    let held = PreparedPitchEnvelope::of(&envelope, None);
    let release = held.settles_at();
    let prepared = PreparedPitchEnvelope::of(
        &envelope,
        Some(Moment::new(release).expect("a settling time is not negative")),
    );
    let length = release * 2.0;
    let octaves_at = |at: f64| Moment::new(at).map_or(0.0, |moment| prepared.octaves(moment));
    let reach = (0..POINTS)
        .map(|step| octaves_at(length * (count_to_f64(step) / count_to_f64(POINTS - 1))).abs())
        .fold(PITCH_ENVELOPE_LEAST_OCTAVES, f64::max);
    let margin = 8.0;
    // The space the time axis's labels take below the line, which the amplitude envelope's graph
    // leaves too. A deliberate second copy of the number: this test computes the geometry itself
    // rather than asking the drawing, which makes it a comparison and not a restatement.
    let axis_room = 11.0;
    let bottom = height - margin - axis_room;
    let middle = f64::midpoint(margin, bottom);

    let mut furthest = 0.0_f64;
    // The carried-on point has no step of its own and is checked above.
    for (step, (x, y)) in points.iter().take(POINTS).enumerate() {
        let at = length * (count_to_f64(step) / count_to_f64(POINTS - 1));
        // Where a moment falls across the axis is the amplitude envelope graph's own function,
        // called rather than copied: the two graphs sit one above the other and a moment must fall
        // in the same place in both, so agreeing with that function is what is checked. What is
        // computed from the engine here is the shape, in the assertion below it, which is what
        // this test exists for.
        let expected_x = margin + (width - 2.0 * margin) * crate::envelope::along(at, length);
        let expected_y = middle - (middle - margin) * (octaves_at(at) / reach).clamp(-1.0, 1.0);
        furthest = furthest.max((y - expected_y).abs());
        assert!(
            (x - expected_x).abs() < 0.02,
            "point {step} is at {x} across and should be at {expected_x}"
        );
        assert!(
            (y - expected_y).abs() < 0.02,
            "point {step} is at {y} down and the engine says it should be at {expected_y} — the \
             picture and the pitch are different shapes"
        );
    }
    println!("the drawn line never differs from the engine by more than {furthest:.4} of a pixel");

    // The line is not flat. A flat drawing would pass everything above if the engine were also
    // flat, so this asserts that it is not.
    let lowest = points.iter().map(|(_, y)| *y).fold(f64::MAX, f64::min);
    let highest = points.iter().map(|(_, y)| *y).fold(f64::MIN, f64::max);
    assert!(
        highest - lowest > height / 4.0,
        "this envelope swoops up and down and its line spans only {:.1} of {height} pixels",
        highest - lowest
    );

    // A flat pitch envelope draws a flat line along the middle, with no release mark. The mark
    // would fall on the left-hand edge, where it would read as a stray line rather than a moment.
    let flat = draw_pitch_envelope(PitchEnvelope::FLAT, width, height);
    for (_, y) in line_points(&flat, "pitch-envelope-line") {
        assert!(
            (y - middle).abs() < 0.02,
            "a pitch envelope that moves nothing should draw along the middle, and this point is \
             at {y} against a middle of {middle}"
        );
    }
    assert!(
        !flat.contains("class=\"released\""),
        "an envelope that settles at once has no release moment to mark"
    );
}

/// The points of one named line in a drawing, as (x, y) pairs.
fn line_points(svg: &str, class: &str) -> Vec<(f64, f64)> {
    let needle = format!("class=\"{class}\" d=\"");
    let from = svg
        .find(&needle)
        .expect("the drawing should carry that line");
    let rest = &svg[from + needle.len()..];
    let path = &rest[..rest.find('"').expect("the path should be closed")];
    path.split(" L")
        .map(|piece| {
            let piece = piece.trim_start_matches('M').trim();
            let (x, y) = piece
                .split_once(' ')
                .expect("every point should be two numbers");
            (
                x.parse::<f64>().expect("a coordinate is a number"),
                y.parse::<f64>().expect("a coordinate is a number"),
            )
        })
        .collect()
}

// --------------------------------------------- performance controls: tuning, pitch bend, mod wheel

/// Each of the four performance settings takes the values asked of it, and no other setting moves
/// with it.
///
/// The second half matters most, as for the LFO's five above: three of these four are integers
/// with a minimum of 0, so one written into the wrong field would still read back correctly
/// through the dial it was set from.
#[test]
fn each_of_the_four_performance_settings_moves_only_itself() {
    for part in PerformPart::ALL {
        for asked in [0.0_f64, 1.0, 7.0] {
            let moved = set_performance(&Performance::OPENS_AT, part, asked);
            assert!(
                (part.at(&moved) - asked).abs() < 1e-12,
                "{part:?} did not take {asked}"
            );
            for other in PerformPart::ALL {
                if other == part {
                    continue;
                }
                assert!(
                    (other.at(&moved) - other.at(&Performance::OPENS_AT)).abs() < 1e-12,
                    "moving {part:?} moved {other:?} as well"
                );
            }
        }
    }
}

/// A control taken past either end gives the value at that end, and a NaN leaves the setting at
/// its opening value.
///
/// `CAP.UI.PERFORMANCE.INSTRUMENT` guarantees this of every dial on the panel, and these four
/// arrive by the same route as the rest: the page works in fractions of a control's travel and
/// multiplies by a range before sending, so any value can arrive here.
#[test]
fn a_performance_dial_taken_past_its_end_gives_the_value_at_that_end() {
    for (part, lowest, highest) in [
        (
            PerformPart::Tune,
            f64::from(-Tune::FURTHEST),
            f64::from(Tune::FURTHEST),
        ),
        (
            PerformPart::BendRange,
            0.0,
            f64::from(BendRange::WIDEST.get()),
        ),
        (
            PerformPart::BendStep,
            0.0,
            f64::from(BendStep::LARGEST.get()),
        ),
        (PerformPart::ModRange, 0.0, f64::from(ModRange::WHOLE.get())),
    ] {
        let past = set_performance(&Performance::OPENS_AT, part, 10_000.0);
        assert!(
            (part.at(&past) - highest).abs() < 1e-12,
            "{part:?} taken past its top gave {} rather than {highest}",
            part.at(&past)
        );
        let under = set_performance(&Performance::OPENS_AT, part, -10_000.0);
        assert!(
            (part.at(&under) - lowest).abs() < 1e-12,
            "{part:?} taken past its bottom gave {} rather than {lowest}",
            part.at(&under)
        );
        let nonsense = set_performance(&Performance::OPENS_AT, part, f64::NAN);
        assert!(
            (part.at(&nonsense) - part.at(&Performance::OPENS_AT)).abs() < 1e-12,
            "{part:?} given something that is not a number did not fall back to where it opens"
        );
    }
}

/// A value between two settings rounds to the nearer one, and a tie rounds away from zero.
#[test]
fn a_performance_value_between_two_settings_goes_to_the_nearer_one() {
    let moved = set_performance(&Performance::OPENS_AT, PerformPart::ModRange, 40.4);
    assert_eq!(moved.mod_range.get(), 40, "40.4 belongs to 40");
    let moved = set_performance(&Performance::OPENS_AT, PerformPart::ModRange, 40.6);
    assert_eq!(moved.mod_range.get(), 41, "40.6 belongs to 41");
    let moved = set_performance(&Performance::OPENS_AT, PerformPart::Tune, -12.5);
    assert_eq!(
        moved.tune.get(),
        -13,
        "a tuning halfway between two cents goes to the further from nothing, as rounding does"
    );
}

/// Each of the mod wheel's three destinations can be switched on and off on its own.
///
/// Read through the fields the audio thread is given, not through [`ModDestination::pointed_at`],
/// so that a destination written into the wrong field is caught.
#[test]
fn each_mod_wheel_destination_is_pointed_at_on_its_own() {
    let fields = |performance: &Performance| {
        [
            performance.mod_assign.pitch,
            performance.mod_assign.amp,
            performance.mod_assign.volume,
        ]
    };
    for (which, destination) in ModDestination::ALL.into_iter().enumerate() {
        for on in [true, false] {
            let moved = point_the_mod_wheel(&Performance::OPENS_AT, destination, on);
            let got = fields(&moved);
            assert_eq!(got[which], on, "{destination:?} did not take {on}");
            assert_eq!(destination.pointed_at(&moved), on);
            let before = fields(&Performance::OPENS_AT);
            for other in 0..got.len() {
                if other != which {
                    assert_eq!(
                        got[other], before[other],
                        "pointing at {destination:?} moved destination {other} as well"
                    );
                }
            }
        }
    }
}

/// The master tuning reads in cents sharp or flat, with the centre of its travel reading "concert
/// pitch" rather than a number.
#[test]
fn the_tuning_reads_in_a_players_words() {
    assert_eq!(tuning_reads(Tune::CONCERT), "concert pitch");
    assert_eq!(
        tuning_reads(Tune::new(25).expect("a real tuning")),
        "25 cents sharp"
    );
    assert_eq!(
        tuning_reads(Tune::new(-75).expect("a real tuning")),
        "75 cents flat"
    );
}

/// The Split reading names its keys as the keyboard scaling Break reading and its graph do: one
/// convention on one screen, scientific pitch notation with middle C as C4. Every split point but
/// the two ends is a key, and its name is the name the Break reading gives that key.
#[test]
fn the_split_names_its_keys_as_the_break_reading_does() {
    let names = split_point_names();
    let mut wrong = Vec::new();
    for (place, name) in names.iter().enumerate() {
        let Some(key) = set_split_point(None, place).map(Key::get) else {
            continue;
        };
        if name.ends_with(" only") {
            continue;
        }
        let breaks = crate::keyboard::key_reads(key);
        if *name != breaks {
            wrong.push(format!(
                "key {key}: the Split reads {name}, the Break {breaks}"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(
        names.iter().any(|name| name == "C4"),
        "middle C is among the split points as C4: {names:?}"
    );
}
