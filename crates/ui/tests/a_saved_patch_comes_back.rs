//! A patch saved and loaded back keeps its waveform, and its four waveform dials come back where
//! they were set (`ST.PATCH.01` criterion 1).
//!
//! `show::samples_of` draws from `Panel::as_controls`, the four dials, not from the engine's own
//! values, so a drawing that moves after loading shows that the dials moved, not that the waveform
//! did.
//!
//! The first three tests rule out two places a loss could occur: the file's number format, and the
//! conversion between the screen's four dials and the engine's own coordinates. Neither loses
//! anything audible or visible; the second is exact to about one part in 10^16. The tests after
//! them drive, for all four dials, the round trip the running instrument makes.

use phaisor_engine::wave::{Controls, FromSine, Unit, controls_from_sine, sine_of};
use phaisor_ui::controls::Panel;

/// A waveform well away from the sine, so that a lossy conversion has something to lose.
///
/// All four values are away from their defaults, because a conversion exact only at the middle
/// would pass a test that stayed there.
const AWAY_FROM_SINE: [f64; 4] = [0.3100, 0.7400, 0.2900, 0.5960];

fn unit(value: f64) -> Unit {
    Unit::new(value).expect("a value between nought and one is a unit")
}

/// The number format the patch file uses carries an f64 back exactly.
///
/// This decides whether a saved patch still sounds right. The file writes the interior and the
/// three shape numbers with `{:.17e}`, and its own header states that they come back exactly as
/// they went in; this asserts that on the values this test uses rather than trusting it.
///
/// It does not exercise the whole file path: building a complete patch by hand here would
/// duplicate the fixture the patch format's own tests carry. It establishes that nothing is lost
/// in writing and reading these numbers.
#[test]
fn the_number_format_the_file_uses_carries_a_value_back_exactly() {
    let panel = Panel::at(AWAY_FROM_SINE);
    let controls = panel.as_controls();

    let mut values = vec![controls.interior.get()];
    for which in 0..3 {
        values.push(controls.shape[which].get());
    }

    for value in values {
        let written = format!("{value:.17e}");
        let back: f64 = written
            .parse()
            .expect("what the file writes, the file can read");
        assert_eq!(
            back.to_bits(),
            value.to_bits(),
            "the file's own number format lost a value: wrote {written} for {value}, read {back}"
        );
    }
}

/// The dials survive the conversion to the engine's coordinates and back, to arithmetic noise.
///
/// The screen holds four values and the engine its own, in different coordinate systems. Going
/// between them loses only the last bit of a double, which nothing can hear and no dial can show.
/// Of the four dials, this test checks Tilt; `every_dial_comes_back_where_it_was_put` checks all
/// four through the running instrument's own conversion.
///
/// The bound is 1e-14, generous room above arithmetic noise.
#[test]
fn the_four_dials_survive_the_conversion_to_engine_coordinates_and_back() {
    let panel = Panel::at(AWAY_FROM_SINE);
    let controls = panel.as_controls();

    // What the screen does on loading: ask the engine which Departure, Bearing and Tilt these
    // values came from, given where the dials already were. `Panel::default` is what the screen
    // passes when a patch arrives from a file.
    let held = Panel::default();
    let was = FromSine {
        departure: unit(held.value(1)),
        bearing: unit(held.value(2)),
        tilt: unit(held.value(3)),
    };
    let recovered = sine_of(controls, was);

    let asked_tilt = AWAY_FROM_SINE[3];
    let got_tilt = recovered.tilt.get();
    let lost = (asked_tilt - got_tilt).abs();

    // Printed as well as bounded, so that a later run can say whether it got better or worse.
    println!("tilt asked {asked_tilt}, recovered {got_tilt}, lost {lost}");

    assert!(
        lost < 1e-14,
        "the conversion between the screen's dials and the engine's coordinates lost {lost} on \
         the tilt, far above arithmetic noise"
    );
}

/// The dials the screen recovers on loading describe the waveform that was saved.
///
/// Otherwise the screen, having recovered its dials from a loaded patch, would push a different
/// waveform into the engine the moment anything else was touched. What the recovered dials
/// describe differs from what was saved only in the last bit.
///
/// A different question from the test above, which asks whether a dial reads what it read before.
/// This asks whether the waveform those dials describe is the waveform that was saved.
#[test]
fn the_screens_recovered_dials_describe_the_patch_that_was_saved() {
    let panel = Panel::at(AWAY_FROM_SINE);
    let saved = panel.as_controls();

    let held = Panel::default();
    let was = FromSine {
        departure: unit(held.value(1)),
        bearing: unit(held.value(2)),
        tilt: unit(held.value(3)),
    };
    let recovered = sine_of(saved, was);
    let from_the_screen: Controls = controls_from_sine(saved.interior, recovered);

    let mut worst = 0.0_f64;
    for which in 0..3 {
        let apart = (from_the_screen.shape[which].get() - saved.shape[which].get()).abs();
        worst = worst.max(apart);
    }
    println!(
        "the worst shape number differs by {worst} between what was saved and what the screen's \
         own dials describe"
    );

    assert!(
        worst < 1e-14,
        "what the screen's recovered dials describe differs from what was saved by {worst}, which \
         is far above arithmetic noise; the screen is capable of pushing a different sound into \
         the engine and this is no longer a ruled-out cause"
    );
}

// ------------------------------------------------- the round trip the running instrument makes

/// Every one of the four dials comes back where it was set, through the conversion the running
/// instrument uses.
///
/// The tests above check one direction dial and the number format, each copying part of the
/// conversion by hand. This one covers all four dials, the Knot (δ on screen, the engine's first
/// control) included; the screen shows the four in reading order and the engine holds them in
/// another, so a test by screen position can miss one.
///
/// It drives what the interface drives: `Panel::as_controls` on the way in and `Panel::showing` on
/// the way out, the pair `run::handles_for` calls. Nothing here reimplements either.
#[test]
fn every_dial_comes_back_where_it_was_put() {
    // Generous room above arithmetic noise, and still well under a hundredth of 0.0067, the
    // smallest loss a wrong conversion has been seen to cause on the running instrument.
    const NOISE: f64 = 1e-6;

    // The first two are values observed on a running instrument (the Knot at 0.5960). The rest
    // spread the Knot across its travel at Departures that are neither an end nor the middle.
    // Two places have nothing to come back to, and neither is a defect. A Departure at either end
    // is a pure sine, where there is no direction to read; a Tilt at either end is a pole of that
    // direction, where there is no Bearing to read. Both return where the handles already were,
    // by design. Case two sits at a Departure of 0 with its two direction dials already at the
    // opening positions, so it is a real case rather than an excluded one; no case sits at a Tilt
    // of 0 or 1.
    let cases: [[f64; 4]; 7] = [
        [0.5960, 0.1000, 0.5000, 0.5000],
        [0.5960, 0.0000, 0.5000, 0.5000],
        [0.5000, 0.3000, 0.5000, 0.5000],
        [0.1000, 0.6000, 0.2500, 0.7500],
        [0.9000, 0.4000, 0.8000, 0.3000],
        [0.3100, 0.7400, 0.2900, 0.5960],
        [0.7500, 0.2000, 0.0000, 0.3000],
    ];

    let mut worst = 0.0_f64;
    let mut worst_case = String::new();
    for values in cases {
        let panel = Panel::at(values);
        let controls = panel.as_controls();
        // What the interface does on loading a patch: the handles start where the instrument
        // opens them, which is `Panel::default`.
        let back = Panel::showing(&controls, Panel::default());

        for which in 0..4 {
            // Bearing is an angle that wraps, so 0.0 and 1.0 are the same place and a plain
            // subtraction would report a whole turn of loss where there is none.
            let apart = (panel.value(which) - back.value(which)).abs();
            let lost = if which == 2 {
                apart.min(1.0 - apart)
            } else {
                apart
            };
            if lost > worst {
                worst = lost;
                worst_case = format!(
                    "dial {which} of {values:?}: put at {} and came back at {}",
                    panel.value(which),
                    back.value(which)
                );
            }
        }
    }

    println!("worst loss across the four dials: {worst} — {worst_case}");
    assert!(
        worst < NOISE,
        "a dial did not come back where it was put; the worst was {worst}, at {worst_case}. \
         A patch saved and loaded back is not the same patch."
    );
}

/// At a pure sine the two direction dials come back at their opening positions, and the waveform
/// is the same.
///
/// So the same waveform can show different direction dial positions depending on whether it was
/// reached by dragging or by loading. At a Departure of 0 the waveform is a sine, so there is no
/// direction to have departed in, and the reverse conversion returns where the handles already were
/// rather than inventing an angle. Loading passes the positions the instrument opens with; dragging
/// passes the player's own.
///
/// The waveform is identical either way, which is the half asserted here. What is shown is not: a
/// dial reading a value that cannot affect the sound. Patches saved by the interface carry their
/// dial positions (`the_waveform_dials_come_back_where_they_were_left_at_a_pure_sine`), so this
/// case arises where a file carries none.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the dials must read exactly where the instrument opens them, with no drift from saving"
)]
fn at_a_pure_sine_the_direction_dials_come_back_where_the_instrument_opens_them() {
    let opening = Panel::default();

    for tilt in [0.2_f64, 0.5, 0.8] {
        for bearing in [0.1_f64, 0.5, 0.9] {
            // Departure 0 is the sine the instrument opens on.
            let dragged = Panel::at([0.5, 0.0, bearing, tilt]);
            let controls = dragged.as_controls();
            let loaded = Panel::showing(&controls, opening);

            assert_eq!(
                loaded.value(2),
                opening.value(2),
                "at a pure sine the bearing should read where the instrument opens it"
            );
            assert_eq!(
                loaded.value(3),
                opening.value(3),
                "at a pure sine the tilt should read where the instrument opens it"
            );

            // It is the same waveform, whatever those two dials were set to.
            let again = loaded.as_controls();
            let worst = (again.interior.get() - controls.interior.get()).abs().max(
                (0..3)
                    .map(|w| (again.shape[w].get() - controls.shape[w].get()).abs())
                    .fold(0.0_f64, f64::max),
            );
            assert!(
                worst < 1e-12,
                "the sound changed by {worst} when the direction dials were moved at a pure sine; \
                 at a sine they should change nothing at all"
            );
        }
    }
}
