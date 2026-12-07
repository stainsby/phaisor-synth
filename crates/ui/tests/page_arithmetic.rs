//! The page's arithmetic must agree with the Rust rule it mirrors.
//!
//! `crates/ui/ui/js/dials.js` is a second implementation of rules the Rust side already has:
//! `crate::band` for the three gestures and `crate::pitch` for the pitch bands. Two
//! implementations of one rule must be kept in step, and an untested page can ship a dial that
//! does not respond while the build, the lints and every other test pass.
//!
//! It generates a table of cases, works each through the Rust side, runs the same table through
//! the page's file under Node, and fails on any disagreement. The cases are generated each run
//! rather than stored, so no fixture here can silently stop matching what either side does.
//!
//! It does not check anything needing a page: what a click does, what is drawn, whether a ring can
//! be worked with a mouse. Those need the interface itself and, for the last, a person.

mod common;

use std::fmt::Write as _;

use phaisor_ui::band::{self, Band};
use phaisor_ui::pitch;

/// One case: a band, a starting position, and what is done to it.
struct Case {
    /// How the band is described to the page.
    shape: String,
    /// The same band, as the Rust side holds it.
    band: Band,
    /// Where the position starts.
    from: f64,
    /// How far it is dragged, in pixels.
    pixels: f64,
    /// How many notches the wheel is turned.
    notches: f64,
    /// Whether Shift is held.
    shift: bool,
}

/// The bands and movements the two sides are compared over.
///
/// The awkward inputs are the point of the list: NaN, both infinities, positions well outside the
/// range, and drags far longer than a band's whole travel. Two implementations of a rule agree
/// easily in the middle and diverge at the edges.
fn every_case() -> Vec<Case> {
    let shapes: Vec<(String, Band)> = vec![
        (
            format!("{{ stops: 0, wraps: false, home: {} }}", 0.5),
            Band::continuous(0.5),
        ),
        (
            format!("{{ stops: 0, wraps: true, home: {} }}", 0.25),
            Band::wrapping(0.25),
        ),
        (
            format!("{{ stops: {}, wraps: false, home: {} }}", 48, 0.0),
            Band::stepped(48, 0.0),
        ),
        (
            format!("{{ stops: {}, wraps: false, home: {} }}", 5, 0.5),
            Band::stepped(5, 0.5),
        ),
    ];
    let starts = [
        0.0,
        0.5,
        1.0,
        0.137,
        -0.4,
        1.9,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let pixels = [
        0.0,
        1.0,
        -1.0,
        25.0,
        -250.0,
        4_000.0,
        f64::NAN,
        f64::INFINITY,
    ];
    let notches = [0.0, 1.0, -1.0, 7.0, -120.0, f64::NAN, f64::NEG_INFINITY];

    let mut cases = Vec::new();
    for (shape, band) in &shapes {
        for from in starts {
            for shift in [false, true] {
                for pixel in pixels {
                    cases.push(Case {
                        shape: shape.clone(),
                        band: *band,
                        from,
                        pixels: pixel,
                        notches: 0.0,
                        shift,
                    });
                }
                for notch in notches {
                    cases.push(Case {
                        shape: shape.clone(),
                        band: *band,
                        from,
                        pixels: 0.0,
                        notches: notch,
                        shift,
                    });
                }
            }
        }
    }
    cases
}

/// A number written so that JavaScript reads back exactly what Rust wrote.
fn as_javascript(value: f64) -> String {
    if value.is_nan() {
        "NaN".to_owned()
    } else if value == f64::INFINITY {
        "Infinity".to_owned()
    } else if value == f64::NEG_INFINITY {
        "-Infinity".to_owned()
    } else {
        format!("{value:?}")
    }
}

/// Two answers agree when they are the same number, or both are NaN.
#[expect(
    clippy::float_cmp,
    reason = "the page and the instrument do the same arithmetic in IEEE doubles, so they must give the same number"
)]
fn agree(one: f64, other: f64) -> bool {
    (one.is_nan() && other.is_nan()) || one == other
}

/// The page and the instrument give the same position for every case of holding a position, a
/// drag and a wheel turn in the table.
#[test]
fn the_page_works_a_gesture_out_the_same_way_the_instrument_does() {
    let cases = every_case();
    assert!(cases.len() > 400, "the table must be worth running");

    // The page's file is asked for its answers to the whole table at once, so Node is started once
    // rather than once per case.
    let mut script = String::new();
    script.push_str("const Dials = require(process.argv[2]);\n");
    let _ = writeln!(
        script,
        "const gestures = {{ sweep: {}, finer_with_shift: {}, wheel_fraction: {} }};",
        as_javascript(band::SWEEP),
        as_javascript(band::FINER_WITH_SHIFT),
        as_javascript(band::WHEEL_FRACTION)
    );
    script.push_str("const out = [];\n");
    for case in &cases {
        let _ = writeln!(
            script,
            "out.push([Dials.hold({from}, {shape}), Dials.dragged({from}, {pixels}, {shift}, \
             {shape}, gestures), Dials.rolled({from}, {notches}, {shift}, {shape}, gestures)]);",
            from = as_javascript(case.from),
            pixels = as_javascript(case.pixels),
            notches = as_javascript(case.notches),
            shift = case.shift,
            shape = case.shape
        );
    }
    script.push_str("console.log(out.map((row) => row.join(' ')).join('\\n'));\n");

    let answers = common::run_under_node(&script, "js/dials.js");
    let rows: Vec<&str> = answers.lines().collect();
    assert_eq!(
        rows.len(),
        cases.len(),
        "the page answered {} of {} cases",
        rows.len(),
        cases.len()
    );

    let mut disagreements = Vec::new();
    for (case, row) in cases.iter().zip(rows.iter()) {
        let theirs: Vec<f64> = row
            .split(' ')
            .map(|piece| piece.parse::<f64>().unwrap_or(f64::NAN))
            .collect();
        assert_eq!(theirs.len(), 3, "each case has three answers");

        let ours = [
            case.band.hold(case.from),
            case.band.dragged(case.from, case.pixels, case.shift),
            case.band.rolled(case.from, case.notches, case.shift),
        ];
        let names = ["holding a position", "a drag", "the wheel"];
        for which in 0..3 {
            if !agree(ours[which], theirs[which]) {
                disagreements.push(format!(
                    "{}: band {}, from {}, pixels {}, notches {}, shift {} — the instrument says \
                     {} and the page says {}",
                    names[which],
                    case.shape,
                    case.from,
                    case.pixels,
                    case.notches,
                    case.shift,
                    ours[which],
                    theirs[which]
                ));
            }
        }
    }

    println!(
        "{} cases compared between the page and the instrument, {} disagreements",
        cases.len(),
        disagreements.len()
    );
    assert!(
        disagreements.is_empty(),
        "the page and the instrument work the same gesture out differently. This is the fault this \
         test exists for: two accounts of one rule, and nothing keeping them together.\n{}",
        disagreements.join("\n")
    );
}

/// The page and the instrument compute the same pitch band values: the fine multiplier, the
/// detune, the fixed frequency at a place on its band, the nearest coarse step to a ratio, and each
/// coarse step's ratio. Where a fixed frequency sits on its band is worked out by the instrument
/// alone, and asserted by `pitch::tests::each_band_reads_back_what_was_set`.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "every pitch case is written into one script, run once under Node, and read back in the same order, so the case lists are kept in one place"
)]
fn the_page_works_a_pitch_out_the_same_way_the_instrument_does() {
    let steps = pitch::coarse_steps();
    let positions = [0.0, 0.25, 0.5, 0.75, 1.0, 0.333, 0.87];
    let ratios = [0.125, 0.5, 1.0, 1.5, 2.0, 3.0, 7.9, 32.0];

    let mut script = String::new();
    script.push_str("const Dials = require(process.argv[2]);\n");
    let _ = writeln!(
        script,
        "const pitch = {{ fine_lowest: {}, fine_span: {}, detune_cents: {}, \
         fixed_hundredths: {}, steps: [{}] }};",
        as_javascript(pitch::FINE_LOWEST),
        as_javascript(pitch::FINE_HIGHEST - pitch::FINE_LOWEST),
        as_javascript(pitch::DETUNE_CENTS),
        as_javascript(pitch::FIXED_HUNDREDTHS),
        steps
            .iter()
            .map(|value| as_javascript(*value))
            .collect::<Vec<_>>()
            .join(", ")
    );
    script.push_str("const out = [];\n");
    for position in positions {
        let _ = writeln!(
            script,
            "out.push(Dials.fineAt({0}, pitch)); out.push(Dials.centsAt({0}, pitch));",
            as_javascript(position)
        );
        let _ = writeln!(
            script,
            "out.push(Dials.fixedCyclesAt({0}, pitch));",
            as_javascript(position)
        );
    }
    for ratio in ratios {
        let _ = writeln!(
            script,
            "out.push(Dials.nearestStep({0}, pitch));",
            as_javascript(ratio)
        );
    }
    for step in 0..steps.len() {
        let _ = writeln!(script, "out.push(Dials.coarseRatio({step}, pitch));");
    }
    script.push_str("console.log(out.join('\\n'));\n");

    let answers = common::run_under_node(&script, "js/dials.js");
    let mut theirs = answers
        .lines()
        .map(|line| line.parse::<f64>().unwrap_or(f64::NAN));

    let mut disagreements = Vec::new();
    let mut check = |what: String, ours: f64, theirs: Option<f64>| {
        let theirs = theirs.expect("the page must answer every case");
        if !agree(ours, theirs) {
            disagreements.push(format!(
                "{what}: the instrument says {ours}, the page says {theirs}"
            ));
        }
    };

    for position in positions {
        check(
            format!("the fine multiplier at {position}"),
            pitch::fine_at(position),
            theirs.next(),
        );
        check(
            format!("the detune at {position}"),
            pitch::cents_at(position),
            theirs.next(),
        );
        check(
            format!("the fixed pitch at {position}"),
            pitch::fixed_cycles_at(position),
            theirs.next(),
        );
    }
    for ratio in ratios {
        let nearest = steps
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let gap = |value: &f64| (value / ratio).ln().abs();
                gap(a).partial_cmp(&gap(b)).expect("no gap is missing")
            })
            .map(|(index, _)| index)
            .expect("there is at least one step");
        check(
            format!("the nearest coarse step to {ratio}"),
            f64::from(u8::try_from(nearest).expect("one of the coarse steps")),
            theirs.next(),
        );
    }
    for (step, value) in steps.iter().enumerate() {
        check(
            format!("the ratio at coarse step {step}"),
            *value,
            theirs.next(),
        );
    }

    println!(
        "the pitch arithmetic agreed on every case bar {}",
        disagreements.len()
    );
    assert!(
        disagreements.is_empty(),
        "the page and the instrument work a pitch out differently:\n{}",
        disagreements.join("\n")
    );
}

/// The page reads every typed text in the table as the instrument would, and rejects what is not a
/// number rather than reading it as something.
///
/// Long because it is one table of typed texts, case by case, run through both sides in one pass.
#[test]
fn a_typed_reading_is_read_the_same_way_the_instrument_would_read_it() {
    // What might be typed into a reading box: plain numbers, numbers with the units the reading
    // shows, scientific notation, and text that is not a number. The texts are fixed; the answers
    // are computed afresh by both sides each run.
    //
    // The awkward inputs are the point of the list. An empty box and an all-letters entry must be
    // rejected: a rule that stripped everything not part of a number and read the empty remainder
    // as zero would set the control to 0 when a reading was cleared or a word typed.
    let texts = [
        "1",
        "1.01",
        "0.3333333333333333",
        "-12.5",
        "+7",
        ".5",
        "5.",
        "2e-3",
        "1E5",
        "1e+3",
        "x2",
        "25.00 c",
        "440 Hz",
        "1,000",
        "50%",
        "0x1A",
        "1/2",
        "-0",
        "1.0043",
        "",
        "   ",
        "abc",
        "hello",
        "NaN",
        "Infinity",
        "-Infinity",
        "1.2.3",
        "1e",
        "--1",
        "+-1",
        "1e999",
        "-1e999",
    ];

    // The instrument's own reading of each text: strip what is not part of a number, as the page
    // does, then let Rust parse the remainder. Rust's and JavaScript's number parsing are two
    // independent implementations of the same IEEE 754 rule, so a disagreement is a fault in the
    // stripping or the rejection, never a rounding difference.
    let ours: Vec<Option<f64>> = texts
        .iter()
        .map(|text| {
            let cleaned: String = text
                .chars()
                .filter(|c| c.is_ascii_digit() || matches!(c, 'e' | 'E' | '+' | '-' | '.'))
                .collect();
            cleaned
                .parse::<f64>()
                .ok()
                .filter(|value| value.is_finite())
        })
        .collect();

    let mut script = String::new();
    script.push_str("const Dials = require(process.argv[2]);\n");
    script.push_str("const texts = [");
    for text in texts {
        let _ = write!(script, "{text:?}, ");
    }
    script.push_str("];\n");
    script.push_str("console.log(texts.map((t) => String(Dials.parseTyped(t))).join('\\n'));\n");

    let answers = common::run_under_node(&script, "js/dials.js");
    let theirs: Vec<Option<f64>> = answers
        .lines()
        .map(|line| {
            if line == "null" {
                None
            } else {
                Some(line.parse::<f64>().expect("the page answers in numbers"))
            }
        })
        .collect();
    assert_eq!(theirs.len(), texts.len(), "the page must answer every text");

    let mut disagreements = Vec::new();
    for ((text, ours), theirs) in texts.iter().zip(&ours).zip(&theirs) {
        let same = match (ours, theirs) {
            (None, None) => true,
            (Some(a), Some(b)) => agree(*a, *b),
            _ => false,
        };
        if !same {
            disagreements.push(format!(
                "typing {text:?}: the instrument reads {ours:?}, the page reads {theirs:?}"
            ));
        }
    }

    println!(
        "{} typed texts compared between the page and the instrument, {} disagreements",
        texts.len(),
        disagreements.len()
    );
    assert!(
        disagreements.is_empty(),
        "the page and the instrument read a typed value differently. A reading that is typed \
         into must mean the same number everywhere, and a text that cannot be read must be \
         rejected, not read as something:\n{}",
        disagreements.join("\n")
    );
}

/// The master volume's bottom reading, typed back, is silence. The volume reads `−∞ dB` at the
/// bottom of its travel, as a DAW fader does, and that reading must be accepted when typed back.
/// Anything else is read as `parseTyped` reads it, so a number is still a number and a word is
/// still refused.
#[test]
fn the_volumes_bottom_reading_typed_back_is_silence() {
    let script = "const Dials = require(process.argv[2]);\n\
                  const texts = ['\u{2212}\u{221e} dB', '-inf', '-INF dB', ' - \u{221e}', '-6.0 dB', \
                  '', 'abc', 'inf'];\n\
                  console.log(texts.map((t) => String(Dials.volumeTyped(t))).join('\\n'));\n";
    let answers = common::run_under_node(script, "js/dials.js");
    let answers: Vec<&str> = answers.lines().collect();
    assert_eq!(
        answers,
        [
            "-Infinity",
            "-Infinity",
            "-Infinity",
            "-Infinity",
            "-6",
            "null",
            "null",
            "null"
        ],
        "the volume reading's typing rule"
    );
}

/// A fall below a level, such as note cutoff's Threshold, which reads "-25 dB", is the same fall
/// typed as it reads, minus sign and unit and all, or as its size alone; text that is not a number
/// is refused. Typed with the sign, it must not be read as a fall of minus 30 and held at the
/// smallest fall. What the running screen does with it is asserted by
/// `a_threshold_typed_as_it_reads_is_the_threshold_it_reads`.
#[test]
fn a_fall_typed_with_or_without_its_sign_is_the_fall() {
    let script = "const Dials = require(process.argv[2]);\n\
                  const texts = ['-30', '30', '-30 dB', ' - 30 dB', '\u{2212}30 dB', '-12.5', \
                  '', 'abc'];\n\
                  console.log(texts.map((t) => String(Dials.fallTyped(t))).join('\\n'));\n";
    let answers = common::run_under_node(script, "js/dials.js");
    let answers: Vec<&str> = answers.lines().collect();
    assert_eq!(
        answers,
        ["30", "30", "30", "30", "30", "12.5", "null", "null"],
        "the typing rule for a fall below a level"
    );
}

/// One notch of the wheel moves a dial's reading one place and never further, and Shift keeps its
/// finer notch; a rule that moved further could throw a dial to the end of its travel. Four cases
/// described to the page's own rule: a dial of eight whole places (Vel sens), from place 3; the
/// same with Shift held; one whose reading is written elsewhere and does not follow the place asked
/// about (Spread, Concert tuning); and one whose reading changes with every hundredth.
#[test]
fn a_notch_moves_the_reading_one_place_and_no_further() {
    let script = "const Dials = require(process.argv[2]);\n\
                  const plain = (from) => (k) => Math.min(1, from + 0.01 * k);\n\
                  const fine = (from) => (k) => Math.min(1, from + 0.001 * k);\n\
                  const places = (p) => String(Math.round(p * 7));\n\
                  const from = 3 / 7;\n\
                  console.log(places(Dials.notchToNextReading(from, plain(from), places, false)));\n\
                  console.log(Dials.notchToNextReading(from, plain(from), places, false).toFixed(4));\n\
                  console.log(Dials.notchToNextReading(from, fine(from), places, true).toFixed(4));\n\
                  console.log(Dials.notchToNextReading(0.33, plain(0.33), () => '33%', false).toFixed(4));\n\
                  console.log(Dials.notchToNextReading(0.5, plain(0.5), (p) => p.toFixed(2), false).toFixed(4));\n\
                  console.log(places(Dials.notchToNextReading(1, plain(1), places, false)));\n";
    let answers = common::run_under_node(script, "js/dials.js");
    let answers: Vec<&str> = answers.lines().collect();
    assert_eq!(
        answers,
        ["4", "0.5786", "0.4296", "0.3400", "0.5100", "7"],
        "a whole-place dial moves one place, landing in the middle of it; Shift moves a \
         thousandth; a reading that does not follow the place takes the plain notch; a reading that \
         changes every hundredth takes one; a dial at its top stays there"
    );
}

/// Every coarse step reads as its ratio to at most three places, with no trailing zeros: "x1",
/// "x0.125", "x1.5", and "x0.667" for 2/3. The reading of each step is compared with the same rule
/// worked in Rust, so a change that wrote "x1.000" or cut a fraction short fails here.
#[test]
fn every_coarse_step_reads_as_its_ratio_to_three_places() {
    let steps = pitch::coarse_steps();
    let mut script = String::new();
    script.push_str("const Dials = require(process.argv[2]);\n");
    let _ = writeln!(
        script,
        "const pitch = {{ steps: [{}] }};",
        steps
            .iter()
            .map(|value| as_javascript(*value))
            .collect::<Vec<_>>()
            .join(", ")
    );
    script.push_str(
        "console.log(pitch.steps.map((_, i) => Dials.coarseShown(i, pitch)).join('\\n'));\n",
    );
    let answers = common::run_under_node(&script, "js/dials.js");
    let shown: Vec<&str> = answers.lines().collect();
    let expected: Vec<String> = steps
        .iter()
        .map(|ratio| {
            let three = format!("{ratio:.3}");
            let trimmed = three.trim_end_matches('0').trim_end_matches('.');
            format!("x{trimmed}")
        })
        .collect();
    assert_eq!(shown, expected, "each coarse step's reading");
    assert!(shown.contains(&"x1") && shown.contains(&"x0.125") && shown.contains(&"x0.667"));
}
