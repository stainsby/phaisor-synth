//! Tests of what the performance controls compute, without hardware.
//!
//! Everything here is arithmetic. Whether the values reach the output is the subject of the
//! player's tests in `crate::play`, and whether a whole bank of patches is unchanged by controls at
//! rest is the subject of the tests in `crates/ui/src/run/tests/whole_banks.rs`; this file checks
//! that the values themselves are right.

use phaisor_engine::lfo::{
    ControlDepth, Lfo, LfoClock, LfoDepth, LfoRate, PitchSensitivity, PreparedLfo,
};
use phaisor_engine::op::Moment;

use super::{
    Applied, BEND_CENTRE, BEND_LARGEST, BendRange, BendStep, CONTROL_LARGEST, ModAssign, ModRange,
    Performance, Tune, Wheels, depth_reaching,
};

/// How close two pitch factors, or two bends in semitones, must be to count as the same interval.
///
/// A tolerance on an exponential, not on a guarantee. The bend is computed with `exp2`, so two
/// routes to the same interval agree to within the last few bits of an `f64` rather than exactly.
/// As a factor, one part in a hundred million is about 0.000 02 cents, far below anything
/// measurable, let alone audible.
const SAME_INTERVAL: f64 = 1e-8;

/// LFO settings with pitch and amplitude modulation depth and pitch modulation sensitivity, so
/// that the mod wheel has modulation to raise.
fn a_moving_lfo() -> Lfo {
    Lfo {
        rate: LfoRate::new(40).expect("a real speed"),
        pitch_depth: LfoDepth::new(10).expect("a real depth"),
        amp_depth: LfoDepth::new(20).expect("a real depth"),
        pitch_sensitivity: PitchSensitivity::new(4).expect("a real sensitivity"),
        ..Lfo::STILL
    }
}

/// The mod wheel at maximum.
const FULL: u8 = CONTROL_LARGEST;

/// Whether a factor is exactly 1, bit for bit.
///
/// Controls at rest promise to change nothing, and multiplying by exactly 1 is what changes no
/// bit of a sample; a factor merely close to 1 would move the output, so no tolerance applies.
fn is_exactly_one(factor: f64) -> bool {
    factor.to_bits() == 1.0_f64.to_bits()
}

/// With every control at rest, what this module hands the audio thread is exactly neutral: both
/// pitch factors are exactly 1 and the LFO is the patch's own, bit for bit, for every mod wheel
/// assignment tried.
///
/// This is the arithmetic half of `nothing_changes_while_every_control_is_at_rest`; the half that
/// renders every patch is that test itself, on a built bank, and
/// `nothing_in_the_dx7_collection_changes_while_every_control_is_at_rest` across the collection of
/// 41 DX7 banks (1,312 patches), both in `crates/ui/src/run/tests/whole_banks.rs`.
#[test]
fn everything_at_rest_is_exactly_neutral() {
    for tune in [Tune::CONCERT] {
        for assign in [
            ModAssign::NOTHING,
            ModAssign::OPENS_AT,
            ModAssign {
                pitch: true,
                amp: true,
                volume: false,
            },
        ] {
            for sound in [Lfo::STILL, a_moving_lfo()] {
                let performance = Performance {
                    mod_assign: assign,
                    tune,
                    ..Performance::OPENS_AT
                };
                let applied = performance.applied(Wheels::AT_REST);
                assert!(
                    applied.changes_nothing(),
                    "at rest nothing may change, and {applied:?} does"
                );
                assert!(
                    PreparedLfo::with_controls(&sound, applied.lfo_control)
                        == PreparedLfo::of(&sound),
                    "at rest the LFO the engine works out must be the sound's own"
                );
                assert!(
                    is_exactly_one(applied.note_factor) && is_exactly_one(applied.fixed_factor),
                    "the two pitch factors must be exactly one, not merely close: {applied:?}"
                );
            }
        }
    }
}

/// Pitch bend bends by the range set, from 0 to 12 semitones, and by exactly nothing at the
/// centre.
///
/// Fully down it is exactly the range; fully up it is one part in 8192 short of it, because a
/// 14-bit value has one more position below its centre than above. That shortfall is the DX7
/// reference engine's own and is kept rather than rounded away.
#[test]
fn the_wheel_bends_by_the_range_it_is_set_to() {
    for semitones in 0..=12u8 {
        let performance = Performance {
            bend_range: BendRange::new(semitones).expect("a real range"),
            ..Performance::OPENS_AT
        };
        assert!(
            performance.bend_semitones(BEND_CENTRE) == 0.0,
            "the middle of the travel must bend by exactly nothing"
        );
        assert!(
            is_exactly_one(performance.bend_factor(BEND_CENTRE)),
            "the middle of the travel must multiply the pitch by exactly one"
        );
        let down = performance.bend_semitones(0);
        assert!(
            (down + f64::from(semitones)).abs() < SAME_INTERVAL,
            "fully down at a range of {semitones} must bend down {semitones} semitones, and it \
             bends {down}"
        );
        let up = performance.bend_semitones(BEND_LARGEST);
        let short = f64::from(semitones) / 8192.0;
        assert!(
            (up - (f64::from(semitones) - short)).abs() < SAME_INTERVAL,
            "fully up at a range of {semitones} must bend up {semitones} semitones less one part \
             in 8192, and it bends {up}"
        );
    }
}

/// A stepped bend at a step of 1 rises in twelve semitone steps over the upper half of the wheel,
/// never falling, and spans an octave whatever the bend range.
///
/// The steps are the DX7 reference engine's own: an octave each way divided into steps, with the
/// bend range playing no part. That is unexpected, so it is asserted here rather than only
/// described. Read from Dexed's `msfa/dx7note.cc`, at the commit
/// `docs/reference/dx7-reference-renderer.md` pins.
#[test]
fn a_stepped_bend_holds_and_jumps() {
    let performance = Performance {
        bend_range: BendRange::new(2).expect("a real range"),
        bend_step: BendStep::new(1).expect("a real step"),
        ..Performance::OPENS_AT
    };
    // Every position from the centre upwards, in the units the message carries.
    let landed: Vec<f64> = (0..=8191)
        .map(|above| performance.bend_semitones(BEND_CENTRE + above))
        .collect();
    let mut jumps = 0_usize;
    for pair in landed.windows(2) {
        let step = pair[1] - pair[0];
        assert!(
            step >= 0.0,
            "a stepped bend must never go backwards as the wheel goes up"
        );
        if step > 0.0 {
            jumps += 1;
            assert!(
                (step - 1.0).abs() < 0.01,
                "at a step of one the jumps must be a semitone, and one is {step}"
            );
        }
    }
    assert!(
        jumps == 12,
        "an octave in semitone jumps is twelve jumps, and there were {jumps}"
    );
    // An octave less about a hundredth of a semitone, from the DX7 reference engine's integer
    // arithmetic: it divides 8191 by the number of steps and multiplies back, so twelve steps of
    // 682 reach 8184 of a possible 8192. The bound is two hundredths of a semitone because that
    // shortfall is 0.012 of one.
    let widest = performance.bend_semitones(BEND_LARGEST);
    assert!(
        (widest - 12.0).abs() < 0.02,
        "a stepped bend spans an octave whatever the range is set to, and this one spans {widest}"
    );
}

/// Master tuning shifts the pitch by the number of cents set, and concert pitch multiplies by
/// exactly 1.
#[test]
fn tuning_moves_the_instrument_by_the_cents_asked_for() {
    let at_rest = Performance::OPENS_AT;
    assert!(
        is_exactly_one(at_rest.tune_factor()),
        "concert pitch must multiply by exactly one"
    );
    for cents in [-75_i16, -50, -1, 1, 25, 75] {
        let performance = Performance {
            tune: Tune::new(cents).expect("a real tuning"),
            ..Performance::OPENS_AT
        };
        let wanted = (f64::from(cents) / 1200.0).exp2();
        let got = performance.tune_factor();
        assert!(
            (got - wanted).abs() < SAME_INTERVAL,
            "{cents} cents must multiply the pitch by {wanted}, and it multiplies by {got}"
        );
    }
}

/// Master tuning stops at the ends of its range rather than wrapping or going past them: 76 cents
/// either way is refused, and a larger request is clamped to the end.
///
/// `ST.PLAY.11`'s sixth criterion.
#[test]
fn the_tuning_stops_at_the_end_of_its_range() {
    assert!(Tune::new(76).is_none(), "76 cents is past the range");
    assert!(Tune::new(-76).is_none(), "minus 76 cents is past the range");
    assert!(
        Tune::nearest(4000).get() == Tune::FURTHEST,
        "asking for more than the range gives the end of it"
    );
    assert!(
        Tune::nearest(-4000).get() == -Tune::FURTHEST,
        "asking for less than the range gives the other end of it"
    );
}

/// With the mod wheel assigned to nothing, no wheel position changes anything: over the whole
/// travel the LFO is exactly the patch's own and the gain is exactly 1, on a patch with no LFO
/// modulation and on one with it.
///
/// One of the tests `CAP.IO.PERFORM` names.
#[test]
fn a_wheel_pointed_at_nothing_changes_nothing() {
    let performance = Performance {
        mod_assign: ModAssign::NOTHING,
        ..Performance::OPENS_AT
    };
    for sound in [Lfo::STILL, a_moving_lfo()] {
        for position in 0..=FULL {
            let mut controls = Wheels::AT_REST;
            controls.modulate_to(position);
            let applied = performance.applied(controls);
            assert!(
                applied.lfo_control == ControlDepth::NONE
                    && PreparedLfo::with_controls(&sound, applied.lfo_control)
                        == PreparedLfo::of(&sound),
                "a wheel pointed at nothing must leave the sound's own oscillator alone, and at \
                 {position} it gave {:?}",
                applied.lfo_control
            );
            assert!(
                is_exactly_one(applied.gain),
                "and must leave how loud the instrument is exactly alone, not {}",
                applied.gain
            );
            assert!(
                applied.changes_nothing(),
                "so nothing at all changes: {applied:?}"
            );
        }
    }
}

/// With the mod wheel not assigned to Volume, the Volume gain is exactly 1 at every wheel position;
/// assigned to it, the wheel at minimum is silent, at maximum above 0.97, and never quieter as it
/// rises.
///
/// One of the tests `CAP.IO.PERFORM` names, and the trap: the Volume destination is an
/// attenuation, so holding it closed when it is not assigned would make an instrument with nothing
/// assigned play silently. The DX7 reference engine holds it at its ceiling in that case
/// (`Controllers::refresh` sets it to 127), and so does this.
#[test]
fn an_unassigned_volume_destination_is_wide_open() {
    let unassigned = Performance {
        mod_assign: ModAssign {
            pitch: true,
            amp: true,
            volume: false,
        },
        ..Performance::OPENS_AT
    };
    for position in 0..=FULL {
        let mut controls = Wheels::AT_REST;
        controls.modulate_to(position);
        let gain = unassigned.overall_gain(unassigned.reach(controls.modulation()));
        assert!(
            is_exactly_one(gain),
            "with nothing pointed at it the loudness destination must sit wide open at every wheel \
             position, and at {position} it sat at {gain}"
        );
    }

    // Assigned to Volume, the wheel is a volume control: down is silent, up is open.
    let assigned = Performance {
        mod_assign: ModAssign {
            pitch: false,
            amp: false,
            volume: true,
        },
        ..Performance::OPENS_AT
    };
    assert!(
        assigned.overall_gain(assigned.reach(0)) == 0.0,
        "pointed at the loudness and pushed all the way down, the instrument is silent — which is \
         the original instrument's own behaviour and the reason this is not what it opens with"
    );
    let full = assigned.overall_gain(assigned.reach(FULL));
    assert!(
        full > 0.97,
        "and pushed all the way up it is all but wide open, not {full}"
    );
    let mut rising = 0.0;
    for position in 0..=FULL {
        let here = assigned.overall_gain(assigned.reach(position));
        assert!(
            here >= rising,
            "raising the wheel must never make the instrument quieter"
        );
        rising = here;
    }
}

/// The mod wheel raises the patch's own LFO modulation and adds none of its own: assigned to LFO
/// Pitch, at maximum it gives no pitch modulation to a patch with pitch modulation sensitivity 0,
/// raises the pitch modulation depth above the patch's own, leaves the amplitude modulation depth
/// alone, and at no position reduces the patch's own pitch modulation.
///
/// `ST.PLAY.09`'s fifth criterion, which makes the wheel mean the same on every patch: a patch with
/// pitch modulation sensitivity 0 gets no vibrato from the wheel however far it is pushed.
#[test]
fn the_wheel_opens_the_sounds_own_movement_and_adds_none() {
    let performance = Performance {
        mod_assign: ModAssign {
            pitch: true,
            amp: false,
            volume: false,
        },
        ..Performance::OPENS_AT
    };
    let deaf = Lfo {
        pitch_sensitivity: PitchSensitivity::new(0).expect("a real sensitivity"),
        ..a_moving_lfo()
    };
    let mut controls = Wheels::AT_REST;
    controls.modulate_to(FULL);
    let applied = performance.applied(controls);
    let deaf_lfo = PreparedLfo::with_controls(&deaf, applied.lfo_control);
    // Moments over the first 10 seconds, inside and after any LFO delay.
    let moments = (0..400).map(|step| f64::from(step) * 0.025);
    for seconds in moments.clone() {
        let at = Moment::new(seconds).expect("a real moment");
        let state = deaf_lfo.state_at(at, LfoClock::AT_THE_BEGINNING);
        assert!(
            deaf_lfo.octaves(state) == 0.0
                && deaf_lfo.phase_offset_per_hz(at, LfoClock::AT_THE_BEGINNING) == 0.0,
            "a sound that does not follow its oscillator in pitch must be unmoved by a wheel \
             pointed at the pitch, and at {seconds} seconds it moved"
        );
    }

    // A patch with pitch modulation sensitivity has its pitch modulation raised, never reduced.
    let sound = a_moving_lfo();
    let opened = performance.applied(controls).lfo_control;
    assert!(
        opened.pitch > sound.pitch_depth,
        "a wheel pushed all the way up must open the movement further than the sound asks for \
         itself: {:?} against {:?}",
        opened.pitch,
        sound.pitch_depth
    );
    assert!(
        opened.amp == LfoDepth::NONE,
        "and must leave the destination it is not pointed at alone"
    );
    let own = PreparedLfo::of(&sound);
    for position in 0..=FULL {
        let mut controls = Wheels::AT_REST;
        controls.modulate_to(position);
        let opened = PreparedLfo::with_controls(&sound, performance.applied(controls).lfo_control);
        for seconds in moments.clone() {
            let at = Moment::new(seconds).expect("a real moment");
            let state = own.state_at(at, LfoClock::AT_THE_BEGINNING);
            assert!(
                opened.octaves(state).abs() >= own.octaves(state).abs(),
                "the engine takes the larger of the two, so the wheel can never close a sound's \
                 own movement, and at {position} and {seconds} seconds it did"
            );
        }
    }
}

/// The mod wheel's reach follows the DX7 reference engine's arithmetic: 0 at minimum, 125 at full
/// travel and full range, 63 at full travel and half range, and 0 at every position with a range
/// of 0.
///
/// The reach is the position multiplied by a hundredth of the range, truncated to an integer, as
/// in `Controllers::applyMod`. At full travel and full range that is 125 of a possible 127, the
/// DX7's own slight shortfall.
#[test]
fn the_reach_is_the_reference_instruments_own_arithmetic() {
    let whole = Performance {
        mod_range: ModRange::WHOLE,
        ..Performance::OPENS_AT
    };
    assert!(whole.reach(0) == 0, "a wheel at the bottom reaches nothing");
    assert!(
        whole.reach(FULL) == 125,
        "the whole travel at the whole range reaches 125, not {}",
        whole.reach(FULL)
    );
    let none = Performance {
        mod_range: ModRange::NONE,
        ..Performance::OPENS_AT
    };
    for position in 0..=FULL {
        assert!(
            none.reach(position) == 0,
            "a range of nothing reaches nothing at every position"
        );
    }
    let half = Performance {
        mod_range: ModRange::new(50).expect("a real range"),
        ..Performance::OPENS_AT
    };
    assert!(
        half.reach(FULL) == 63,
        "half the range at the whole travel reaches 63, not {}",
        half.reach(FULL)
    );
}

/// The conversion from the mod wheel's reach to the patch's 0 to 99 LFO depth scale gives 0 at a
/// reach of 0, 97 at full reach, 48 at half, and the largest depth for any reach beyond.
///
/// The conversion is derived from the DX7 reference engine's arithmetic rather than chosen; this
/// pins it at the two ends and in the middle, so that a later change to it is visible. Full reach
/// gives 97, two short of the most a patch's own LFO depth can be.
#[test]
fn what_a_full_wheel_is_worth_on_the_sounds_own_scale() {
    assert!(
        depth_reaching(0) == LfoDepth::NONE,
        "a control reaching nothing is worth no depth at all"
    );
    assert!(
        depth_reaching(125).get() == 97,
        "the whole travel at the whole range is worth 97 of a possible 99, not {}",
        depth_reaching(125).get()
    );
    assert!(
        depth_reaching(62).get() == 48,
        "half the travel is worth about half the depth, not {}",
        depth_reaching(62).get()
    );
    assert!(
        depth_reaching(10_000) == LfoDepth::LARGEST,
        "a reach beyond anything a control can send is held at the largest depth there is"
    );
}

/// A pitch bend or mod wheel position past the largest its message can carry is clamped to the
/// largest.
///
/// The audio thread applies these positions and has no one to report a refusal to, so a position
/// past the end of a message's range is taken as that end rather than refused or wrapped.
#[test]
fn a_control_position_is_held_inside_its_range() {
    let mut controls = Wheels::AT_REST;
    assert!(controls.at_rest(), "the resting position is at rest");
    controls.bend_to(u16::MAX);
    assert!(
        controls.bend() == BEND_LARGEST,
        "a bend past the largest a message carries is held at the largest"
    );
    controls.modulate_to(u8::MAX);
    assert!(
        controls.modulation() == CONTROL_LARGEST,
        "a wheel past the largest a message carries is held at the largest"
    );
    assert!(!controls.at_rest(), "and it is no longer at rest");
}

/// `Applied::changes_nothing` is false when the note pitch factor, the gain or the mod wheel's LFO
/// depth is not neutral.
///
/// A guard on the check the at-rest guarantee relies on: if `changes_nothing` answered true while
/// a value was not neutral, every test that uses it would pass while the output changed. The
/// fixed-frequency pitch factor, the fourth value, is not varied here.
#[test]
fn changing_nothing_means_all_four_values_are_neutral() {
    let moved = Applied {
        note_factor: 1.000_001,
        fixed_factor: 1.0,
        lfo_control: ControlDepth::NONE,
        gain: 1.0,
    };
    assert!(
        !moved.changes_nothing(),
        "a pitch factor that is not exactly one is a change"
    );
    let quieter = Applied {
        note_factor: 1.0,
        fixed_factor: 1.0,
        lfo_control: ControlDepth::NONE,
        gain: 0.999,
    };
    assert!(
        !quieter.changes_nothing(),
        "a gain that is not exactly one is a change"
    );
    let opened = Applied {
        note_factor: 1.0,
        fixed_factor: 1.0,
        lfo_control: ControlDepth {
            pitch: LfoDepth::LARGEST,
            amp: LfoDepth::NONE,
        },
        gain: 1.0,
    };
    assert!(
        !opened.changes_nothing(),
        "an LFO depth from the wheel is a change"
    );
}

/// With pitch bend switched off, no wheel position bends, smooth or stepped, and switching it on
/// again restores the range and step.
///
/// This asserts the two things that make the switch worth having over a range of 0: it stops a
/// stepped bend, which a range of 0 does not, because a stepped bend ignores the range; and it
/// keeps the range and the step, so switching on again restores the player's bend rather than a
/// wheel to set up again.
#[test]
fn a_switched_off_wheel_bends_nothing_and_forgets_nothing() {
    for step in [BendStep::SMOOTH, BendStep::new(1).expect("a real step")] {
        let off = Performance {
            bend_on: false,
            bend_range: BendRange::new(12).expect("a real range"),
            bend_step: step,
            ..Performance::OPENS_AT
        };
        for position in [
            0,
            1,
            BEND_CENTRE - 1,
            BEND_CENTRE,
            BEND_CENTRE + 1,
            BEND_LARGEST,
        ] {
            let moved = off.bend_semitones(position);
            assert!(
                moved.abs() < f64::EPSILON,
                "a wheel switched off must bend nothing at {position} with a step of {}, \
                 and it bends {moved}",
                step.get()
            );
        }
        // Switched on again, the same settings bend as before.
        let on = Performance {
            bend_on: true,
            ..off
        };
        let moved = on.bend_semitones(BEND_LARGEST);
        assert!(
            moved > 11.0,
            "the range and the step must survive the switch: fully up should still reach an \
             octave with a step of {}, and it reaches {moved}",
            step.get()
        );
    }
}

/// The bend step runs from 0, continuous, to 12, an octave, and refuses anything above it: both
/// ends of the range are held.
#[test]
fn the_bend_step_runs_from_continuous_to_an_octave() {
    assert_eq!(BendStep::new(0).map(BendStep::get), Some(0));
    assert_eq!(BendStep::new(12).map(BendStep::get), Some(12));
    assert_eq!(BendStep::SMOOTH.get(), 0);
    assert_eq!(BendStep::LARGEST.get(), 12);
    assert!(BendStep::new(13).is_none());
}
