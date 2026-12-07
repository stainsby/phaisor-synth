//! The Patch panel against what a saved patch carries (`ST.SCREEN.01` criterion 3).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use phaisor_engine::lfo::{AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, PitchSensitivity};
use phaisor_engine::op::{
    Curve, Detune, Key, LevelScaling, ModulationIndex, ScalingDepth, Tuning, VelocitySensitivity,
};
use phaisor_engine::wave::Phase;
use phaisor_patch::Patch;
use phaisor_test_support::Scratch;

use crate::readings::readings;
use crate::screen::Kind;

/// The Patch panel holds every setting a saved patch carries, and nothing else.
///
/// `ST.SCREEN.01` criterion 3: a set of controls drawn wrongly or left out of the panel is found by
/// this rather than by eye.
///
/// What a patch carries is read from the file a patch is actually written to, not from a typed
/// list. A patch with every optional setting away from its default is saved to a real file by the
/// same code the instrument saves with, and the keys of that file are the settings. A setting added
/// to a patch therefore appears here as soon as it is saved, whether or not anyone updates this
/// test.
///
/// What is on the screen comes from the running screen, by the same measuring run as every other
/// check in this program.
///
/// The mapping between the two, [`REACHED_BY`], is written by hand and is the one hand-made thing
/// here, the same arrangement `what_the_interface_accepts_and_what_the_catalogue_claims_agree`
/// keeps for the same reason: no machine can know that the setting "amplitude modulation
/// sensitivity" is the dial labelled "LFO depth". What makes it safe is that it fails three ways: a
/// saved setting with no row fails, a row naming a control that is not on the screen fails, and a
/// control in the Patch panel that no row claims fails. A row cannot be forgotten, only written
/// wrongly.
#[test]
#[ignore = "needs the release build of the interface and Xvfb"]
fn the_patch_panel_holds_what_a_patch_saves() {
    let drawn = readings();
    let one = &drawn.small;
    // Writing a patch to a file of this run's own is something the code must manage on any machine
    // that can run the rest, so a failure here fails the test, and leaves the file for inspection.
    let work = Scratch::new("saves");
    let saved = what_a_patch_saves(&work)
        .expect("a patch could be written to a file to read its settings back");

    // Which groups are in the Patch panel is the screen's own answer, not a list here: a group
    // moved between panels is exactly the fault this criterion is about.
    let in_the_patch_panel: BTreeSet<&str> = one
        .iter()
        .filter(|row| row.kind == Kind::Group && row.within == "patch-panel")
        .map(|row| row.name.as_str())
        .collect();
    // Which group a control is in is the group of the tile that holds it, which the screen reports
    // for every tile. Nothing here works out where anything is.
    let group_of_tile: BTreeMap<&str, &str> = one
        .iter()
        .filter(|row| row.kind == Kind::Tile)
        .map(|row| (row.name.as_str(), row.within.as_str()))
        .collect();
    let mut on_the_screen: BTreeSet<(String, String)> = BTreeSet::new();
    for row in one
        .iter()
        .filter(|row| matches!(row.kind, Kind::Dial | Kind::Button) && row.drawn())
    {
        let Some(group) = group_of_tile.get(row.within.as_str()) else {
            continue;
        };
        if !in_the_patch_panel.contains(*group) || row.label.is_empty() {
            continue;
        }
        on_the_screen.insert(((*group).to_owned(), row.label.clone()));
    }

    let mut wrong: Vec<String> = Vec::new();
    let mut claimed: BTreeSet<(String, String)> = BTreeSet::new();
    for key in &saved {
        let Some(reached_by) = REACHED_BY.iter().find(|(setting, _)| setting == key) else {
            wrong.push(format!(
                "a saved patch carries `{key}` and nothing here says which control reaches it. Add \
                 a row to REACHED_BY — an empty list is a real answer for something a person does \
                 not set"
            ));
            continue;
        };
        for (group, control) in reached_by.1 {
            let named = ((*group).to_owned(), (*control).to_owned());
            if on_the_screen.contains(&named) {
                claimed.insert(named);
            } else {
                wrong.push(format!(
                    "`{key}` is said to be reached by \"{control}\" in the {group} group, and no \
                     control of that name is drawn there"
                ));
            }
        }
    }
    for (group, control) in NOT_A_SETTING {
        let named = ((*group).to_owned(), (*control).to_owned());
        if on_the_screen.contains(&named) {
            claimed.insert(named);
        } else {
            wrong.push(format!(
                "\"{control}\" is listed as an action in the {group} group and is not drawn there"
            ));
        }
    }
    for named in &on_the_screen {
        if !claimed.contains(named) {
            wrong.push(format!(
                "\"{}\" is drawn in the Patch panel's {} group and no setting a saved patch carries \
                 is reached by it — so either a patch does not carry it, or this test's own list is \
                 out of date",
                named.1, named.0
            ));
        }
    }
    println!(
        "a saved patch carries {} settings, and {} controls are drawn in the Patch panel",
        saved.len(),
        on_the_screen.len()
    );

    assert!(
        wrong.is_empty(),
        "the Patch panel and a saved patch disagree:\n  {}",
        wrong.join("\n  ")
    );
}

/// Which control on the screen reaches each setting a saved patch carries.
///
/// This is the one hand-made thing in these checks, and it exists because no machine can know that
/// the setting a file calls "amplitude modulation sensitivity" is the dial labelled "LFO depth".
/// What makes it safe is that it fails three ways: a saved setting with no row here fails; a row
/// naming a control that is not drawn in the Patch panel fails; and a control drawn in the Patch
/// panel that no row names fails. A row cannot be silently forgotten, only written wrongly.
///
/// A control is named by its group as well as its own label, because several share a label: the
/// LFO's Level and an operator's Level are two different settings, and so are the two groups of
/// Rate 1 to Rate 4. Which group a control is in is what `ST.SCREEN.01`'s third criterion is about.
///
/// An empty list is a real answer and says that a player does not set this at all. Each says why
/// beside it, because "no control" is what this check exists to surface and a silent empty list
/// would hide it.
///
/// Where a setting is reached by several controls, every one is named, so that losing one is
/// caught.
type Reaches = (&'static str, &'static [(&'static str, &'static str)]);
const REACHED_BY: &[Reaches] = &[
    // ---- the file's own bookkeeping, which is not a setting of the patch -----------------------
    ("contents", &[]),               // the file format version
    ("name", &[]), // the patch's name, which the patch list holds and not this panel
    ("operators", &[]), // the heading over the list of them
    ("number", &[]), // which operator this is, which the algorithm diagram shows
    ("lfo", &[]),  // the heading over the LFO's settings
    ("keyboard level scaling", &[]), // the heading over keyboard level scaling's six settings
    ("pitch envelope", &[]), // the heading over the patch's own pitch envelope
    // The two All Ops switches: each operator's own pitch envelope is reached by the Pitch
    // envelope group's switch, the link between the operators' envelopes by the Envelope group's.
    (
        "pitch envelope per operator",
        &[("Pitch envelope", "All Ops")],
    ),
    ("envelopes linked", &[("Envelope", "All Ops")]),
    (
        "keyboard scaling linked",
        &[("Keyboard scaling", "All Ops")],
    ),
    ("handles", &[]), // where the four waveform dials were left, which is the screen's own state
    // ---- what the whole patch carries ----------------------------------------------------------
    ("transpose", &[("Pitch envelope", "Transpose")]),
    // The algorithm diagram is a drawing, not a labelled control. Both of these are set by
    // dragging in it and by clicking the bottom of an operator, and neither has a label.
    ("modulates", &[]),
    ("carriers", &[]),
    ("oscillator key sync", &[("Algorithm", "Retrigger")]),
    // The LFO, which a patch carries and which is therefore in this panel.
    ("rate", &[("LFO", "Rate")]),
    ("delay", &[("LFO", "Delay")]),
    ("pitch modulation depth", &[("LFO", "Pitch")]),
    ("amplitude modulation depth", &[("LFO", "Level")]),
    ("pitch modulation sensitivity", &[("LFO", "Pitch sens")]),
    ("key sync", &[("LFO", "Key sync")]),
    (
        "waveform",
        &[
            ("LFO", "Triangle"),
            ("LFO", "Saw down"),
            ("LFO", "Saw up"),
            ("LFO", "Square"),
            ("LFO", "Sine"),
            ("LFO", "S&H"),
        ],
    ),
    // Each operator's own waveform, which the three dials below the waveform drawing set.
    (
        "shape",
        &[
            ("Waveform", "\u{3b1}"),
            ("Waveform", "\u{3b2}"),
            ("Waveform", "\u{3b4}"),
        ],
    ),
    // ---- what each operator carries ------------------------------------------------------------
    ("interior", &[("Waveform", "\u{3b3}")]),
    ("ratio", &[("Waveform", "Pitch"), ("Waveform", "Ratio")]),
    ("fixed", &[("Waveform", "Pitch"), ("Waveform", "Fixed")]),
    ("detune", &[("Waveform", "Detune")]),
    ("fixed detune", &[("Waveform", "Detune")]),
    // The operator's start phase, which nothing on the screen sets. A saved patch carries it and a
    // player cannot change it. Recorded here rather than left as a silent gap.
    ("start", &[]),
    ("modulation index", &[("Waveform", "Modulation")]),
    ("feedback", &[("Waveform", "Feedback")]),
    ("level", &[("Waveform", "Level")]),
    // In the Keyboard scaling group, beside Vel sens: its tile in the Waveform group holds the two
    // waveform switches.
    (
        "amplitude modulation sensitivity",
        &[("Keyboard scaling", "LFO depth")],
    ),
    // The two waveform switches, each written only where it is on.
    ("invert", &[("Waveform", "Invert")]),
    ("reverse", &[("Waveform", "Reverse")]),
    ("rate scaling", &[("Envelope", "Rate scaling")]),
    // In the Keyboard scaling group, because it and keyboard level scaling are
    // the pair that say how an operator responds to playing, one to where on the keyboard and one
    // to velocity.
    ("velocity sensitivity", &[("Keyboard scaling", "Vel sens")]),
    // `rates` and `levels` are each one key for both envelopes, and name the eight dials of both
    // groups.
    (
        "rates",
        &[
            ("Envelope", "Rate 1"),
            ("Envelope", "Rate 2"),
            ("Envelope", "Rate 3"),
            ("Envelope", "Rate 4"),
            ("Pitch envelope", "Rate 1"),
            ("Pitch envelope", "Rate 2"),
            ("Pitch envelope", "Rate 3"),
            ("Pitch envelope", "Rate 4"),
        ],
    ),
    (
        "levels",
        &[
            ("Envelope", "Level 1"),
            ("Envelope", "Level 2"),
            ("Envelope", "Level 3"),
            ("Envelope", "Level 4"),
            ("Pitch envelope", "Level 1"),
            ("Pitch envelope", "Level 2"),
            ("Pitch envelope", "Level 3"),
            ("Pitch envelope", "Level 4"),
        ],
    ),
    // Keyboard level scaling: how an operator's level changes across the keyboard.
    ("break point", &[("Keyboard scaling", "Break")]),
    ("left depth", &[("Keyboard scaling", "Depth below")]),
    ("right depth", &[("Keyboard scaling", "Depth above")]),
    (
        "left curve",
        &[
            ("Keyboard scaling", "−Lin, below"),
            ("Keyboard scaling", "−Exp, below"),
            ("Keyboard scaling", "+Exp, below"),
            ("Keyboard scaling", "+Lin, below"),
        ],
    ),
    (
        "right curve",
        &[
            ("Keyboard scaling", "−Lin, above"),
            ("Keyboard scaling", "−Exp, above"),
            ("Keyboard scaling", "+Exp, above"),
            ("Keyboard scaling", "+Lin, above"),
        ],
    ),
    // Computed from the other settings and never chosen, so it correctly has no control.
    ("headroom", &[]),
];

/// Controls the Patch panel draws that reach no setting a saved patch carries.
///
/// Each is an action rather than a setting, which is why nothing in the file corresponds to it, and
/// each is named here rather than allowed through by a rule about actions, which would let a real
/// omission past under the same words.
const NOT_A_SETTING: &[(&str, &str)] = &[
    ("Algorithm", "Add"),       // adds an operator to the patch
    ("Algorithm", "Remove"),    // removes one
    ("Algorithm", "Reset"),     // resets one to its initial settings
    ("Algorithm", "Clone"),     // copies one into a free operator
    ("Algorithm", "Algorithm"), // applies one of the thirty-two algorithms, which is `modulates`
    ("Algorithm", "New"),       // starts a patch from the one the instrument opens with
    ("Algorithm", "Save"),      // writes this patch to a file, under a name it asks for
    ("Algorithm", "Rename"),    // renames this patch's file in its bank
    ("Algorithm", "Delete"),    // deletes this patch's file from its bank
];

/// Every setting a saved patch carries, read from a patch this test writes.
///
/// Written by the same code the instrument writes with, so a setting added to a patch appears here
/// as soon as it is saved, not when someone remembers to add it to a list.
///
/// Every optional setting is moved away from its default first. A patch file leaves out what is at
/// its default, such as zero detune or keyboard level scaling that does nothing, so a patch saved
/// as it opens would show fewer settings than the instrument carries, and this check would pass by
/// not looking.
///
/// The patch is written into `into`.
fn what_a_patch_saves(into: &Path) -> Option<BTreeSet<String>> {
    let patch = a_patch_with_every_setting_moved()?;
    let file = into.join("what-a-patch-carries.phaisor");
    phaisor_patch::save(&patch, &file, Some("what a patch carries"), None).ok()?;
    let text = std::fs::read_to_string(&file).ok()?;
    keys_of(&text)
}

/// A patch with every optional setting away from its default.
///
/// Built here rather than taken from what the instrument opens with, because that leaves most of
/// them at their defaults and a file written from it would carry fewer settings than a patch can.
fn a_patch_with_every_setting_moved() -> Option<Patch> {
    let mut patch = Patch {
        // Every All Ops switch away from its default, because a file writes each only where it is
        // not at its default.
        envelopes_linked: true,
        keyboard_scaling_linked: true,
        own_pitch_envelopes: Some(
            [phaisor_engine::lfo::pitch_envelope::PitchEnvelope::new(
                [70, 60, 50, 40],
                [60, 55, 45, 50],
            )?; phaisor_engine::graph::OPERATORS],
        ),
        algorithm: phaisor_engine::graph::classic(1)?,
        operators: std::array::from_fn(|_| phaisor_patch::OperatorSetting::unused()),
        lfo: Lfo::STILL,
        pitch_envelope: phaisor_engine::lfo::pitch_envelope::PitchEnvelope::FLAT,
        present: [true; phaisor_engine::graph::OPERATORS],
        transpose: phaisor_patch::Transpose::new(5)?,
        // False, because a file writes this only when it is false. A patch saved with it true
        // would leave the key out and the control that reaches it would go unchecked.
        osc_key_sync: false,
    };
    // A pitch envelope that moves, for the same reason: a flat one is left out of the file
    // entirely, and with it the eight dials of the Pitch envelope group.
    patch.pitch_envelope = phaisor_engine::lfo::pitch_envelope::PitchEnvelope::new(
        [70, 60, 50, 40],
        [60, 55, 45, 50],
    )?;
    patch.lfo = Lfo {
        rate: LfoRate::new(40)?,
        delay: LfoDelay::new(7)?,
        pitch_depth: LfoDepth::new(50)?,
        amp_depth: LfoDepth::new(30)?,
        pitch_sensitivity: PitchSensitivity::new(4)?,
        ..patch.lfo
    };
    for (which, own) in patch.operators.iter_mut().enumerate() {
        // One operator at a fixed frequency and the rest at a ratio, because a file writes one pair
        // of keys for the first and another pair for the second, and a patch with only one kind
        // leaves two settings unchecked.
        if which == 0 {
            own.tuning = Tuning::Fixed {
                at: phaisor_engine::op::Frequency::new(440.0)?,
                detune: Detune::new(2)?,
            };
        }
        // A ratio with a detune, so that both keys are written. A fixed frequency writes two other
        // keys, and each of those has its own row.
        else {
            own.tuning = Tuning::Ratio {
                ratio: phaisor_engine::op::FrequencyRatio::new(2.0)?,
                detune: Detune::new(3)?,
            };
        }
        own.start = Phase::new(0.25)?;
        // Both waveform switches on, because a file writes each only where it is on.
        own.orientation = phaisor_engine::wave::Orientation {
            inverted: true,
            reversed: true,
        };
        own.amount = ModulationIndex::new(2.0)?;
        own.velocity = VelocitySensitivity::new(4)?;
        own.amp_mod_sensitivity = AmpModSensitivity::new(2)?;
        // Keyboard level scaling that does something, or the whole block it belongs to is left
        // out of the file and six of its settings would go unchecked.
        own.level_scaling = LevelScaling {
            break_point: Key::new(60)?,
            left: ScalingDepth::new(20)?,
            right: ScalingDepth::new(30)?,
            left_curve: Curve::ALL[1],
            right_curve: Curve::ALL[2],
            headroom: 10,
        };
    }
    Some(patch)
}

/// Every key of a patch file, at every depth, with the list markers and the comments left out, or
/// `None` where it has none.
fn keys_of(text: &str) -> Option<BTreeSet<String>> {
    let mut keys = BTreeSet::new();
    for line in text.lines() {
        let line = line.trim_start().trim_start_matches("- ");
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some((key, _)) = line.split_once(':')
            && !key.is_empty()
            && !key.contains('[')
        {
            keys.insert(key.to_owned());
        }
    }
    (!keys.is_empty()).then_some(keys)
}
