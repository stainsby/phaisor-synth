//! Tests for `CMP.PATCH`, named as the specification names them, by subject: a patch saved and
//! loaded back, a file that leaves settings out, a file refused, a save that must not lose
//! anything, what reaches the disk before an operation returns, and a bank listed. The tests of
//! each module are beside it; what they share is in [`support`].

mod absent;
mod flushing;
mod listing;
mod refusals;
mod round_trip;
mod saving;
pub(crate) mod support;

use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{
    AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity,
};
use phaisor_engine::op::{
    Curve, Envelope, FrequencyRatio, Key, LevelScaling, ModulationIndex, Rate, RateScaling,
    ScalingDepth, Tuning, VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, Orientation, Phase, Unit};

use super::{CONTENTS_VERSION, OperatorSetting, Patch};
use support::{semitones, small};

fn unit(value: f64) -> Unit {
    Unit::new(value).expect("a setting from nothing to full is real")
}

fn rate(setting: u8) -> Rate {
    Rate::new(setting).expect("a setting at or below 99 is a real setting")
}

fn op(which: u8) -> Operator {
    Operator::new(which).expect("operators one to six exist")
}

/// A patch worth saving: every operator different, so nothing can pass by coincidence.
fn a_patch() -> Patch {
    let algorithm = Algorithm::empty()
        .connect(op(6), op(5))
        .expect("a single connection cannot loop")
        .connect(op(5), op(4))
        .expect("a chain cannot loop")
        .connect(op(2), op(1))
        .expect("a second chain cannot loop")
        .set_carrier(op(1), true)
        .set_carrier(op(4), true);
    let operators = core::array::from_fn(|index| {
        let which = small(index);
        let step = f64::from(which + 1) / 10.0;
        OperatorSetting {
            // Every combination of the two waveform switches across the six operators, so the round
            // trip covers each switch alone and both together.
            orientation: Orientation {
                inverted: index % 2 == 0,
                reversed: index % 3 == 0,
            },
            controls: Controls {
                interior: unit(0.1 + step * 0.5),
                shape: [unit(step), unit(1.0 - step), unit(0.5)],
            },
            tuning: Tuning::from_ratio(
                FrequencyRatio::new(1.0 + f64::from(which)).expect("ratios from 1 up are positive"),
            ),
            start: Phase::new(step * 0.5).expect("a position within the cycle"),
            amount: ModulationIndex::new(step * 3.0).expect("a real amount"),
            feedback: ModulationIndex::new(step * 0.1).expect("a real amount"),
            level: Level::new(1.0 - step * 0.5).expect("a level from 0.7 to 0.95"),
            // Not 0 throughout, for the same reason as rate scaling: this is the patch the save
            // and load tests round-trip.
            velocity: VelocitySensitivity::new((which + 3) % 8)
                .expect("a remainder by eight is a setting"),
            // Not the default, and different on every operator, for the same reason as the two
            // settings above: a field left at its default would round-trip even if saving dropped
            // it.
            level_scaling: LevelScaling {
                break_point: Key::new(40 + which * 5).expect("within the keys there are"),
                left: ScalingDepth::new(20 + which * 7).expect("at or below 99"),
                right: ScalingDepth::new(30 + which * 3).expect("at or below 99"),
                left_curve: Curve::ALL[index % 4],
                right_curve: Curve::ALL[(index + 2) % 4],
                headroom: 10 + which,
            },
            // Not 0, and different on every operator, for the same reason as the settings above: a
            // reader that dropped it would still round-trip a patch with every operator at the
            // default.
            amp_mod_sensitivity: AmpModSensitivity::new((which + 1) % 4)
                .expect("a remainder by four is a setting"),
            envelope: Envelope {
                levels: [unit(1.0), unit(step), unit(step), unit(0.0)],
                rates: [
                    rate(90 - which),
                    rate(60 + which),
                    rate(99),
                    rate(50 + which * 2),
                ],
                // Not 0 throughout. This is the patch the save and load tests round-trip, so rate
                // scaling differs between operators, or a reader that dropped it would still pass.
                scaling: RateScaling::new(which % 8).expect("a remainder by eight is a setting"),
            },
        }
    });
    Patch {
        envelopes_linked: false,
        keyboard_scaling_linked: false,
        own_pitch_envelopes: None,
        algorithm,
        operators,
        // Not at rest, for the same reason as the settings above: an LFO at rest would round-trip
        // even if saving dropped it. All seven of its settings differ from rest, including the
        // waveform, which is written by name rather than by number.
        lfo: Lfo {
            rate: LfoRate::new(37).expect("a real speed"),
            delay: LfoDelay::new(21).expect("a real delay"),
            pitch_depth: LfoDepth::new(64).expect("a real depth"),
            amp_depth: LfoDepth::new(48).expect("a real depth"),
            pitch_sensitivity: PitchSensitivity::new(5).expect("a real setting"),
            waveform: LfoWaveform::SawtoothUp,
            key_sync: true,
        },
        // Not flat, for the same reason as the LFO above: a flat pitch envelope would round-trip
        // even if saving dropped it. All eight settings differ from flat.
        pitch_envelope: PitchEnvelope::new([84, 30, 61, 45], [72, 28, 55, 41])
            .expect("settings within range are real"),
        // Every operator present, which is what the tests below are written against.
        present: [true; OPERATORS],
        // Not 0, for the same reason as Vel sens and rate scaling above: a field left at its
        // default would round-trip even if saving dropped it.
        transpose: semitones(-12),
        osc_key_sync: true,
    }
}

fn scratch(name: &str) -> phaisor_test_support::Scratch {
    phaisor_test_support::Scratch::new(&format!("patch-tests-{name}"))
}

/// A patch file's text, written by this version, with its contents version changed to another.
fn at_version(text: &str, version: u32) -> String {
    let changed = text.replacen(
        &format!("\ncontents: {CONTENTS_VERSION}\n"),
        &format!("\ncontents: {version}\n"),
        1,
    );
    assert_ne!(
        changed, text,
        "the fixture names the version it was written at"
    );
    changed
}

/// A patch file's text with every line holding the setting named by `key` removed.
fn without_lines(text: &str, key: &str) -> String {
    text.lines()
        .filter(|line| !line.trim_start().starts_with(key))
        .flat_map(|line| [line, "\n"])
        .collect()
}

/// Names chosen to break the rule that makes a name safe for a file, not to be typical, and to
/// break the line the name is written on: a line break, a carriage return and the other characters
/// a YAML double-quoted string must escape. An ordinary name survives as a file name, so a test
/// using one would pass whether or not the name was stored.
const AWKWARD_NAMES: [&str; 16] = [
    "E.PIANO 1",
    "BASS/LEAD",
    "a:b",
    "he said \"hello\"",
    "back\\slash",
    "  padded  ",
    "*?<>|",
    "two\nlines",
    "carriage\rreturn",
    "a\ttab",
    "bell\u{7} and nul\u{0}",
    "escape\u{1b}[0m and delete\u{7f}",
    "next line\u{85} and control\u{9b}",
    "line\u{2028}separator\u{2029}paragraph",
    "\u{feff}marked and \u{fffe}",
    "keys \u{1f3b9}",
];
