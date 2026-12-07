//! A file that does not name a setting loads with that setting at its default, which is what the
//! writer leaves out and what a file written by hand without it means.

use phaisor_engine::graph::OPERATORS;
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{Lfo, PitchSensitivity};
use phaisor_engine::op::{
    Detune, Frequency, FrequencyRatio, LevelScaling, RateScaling, Tuning, VelocitySensitivity,
};

use super::support::{exactly_zero, patch_from_text};
use super::{a_patch, scratch, without_lines};
use crate::{load, save};

/// A patch file listing six operators without numbers, as one written by hand may, loads with all
/// six present and its operators and algorithm as listed: each is read by its position in the
/// list.
#[test]
fn a_patch_listing_six_operators_without_numbers_loads_as_six() {
    // Six entries, no numbers. Made by removing the number lines from what this version writes for
    // an all-present patch, so the fixture cannot drift from the format.
    let all_six = a_patch();
    let unnumbered: String = crate::format::text_of(&all_six, None, None)
        .lines()
        .map(|line| {
            if line.starts_with("  - number: ") {
                String::new()
            } else if let Some(rest) = line.strip_prefix("    interior:") {
                format!("  - interior:{rest}")
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !unnumbered.contains("number:"),
        "the fixture must carry no operator numbers:\n{unnumbered}"
    );

    let back = patch_from_text(&unnumbered, "unnumbered.phaisor").expect("the file must load");
    assert_eq!(
        back.present, [true; OPERATORS],
        "six operators without numbers must load as all six present"
    );
    assert_eq!(back.operators, all_six.operators, "the settings changed");
    assert_eq!(back.algorithm, all_six.algorithm, "the wiring changed");
}

/// A patch that names no feedback loads with feedback at exactly zero on every operator.
#[test]
fn a_patch_with_no_feedback_named_loads_with_none() {
    let directory = scratch("no feedback named");
    let file = directory.join("with no feedback.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    std::fs::write(&file, without_lines(&text, "feedback:"))
        .expect("the scratch file can be rewritten");

    let loaded = load(&file).expect("a file naming no feedback must still load");
    for (which, operator) in loaded.operators.iter().enumerate() {
        exactly_zero(
            operator.feedback.get(),
            &format!(
                "operator {} of a file naming no feedback must load with feedback at exactly zero",
                which + 1
            ),
        );
    }
}

/// A patch that names no rate scaling loads with rate scaling 0 on every operator rather than
/// being refused.
#[test]
fn a_patch_with_no_rate_scaling_named_loads_with_none() {
    let directory = scratch("no rate scaling named");
    let file = directory.join("with no rate scaling.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    let without = without_lines(&text, "rate scaling:");
    assert!(
        !without.contains("rate scaling"),
        "the fixture must not still name the setting it is testing the absence of"
    );
    std::fs::write(&file, without).expect("the scratch file can be rewritten");

    let loaded = load(&file).expect("a file naming no rate scaling must still load");
    for (which, operator) in loaded.operators.iter().enumerate() {
        assert_eq!(
            operator.envelope.scaling,
            RateScaling::NONE,
            "operator {} of a file naming no rate scaling must load with none at all",
            which + 1
        );
    }
}

/// A patch that names no velocity sensitivity loads with Vel sens 0 on every operator rather than
/// being refused. Such a patch does not respond to velocity until Vel sens is raised.
#[test]
fn a_patch_with_no_velocity_named_loads_with_none() {
    let directory = scratch("no velocity named");
    let file = directory.join("with no velocity.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    let without = without_lines(&text, "velocity sensitivity:");
    assert!(
        !without.contains("velocity"),
        "the fixture must not still name the setting it is testing the absence of"
    );
    std::fs::write(&file, without).expect("the scratch file can be rewritten");

    let loaded = load(&file).expect("a file naming no velocity must still load");
    for (which, operator) in loaded.operators.iter().enumerate() {
        assert_eq!(
            operator.velocity,
            VelocitySensitivity::NONE,
            "operator {} of a file naming no velocity must load with none at all",
            which + 1
        );
    }
}

/// A patch that names no transpose loads at transpose 0.
#[test]
fn a_patch_with_no_shift_named_loads_at_no_shift() {
    let directory = scratch("no transpose named");
    let file = directory.join("with no transpose.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    let without = without_lines(&text, "transpose:");
    assert!(
        !without.contains("transpose"),
        "the fixture must not still name the setting it is testing the absence of"
    );
    std::fs::write(&file, without).expect("the scratch file can be rewritten");

    let loaded = load(&file).expect("a file naming no transpose must still load");
    assert_eq!(
        loaded.transpose,
        crate::Transpose::NONE,
        "a file naming no transpose must load sounding at the pitch of the key played"
    );
}

/// A patch that names no keyboard level scaling loads with none on every operator: both depths at
/// 0, the break point at C4, both curves −LIN, and the headroom that follows from the operator's
/// Level and Vel sens, which is not heard while both depths are 0.
#[test]
fn a_patch_with_no_keyboard_level_scaling_named_loads_with_none() {
    let directory = scratch("no level scaling named");
    let file = directory.join("with no level scaling.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    // Remove the whole block: its heading and the six lines under it, which are the only lines in
    // the file indented six spaces.
    let without: String = text
        .lines()
        .filter(|line| {
            !line.trim_start().starts_with("keyboard level scaling:") && !line.starts_with("      ")
        })
        .flat_map(|line| [line, "\n"])
        .collect();
    assert!(
        !without.contains("keyboard level scaling"),
        "the fixture must not still name the settings it is testing the absence of"
    );
    std::fs::write(&file, without).expect("the scratch file can be rewritten");

    let loaded = load(&file).expect("a file naming no keyboard level scaling must still load");
    for (which, operator) in loaded.operators.iter().enumerate() {
        assert_eq!(
            operator.level_scaling,
            LevelScaling {
                headroom: crate::dx7::headroom_for(operator.level.get(), operator.velocity),
                ..LevelScaling::NONE
            },
            "operator {} of a file naming nothing must be as loud wherever it is played",
            which + 1
        );
    }
}

/// A patch that names neither the LFO nor the pitch envelope loads with the LFO at rest in every
/// setting and the pitch envelope flat, so that it has no LFO modulation and a fixed pitch.
#[test]
fn a_patch_with_no_lfo_or_pitch_envelope_named_loads_with_them_at_rest() {
    let directory = scratch("no lfo named");
    let file = directory.join("with no lfo.phaisor");

    // A patch that uses both settings, so the fixture cannot pass by having nothing to lose.
    let mut patch = a_patch();
    patch.lfo = Lfo {
        pitch_sensitivity: PitchSensitivity::new(7).expect("seven is the strongest"),
        ..Lfo::STILL
    };
    patch.pitch_envelope =
        PitchEnvelope::new([99, 20, 50, 50], [40, 40, 40, 40]).expect("every setting in range");
    save(&patch, &file, None, None).expect("saving to a scratch directory works");

    // Neither block present.
    let text = std::fs::read_to_string(&file).expect("readable");
    let mut kept = String::new();
    let mut inside_a_dropped_block = false;
    for line in text.lines() {
        let starts_a_block = !line.starts_with(' ') && !line.starts_with('-');
        if starts_a_block {
            inside_a_dropped_block =
                line.starts_with("lfo:") || line.starts_with("pitch envelope:");
        }
        if !inside_a_dropped_block {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    assert!(
        !kept.contains("lfo:") && !kept.contains("pitch envelope"),
        "the fixture must not still name the settings it is testing the absence of"
    );
    std::fs::write(&file, kept).expect("the scratch file can be rewritten");

    let loaded = load(&file).expect("a file naming neither must still load");
    assert_eq!(
        loaded.lfo,
        Lfo::STILL,
        "a file naming no LFO must load with it at rest, every setting of it"
    );
    assert_eq!(
        loaded.pitch_envelope,
        PitchEnvelope::FLAT,
        "a file naming no pitch envelope must load with it flat"
    );
    assert!(
        loaded.lfo.moves_nothing() && loaded.pitch_envelope.moves_nothing(),
        "neither setting may move anything"
    );
}

/// A patch that names no detune loads with detune 0 on every operator and its ratio unchanged.
#[test]
fn a_patch_with_no_detune_named_loads_with_none() {
    let directory = scratch("no detune named");
    let file = directory.join("detuned.phaisor");

    // A patch that uses detune, so the fixture cannot pass by having nothing to lose.
    let mut patch = a_patch();
    patch.operators[0].tuning = Tuning::Ratio {
        ratio: FrequencyRatio::new(2.0).expect("a positive ratio"),
        detune: Detune::new(7).expect("seven is the furthest"),
    };
    save(&patch, &file, None, None).expect("saving to a scratch directory works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        text.contains("detune: 7"),
        "a sound that is detuned must write the setting, or this fixture proves nothing"
    );

    let without_file = directory.join("with no detune.phaisor");
    std::fs::write(&without_file, without_lines(&text, "detune:")).expect("writable");

    let loaded = load(&without_file).expect("a file naming no detune loads");
    assert_eq!(
        loaded.operators[0].tuning,
        Tuning::from_ratio(FrequencyRatio::new(2.0).expect("a positive ratio")),
        "a file that names no detune must load with none, and keep its ratio untouched"
    );
    for (which, operator) in loaded.operators.iter().enumerate() {
        assert_eq!(
            operator.tuning.detune(),
            Some(Detune::NONE),
            "operator {} loaded with a detune it never named",
            which + 1
        );
    }
}

/// A patch that names no oscillator key sync loads with it on, and otherwise exactly as written.
#[test]
fn a_patch_with_no_osc_key_sync_named_loads_with_it_on() {
    let directory = scratch("no osc key sync named");

    // A patch that uses the setting, so the fixture cannot pass by having nothing to lose.
    let mut patch = a_patch();
    patch.osc_key_sync = false;
    let file = directory.join("free running.phaisor");
    save(&patch, &file, None, None).expect("saving to a scratch directory works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        text.contains("oscillator key sync: false"),
        "a sound with oscillator key sync off must write the setting, or this fixture proves \
         nothing"
    );

    let without_file = directory.join("with no osc key sync.phaisor");
    std::fs::write(&without_file, without_lines(&text, "oscillator key sync:"))
        .expect("writing a scratch file works");

    let back = load(&without_file).expect("a file naming no oscillator key sync loads");
    assert!(
        back.osc_key_sync,
        "a file naming no oscillator key sync must load with it on"
    );
    let mut expected = patch;
    expected.osc_key_sync = true;
    assert_eq!(back, expected, "nothing else about the patch may change");
}

/// Detune on a fixed-frequency operator survives a save and a reload at six settings from -7 to 7,
/// is written only where it is not 0, and a file that names none loads with none.
#[test]
fn fixed_detune_survives_a_save_and_a_patch_naming_none_loads_with_none() {
    let directory = scratch("fixed detune");

    for steps in [-7i8, -1, 0, 1, 4, 7] {
        let mut patch = a_patch();
        patch.operators[0].tuning = Tuning::Fixed {
            at: Frequency::new(440.0).expect("a real pitch"),
            detune: Detune::new(steps).expect("within the range"),
        };
        let file = directory.join(format!("detuned {steps}.phaisor"));
        save(&patch, &file, None, None).expect("saving to a scratch directory works");
        let back = load(&file).expect("what was just written can be read");
        assert_eq!(
            back, patch,
            "a fixed-frequency operator detuned {steps} steps must come back exactly as it went in"
        );
    }

    // Written only where it is not 0.
    let mut resting = a_patch();
    resting.operators[0].tuning = Tuning::Fixed {
        at: Frequency::new(440.0).expect("a real pitch"),
        detune: Detune::NONE,
    };
    let file = directory.join("resting.phaisor");
    save(&resting, &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        !text.contains("fixed detune"),
        "a fixed-frequency operator without detune must not write the line at all, and wrote:\n\
         {text}"
    );

    // The line removed from a file that held it.
    let mut detuned = a_patch();
    detuned.operators[0].tuning = Tuning::Fixed {
        at: Frequency::new(440.0).expect("a real pitch"),
        detune: Detune::new(7).expect("within the range"),
    };
    let named = directory.join("named.phaisor");
    save(&detuned, &named, None, None).expect("saving works");
    let text = std::fs::read_to_string(&named).expect("readable");
    assert!(
        text.contains("fixed detune: 7"),
        "a detuned fixed-frequency operator must write the setting, or this fixture proves nothing"
    );
    let unnamed = directory.join("unnamed.phaisor");
    std::fs::write(&unnamed, without_lines(&text, "fixed detune:"))
        .expect("writing a scratch file works");

    let back = load(&unnamed).expect("a file naming no fixed detune loads");
    assert_eq!(
        back.operators[0].tuning.fixed_detune(),
        Some(Detune::NONE),
        "a fixed-frequency operator in a file naming no detune must load with none"
    );
}

/// A patch with neither All Ops switch set writes neither line, and a file naming neither loads
/// with the operators sharing one pitch envelope and their envelopes unlinked.
#[test]
fn a_patch_naming_neither_all_ops_switch_loads_with_one_shared_pitch_envelope() {
    let directory = scratch("no all ops switch named");
    let file = directory.join("shared.phaisor");
    let patch = a_patch();
    save(&patch, &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        !text.contains("pitch envelope per operator") && !text.contains("envelopes linked"),
        "a sound with neither switch set wrote one of their lines"
    );
    let loaded = load(&file).expect("the file loads");
    assert_eq!(loaded.own_pitch_envelopes, None);
    assert!(!loaded.envelopes_linked);
    assert_eq!(loaded, patch);
}
