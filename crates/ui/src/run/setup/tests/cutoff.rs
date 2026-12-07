//! Note cutoff's controls in the settings menu: each reaches the audio thread and is held inside
//! its range.

use crate::convert::count_to_f64;
use crate::run::Setting;
use phaisor_io::sound::ReleaseCurve;

/// Every note cutoff control in the settings menu reaches the audio thread: the two switches, the
/// four numbers and the release curve.
///
/// A setting can be stored and shown and still reach nothing if one line is missing, so each is
/// asserted where the audio thread receives it, and both positions of each switch, because a
/// switch wired to a constant passes one of them. The other settings menu controls are not
/// covered here.
///
/// This test carries no `implements:` marker: a test asserts a capability rather than delivering
/// it, and the marker is given only to entry points that deliver. `CAP.UI.SETUP.CUTOFF` is
/// claimed in `instrument.rs` and `run/setup.rs`.
#[test]
fn every_control_in_the_cog_menu_reaches_the_sound() {
    for (which, on) in [(0_usize, true), (0, false), (1, true), (1, false)] {
        let mut state = Setting::default();
        // Set it the other way first, so that a switch that never moves fails rather than passing
        // on its opening value.
        state.set_cutoff_on(which, !on);
        state.set_cutoff_on(which, on);
        let reached = if which == 0 {
            state.voice_in_hand().cutoff.on
        } else {
            state.voice_in_hand().cutoff.mask
        };
        assert_eq!(
            reached, on,
            "switch {which} set to {on} did not reach the sound"
        );
    }

    for (part, wanted) in [(0_usize, 45.0_f64), (1, 72.0), (2, 25.0), (4, 400.0)] {
        let mut state = Setting::default();
        state.set_cutoff(part, wanted);
        let cutoff = state.voice_in_hand().cutoff;
        let got = match part {
            0 => cutoff.threshold,
            1 => cutoff.masking_threshold,
            2 => cutoff.release,
            _ => cutoff.hold,
        };
        assert!(
            (got - wanted).abs() < 1e-12,
            "cutoff setting {part} did not reach the sound: {got} rather than {wanted}"
        );
    }

    for (place, shape) in ReleaseCurve::ALL.iter().enumerate() {
        let mut state = Setting::default();
        state.set_cutoff(3, count_to_f64(place));
        assert_eq!(
            state.voice_in_hand().cutoff.curve,
            *shape,
            "choosing {} did not reach the sound",
            shape.name()
        );
    }
}

/// Every note cutoff number in the settings menu is held inside its range by the instrument, not by
/// the page.
///
/// A page carrying its own bounds would be a second copy of them, so the page sends what was asked
/// for and the instrument decides what is allowed.
#[test]
fn the_cog_menus_numbers_are_held_inside_their_ranges() {
    use phaisor_io::sound::Cutoff;

    for part in [0_usize, 1, 2, 4] {
        for asked in [-500.0_f64, 0.0, 1e9, f64::NAN, f64::INFINITY] {
            let mut state = Setting::default();
            state.set_cutoff(part, asked);
            let cutoff = state.voice_in_hand().cutoff;
            let (got, range) = match part {
                0 => (cutoff.threshold, Cutoff::THRESHOLDS),
                1 => (cutoff.masking_threshold, Cutoff::THRESHOLDS),
                2 => (cutoff.release, Cutoff::RELEASES),
                _ => (cutoff.hold, Cutoff::HOLDS),
            };
            assert!(
                got.is_finite() && range.contains(&got),
                "asking for {asked} on setting {part} gave {got}, outside its own range"
            );
        }
    }

    // A setting named that does not exist changes nothing, `CAP.UI.SETUP.CUTOFF`'s own rule.
    //
    // Compared against what the instrument opens with, read from `Setting::default()`, not against
    // a written-out value: that makes it a test of "nothing changed" rather than a second copy of
    // the defaults, which would fail whenever a default changed.
    let opening = Setting::default().cutoff;
    let mut state = Setting::default();
    state.set_cutoff(12, 12.0);
    state.set_cutoff_on(9, true);
    assert_eq!(
        state.voice_in_hand().cutoff,
        opening,
        "a setting named that does not exist must leave every one of the seven alone"
    );
}

/// A release curve past the end of the list is a setting that does not exist, and changes nothing:
/// `CAP.UI.SETUP.CUTOFF`'s rule, for the one cutoff setting that is a place in a list. The curve is
/// first set away from the one the instrument opens with, so that falling back to the opening curve
/// cannot pass as changing nothing.
#[test]
fn a_release_curve_that_does_not_exist_changes_nothing() {
    let last = ReleaseCurve::ALL.len() - 1;
    for beyond in [
        count_to_f64(last + 1),
        count_to_f64(last + 7),
        255.0,
        1e9,
        f64::INFINITY,
    ] {
        let mut state = Setting::default();
        state.set_cutoff(3, count_to_f64(last));
        let before = state.voice_in_hand().cutoff;
        assert_ne!(
            before.curve,
            Setting::default().cutoff.curve,
            "the curve must start away from the opening curve"
        );
        state.set_cutoff(3, beyond);
        assert_eq!(
            state.voice_in_hand().cutoff,
            before,
            "a curve at place {beyond} does not exist and must change nothing"
        );
    }
}
