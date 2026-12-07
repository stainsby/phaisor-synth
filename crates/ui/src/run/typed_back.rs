//! Every reading of a saved patch's parameters, typed back into a fresh instrument, gives the value
//! it was read from. `ST.SCREEN.04` criterion 2.
//!
//! How it reads the screen: the instrument publishes a view; the page turns each number in it into
//! the text the player reads, and turns what the player types back into a number. Both halves run
//! here under Node, from `ui/js/dials.js`, the module the page itself calls. The number that comes back
//! is sent through the same method the page's command calls, on a fresh instrument, and the
//! setting it produces is compared bit for bit with the one it was read from.
//!
//! Which reading a view field goes to, and with which rule, is written out here as it is in the
//! page, because the page's binding of a field to a rule is a line in one of its modules that only
//! a browser can run. That is the one thing this does not drive.
//!
//! What is typed back is every dial and nothing else. A choice the screen shows as a lit button
//! (the algorithm, the LFO waveform, a keyboard level scaling curve, whether an operator is at a
//! ratio or a fixed frequency) is carried across first, as the player would press it; criterion 2
//! is about numbers read and typed.
//!
//! implements: nothing; it is the test named by `CAP.UI.DIAL.DRAW` for criterion 2.

use crate::convert::count_to_f64;
use std::fmt::Write as _;

use phaisor_engine::graph::OPERATORS;
use phaisor_patch::Patch;

use super::Setting;
use super::constants::constants;
use super::test_support::{a_bank_of_the_dx7_collection, op, varied_bank};
use crate::envelope::Part;
use crate::envelope::tests::name as envelope_part_name;
use crate::instrument::LfoPart;
use crate::keyboard::BreakSide;

/// How the page shows one reading and reads back what is typed into it, by the rule it uses.
#[derive(Clone, Copy, Debug)]
enum Shown {
    /// `Dials.asSetting` and `Dials.fromSetting`: a fraction of the DX7's 99.
    Setting,
    /// A whole number, `Dials.wholeShown`, read back by `Dials.parseTyped`.
    Whole,
    /// A number to so many places, `Dials.placesShown`, read back by `Dials.parseTyped`.
    Places(u8),
    /// A number to so many significant figures, `Dials.figuresShown`, read back by
    /// `Dials.parseTyped`.
    Figures(u8),
    /// A whole number of semitones, `Dials.semitonesShown`, read back by `Dials.parseTyped`.
    Semitones,
    /// A waveform angle, `Dials.angleShown` and `Dials.angleTyped`, over so many degrees.
    Angle(f64),
    /// The Pitch control's detune ring, `Dials.centsShown`, read back by `Dials.parseTyped`.
    Cents,
    /// The Pitch control's coarse ring: `"x"` and the step's ratio to three places,
    /// `Dials.coarseShown`, read back as the nearest step.
    Coarse,
    /// The break point: the note name the instrument gives it, read back by the break dial's own
    /// rule.
    Key,
    /// An operator's Level, or one of its four envelope levels: the decibels the instrument gives
    /// it, read back by `Dials.levelTyped`.
    Level,
}

/// What a reading sends back, on the instrument it is typed into.
type Put = Box<dyn Fn(&mut Setting, f64)>;

/// One reading on the screen.
struct Reading {
    /// Its name in a failure report.
    what: String,
    /// Which operator's panel it is on, or `None` for a patch-wide or instrument parameter.
    operator: Option<u8>,
    shown: Shown,
    /// The number the instrument published for it.
    value: f64,
    /// The text published beside it, where the page shows that rather than the number.
    text: Option<String>,
    put: Put,
}

/// Every dial reading of a saved patch's parameters, as the instrument shows it now.
#[expect(
    clippy::too_many_lines,
    reason = "one entry per dial; splitting it would hide which dial is missing"
)]
fn every_reading(state: &mut Setting) -> Vec<Reading> {
    let view = state.view(None);
    let mut readings = Vec::new();
    for shown in &view.panels.operators {
        let which = shown.which;
        let place = usize::from(which) - 1;
        if !state.patch().present[place] {
            continue;
        }
        let on = |what: &str| format!("op {which} {what}");
        for control in 0..4 {
            readings.push(Reading {
                what: on(&format!("shape {control}")),
                operator: Some(which),
                // The Knot is engine control 0 and reads in hundredths; the angles in degrees.
                shown: if control == 0 {
                    Shown::Places(2)
                } else {
                    Shown::Angle(constants().shape_steps[control])
                },
                value: shown.controls[control],
                text: None,
                put: Box::new(move |s, v| s.move_control(op(which), control, v)),
            });
        }
        readings.push(Reading {
            what: on("Level"),
            operator: Some(which),
            shown: Shown::Level,
            value: shown.level,
            text: Some(shown.level_reads.clone()),
            put: Box::new(move |s, v| s.set_level_decibels(op(which), v)),
        });
        readings.push(Reading {
            what: on("Modulation"),
            operator: Some(which),
            shown: Shown::Places(4),
            value: shown.amount,
            text: None,
            put: Box::new(move |s, v| s.set_modulation(op(which), v)),
        });
        readings.push(Reading {
            what: on("Feedback"),
            operator: Some(which),
            shown: Shown::Places(4),
            value: shown.feedback,
            text: None,
            put: Box::new(move |s, v| s.set_feedback_amount(op(which), v)),
        });
        readings.push(Reading {
            what: on("Follows LFO"),
            operator: Some(which),
            shown: Shown::Whole,
            value: f64::from(shown.amp_mod_sensitivity),
            text: None,
            put: Box::new(move |s, v| s.set_operator_amp_mod_sensitivity(op(which), v)),
        });
        for (part, named) in Part::ALL.iter().enumerate() {
            // A level reads in decibels, as Level does, and is typed back as decibels.
            let reading = match named {
                Part::Rate(_) => Reading {
                    what: on(&envelope_part_name(*named)),
                    operator: Some(which),
                    shown: Shown::Setting,
                    value: shown.envelope[part],
                    text: None,
                    put: Box::new(move |s, v| s.move_envelope(op(which), part, v)),
                },
                Part::Level(_) => Reading {
                    what: on(&envelope_part_name(*named)),
                    operator: Some(which),
                    shown: Shown::Level,
                    value: shown.envelope[part],
                    text: Some(shown.envelope_level_reads[part - 4].clone()),
                    put: Box::new(move |s, v| s.set_envelope_level_decibels(op(which), part, v)),
                },
            };
            readings.push(reading);
        }
        readings.push(Reading {
            what: on("Rate scaling"),
            operator: Some(which),
            shown: Shown::Whole,
            value: f64::from(shown.rate_scaling),
            text: None,
            put: Box::new(move |s, v| s.set_rate_scaling(op(which), v)),
        });
        readings.push(Reading {
            what: on("Vel sens"),
            operator: Some(which),
            shown: Shown::Whole,
            value: f64::from(shown.velocity),
            text: None,
            put: Box::new(move |s, v| s.set_velocity(op(which), v)),
        });
        readings.push(Reading {
            what: on("Detune"),
            operator: Some(which),
            shown: Shown::Whole,
            value: f64::from(shown.detune),
            text: None,
            put: Box::new(move |s, v| s.set_detune(op(which), v)),
        });
        if let Some(cycles) = shown.fixed_cycles {
            readings.push(Reading {
                what: on("fixed pitch"),
                operator: Some(which),
                shown: Shown::Figures(6),
                value: cycles,
                text: None,
                put: Box::new(move |s, v| s.set_fixed_cycles(op(which), v)),
            });
        } else {
            // Each ring sends all three bands, the other two as the screen has them at that moment,
            // as `pitchBands` in the page does.
            let bands = &shown.pitch_bands;
            #[expect(
                clippy::cast_precision_loss,
                reason = "a step is a small place in a list"
            )]
            let step = bands.step as f64;
            readings.push(Reading {
                what: on("pitch coarse"),
                operator: Some(which),
                shown: Shown::Coarse,
                value: step,
                text: None,
                put: Box::new(move |s, v| {
                    let now = s.in_hand().pitch_bands[place];
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "the page sends a step it found in the list"
                    )]
                    s.set_pitch_bands(op(which), v as usize, now.fine, now.cents);
                }),
            });
            readings.push(Reading {
                what: on("pitch fine"),
                operator: Some(which),
                shown: Shown::Places(5),
                value: bands.fine,
                text: None,
                put: Box::new(move |s, v| {
                    let now = s.in_hand().pitch_bands[place];
                    s.set_pitch_bands(op(which), now.step, v, now.cents);
                }),
            });
            readings.push(Reading {
                what: on("pitch detune"),
                operator: Some(which),
                shown: Shown::Cents,
                value: bands.cents,
                text: None,
                put: Box::new(move |s, v| {
                    let now = s.in_hand().pitch_bands[place];
                    s.set_pitch_bands(op(which), now.step, now.fine, v);
                }),
            });
        }
        readings.push(Reading {
            what: on("Break"),
            operator: Some(which),
            shown: Shown::Key,
            value: f64::from(shown.keyboard.break_key),
            text: Some(shown.keyboard.break_reads.clone()),
            put: Box::new(move |s, v| {
                s.set_keyboard_break(op(which), v);
            }),
        });
        for (side, depth, named) in [
            (BreakSide::Left, shown.keyboard.left_depth, "Depth below"),
            (BreakSide::Right, shown.keyboard.right_depth, "Depth above"),
        ] {
            readings.push(Reading {
                what: on(named),
                operator: Some(which),
                shown: Shown::Whole,
                value: f64::from(depth),
                text: None,
                put: Box::new(move |s, v| {
                    s.set_keyboard_depth(op(which), side, v);
                }),
            });
        }
    }
    for (part, named) in LfoPart::ALL.iter().enumerate() {
        readings.push(Reading {
            what: format!("LFO {named:?}"),
            operator: None,
            shown: Shown::Whole,
            value: f64::from(view.instrument.lfo.dials[part].setting),
            text: None,
            put: Box::new(move |s, v| s.move_lfo(part, v)),
        });
    }
    for (part, named) in Part::ALL.iter().enumerate() {
        readings.push(Reading {
            what: format!("pitch envelope {}", envelope_part_name(*named)),
            operator: None,
            shown: Shown::Whole,
            value: f64::from(view.instrument.pitch_envelope.dials[part].setting),
            text: None,
            put: Box::new(move |s, v| s.move_pitch_envelope(part, v)),
        });
    }
    readings.push(Reading {
        what: "Transpose".to_owned(),
        operator: None,
        shown: Shown::Semitones,
        value: f64::from(view.instrument.transpose),
        text: None,
        put: Box::new(Setting::set_transpose),
    });
    // The pitch bend wheel's two dials, which are instrument settings and not patch parameters:
    // Range in semitones each way, and Step, the DX7's own pitch bend step setting, 0 to 12.
    readings.push(Reading {
        what: "Range".to_owned(),
        operator: None,
        shown: Shown::Semitones,
        value: view.instrument.perform.dials[1].setting,
        text: None,
        put: Box::new(|s, v| s.move_performance(1, v)),
    });
    readings.push(Reading {
        what: "Step".to_owned(),
        operator: None,
        shown: Shown::Whole,
        value: view.instrument.perform.dials[2].setting,
        text: None,
        put: Box::new(|s, v| s.move_performance(2, v)),
    });
    readings
}

/// A number written so that JavaScript reads back exactly what Rust wrote.
fn as_javascript(value: f64) -> String {
    format!("{value:?}")
}

/// What the page shows for each reading, and the number it reads back from that text.
///
/// Run through the page's own file, `dials.js`, so that a change to how the page shows or reads a
/// number is a change this sees.
fn through_the_page(readings: &[Reading]) -> Vec<(String, Option<f64>)> {
    let fixed = serde_json::to_string(&constants()).expect("the constants are plain data");
    let mut script = String::new();
    let _ = writeln!(script, "const Dials = require(process.argv[2]);");
    let _ = writeln!(script, "const fixed = {fixed};");
    let _ = writeln!(script, "const pitch = fixed.pitch;");
    // The keys the Break dial offers, taken from the whole list by the page's own rule.
    let _ = writeln!(script, "const keys = Dials.breakKeyNames(fixed);");
    let _ = writeln!(script, "const lowest = fixed.keyboard_lowest;");
    // Each rule as the page's modules call it, from `dials.js`, named by the reading that uses it.
    let _ = writeln!(
        script,
        "const rules = {{\n\
         setting: [(v) => Dials.asSetting(v), (t) => Dials.fromSetting(t)],\n\
         whole: [(v) => Dials.wholeShown(v), (t) => Dials.parseTyped(t)],\n\
         places: (n) => [(v) => Dials.placesShown(v, n), (t) => Dials.parseTyped(t)],\n\
         figures: (n) => [(v) => Dials.figuresShown(v, n), (t) => Dials.parseTyped(t)],\n\
         semitones: [(v) => Dials.semitonesShown(v), (t) => Dials.parseTyped(t)],\n\
         angle: (d) => [(v) => Dials.angleShown(v, d), (t) => Dials.angleTyped(t, d)],\n\
         cents: [(v) => Dials.centsShown(v), (t) => Dials.parseTyped(t)],\n\
         coarse: [(v) => Dials.coarseShown(v, pitch), \
                  (t) => {{ const r = Dials.parseTyped(t); \
                           return r === null ? null : Dials.nearestStep(r, pitch); }}],\n\
         key: [null, (t) => Dials.keyTyped(t, keys, lowest)],\n\
         level: [null, (t) => Dials.levelTyped(t)],\n\
         }};"
    );
    let _ = writeln!(script, "const asked = [");
    for reading in readings {
        let rule = match reading.shown {
            Shown::Setting => "rules.setting".to_owned(),
            Shown::Whole => "rules.whole".to_owned(),
            Shown::Places(count) => format!("rules.places({count})"),
            Shown::Figures(count) => format!("rules.figures({count})"),
            Shown::Semitones => "rules.semitones".to_owned(),
            Shown::Angle(degrees) => format!("rules.angle({})", as_javascript(degrees)),
            Shown::Cents => "rules.cents".to_owned(),
            Shown::Coarse => "rules.coarse".to_owned(),
            Shown::Key => "rules.key".to_owned(),
            Shown::Level => "rules.level".to_owned(),
        };
        let text = reading.text.as_ref().map_or_else(
            || "null".to_owned(),
            |text| serde_json::to_string(text).expect("a string"),
        );
        let _ = writeln!(
            script,
            "  [{rule}, {}, {text}],",
            as_javascript(reading.value)
        );
    }
    let _ = writeln!(script, "];");
    let _ = writeln!(
        script,
        "for (const [rule, value, given] of asked) {{\n\
           const text = given !== null ? given : rule[0](value);\n\
           const back = rule[1](text);\n\
           console.log(JSON.stringify([text, back]));\n\
         }}"
    );
    crate::node::run_under_node(&script, "js/dials.js")
        .lines()
        .map(|line| {
            let (text, back): (String, Option<f64>) =
                serde_json::from_str(line).expect("one pair a line");
            (text, back)
        })
        .collect()
}

/// Read every dial of `from`, type each reading into a fresh instrument, and report every setting
/// that did not come back exactly.
fn typed_back(from: &mut Setting) -> Vec<String> {
    let readings = every_reading(from);
    let page = through_the_page(&readings);
    assert_eq!(page.len(), readings.len(), "one answer per reading");

    // A fresh instrument, given what is pressed rather than typed: which operators are present, the
    // algorithm, and the choices shown as lit buttons.
    let mut fresh = Setting::default();
    fresh.patch_mut().present = from.patch().present;
    fresh.patch_mut().algorithm = from.patch().algorithm;
    fresh.patch_mut().lfo.waveform = from.patch().lfo.waveform;
    fresh.patch_mut().lfo.key_sync = from.patch().lfo.key_sync;
    fresh.patch_mut().osc_key_sync = from.patch().osc_key_sync;
    for place in 0..OPERATORS {
        let curves = from.patch().operators[place].level_scaling;
        let into = &mut fresh.patch_mut().operators[place].level_scaling;
        into.left_curve = curves.left_curve;
        into.right_curve = curves.right_curve;
        // An operator's start phase has no control; it is the same in every patch.
        fresh.patch_mut().operators[place].start = from.patch().operators[place].start;
    }

    let mut wrong = Vec::new();
    for (reading, (text, back)) in readings.iter().zip(&page) {
        let Some(back) = back else {
            wrong.push(format!(
                "{}: shows {text:?}, which reads back as nothing",
                reading.what
            ));
            continue;
        };
        if let Some(which) = reading.operator {
            // The panel shows the selected operator, so the player selects it first.
            fresh.selected = op(which);
            fresh.also = [false; OPERATORS];
        }
        (reading.put)(&mut fresh, *back);
    }

    compare(from, &fresh, &readings, &page, &mut wrong);
    wrong
}

/// Every setting a dial carries, compared bit for bit, each named.
#[expect(
    clippy::too_many_lines,
    reason = "one named comparison per setting a dial carries, in a flat list as long as the settings are many"
)]
fn compare(
    from: &Setting,
    fresh: &Setting,
    readings: &[Reading],
    page: &[(String, Option<f64>)],
    wrong: &mut Vec<String>,
) {
    let shown_as = |what: &str| {
        readings
            .iter()
            .zip(page)
            .find(|(reading, _)| reading.what == what)
            .map_or_else(String::new, |(_, (text, _))| {
                format!(" (shown as {text:?})")
            })
    };
    let mut differ = |what: String, was: String, now: String| {
        if was != now {
            let shown = shown_as(&what);
            wrong.push(format!("{what}{shown}: held {was}, typed back gives {now}"));
        }
    };
    for place in 0..OPERATORS {
        if !from.patch().present[place] {
            continue;
        }
        let which = place + 1;
        let (a, b) = (
            from.patch().operators[place],
            fresh.patch().operators[place],
        );
        for control in 0..4 {
            differ(
                format!("op {which} shape {control}"),
                format!("{:?}", from.in_hand().panels[place].value(control)),
                format!("{:?}", fresh.in_hand().panels[place].value(control)),
            );
        }
        differ(
            format!("op {which} shape controls"),
            format!("{:?}", a.controls),
            format!("{:?}", b.controls),
        );
        differ(
            format!("op {which} Level"),
            format!("{:?}", a.level),
            format!("{:?}", b.level),
        );
        differ(
            format!("op {which} Modulation"),
            format!("{:?}", a.amount),
            format!("{:?}", b.amount),
        );
        differ(
            format!("op {which} Feedback"),
            format!("{:?}", a.feedback),
            format!("{:?}", b.feedback),
        );
        differ(
            format!("op {which} Follows LFO"),
            format!("{:?}", a.amp_mod_sensitivity),
            format!("{:?}", b.amp_mod_sensitivity),
        );
        for part in Part::ALL {
            let (was, now) = match part {
                Part::Rate(stage) => (
                    format!("{:?}", a.envelope.rates[stage.index()]),
                    format!("{:?}", b.envelope.rates[stage.index()]),
                ),
                Part::Level(stage) => (
                    format!("{:?}", a.envelope.levels[stage.index()]),
                    format!("{:?}", b.envelope.levels[stage.index()]),
                ),
            };
            differ(format!("op {which} {}", envelope_part_name(part)), was, now);
        }
        differ(
            format!("op {which} Rate scaling"),
            format!("{:?}", a.envelope.scaling),
            format!("{:?}", b.envelope.scaling),
        );
        differ(
            format!("op {which} Vel sens"),
            format!("{:?}", a.velocity),
            format!("{:?}", b.velocity),
        );
        differ(
            format!("op {which} pitch"),
            format!("{:?}", a.tuning),
            format!("{:?}", b.tuning),
        );
        differ(
            format!("op {which} Break"),
            format!("{:?}", a.level_scaling.break_point),
            format!("{:?}", b.level_scaling.break_point),
        );
        differ(
            format!("op {which} Depth below"),
            format!("{:?}", a.level_scaling.left),
            format!("{:?}", b.level_scaling.left),
        );
        differ(
            format!("op {which} Depth above"),
            format!("{:?}", a.level_scaling.right),
            format!("{:?}", b.level_scaling.right),
        );
    }
    differ(
        "LFO".to_owned(),
        format!("{:?}", from.patch().lfo),
        format!("{:?}", fresh.patch().lfo),
    );
    differ(
        "pitch envelope".to_owned(),
        format!("{:?}", from.patch().pitch_envelope),
        format!("{:?}", fresh.patch().pitch_envelope),
    );
    differ(
        "Transpose".to_owned(),
        format!("{:?}", from.patch().transpose),
        format!("{:?}", fresh.patch().transpose),
    );
    differ(
        "Range".to_owned(),
        format!("{:?}", from.performance.bend_range),
        format!("{:?}", fresh.performance.bend_range),
    );
    differ(
        "Step".to_owned(),
        format!("{:?}", from.performance.bend_step),
        format!("{:?}", fresh.performance.bend_step),
    );
    // And the whole patch, so that a parameter carried by no dial named above is still caught.
    if wrong.is_empty() && from.patch() != fresh.patch() {
        wrong.push(format!(
            "the whole patch differs where no dial above says so:\n{:?}\n{:?}",
            from.patch(),
            fresh.patch()
        ));
    }
}

/// Every operator present, at whatever the instrument opens them with.
fn the_opening_patch() -> Setting {
    let mut state = Setting::default();
    state.patch_mut().present = [true; OPERATORS];
    state
}

/// Every dial on every operator, and every patch-wide dial, moved as a drag moves it: to a
/// position along its travel that is not a whole step of anything.
fn a_patch_built_on_screen() -> Setting {
    let mut state = the_opening_patch();
    let along = |seed: usize| count_to_f64((seed * 37 + 11) % 97) / 97.0 + 0.001_3;
    for which in 1..=6u8 {
        state.selected = op(which);
        state.also = [false; OPERATORS];
        let seed = usize::from(which) * 41;
        for control in 0..4 {
            state.move_control(op(which), control, along(seed + control));
        }
        state.set_level(op(which), along(seed + 4));
        state.set_modulation(op(which), 8.0 * along(seed + 5));
        state.set_feedback_amount(op(which), 0.5 * along(seed + 6));
        state.set_operator_amp_mod_sensitivity(op(which), 3.0 * along(seed + 7));
        for part in 0..8 {
            state.move_envelope(op(which), part, along(seed + 8 + part));
        }
        state.set_rate_scaling(op(which), 7.0 * along(seed + 16));
        state.set_velocity(op(which), 7.0 * along(seed + 17));
        state.set_detune(op(which), 14.0 * along(seed + 18) - 7.0);
        if which == 4 {
            state.set_fixed_cycles(op(which), 10.0 + 900.0 * along(seed + 19));
        } else {
            let fine = 1.0 + 0.999 * along(seed + 20);
            let cents = 50.0 * along(seed + 21) - 25.0;
            let step = (seed * 7) % constants().pitch.steps.len();
            state.set_pitch_bands(op(which), step, fine, cents);
        }
        state.set_keyboard_break(op(which), 21.0 + 87.0 * along(seed + 22));
        state.set_keyboard_depth(op(which), BreakSide::Left, 99.0 * along(seed + 23));
        state.set_keyboard_depth(op(which), BreakSide::Right, 99.0 * along(seed + 24));
    }
    for part in 0..5 {
        state.move_lfo(part, 99.0 * along(100 + part));
    }
    for part in 0..8 {
        state.move_pitch_envelope(part, 99.0 * along(200 + part));
    }
    state.set_transpose(48.0 * along(300) - 24.0);
    state.move_performance(1, 12.0 * along(400));
    state.move_performance(2, 12.0 * along(401));
    state
}

/// A DX7 patch, loaded as the library loads one.
#[expect(
    clippy::large_types_passed_by_value,
    reason = "the patch given is kept, so a reference would only move the copy inside"
)]
fn an_imported_patch(patch: Patch) -> Setting {
    let mut state = Setting::default();
    state.in_hand_mut().settle_into(patch, None);
    state
}

/// Reads every patch given, and types every reading back, each on a thread of its own, and fails
/// naming every setting that did not come back exactly. `None` stands for the opening patch first
/// and for a patch built by dragging every dial after it; `Some` is an imported patch.
fn every_reading_typed_back(patches: &[(String, Option<Patch>)]) {
    // The reports are collected in the patches' order, each patch made on the thread that reads
    // it.
    let each: Vec<Vec<String>> = std::thread::scope(|scope| {
        let running: Vec<_> = patches
            .iter()
            .enumerate()
            .map(|(place, (_, patch))| {
                scope.spawn(move || {
                    let mut state = match (place, patch) {
                        (_, Some(patch)) => an_imported_patch(*patch),
                        (0, None) => the_opening_patch(),
                        (_, None) => a_patch_built_on_screen(),
                    };
                    typed_back(&mut state)
                })
            })
            .collect();
        running
            .into_iter()
            .map(|one| {
                one.join()
                    .unwrap_or_else(|failure| std::panic::resume_unwind(failure))
            })
            .collect()
    });
    let mut report = String::new();
    let mut faults = 0;
    for ((named, _), lines) in patches.iter().zip(each) {
        for line in lines {
            faults += 1;
            let _ = writeln!(report, "{named}: {line}");
        }
    }
    println!(
        "{} patches read and typed back, {} of them imported; {faults} settings differed",
        patches.len(),
        patches.iter().filter(|(_, patch)| patch.is_some()).count()
    );
    assert!(
        faults == 0,
        "{faults} settings did not come back exactly:\n{report}"
    );
}

/// Every voice of a DX7 bank that imports, named `{bank} voice {number}`.
fn imported_from(bank: &[u8], named: &str) -> Vec<(String, Option<Patch>)> {
    (1..=32)
        .filter_map(|voice| {
            phaisor_patch::dx7::import(bank, voice)
                .ok()
                .map(|patch| (format!("{named} voice {voice}"), Some(patch)))
        })
        .collect()
}

/// `ST.SCREEN.04` criterion 2: a value read off the screen and set again from scratch is exactly
/// the setting it was read from. Every dial of a saved patch's parameters, and the pitch bend
/// wheel's Range and Step beside them, read through the page's own rules and typed into a fresh
/// instrument through the methods its commands call, compared bit for bit: on the opening patch,
/// on a patch built by dragging every dial, and on every patch of a bank whose voices are drawn
/// across every parameter's range.
#[test]
fn every_reading_typed_back_gives_the_setting_it_was_read_from() {
    let mut patches: Vec<(String, Option<Patch>)> = vec![
        ("the opening patch".to_owned(), None),
        ("a patch built on screen".to_owned(), None),
    ];
    patches.extend(imported_from(&varied_bank(), "the varied bank"));
    assert_eq!(patches.len(), 34, "every voice of the varied bank imports");
    every_reading_typed_back(&patches);
}

/// The same, on every patch of the DX7's first factory bank, from the DX7 bank collection.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn every_reading_from_the_dx7_collection_typed_back_gives_the_setting_it_was_read_from() {
    let bank = a_bank_of_the_dx7_collection("ROM1/ROM1A.syx");
    let patches = imported_from(&bank, "ROM1A");
    assert_eq!(patches.len(), 32, "every voice of ROM1A imports");
    every_reading_typed_back(&patches);
}

/// One operator as the DX7 stores it, at a given frequency setting and otherwise plain.
fn a_reference_operator(fixed: bool, coarse: u8, fine: u8) -> phaisor_patch::dx7::UnpackedOperator {
    phaisor_patch::dx7::UnpackedOperator {
        rates: [99; 4],
        levels: [99, 99, 99, 0],
        output: 99,
        fixed,
        coarse,
        fine,
        detune: 7,
        rate_scaling: 0,
        velocity: 0,
        amp_mod_sensitivity: 0,
        break_point: 39,
        left_depth: 0,
        right_depth: 0,
        left_curve: 0,
        right_curve: 0,
    }
}

/// Every frequency setting the DX7 can hold, imported, read off the Pitch control's three rings or
/// the fixed frequency reading and typed back, is exactly the value imported. All 3,200 of its
/// coarse and fine settings in ratio mode, and all 400 in fixed mode, six to a patch: every
/// frequency setting any DX7 bank can hold. Read through the page's own rules, as
/// [`every_reading_typed_back_gives_the_setting_it_was_read_from`] reads every other dial.
#[test]
fn every_pitch_the_reference_instrument_can_hold_types_back_exactly() {
    let mut pitches = Vec::new();
    for coarse in 0..32 {
        for fine in 0..100 {
            pitches.push((false, coarse, fine));
        }
    }
    for coarse in 0..4 {
        for fine in 0..100 {
            pitches.push((true, coarse, fine));
        }
    }
    // In parallel, a share of the patches to each thread, because loading a patch works out its
    // waveform dials, and six hundred patches in sequence take half a minute.
    let shares: Vec<_> = pitches.chunks(OPERATORS * 25).collect();
    let wrong: Vec<String> = std::thread::scope(|scope| {
        let each: Vec<_> = shares
            .iter()
            .map(|share| scope.spawn(move || pitches_typed_back(share)))
            .collect();
        each.into_iter()
            .flat_map(|share| {
                share
                    .join()
                    .unwrap_or_else(|failure| std::panic::resume_unwind(failure))
            })
            .collect()
    });
    println!(
        "{} pitches imported, read and typed back; {} differed",
        pitches.len(),
        wrong.len()
    );
    assert!(
        wrong.is_empty(),
        "pitches that did not come back:\n{}",
        wrong.join("\n")
    );
}

/// Import these DX7 frequency settings six to a patch, read each off the screen, type it back into
/// a fresh instrument, and report every one that came back different.
fn pitches_typed_back(pitches: &[(bool, u8, u8)]) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut loaded = Setting::default();
    let mut fresh = Setting::default();
    fresh.patch_mut().present = [true; OPERATORS];
    let mut wanted = Vec::new();
    let mut readings = Vec::new();
    let mut whose = Vec::new();
    for six in pitches.chunks(OPERATORS) {
        let operators = std::array::from_fn(|which| {
            let (fixed, coarse, fine) = six[which % six.len()];
            a_reference_operator(fixed, coarse, fine)
        });
        let voice = phaisor_patch::dx7::Unpacked {
            operators,
            algorithm: 31,
            feedback: 0,
            osc_key_sync: true,
            transpose: 24,
            lfo: phaisor_patch::dx7::UnpackedLfo {
                rate: 35,
                delay: 0,
                pitch_depth: 0,
                amp_depth: 0,
                key_sync: true,
                waveform: 0,
                pitch_sensitivity: 3,
            },
            pitch_envelope: [99, 99, 99, 99, 50, 50, 50, 50],
            name: *b"PITCHES   ",
        };
        let patch = phaisor_patch::dx7::into_patch(&voice).expect("every setting imports");
        loaded.in_hand_mut().settle_into(patch, None);
        for reading in every_reading(&mut loaded) {
            if ["pitch coarse", "pitch fine", "pitch detune", "fixed pitch"]
                .iter()
                .any(|pitch| reading.what.ends_with(pitch))
            {
                whose.push(wanted.len());
                readings.push(reading);
            }
        }
        wanted.push(patch.operators.map(|operator| operator.tuning));
    }
    let page = through_the_page(&readings);
    assert_eq!(page.len(), readings.len(), "one answer per reading");
    let mut at = 0;
    for (voice, tunings) in wanted.iter().enumerate() {
        while at < readings.len() && whose[at] == voice {
            let (text, back) = &page[at];
            let reading = &readings[at];
            let back = back.unwrap_or_else(|| {
                panic!(
                    "{} shows {text:?}, which reads back as nothing",
                    reading.what
                )
            });
            fresh.selected = op(reading.operator.expect("a pitch is an operator's"));
            fresh.also = [false; OPERATORS];
            (reading.put)(&mut fresh, back);
            at += 1;
        }
        for (place, was) in tunings.iter().enumerate() {
            let now = fresh.patch().operators[place].tuning;
            if *was != now {
                wrong.push(format!("op {}: {was:?} came back {now:?}", place + 1));
            }
        }
    }
    wrong
}

/// An imported operator plays the waveform the instrument's own opening operator plays, bit for
/// bit: the most sine-like shape, expressed on the four waveform dials. The import writes the
/// controls out (`phaisor_patch::reading::SINE_ON_THE_DIALS`) because working them out is this
/// crate's job; this test keeps the two the same.
#[test]
fn an_imported_shape_is_the_opening_shape_on_the_dials() {
    let written = super::opening::raw_controls(phaisor_patch::reading::SINE_ON_THE_DIALS);
    let (worked_out, switches) = super::opening::opening_shapes()[0];
    assert_eq!(switches, phaisor_engine::wave::Orientation::AS_IS);
    println!("written by the import:   {written:?}\nworked out on the dials: {worked_out:?}");
    assert!(
        written == worked_out,
        "the import must play the shape the dials describe"
    );
}
