//! Tests for the Keyboard scaling group: keyboard level scaling and velocity sensitivity.
//! `CAP.UI.OPERATOR.KEYBOARD`.

use crate::convert::count_to_f64;
use crate::patches::Saving;
use crate::run::test_support::told;
use phaisor_engine::graph::{OPERATORS, Operator};
use phaisor_engine::op::{Key, Moment, Span, Velocity};
use phaisor_engine::render::Level;

use crate::run::Setting;
use crate::run::test_support::{op, opened_on_my_sounds, peak_at, with_every_operator};
use crate::side::Side;

/// Vel sens acts on every selected operator, and each one's headroom follows. The operators not
/// selected keep what they had.
#[test]
fn vel_sens_acts_on_every_picked_operator() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    let before: Vec<u8> = (0..OPERATORS)
        .map(|place| state.patch().operators[place].velocity.get())
        .collect();
    assert!(
        before.iter().all(|setting| *setting != 5),
        "the reading needs operators that do not already hold 5"
    );
    // Levels below full, so each operator's headroom depends on its Vel sens and a stale value
    // would show.
    for place in 0..OPERATORS {
        state.patch_mut().operators[place].level =
            Level::new(0.3 + 0.05 * count_to_f64(place)).expect("a level from 0.3 to 0.55");
        state.patch_mut().operators[place].level_scaling.headroom =
            super::super::splits::room_above(&state.patch().operators[place]);
    }
    state.also[1] = true;
    state.also[3] = true;
    state.set_velocity(op(1), 5.0);
    for place in [0usize, 1, 3] {
        assert_eq!(
            state.patch().operators[place].velocity.get(),
            5,
            "operator {} was picked and did not take the new Vel sens",
            place + 1
        );
        assert_eq!(
            state.patch().operators[place].level_scaling.headroom,
            super::super::splits::room_above(&state.patch().operators[place]),
            "operator {} was picked and its room above was not worked out again",
            place + 1
        );
    }
    for place in [2usize, 4, 5] {
        assert_eq!(
            state.patch().operators[place].velocity.get(),
            before[place],
            "operator {} was not picked and its Vel sens changed",
            place + 1
        );
    }
}

/// Each keyboard level scaling control acts on every selected operator, and only that one setting
/// moves, as Vel sens does above. Moving the break point, either side's depth or either side's
/// curve gives every selected operator that setting; each keeps its own other four. The operators
/// not selected keep all five. Every operator starts with all five different from every other's,
/// so a scaling copied whole from the one being edited would show.
#[test]
fn keyboard_scaling_acts_on_every_picked_operator() {
    use crate::keyboard::BreakSide;
    use phaisor_engine::op::{Curve, Key, LevelScaling, ScalingDepth};

    type Movement = fn(&mut Setting);
    type Expected = fn(LevelScaling) -> LevelScaling;
    let movements: [(&str, Movement, Expected); 5] = [
        (
            "break key",
            |state| state.set_keyboard_break(op(1), 72.0),
            |scaling| LevelScaling {
                break_point: Key::new(72).expect("a real key"),
                ..scaling
            },
        ),
        (
            "depth below",
            |state| state.set_keyboard_depth(op(1), BreakSide::Left, 77.0),
            |scaling| LevelScaling {
                left: ScalingDepth::new(77).expect("a real depth"),
                ..scaling
            },
        ),
        (
            "depth above",
            |state| state.set_keyboard_depth(op(1), BreakSide::Right, 88.0),
            |scaling| LevelScaling {
                right: ScalingDepth::new(88).expect("a real depth"),
                ..scaling
            },
        ),
        (
            "curve below",
            |state| state.set_keyboard_shape(op(1), BreakSide::Left, 2),
            |scaling| LevelScaling {
                left_curve: Curve::PositiveExponential,
                ..scaling
            },
        ),
        (
            "curve above",
            |state| state.set_keyboard_shape(op(1), BreakSide::Right, 3),
            |scaling| LevelScaling {
                right_curve: Curve::PositiveLinear,
                ..scaling
            },
        ),
    ];
    for (named, movement, expected) in movements {
        let mut state = Setting::default();
        with_every_operator(&mut state);
        for place in 0..OPERATORS {
            let step = u8::try_from(place).expect("six operators");
            state.patch_mut().operators[place].level_scaling = LevelScaling {
                break_point: Key::new(30 + 10 * step).expect("a real key"),
                left: ScalingDepth::new(10 + 5 * step).expect("a real depth"),
                right: ScalingDepth::new(40 + 5 * step).expect("a real depth"),
                left_curve: Curve::ALL[place % 4],
                right_curve: Curve::ALL[(place + 1) % 4],
                headroom: 0,
            };
            state
                .in_hand_mut()
                .room_above_follows_the_strength(Operator::ALL[place]);
        }
        let before: Vec<LevelScaling> = (0..OPERATORS)
            .map(|place| state.patch().operators[place].level_scaling)
            .collect();
        state.also[1] = true;
        state.also[3] = true;
        movement(&mut state);
        for place in [0usize, 1, 3] {
            assert_eq!(
                state.patch().operators[place].level_scaling,
                expected(before[place]),
                "operator {} was picked: it should take the new {named} and keep its own other \
                 keyboard scaling",
                place + 1
            );
        }
        for place in [2usize, 4, 5] {
            assert_eq!(
                state.patch().operators[place].level_scaling,
                before[place],
                "operator {} was not picked and its keyboard scaling changed when the {named} moved",
                place + 1
            );
        }
    }
}

/// A two-operator patch: operator 2 modulates operator 1, the only carrier.
///
/// A modulator is what makes velocity sensitivity's guarantee checkable. On a carrier alone, higher
/// velocity changes only the level, and `ST.PATCH.03` criterion 1 asks for a change of timbre. A
/// modulator played harder modulates its carrier more deeply, which makes the sound brighter and
/// not merely louder.
///
/// Both operators start with velocity sensitivity 0, unlike the opening patch, which sets 2 on
/// every operator so that a new patch responds to velocity at all. Left at 2, the carrier's own
/// level would change with velocity too.
fn two_parts_one_modulating_the_other() -> Setting {
    let mut state = Setting::default();
    state.add_operator();
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(2), op(1))
        .expect("one modulator closes no loop")
        .set_carrier(op(2), false);
    state.set_velocity(op(1), 0.0);
    state.set_velocity(op(2), 0.0);
    state
}

/// Velocity sensitivity is heard as a change of timbre, not only of level: `ST.PATCH.03`
/// criterion 1.
///
/// A test that a setting reaches the audio thread is not accepted as a test that it is heard, since
/// a value can arrive and still be silent. So this renders the patch and measures it.
///
/// Two renderings are normalised to the same peak before they are compared. A change of level alone
/// disappears under normalisation and the two become identical; a change of timbre survives it.
/// That is the criterion, and it is why the comparison is made on the normalised samples.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the specification guarantees bit-identical output here, not closeness"
)]
fn following_velocity_changes_the_tone_and_not_only_the_loudness() {
    use phaisor_tooling::sweep::{How, render_ours_how};

    /// How far a normalised sample must change before the timbre counts as changed. A chosen
    /// figure, not a measurement, with the same bound and reasoning as this project's other "is
    /// heard" tests.
    const HEARD: f64 = 0.01;
    const SOFT: u8 = 30;
    const HARD: u8 = 127;
    const SECONDS: f64 = 1.5;
    const HELD: f64 = 1.0;

    let at_velocity = |state: &Setting, how_hard: u8| -> Vec<f64> {
        let how = How {
            velocity: Velocity::new(how_hard).expect("a velocity, 1 to 127"),
            ..How::compared(
                Span::new(SECONDS).expect("a length of time"),
                Moment::new(HELD).expect("a time after note-on"),
            )
        };
        render_ours_how(state.patch(), Key::MIDDLE_C, how)
    };
    // Every sample divided by the peak, so two renderings that differ only in level become the same
    // rendering. A silent rendering is left as it is rather than divided by zero.
    let scaled = |samples: &[f64]| -> Vec<f64> {
        let loudest = samples.iter().fold(0.0_f64, |most, s| most.max(s.abs()));
        if loudest <= 0.0 {
            return samples.to_vec();
        }
        samples.iter().map(|s| s / loudest).collect()
    };
    let furthest = |a: &[f64], b: &[f64]| -> f64 {
        assert_eq!(
            a.len(),
            b.len(),
            "two renderings of one note are equal length"
        );
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).abs())
            .fold(0.0, f64::max)
    };

    // The control case: the same patch played at the same velocity twice must be bit-identical, or
    // nothing below means anything.
    let none = two_parts_one_modulating_the_other();
    assert_eq!(
        furthest(&at_velocity(&none, HARD), &at_velocity(&none, HARD)),
        0.0,
        "the same patch struck the same way twice must be identical"
    );

    // At velocity sensitivity 0 the patch sounds the same at any velocity, criterion 1's other
    // half. Bit for bit, because the specification guarantees exactness here, not closeness.
    assert_eq!(
        furthest(&at_velocity(&none, SOFT), &at_velocity(&none, HARD)),
        0.0,
        "at nothing, how hard the key is struck must change the operator not at all"
    );

    // Raised on the modulator alone, the two velocities differ in timbre, which survives the
    // normalisation. The carrier is left at 0 deliberately: raised too, velocity would change the
    // level as well, and the point here is that timbre changes on its own.
    let mut following = two_parts_one_modulating_the_other();
    following.set_velocity(op(2), 7.0);
    assert_eq!(
        following.patch().operators[1].velocity.get(),
        7,
        "the strongest following must be reachable from the screen"
    );
    let soft = at_velocity(&following, SOFT);
    let hard = at_velocity(&following, HARD);
    let tone = furthest(&scaled(&soft), &scaled(&hard));
    assert!(
        tone > HEARD,
        "a soft and a hard strike must differ in tone once the control is raised, and differed by \
         {tone} once loudness was taken out"
    );
    println!("soft against hard, loudness taken out: {tone:.4}");
}

/// The velocity sensitivity the screen shows is what the patch carries (`ST.PATCH.03` criterion
/// 9), and the setting survives a save and a reload (criterion 11).
#[test]
fn the_velocity_sensitivity_is_shown_saved_and_reloaded() {
    let directory = phaisor_test_support::Scratch::new("ui-run-strike-round-trip");

    let mut state = opened_on_my_sounds(&directory);
    state.set_velocity(op(1), 5.0);
    assert_eq!(
        state.view(None).panels.operators[0].velocity,
        5,
        "the screen must show the setting the operator actually carries"
    );

    assert!(
        told(state.save_into("strike", None, Saving::New)).is_none(),
        "saving must not refuse"
    );
    let mut reopened = opened_on_my_sounds(&directory);
    assert!(
        told(reopened.load_saved(Side::Lower, "strike")).is_none(),
        "loading back must not refuse"
    );
    assert_eq!(
        reopened.patch().operators[0].velocity.get(),
        5,
        "the setting left is the setting you get back"
    );
}

/// A velocity sensitivity from the screen is held inside 0 to 7 rather than refused, NaN included,
/// and rounds to the nearest setting.
#[test]
fn the_velocity_sensitivity_is_held_inside_its_range() {
    for (typed, expected) in [
        (-100.0, 0),
        (0.0, 0),
        (3.4, 3),
        (3.6, 4),
        (7.0, 7),
        (100.0, 7),
        (f64::NAN, 0),
    ] {
        let mut state = Setting::default();
        state.set_velocity(op(1), typed);
        assert_eq!(
            state.patch().operators[0].velocity.get(),
            expected,
            "a typed {typed} should settle at {expected}"
        );
        assert_eq!(
            state.view(None).panels.operators[0].velocity,
            expected,
            "and the screen should show what it settled at"
        );
    }
}

/// Each of the four keyboard level scaling curves, set from the panel, is heard as that curve and
/// not another (`ST.PATCH.03` criteria 7 and 8), measured from rendered notes rather than read
/// back.
///
/// The break point and three keys above it are rendered and the peak level of each is measured.
/// Two things then distinguish all four: whether the level rises or falls as the key moves away
/// from the break point, and whether it does so linearly or exponentially. An exponential curve
/// changes little near the break point and quickly far from it, so its middle key lies below the
/// straight line between its ends; a linear one lies on that line.
///
/// Long because each fixed figure carries the reason it was chosen, and the four curves are
/// rendered and judged in one loop, on the same terms.
#[test]
fn each_of_the_four_keyboard_shapes_is_heard_as_that_shape() {
    use phaisor_engine::op::{Curve, LevelScaling, ScalingDepth};

    /// The break point, and three keys above it, two octaves apart.
    ///
    /// The break point is low and the keys spread wide deliberately. The DX7's own table for an
    /// exponential curve is a straight line for its first ten entries and bends only after them, so
    /// an exponential side measured close to the break point is indistinguishable from a linear one
    /// because the measurement never reaches the bend. These keys reach group thirty of that table,
    /// where the bend is unmistakable.
    const BREAK: u8 = 24;
    const ABOVE: [u8; 3] = [48, 72, 96];
    /// The scaling depth, of the 99 the setting offers.
    ///
    /// Not the steepest, because the steepest does not fit. A curve that makes an operator louder
    /// is held where the operator reaches full level, and at the steepest depth a linear curve
    /// wants about 95 of the DX7's level units where the most any audible operator can have is 79.
    /// Setting the headroom to 99 by hand would measure the curves in a state no patch can reach.
    const DEPTH: u8 = 40;
    /// The operator's output level, which decides its headroom.
    ///
    /// Low on purpose: what is measured is the ratio between keys, and this level leaves 88 units
    /// of headroom where the widest of the four curves wants 77.
    ///
    /// Only for the two curves that make it louder. The envelope includes the operator's output
    /// level, as the DX7's does, so an operator this quiet made quieter still by a curve reaches
    /// the DX7's floor at the far key and is silent there, on the DX7 reference too. The two
    /// falling curves need no headroom, so they start at full level and fall from there.
    const STRENGTH: f64 = 0.0005;
    /// The output level of the two falling curves: full, so their whole range stays above the
    /// floor.
    const STRENGTH_FALLING: f64 = 1.0;
    /// How far from the straight line a curve must lie before it counts as exponential, as a share
    /// of its whole range. A chosen figure, not a measurement: it says "visibly bent" rather than
    /// pinning a value that would change whenever the timbre did.
    const BENT: f64 = 0.05;

    let loudness =
        |state: &Setting, key: u8| peak_at(state.patch(), Key::new(key).expect("a real key"));

    for (which, curve) in Curve::ALL.iter().enumerate() {
        let mut state = Setting::default();
        // The output level is set well below full first, through the Level control, because that
        // is what gives the operator headroom, and a rising curve needs headroom to rise into. A
        // headroom written by hand would be a value the interface cannot produce. The Level control
        // is a position on a fader, the amplitude being the travel cubed, so the level is sent as
        // the position that gives it, as the dial would.
        let written: f64 =
            if *curve == Curve::PositiveExponential || *curve == Curve::PositiveLinear {
                STRENGTH
            } else {
                STRENGTH_FALLING
            };
        state.set_level(op(1), written.cbrt());
        state.set_velocity(op(1), 0.0);
        // Scaling above the break point and none below it, so that what is measured is one side's
        // curve and nothing else.
        state.change_keyboard(op(1), |scaling| LevelScaling {
            break_point: phaisor_engine::op::Key::new(BREAK).expect("a real key"),
            left: ScalingDepth::NONE,
            right: ScalingDepth::new(DEPTH).expect("within the ninety-nine on offer"),
            left_curve: Curve::NegativeLinear,
            right_curve: *curve,
            ..scaling
        });

        let at_break = loudness(&state, BREAK);
        let heard: Vec<f64> = ABOVE.iter().map(|key| loudness(&state, *key)).collect();
        assert!(
            at_break > 0.0,
            "the operator must be audible at the break key"
        );

        // As a log2 ratio to the level at the break point, which makes the two directions
        // comparable.
        let travel: Vec<f64> = heard.iter().map(|l| (l / at_break).log2()).collect();
        let furthest = travel[2];
        assert!(
            furthest.abs() > 0.5,
            "shape {which} should change the strength well away from the break key, and moved \
             {furthest} octaves"
        );

        // Rising or falling, which separates the two negative curves from the two positive ones.
        let rises = *curve == Curve::PositiveExponential || *curve == Curve::PositiveLinear;
        assert_eq!(
            furthest > 0.0,
            rises,
            "shape {which} should {} the strength away from the break key, and moved {furthest} \
             octaves",
            if rises { "raise" } else { "lower" }
        );

        // Linear or exponential, which separates the two within each pair. The middle of the three
        // keys is compared with the straight line between the break point and the furthest key.
        //
        // The middle key is two thirds of the way to the furthest, not half, because the three keys
        // are spread evenly above the break point; at a half, the linear curves would read as bent
        // by 0.16 of their range.
        let along = f64::from(ABOVE[1] - BREAK) / f64::from(ABOVE[2] - BREAK);
        let on_the_line = furthest * along;
        let bend = (travel[1] - on_the_line) / furthest.abs();
        let is_even = *curve == Curve::NegativeLinear || *curve == Curve::PositiveLinear;
        if is_even {
            assert!(
                bend.abs() < BENT,
                "shape {which} is the even one and its middle key should sit on the straight line, \
                 and sat {bend} of the travel off it"
            );
        } else {
            assert!(
                bend.abs() > BENT,
                "shape {which} is the curved one and its middle key should sit off the straight \
                 line, and sat {bend} of the travel off it"
            );
        }
        println!(
            "shape {which}: {furthest:.2} octaves at the far key, middle {bend:.3} of the travel off \
             the line"
        );
    }
}

/// The five keyboard level scaling settings survive a save and a reload (`ST.PATCH.03` criterion
/// 11), and the screen shows what a loaded patch carries (criterion 9).
#[test]
fn the_keyboard_settings_are_shown_saved_and_reloaded() {
    let directory = phaisor_test_support::Scratch::new("ui-run-keyboard-round-trip");

    let mut state = opened_on_my_sounds(&directory);
    state.set_keyboard_break(op(1), 48.0);
    state.set_keyboard_depth(op(1), crate::keyboard::BreakSide::Left, 60.0);
    state.set_keyboard_depth(op(1), crate::keyboard::BreakSide::Right, 30.0);
    state.set_keyboard_shape(op(1), crate::keyboard::BreakSide::Left, 1);
    state.set_keyboard_shape(op(1), crate::keyboard::BreakSide::Right, 3);

    let before = state.view(None);
    let seen = &before.panels.operators[0].keyboard;
    assert_eq!(seen.break_key, 48, "the screen shows the break key");
    assert_eq!(seen.break_reads, "C3", "and reads it as a note");
    assert_eq!((seen.left_depth, seen.right_depth), (60, 30));
    assert_eq!((seen.left_shape, seen.right_shape), (1, 3));
    assert!(!seen.changes_nothing, "these settings change something");

    assert!(told(state.save_into("across-the-keyboard", None, Saving::New)).is_none());
    let mut fresh = opened_on_my_sounds(&directory);
    assert!(
        fresh.view(None).panels.operators[0]
            .keyboard
            .changes_nothing,
        "a fresh instrument is flat across the keyboard"
    );
    assert!(told(fresh.load_saved(Side::Lower, "across-the-keyboard")).is_none());
    let after = fresh.view(None);
    let back = &after.panels.operators[0].keyboard;
    assert_eq!(
        (
            back.break_key,
            back.left_depth,
            back.right_depth,
            back.left_shape,
            back.right_shape
        ),
        (48, 60, 30, 1, 3),
        "the five settings left are the five you get back"
    );
}

/// Moving Vel sens changes an operator's headroom for keyboard level scaling and leaves its Level
/// where it is. The Level is the operator's peak, at the highest velocity, whatever Vel sens; the
/// DX7's ceiling sits below it by what Vel sens adds at that velocity, so an operator at the DX7's
/// full output level has no headroom at Vel sens 0 and seven of the DX7's units at Vel sens 7.
/// Driven through the methods the commands call, with nothing set directly.
#[test]
fn moving_vel_sens_moves_the_room_above_and_not_the_level() {
    let mut state = Setting::default();
    state.set_level_decibels(op(1), -5.3);
    let level = state.patch().operators[0].level;
    state.set_velocity(op(1), 0.0);
    assert_eq!(
        state.patch().operators[0].level_scaling.headroom,
        0,
        "an operator at the DX7's full output level at Vel sens 0 has no room above it"
    );
    state.set_velocity(op(1), 7.0);
    assert_eq!(
        state.patch().operators[0].level,
        level,
        "Vel sens leaves the Level where it is"
    );
    assert_eq!(
        state.patch().operators[0].level_scaling.headroom,
        7,
        "at Vel sens 7 the DX7's ceiling is seven of its units above that Level"
    );
    state.set_velocity(op(1), 0.0);
    assert_eq!(
        state.patch().operators[0].level_scaling.headroom,
        0,
        "back at Vel sens 0 the room is gone again"
    );
}

/// The two positive keyboard level scaling curves do something when driven as a player drives
/// them: the graph is not flat and the operator is louder above the break point.
///
/// Nothing is set directly. The operator's output level, curve and depth are all set through the
/// methods the registered commands call, and what is asserted is what comes back: the drawn line in
/// the view, and the rendered audio. The headroom field is never written, because a headroom
/// written by hand is a value the interface cannot produce and would hide a fault in computing it.
#[test]
fn the_louder_shapes_across_the_keyboard_do_something_when_driven_from_the_screen() {
    /// The break point, and a key well above it.
    const BREAK: f64 = 60.0;
    const HIGH: u8 = 96;
    /// The positions, in the engine's own list of four curves, of the two positive curves.
    const LOUDER: [usize; 2] = [2, 3];

    let loudness =
        |state: &Setting, key: u8| peak_at(state.patch(), Key::new(key).expect("a real key"));

    for shape in LOUDER {
        let mut state = Setting::default();
        // The output level turned down, which is what gives the operator headroom for the curve to
        // rise into.
        state.set_level(op(1), 0.25);
        state.set_velocity(op(1), 0.0);
        state.set_keyboard_break(op(1), BREAK);
        state.set_keyboard_shape(op(1), crate::keyboard::BreakSide::Right, shape);
        state.set_keyboard_depth(op(1), crate::keyboard::BreakSide::Right, 99.0);

        // The graph: the line is drawn from the engine's own level at each key, so a flat line
        // means the level is flat too.
        let drawn = points_of_the_keyboard_line(&state.view(None).panels.keyboard_drawing);
        let highest = drawn.iter().copied().fold(f64::MAX, f64::min);
        let lowest = drawn.iter().copied().fold(f64::MIN, f64::max);
        assert!(
            lowest - highest > 1.0,
            "shape {shape} at full depth drew a line spanning {} pixels: a flat line",
            lowest - highest
        );

        // The audio too, because a drawing that agreed with a faulty engine would still be wrong:
        // above the break point the operator must be louder.
        let at_break = loudness(&state, 60);
        let up_high = loudness(&state, HIGH);
        assert!(
            at_break > 0.0,
            "the operator must be audible at the break key"
        );
        let travelled = (up_high / at_break).log2();
        assert!(
            travelled > 0.5,
            "shape {shape} should make the operator louder well above the break key, and moved \
             {travelled} octaves"
        );
        println!("shape {shape}: {travelled:.2} octaves louder at key {HIGH} than at the break");
    }
}

/// The vertical positions of the drawn keyboard line, so a test can say whether it is flat.
fn points_of_the_keyboard_line(svg: &str) -> Vec<f64> {
    let marker = r#"class="keyboard-line" d=""#;
    let from = svg.find(marker).expect("the drawing carries a line");
    let rest = &svg[from + marker.len()..];
    let to = rest.find('"').expect("the line's path is closed");
    rest[..to]
        .replace(['M', 'L'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| pair[1].parse().expect("a number"))
        .collect()
}

/// The Keyboard scaling group's All Ops switch. Turned on, every operator takes the selected
/// operator's keyboard level scaling and Vel sens at once, and an edit to one is then made to all,
/// including an operator added later; each operator's headroom is computed from its own Level.
/// Turned off, each is edited alone again.
///
/// Long because it follows one instrument through the switch turned on, an edit, an operator added,
/// one reset and the switch turned off: only together do they show the link holds.
#[test]
fn the_keyboard_scalings_all_ops_switch_links_every_operator() {
    use super::super::splits::room_above;
    use crate::keyboard;
    let mut state = Setting::default();
    state.add_operator();
    state.add_operator();
    // Operator 2 is given settings of its own and selected, so a switch that copied operator 1, or
    // whichever operator came first, would show.
    state.selected = op(2);
    state.set_keyboard_break(op(2), 0.3);
    state.set_keyboard_depth(op(2), keyboard::BreakSide::Right, 0.6);
    state.set_velocity(op(2), 5.0);
    state.set_level(op(3), 0.5);
    let in_hand = state.patch().operators[1];
    for other in [0, 2] {
        assert_ne!(
            (
                in_hand.level_scaling.right,
                in_hand.level_scaling.break_point,
                in_hand.velocity
            ),
            (
                state.patch().operators[other].level_scaling.right,
                state.patch().operators[other].level_scaling.break_point,
                state.patch().operators[other].velocity
            ),
            "the operators start unlinked"
        );
    }
    assert!(
        !state.view(None).panels.keyboard_scaling_linked,
        "the link opens off"
    );

    state.set_keyboard_scaling_linked(true);
    assert!(state.view(None).panels.keyboard_scaling_linked);
    for place in 0..3 {
        let operator = state.patch().operators[place];
        assert_eq!(
            (
                operator.level_scaling.left,
                operator.level_scaling.right,
                operator.level_scaling.break_point
            ),
            (
                in_hand.level_scaling.left,
                in_hand.level_scaling.right,
                in_hand.level_scaling.break_point
            ),
            "operator {} did not take the scaling of the operator in hand",
            place + 1
        );
        assert_eq!(
            operator.velocity,
            in_hand.velocity,
            "operator {}'s Vel sens not linked",
            place + 1
        );
        assert_eq!(
            operator.level_scaling.headroom,
            room_above(&operator),
            "operator {}'s room above was not worked out from its own Level",
            place + 1
        );
    }

    // An edit to an operator other than the selected one is made to all. Vel sens is set to 6, not
    // the 2 a new operator opens with, so an added operator that kept its own would show.
    state.set_keyboard_depth(op(3), keyboard::BreakSide::Left, 0.8);
    state.set_velocity(op(3), 6.0);
    let moved = state.patch().operators[2];
    for place in 0..3 {
        assert_eq!(
            state.patch().operators[place].level_scaling.left,
            moved.level_scaling.left,
            "an edit missed operator {}",
            place + 1
        );
        assert_eq!(state.patch().operators[place].velocity, moved.velocity);
    }
    state.add_operator();
    assert_eq!(
        state.patch().operators[3].level_scaling.left,
        moved.level_scaling.left,
        "an added operator broke the link"
    );
    assert_eq!(
        state.patch().operators[3].velocity,
        moved.velocity,
        "an added operator kept its own Vel sens"
    );
    // An operator reset with Reset joins the link, as the specification says.
    state.reset_operator(op(1));
    assert_eq!(
        (
            state.patch().operators[0].level_scaling.left,
            state.patch().operators[0].velocity
        ),
        (moved.level_scaling.left, moved.velocity),
        "a reset operator broke the link"
    );

    state.set_keyboard_scaling_linked(false);
    state.set_keyboard_depth(op(3), keyboard::BreakSide::Left, 0.1);
    assert_ne!(
        state.patch().operators[0].level_scaling.left,
        state.patch().operators[2].level_scaling.left,
        "unlinked, an edit still reached another operator"
    );
}
