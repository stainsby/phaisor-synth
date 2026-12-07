//! Tests for `CAP.UI.OPERATOR.ENVELOPE`.

use phaisor_engine::op::{Envelope, Rate, RateScaling};
use phaisor_engine::wave::Unit;

use super::{POINTS, Part, Stage, at, draw, released_at, set, strengths};

/// What a part is called beside its control: the DX7's names, so that a DX7 patch chart reads
/// straight onto the screen.
pub(crate) fn name(part: Part) -> String {
    let (kind, stage) = match part {
        Part::Rate(stage) => ("rate", stage),
        Part::Level(stage) => ("level", stage),
    };
    format!("{kind} {}", stage.index() + 1)
}

fn unit(value: f64) -> Unit {
    Unit::new(value).expect("within nothing to full")
}

fn rate(setting: u8) -> Rate {
    Rate::new(setting).expect("a setting at or below 99 is a real setting")
}

fn envelope(levels: [f64; 4], rates: [u8; 4]) -> Envelope {
    Envelope {
        levels: levels.map(unit),
        rates: rates.map(rate),
        // The graph draws the envelope as set, as the eight controls beside it show it. Keyboard
        // rate scaling is not drawn, so these envelopes carry none.
        scaling: RateScaling::NONE,
    }
}

fn an_envelope() -> Envelope {
    envelope([1.0, 0.8, 0.6, 0.0], [70, 50, 60, 45])
}

/// The line drawn is the envelope that is heard: the guarantee `CAP.UI.OPERATOR.ENVELOPE` exists
/// for.
///
/// The test reads the drawn values, not the settings, and renders no audio. It asserts that the
/// line reaches full level, peaks at or before the key is released, ends at zero, and never rises
/// during the release.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the drawn line must end at zero exactly; a line ending just above it says the note never falls silent"
)]
fn the_envelope_drawn_is_the_envelope_heard() {
    for envelope in [
        an_envelope(),
        // Instant attack, full sustain, the fastest release.
        envelope([1.0, 1.0, 1.0, 0.0], [99, 99, 99, 99]),
        // A slow attack that decays to zero while the key is held.
        envelope([1.0, 0.5, 0.0, 0.0], [25, 35, 30, 20]),
    ] {
        let values = strengths(&envelope);
        assert!(
            values.len() >= POINTS,
            "the line should carry at least the points asked for, plus every corner"
        );

        let loudest = values.iter().fold(0.0_f64, |most, (_, v)| most.max(*v));
        assert!(
            (loudest - 1.0).abs() < 1e-6,
            "the envelope never reaches full strength: the loudest point drawn is {loudest}"
        );

        // The peak is at or before the key is released, because nothing rises after that.
        let peak_at = values
            .iter()
            .find(|(_, v)| (*v - loudest).abs() < 1e-12)
            .map(|(at, _)| *at)
            .expect("the loudest point is one of the points");
        let release = released_at(&envelope);
        assert!(
            peak_at <= release + 1e-9,
            "the note is loudest at {peak_at} seconds, after the key came up at {release}, which \
             nothing in the engine can do"
        );

        let (_, last) = *values.last().expect("there is a last point");
        assert_eq!(
            last, 0.0,
            "the line does not reach zero, so the drawing says the note never falls silent"
        );

        // Nothing rises after the key is released: a release only falls.
        let after: Vec<f64> = values
            .iter()
            .filter(|(at, _)| *at >= release)
            .map(|(_, v)| *v)
            .collect();
        for pair in after.windows(2) {
            assert!(
                pair[1] <= pair[0] + 1e-12,
                "the drawn release rises from {} to {}, and a release only falls",
                pair[0],
                pair[1]
            );
        }
    }
}

/// Every position of every control, both ends included, gives an envelope the engine accepts:
/// every drawn level is finite and between 0 and full.
#[test]
fn every_setting_a_control_can_express_is_one_the_engine_accepts() {
    let envelope = an_envelope();
    for part in Part::ALL {
        for value in [0.0, 0.001, 0.5, 0.999, 1.0] {
            let changed = set(&envelope, part, value);
            let values = strengths(&changed);
            assert!(
                values
                    .iter()
                    .all(|(_, v)| v.is_finite() && (0.0..=1.0).contains(v)),
                "setting {} to {value} produced a strength outside nothing to full",
                name(part)
            );
        }
    }
}

/// A value outside what a control can reach is held inside it rather than refused.
#[test]
fn values_outside_the_range_are_held_inside_it() {
    let envelope = an_envelope();
    for part in Part::ALL {
        for value in [-1.0, 1e9, f64::NAN, f64::INFINITY] {
            let changed = set(&envelope, part, value);
            for which in 0..4 {
                assert!(
                    (0.0..=1.0).contains(&changed.levels[which].get()),
                    "setting {} to {value} put level {} outside nothing to full",
                    name(part),
                    which + 1
                );
                assert!(
                    changed.rates[which].get() <= 99,
                    "setting {} to {value} put speed {} past the highest the reference \
                     instrument has",
                    name(part),
                    which + 1
                );
            }
        }
    }
}

/// Changing one setting changes that setting and nothing else.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a level set from a DX7 setting is that setting's strength exactly, from the same table"
)]
fn changing_one_setting_leaves_the_others_alone() {
    let envelope = an_envelope();
    // A quarter of the fader's travel is 1/64 of full amplitude, the travel cubed, which is the
    // DX7's envelope level 50.
    let changed = set(&envelope, Part::Level(Stage::Second), 0.25);
    assert_eq!(
        changed.levels[1].get(),
        phaisor_patch::dx7::envelope_strength(50)
    );
    assert_eq!(changed.levels[0], envelope.levels[0]);
    assert_eq!(changed.levels[2], envelope.levels[2]);
    assert_eq!(changed.levels[3], envelope.levels[3]);
    assert_eq!(changed.rates, envelope.rates);

    let changed = set(&envelope, Part::Rate(Stage::Third), 0.0);
    assert_eq!(changed.rates[2], Rate::SLOWEST);
    assert_eq!(changed.rates[0], envelope.rates[0]);
    assert_eq!(changed.rates[1], envelope.rates[1]);
    assert_eq!(changed.rates[3], envelope.rates[3]);
    assert_eq!(changed.levels, envelope.levels);
}

/// Where a control stands is the exact inverse of putting it there.
///
/// Otherwise a control jumps the first time it is touched: what the screen shows and what the patch
/// holds must be one number read two ways.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a level set from a DX7 setting is that setting's strength exactly, from the same table"
)]
fn reading_a_control_is_the_inverse_of_setting_it() {
    let envelope = an_envelope();
    for part in Part::ALL {
        for value in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let changed = set(&envelope, part, value);
            let read = at(&changed, part);
            // Rates and levels rest only on the DX7's own steps, so reading one back gives the
            // nearest step rather than the value asked for. A rate is one of a hundred settings, so
            // it comes back within half a setting. A level is the nearest of the DX7's envelope
            // levels to the travel cubed, about 1.5 dB apart, so the ring comes back within half a
            // step, a factor of 2^(1/24) in travel; the bottom of the travel is the lowest level.
            let near = match part {
                Part::Level(_) if value == 0.0 => {
                    read <= phaisor_patch::dx7::envelope_strength(0).cbrt() + 1e-12
                }
                Part::Level(_) => (read / value).log2().abs() <= 1.0 / 24.0 + 1e-12,
                Part::Rate(_) => (read - value).abs() <= 0.5 / 99.0 + 1e-12,
            };
            assert!(
                near,
                "{} was set to {value} and reads back as {read}",
                name(part)
            );
        }
        // Every one of the hundred settings reads back as itself exactly. For a level this is
        // criterion 2 of `ST.SCREEN.04` at this capability's boundary: each of the DX7's hundred
        // envelope levels, placed at its own position on the fader, sets exactly that level's
        // amplitude and reads back as itself.
        for setting in 0..=99u8 {
            let value = match part {
                Part::Level(_) => phaisor_patch::dx7::envelope_strength(setting).cbrt(),
                Part::Rate(_) => f64::from(setting) / 99.0,
            };
            let changed = set(&envelope, part, value);
            if let Part::Level(stage) = part {
                assert_eq!(
                    changed.levels[stage.index()].get(),
                    phaisor_patch::dx7::envelope_strength(setting),
                    "{} at the place of level {setting} is not that level",
                    name(part)
                );
            }
            let again = set(&envelope, part, at(&changed, part));
            assert_eq!(
                again,
                changed,
                "{} at setting {setting} did not come back exactly from its own reading",
                name(part)
            );
        }
    }
}

/// The drawing stays inside the space it was given.
#[test]
fn the_drawing_stays_inside_its_box() {
    let envelope = an_envelope();
    for (width, height) in [(360.0, 160.0), (200.0, 90.0), (800.0, 300.0)] {
        let svg = draw(&envelope, width, height);
        for piece in svg.split(['M', 'L']).skip(1) {
            let mut numbers = piece.split_whitespace();
            let (Some(x), Some(y)) = (numbers.next(), numbers.next()) else {
                continue;
            };
            let (Ok(x), Ok(y)) = (
                x.trim_end_matches(['"', '/', '>']).parse::<f64>(),
                y.trim_end_matches(['"', '/', '>']).parse::<f64>(),
            ) else {
                continue;
            };
            assert!(
                (0.0..=width).contains(&x) && (0.0..=height).contains(&y),
                "the line reaches {x}, {y}, outside a picture {width} by {height}"
            );
        }
    }
}

/// The same envelope drawn twice gives the same picture, exactly.
///
/// The interface redraws on every change, and a drawing that differed between two identical
/// settings would defeat any automated check of the screenshots.
#[test]
fn the_same_envelope_draws_the_same_picture() {
    let envelope = an_envelope();
    assert_eq!(
        draw(&envelope, 360.0, 160.0),
        draw(&envelope, 360.0, 160.0),
        "the same envelope drew two different pictures"
    );
}

/// An envelope at the fastest rates is drawn reaching zero.
///
/// No rate gives zero time: the fastest of the hundred settings is the fastest there is, and the
/// engine applies its own minimum times. The test asserts that the drawn line of the fastest
/// release reaches zero rather than running off the edge.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the drawn line must end at zero exactly, and the fastest rate reads as the top of its control"
)]
fn the_fastest_stop_is_drawn_reaching_silence() {
    let instant = envelope([1.0, 1.0, 1.0, 0.0], [99, 99, 99, 99]);
    let values = strengths(&instant);
    let (_, last) = *values.last().expect("there is a last point");
    assert_eq!(
        last, 0.0,
        "the drawn line does not reach silence, so it says a note stopping as fast as it can \
         never stops"
    );
    // Rate 4 at 99 is at the top of its travel.
    assert_eq!(at(&instant, Part::Rate(Stage::Fourth)), 1.0);
}
