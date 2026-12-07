//! Tests for the Pitch control: the ratio bands, a fixed frequency and the DX7 detune.
//! `CAP.UI.OPERATOR.PITCH`.

use crate::convert::count_to_f64;
use crate::patches::Saving;
use crate::run::test_support::told;
use phaisor_engine::op::{FrequencyRatio, Moment, Tuning};

use crate::pitch;
use crate::run::Setting;
use crate::run::test_support::{op, opened_on_my_sounds, with_every_operator};
use crate::side::Side;

/// A detune the player sets stays where it was set, and the other two bands stay where they were.
///
/// This belongs here rather than in `pitch` because the risk is not in the arithmetic but in
/// recomputing the three bands from the single frequency ratio on every redraw. `pitch::split`
/// always answers with no detune, correctly, because that is the plainest split of a number and is
/// what a loaded patch needs; recomputed on redraw, a detune just set would fold into the fine band
/// and the ring would spring back to its centre.
#[test]
fn the_pitch_bands_stay_where_the_person_put_them() {
    let mut state = Setting::default();
    let step = state.in_hand().pitch_bands[0].step;

    // Set all three bands to values a drag could reach.
    state.in_hand_mut().pitch_bands[0] = pitch::held(pitch::PitchBands {
        step,
        fine: 1.25,
        cents: -18.0,
    });
    state.patch_mut().operators[0].tuning = Tuning::from_ratio(
        FrequencyRatio::new(pitch::pitch_of(state.in_hand().pitch_bands[0]))
            .expect("a positive ratio"),
    );

    // Redrawing must not disturb them: a recomputed split would report 0 cents every time.
    for round in 0..3 {
        let view = state.view(None);
        let bands = &view.panels.operators[0].pitch_bands;
        println!(
            "redraw {round}: step {}, fine {}, cents {}",
            bands.step, bands.fine, bands.cents
        );
        assert_eq!(bands.step, step, "the coarse band moved on redraw {round}");
        assert!(
            (bands.fine - 1.25).abs() < 1e-12,
            "the fine band read {} on redraw {round}",
            bands.fine
        );
        assert!(
            (bands.cents + 18.0).abs() < 1e-12,
            "the detune band read {} cents on redraw {round}, not -18",
            bands.cents
        );
    }

    // The frequency ratio played is what those three bands give.
    let expected = pitch::pitch_of(state.in_hand().pitch_bands[0]);
    assert!(
        (state.patch().operators[0]
            .tuning
            .ratio()
            .expect("it follows the note")
            .get()
            - expected)
            .abs()
            < 1e-15
    );

    // A detune beyond the band's range is held at its end rather than taken.
    let far = pitch::held(pitch::PitchBands {
        step,
        fine: 1.25,
        cents: 900.0,
    });
    assert!(
        (far.cents - pitch::DETUNE_CENTS).abs() < 1e-12,
        "a detune of 900 cents was not held at {}",
        pitch::DETUNE_CENTS
    );
}

/// Setting the pitch bands through the path the interface uses shows up in the next view.
///
/// Driving `Setting` directly would miss a fault between the command and the view, so this drives
/// the function the command drives and then reads the view the page would receive.
#[test]
fn setting_the_pitch_bands_reaches_the_next_view() {
    let mut state = Setting::default();
    let step = state.in_hand().pitch_bands[0].step;

    state.set_pitch_bands(op(1), step, 1.25, -18.0);

    let view = state.view(None);
    let bands = &view.panels.operators[0].pitch_bands;
    println!(
        "after setting: step {} at {}, fine {} at {}, cents {} at {}",
        bands.step, bands.coarse_at, bands.fine, bands.fine_at, bands.cents, bands.detune_at
    );
    assert_eq!(bands.step, step);
    assert!(
        (bands.fine - 1.25).abs() < 1e-12,
        "fine came back {}",
        bands.fine
    );
    assert!(
        (bands.cents + 18.0).abs() < 1e-12,
        "cents came back {}",
        bands.cents
    );

    // The positions the page draws from must move with the values, or the rings stand still while
    // the sound changes.
    assert!(
        (bands.fine_at - pitch::position_of_fine(1.25)).abs() < 1e-12,
        "the fine ring would be drawn at {}",
        bands.fine_at
    );
    assert!(
        (bands.detune_at - pitch::position_of_cents(-18.0)).abs() < 1e-12,
        "the detune ring would be drawn at {}",
        bands.detune_at
    );
    assert!(
        bands.detune_at < 0.5,
        "a negative detune must sit below the middle"
    );
}

/// Fixed frequency and keyboard rate scaling are heard, not merely stored.
///
/// A rendering test rather than a settings test, deliberately: a value can reach the audio thread
/// and still be silent. Each of these settings depends on something else to be audible at all: a
/// fixed frequency is distinguishable from a ratio only if two different keys are played, and rate
/// scaling changes anything only at a key away from the bottom of the keyboard. So the assertion is
/// that a rendering changes at the key where it should, and does not change where it should not.
///
/// Every gesture goes through the method the interface's own command calls, so a control that
/// worked in a test and not in the program would fail here.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "two renders of one patch are bit-identical, so the claim is a difference of exactly zero"
)]
fn the_fixed_pitch_and_the_rate_scaling_are_heard() {
    /// How far a sample must change before a setting counts as heard. A chosen figure, not a
    /// measurement: the same bound and reasoning as `crates/ui/tests/the_oscillator_is_heard.rs`.
    /// It asserts that the change is audible at all, rather than pinning a value that would have to
    /// change whenever the timbre did.
    const HEARD: f64 = 0.01;
    /// A low key and a high key, three octaves apart: middle C and the C three octaves above.
    const LOW: u8 = 60;
    const HIGH: u8 = 96;
    const SECONDS: f64 = 1.5;
    const HELD: f64 = 1.0;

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
    let heard = |state: &Setting, note: u8| -> Vec<f64> {
        phaisor_tooling::sweep::render_ours(
            state.patch(),
            phaisor_engine::op::Key::new(note).expect("a real key"),
            phaisor_engine::op::Span::new(SECONDS).expect("a length of time"),
            Moment::new(HELD).expect("a time after note-on"),
        )
    };

    // The control case: rendering the same patch twice must be bit-identical, or nothing below
    // means anything.
    let opening = Setting::default();
    assert_eq!(
        furthest(&heard(&opening, LOW), &heard(&opening, LOW)),
        0.0,
        "the same patch rendered twice must be identical"
    );

    // A fixed-frequency operator ignores the key. Two keys three octaves apart must give
    // bit-identical renderings, which is what the setting means and the strongest form the
    // assertion can take.
    let mut fixed = Setting::default();
    fixed.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
    assert_eq!(
        furthest(&heard(&fixed, LOW), &heard(&fixed, HIGH)),
        0.0,
        "a fixed operator must sound the same at every key"
    );
    // It must also sound different from the ratio setting at the same key: a switch that silenced
    // the operator would pass the assertion above trivially.
    assert!(
        furthest(&heard(&opening, LOW), &heard(&fixed, LOW)) > HEARD,
        "fixing an operator's pitch must be heard"
    );

    // Switching back to a ratio is heard too, and lands on what the bands read, so the control is
    // reversible. The bands on a fresh instrument read a ratio of 1.
    let mut back = fixed;
    back.set_ratio_mode(op(1));
    assert_eq!(
        furthest(&heard(&opening, LOW), &heard(&back, LOW)),
        0.0,
        "switching back to following the key must give the sound that was there before"
    );

    // Rate scaling is heard at a high key. The DX7's rule counts from below the bottom of a piano
    // keyboard, so the lowest keys gain almost nothing; this asserts the change at the high key
    // only, and does not render the scaled patch at the low key.
    let mut scaled = Setting::default();
    scaled.set_rate_scaling(
        op(1),
        f64::from(phaisor_engine::op::RateScaling::STRONGEST.get()),
    );
    assert_eq!(
        scaled.patch().operators[0].envelope.scaling.get(),
        phaisor_engine::op::RateScaling::STRONGEST.get(),
        "the strongest rate scaling must be reachable from the screen"
    );
    assert!(
        furthest(&heard(&opening, HIGH), &heard(&scaled, HIGH)) > HEARD,
        "rate scaling must be heard at a key well up the keyboard"
    );

    // Rate scaling 0 renders exactly as the opening patch, which carries none.
    let mut none = Setting::default();
    none.set_rate_scaling(op(1), 0.0);
    assert_eq!(
        furthest(&heard(&opening, HIGH), &heard(&none, HIGH)),
        0.0,
        "rate scaling at nought must leave the sound exactly as it was"
    );
}

/// Fixed frequency and rate scaling are held inside their ranges rather than refusing what was
/// typed, and the screen then shows the value settled on.
///
/// `ST.PATCH.03` criterion 4 asks this of the fixed frequency. Rate scaling is held the same way
/// for the same reason.
#[test]
fn the_two_new_controls_hold_what_is_typed_inside_their_ranges() {
    let top = pitch::fixed_highest();
    // Below the bottom, at the bottom, in the middle, at the top, far above it, and NaN.
    for (typed, expected) in [
        (-100.0, pitch::FIXED_LOWEST),
        (0.0, pitch::FIXED_LOWEST),
        (pitch::FIXED_LOWEST, pitch::FIXED_LOWEST),
        (440.0, 440.0),
        (top, top),
        (99_000.0, top),
        (f64::NAN, pitch::FIXED_LOWEST),
    ] {
        let mut state = Setting::default();
        state.set_fixed_cycles(op(1), typed);
        let view = state.view(None);
        let shown = view.panels.operators[0]
            .fixed_cycles
            .expect("the operator is fixed now");
        println!("typing {typed} as a fixed pitch gives {shown}");
        assert!(
            (shown - expected).abs() < 1e-9,
            "typing {typed} gave {shown}, not {expected}"
        );
        // Its position on its band is inside the band, whatever was typed.
        let at = view.panels.operators[0]
            .fixed_at
            .expect("the operator is fixed now");
        assert!(
            (0.0..=1.0).contains(&at),
            "a fixed pitch of {shown} sits at {at} on its band, which is outside it"
        );
    }

    let top = phaisor_engine::op::RateScaling::STRONGEST.get();
    for (typed, expected) in [
        (-3.0, 0u8),
        (0.0, 0),
        (2.4, 2),
        (2.6, 3),
        (f64::from(top), top),
        (900.0, top),
        (f64::NAN, 0),
    ] {
        let mut state = Setting::default();
        state.set_rate_scaling(op(1), typed);
        let view = state.view(None);
        println!(
            "typing {typed} as rate scaling gives {}",
            view.panels.operators[0].rate_scaling
        );
        assert_eq!(
            view.panels.operators[0].rate_scaling, expected,
            "typing {typed} as rate scaling gave {}, not {expected}",
            view.panels.operators[0].rate_scaling
        );
    }
}

/// A patch saved with fixed frequency or rate scaling set comes back with it, through the commands
/// the interface uses.
///
/// `ST.PATCH.03` criterion 9. A test of its own, because a patch format can drop a setting that the
/// screen sets and nothing else exercises.
#[test]
fn the_two_new_settings_survive_a_save_and_a_load() {
    let directory = phaisor_test_support::Scratch::new("ui-run-fixed-and-scaling-round-trip");

    let mut state = opened_on_my_sounds(&directory);
    // Every operator present first. A saved patch lists only the operators present, so setting an
    // absent one and then looking for it in the file would find nothing, a fault in the fixture
    // rather than in the format.
    with_every_operator(&mut state);
    state.set_fixed_cycles(op(2), 1234.5);
    state.set_rate_scaling(op(3), 5.0);
    let before = state.view(None);
    assert!(told(state.save_into("fixed-and-scaled", None, Saving::New)).is_none());

    let mut fresh = opened_on_my_sounds(&directory);
    assert!(fresh.view(None).panels.operators[1].fixed_cycles.is_none());
    assert!(told(fresh.load_saved(Side::Lower, "fixed-and-scaled")).is_none());
    let after = fresh.view(None);

    let saved = before.panels.operators[1]
        .fixed_cycles
        .expect("it was fixed");
    let loaded = after.panels.operators[1]
        .fixed_cycles
        .expect("the loaded patch's fixed operator must still be fixed");
    println!("saved a fixed pitch of {saved} and loaded {loaded}");
    assert!(
        (saved - loaded).abs() < 1e-6,
        "a fixed pitch of {saved} came back as {loaded}"
    );
    assert!(
        after.panels.operators[1].ratio.is_none(),
        "a loaded fixed operator must not also report a pitch multiple"
    );
    assert_eq!(
        after.panels.operators[2].rate_scaling, before.panels.operators[2].rate_scaling,
        "the rate scaling did not survive the round trip"
    );
    assert_eq!(after.panels.operators[2].rate_scaling, 5);

    let _ = std::fs::remove_dir_all(&directory);
}

/// Two operators detuned by equal steps either side of centre beat against each other
/// (`ST.PATCH.03` criterion 5), at the beat rate the engine's own detune gives, at three keys.
///
/// Measured from the rendered audio, not read back from the setting. The beat rate is how often
/// the combined amplitude rises and falls, so this counts that directly: the two operators are
/// rendered together, the amplitude envelope is taken, and the number of upward crossings of its
/// own mean over a known stretch gives the rate.
///
/// This establishes that the control reaches the audio and that the beating heard is the beating
/// the detune asks for. That the detune itself matches the DX7 is `CMP.ENGINE.OP`'s guarantee and
/// is not tested again here.
#[test]
fn two_parts_shifted_either_side_beat_at_the_rate_the_shift_asks_for() {
    use phaisor_engine::op::{Detune, Frequency};
    use phaisor_tooling::sweep::{RATE, render_ours_how};

    /// Three keys well apart: two octaves below middle C, middle C, and two octaves above.
    const KEYS: [u8; 3] = [36, 60, 84];
    const STEPS: i8 = 7;
    const SECONDS: f64 = 6.0;

    for key in KEYS {
        // Two operators at the same ratio, one detuned up and one down by the same amount, both
        // carriers, neither modulating anything.
        let mut state = Setting::default();
        state.add_operator();
        state.patch_mut().algorithm = state.patch().algorithm.set_carrier(op(2), true);
        // Both operators sustain at full level for the whole note, so the only thing that makes
        // the amplitude rise and fall is the beating. The opening patch decays, and a decay would
        // be counted as a fall.
        for part in 0..2 {
            state.patch_mut().operators[part].envelope = flat_envelope();
        }
        state.set_detune(op(1), f64::from(STEPS));
        state.set_detune(op(2), f64::from(-STEPS));
        assert_eq!(
            state.patch().operators[0].tuning.detune().map(Detune::get),
            Some(STEPS),
            "the shift must reach the operator"
        );

        // The two frequencies the engine's own detune gives, and so their beat rate.
        let hertz = 440.0 * 2.0_f64.powf((f64::from(key) - 69.0) / 12.0);
        let note = Frequency::new(hertz).expect("a real pitch");
        let up = Detune::new(STEPS)
            .expect("seven is in range")
            .factor_at(note);
        let down = Detune::new(-STEPS)
            .expect("minus seven is in range")
            .factor_at(note);
        let asked = hertz * (up - down);

        // The two rendered together, and how often the amplitude rises and falls.
        let rendered = render_ours_how(
            state.patch(),
            phaisor_engine::op::Key::new(key).expect("a real key"),
            phaisor_tooling::sweep::How {
                held: None,
                ..phaisor_tooling::sweep::How::compared(
                    phaisor_engine::op::Span::new(SECONDS).expect("a length of time"),
                    Moment::ZERO,
                )
            },
        );
        let heard = beats_a_second(&rendered, RATE);
        assert!(
            (heard - asked).abs() < 0.5,
            "at key {key} the two operators should beat about {asked:.2} times a second and beat \
             {heard:.2}"
        );
        println!("key {key}: asked {asked:.2} beats a second, heard {heard:.2}");
    }
}

/// An envelope with an instant attack that sustains at full level until the key is released.
///
/// For measuring something else: a test of beating needs a steady level, so that any rise and fall
/// belongs to what is being measured.
fn flat_envelope() -> phaisor_engine::op::Envelope {
    use phaisor_engine::op::{Rate, RateScaling};
    use phaisor_engine::wave::Unit;
    let full = Unit::new(1.0).expect("full is a strength");
    let fastest = Rate::new(99).expect("ninety-nine is a setting");
    phaisor_engine::op::Envelope {
        levels: [
            full,
            full,
            full,
            Unit::new(0.0).expect("silence is a strength"),
        ],
        rates: [fastest; 4],
        scaling: RateScaling::NONE,
    }
}

/// How often a signal's amplitude rises and falls, in Hz.
///
/// The amplitude envelope is the peak sample in each short window, and the rate is the number of
/// upward crossings of its own mean per second. The first fifth is dropped, because a note's
/// attack is a rise that is not a beat.
fn beats_a_second(samples: &[f64], rate: f64) -> f64 {
    /// Short enough to follow a beat of a few hertz, long enough to smooth out the waveform.
    const WINDOW: usize = 256;
    // A fifth rather than a tenth, so that the note's onset is well clear of the stretch counted
    // even at the lowest key.

    let contour: Vec<f64> = samples
        .chunks(WINDOW)
        .map(|chunk| chunk.iter().fold(0.0_f64, |most, s| most.max(s.abs())))
        .collect();
    let from = contour.len() / 5;
    let after = &contour[from..];
    if after.len() < 2 {
        return 0.0;
    }
    let mean = after.iter().sum::<f64>() / count_to_f64(after.len());
    let crossings = after
        .windows(2)
        .filter(|pair| pair[0] <= mean && pair[1] > mean)
        .count();
    let seconds = count_to_f64(after.len()) * count_to_f64(WINDOW) / rate;
    count_to_f64(crossings) / seconds
}

/// A fixed-frequency operator is offered detune, and the screen is told where it does nothing
/// (`ST.PATCH.03` criterion 6); moving detune leaves the pitch control's three bands exactly as
/// they were.
///
/// Detune is a control of its own, so the pitch control's bands do not move with it.
#[test]
fn the_shift_is_offered_for_a_fixed_part_and_leaves_the_pitch_bands_alone() {
    let mut state = Setting::default();

    // At a ratio: detune is offered, and reads 0 until it is moved.
    assert_eq!(
        state.view(None).panels.operators[0].detune,
        0,
        "an operator that follows the note is offered the shift"
    );
    assert!(
        !state.view(None).panels.operators[0].detune_does_nothing,
        "the shift does something on an operator that follows the note, at every setting"
    );
    // The three bands as five numbers, so a change to any of them shows up.
    let bands_of = |state: &mut Setting| {
        let view = state.view(None);
        let bands = &view.panels.operators[0].pitch_bands;
        (
            bands.step,
            bands.coarse_at.to_bits(),
            bands.fine.to_bits(),
            bands.fine_at.to_bits(),
            bands.cents.to_bits(),
        )
    };
    let before = bands_of(&mut state);
    state.set_detune(op(1), 5.0);
    let after = bands_of(&mut state);
    assert_eq!(
        state.view(None).panels.operators[0].detune,
        5,
        "the shift must reach the screen"
    );
    assert_eq!(
        before, after,
        "moving the shift must leave the pitch control's three bands exactly as they were"
    );

    // At a fixed frequency: detune is still offered, and keeps what the operator already had.
    state.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
    assert_eq!(
        state.view(None).panels.operators[0].detune,
        5,
        "an operator at a fixed pitch is offered the shift, carrying what it already had"
    );
    assert!(
        !state.view(None).panels.operators[0].detune_does_nothing,
        "above the middle the shift does something on a fixed part: 0.96 cents a step"
    );

    // At or below centre it does nothing, and the screen is told so rather than left to work it
    // out: the DX7's fixed-frequency path adds nothing at or below centre.
    for inert in [0_i8, -1, -7] {
        state.set_detune(op(1), f64::from(inert));
        let view = state.view(None);
        assert_eq!(
            view.panels.operators[0].detune, inert,
            "a fixed part must keep the setting it was given, at {inert}, so a saved patch survives"
        );
        assert!(
            view.panels.operators[0].detune_does_nothing,
            "at {inert} a fixed part is not shifted at all, and the screen must be told so"
        );
    }

    // Moving detune on a fixed-frequency operator must leave the pitch bands alone too.
    let before = bands_of(&mut state);
    state.set_detune(op(1), 6.0);
    assert_eq!(
        before,
        bands_of(&mut state),
        "moving a fixed part's shift must leave the pitch control's three bands as they were"
    );
}

/// A fixed-frequency operator's detune moves its frequency by the amount the DX7 moves it
/// (`ST.PATCH.03` criterion 6).
///
/// The frequency is computed from the operator's tuning as the engine evaluates it
/// (`sounding_at`), at centre and at the furthest setting either way; no audio is rendered. The
/// furthest sharp setting must come out 6.7376 cents above centre, the figure measured from the
/// DX7 reference renderer at two frequencies a decade apart (2026-08-20), and the furthest flat
/// setting must not move it.
#[test]
fn a_fixed_parts_shift_is_offered_on_screen_and_is_heard() {
    /// The operator's fixed frequency, in Hz.
    const FIXED_AT: f64 = 440.0;
    /// How far apart the two settings must come out, in cents. The DX7's own figure: 13457 units
    /// of 2^-24 octave, seven steps above centre.
    const APART: f64 = 6.7376;

    let sounded = |steps: f64| {
        let mut state = Setting::default();
        // One operator on its own, so the frequency is that operator's and no other's.
        state.set_fixed_cycles(op(1), FIXED_AT);
        state.set_detune(op(1), steps);
        let tuning = state.patch().operators[0].tuning;
        let note = phaisor_engine::op::Frequency::new(FIXED_AT).expect("a real pitch");
        tuning
            .sounding_at(note)
            .expect("a fixed part sounds at a real pitch")
            .get()
    };

    let neutral = sounded(0.0);
    assert!(
        (neutral - FIXED_AT).abs() < 1e-9,
        "at neutral a fixed part must sound at exactly the pitch it is fixed at, not {neutral}"
    );

    let furthest = f64::from(phaisor_engine::op::Detune::FURTHEST);
    let sharp = sounded(furthest);
    let cents = 1200.0 * (sharp / neutral).log2();
    assert!(
        (cents - APART).abs() < 0.01,
        "the furthest setting must lift a fixed part by {APART} cents, and it lifted it by {cents}"
    );

    // Below centre it must not move at all, the half of the rule the screen reports in words. A
    // flat detune on a fixed-frequency operator is carried by the patch and not heard.
    let flat = sounded(-furthest);
    assert!(
        (flat - neutral).abs() < 1e-9,
        "a fixed part must not be shifted below neutral, and it moved to {flat} from {neutral}"
    );
}

/// Detune survives a switch between ratio and fixed frequency, in both directions.
///
/// The DX7 stores one detune setting in one place for both modes, and changing how an operator's
/// frequency is set says nothing about its detune, so neither switch may discard it.
#[test]
fn the_shift_survives_a_switch_between_the_two_kinds_of_pitch() {
    // Set on an operator at a ratio, then made fixed, then returned to a ratio.
    let mut state = Setting::default();
    state.set_detune(op(1), -4.0);
    state.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
    assert_eq!(
        state.view(None).panels.operators[0].detune,
        -4,
        "a shift set on an operator that follows the note must survive being made fixed"
    );
    state.set_ratio_mode(op(1));
    assert_eq!(
        state.view(None).panels.operators[0].detune,
        -4,
        "and must survive the way back"
    );

    // The other way round: set while fixed, then switched to a ratio.
    let mut state = Setting::default();
    state.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
    state.set_detune(op(1), 6.0);
    state.set_ratio_mode(op(1));
    assert_eq!(
        state.view(None).panels.operators[0].detune,
        6,
        "a shift set on a fixed part must survive being made to follow the note"
    );
}

/// Detune is held inside the DX7's own range, rounding to the nearest step, and survives a save
/// and a reload (`ST.PATCH.03` criterion 11).
#[test]
fn the_shift_either_side_is_held_in_range_saved_and_reloaded() {
    let furthest = phaisor_engine::op::Detune::FURTHEST;
    for (typed, expected) in [
        (0.0, 0),
        (3.4, 3),
        (3.6, 4),
        (-3.6, -4),
        (f64::from(furthest), furthest),
        (f64::from(-furthest), -furthest),
        (100.0, furthest),
        (-100.0, -furthest),
        (f64::NAN, 0),
    ] {
        let mut state = Setting::default();
        state.set_detune(op(1), typed);
        assert_eq!(
            state.view(None).panels.operators[0].detune,
            expected,
            "a typed {typed} should settle at {expected}"
        );

        // Held the same way on a fixed-frequency operator, since it is the same four bits of the
        // same byte, the settings that sound no different included.
        let mut fixed = Setting::default();
        fixed.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
        fixed.set_detune(op(1), typed);
        assert_eq!(
            fixed.view(None).panels.operators[0].detune,
            expected,
            "a typed {typed} on a fixed part should settle at {expected} too"
        );
    }

    let directory = phaisor_test_support::Scratch::new("ui-run-detune-round-trip");
    let mut state = opened_on_my_sounds(&directory);
    state.set_detune(op(1), -6.0);
    assert!(told(state.save_into("shifted", None, Saving::New)).is_none());

    let mut fresh = opened_on_my_sounds(&directory);
    assert!(told(fresh.load_saved(Side::Lower, "shifted")).is_none());
    assert_eq!(
        fresh.view(None).panels.operators[0].detune,
        -6,
        "the shift left is the shift you get back"
    );

    // On a fixed-frequency operator too, with a setting that sounds no different. A patch imported
    // with a fixed-frequency operator at -6 carries -6 and must come back carrying it: narrowing
    // the control to the settings that do something would rewrite such a patch on loading. This is
    // the case that shows the range is right.
    let mut state = opened_on_my_sounds(&directory);
    state.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
    state.set_detune(op(1), -6.0);
    assert!(told(state.save_into("fixed-and-shifted", None, Saving::New)).is_none());

    let mut fresh = opened_on_my_sounds(&directory);
    assert!(told(fresh.load_saved(Side::Lower, "fixed-and-shifted")).is_none());
    let view = fresh.view(None);
    assert_eq!(
        view.panels.operators[0].detune, -6,
        "a fixed part's shift must come back as it was left, even where it sounds no different"
    );
    assert!(
        view.panels.operators[0].fixed_cycles.is_some(),
        "and the operator must still be at a fixed pitch"
    );
}

/// The detune ranges the page states are the ranges the instrument's constants carry: the Pitch
/// control's cents ring, `pitch::DETUNE_CENTS`, and the DX7 detune, `Detune::FURTHEST` steps either
/// side.
///
/// The page's Waveform group is built under Node, as the page builds it, from the constants and a
/// view the instrument serialises, with each range replaced by a figure the page has no other
/// source for. Every "±… cents" in the hover texts and titles it builds must state the first
/// figure, and the two places that range is stated, the Pitch control's hover text and its detune
/// ring's title, must each state it. The DX7 detune's hover text must state the second, as "−5 to
/// +5". A range written into the page by hand, or built from anything but the constants, states
/// another figure or none.
///
/// The group is built into two bare container elements the test supplies, not into the page's own
/// markup, so a range written by hand into that markup is not seen.
#[test]
fn the_detune_range_the_page_states_is_the_range_it_sets() {
    /// A figure no other source could give the page.
    const STATED: f64 = 13.75;
    /// A DX7 detune range no other source could give the page: the DX7's own is 7.
    const STEPS: i8 = 5;
    /// The elements of the page's markup the Waveform group is built into.
    const BUILT_INTO: &str = r#"[
        { "tag": "div", "id": "waveform-sliders", "attributes": {} },
        { "tag": "div", "id": "detune-dial", "attributes": {} }
    ]"#;
    /// Build the Waveform group from `CONSTANTS` and `VIEW`, and print every hover text, title and
    /// accessible name in it that speaks of cents or names the DX7 detune, one to a line.
    const DRIVE: &str = r#"
const path = require("node:path");
const waveform = require(process.argv[2]);
const instrument = require(path.join(path.dirname(process.argv[2]), "instrument.js"));
async function drive() {
  answer = () => Promise.resolve(CONSTANTS);
  await instrument.takeUpTheConstants();
  instrument.takeView(VIEW);
  waveform.buildWaveform();
  const said = document.body.descendants().flatMap((element) => [
    element.title,
    element.tagName === "TITLE" ? element.textContent : "",
    element.getAttribute("aria-label") ?? "",
  ]);
  const spoken = said.filter((text) => text.includes("cents") || text.startsWith("Detune, "));
  for (const text of new Set(spoken)) {
    console.log(text);
  }
}
drive().catch((error) => { console.error(error); process.exitCode = 1; });
"#;

    let mut constants = serde_json::to_value(super::super::constants::constants())
        .expect("the constants are plain data");
    assert_eq!(
        constants["pitch"]["detune_cents"].as_f64(),
        Some(pitch::DETUNE_CENTS),
        "the instrument sends its own detune range"
    );
    constants["pitch"]["detune_cents"] = STATED.into();
    assert_eq!(
        constants["detune_furthest"].as_i64(),
        Some(i64::from(phaisor_engine::op::Detune::FURTHEST)),
        "the instrument sends the DX7 detune's own range"
    );
    constants["detune_furthest"] = STEPS.into();
    let view = serde_json::to_string(&Setting::default().view(None)).expect("a view is plain data");
    let script = format!(
        "const PAGE_ELEMENTS = {BUILT_INTO};\n{}\nconst CONSTANTS = {constants};\n\
         const VIEW = {view};\n{DRIVE}",
        include_str!("../../../tests/common/document.cjs"),
    );
    let printed = crate::node::run_under_node(&script, "js/waveform.js");
    println!("{printed}");

    let wanted = format!("±{STATED} cents");
    let mut stated = 0_usize;
    let mut otherwise = Vec::new();
    for text in printed.lines() {
        for after in text.split('±').skip(1) {
            if after.starts_with(&format!("{STATED} cents")) {
                stated += 1;
            } else {
                otherwise.push(text);
            }
        }
    }
    assert!(
        otherwise.is_empty(),
        "the page states a detune range other than the constants' {wanted}: {otherwise:?}"
    );
    for (place, words) in [
        ("the Pitch control's hover text", "Frequency ratio"),
        ("the detune ring's title", "Detune ("),
    ] {
        assert!(
            printed
                .lines()
                .any(|text| text.starts_with(words) && text.contains(&wanted)),
            "{place} must state the range as {wanted}: {printed}"
        );
    }
    assert!(stated >= 2, "the page states the range {stated} times");

    let dx7 = format!("Detune, \u{2212}{STEPS} to +{STEPS},");
    assert!(
        printed.lines().any(|text| text.starts_with(&dx7)),
        "the DX7 detune's hover text must state the range the constants carry, \u{2212}{STEPS} to \
         +{STEPS}: {printed}"
    );
}
