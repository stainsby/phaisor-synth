//! Tests for `CAP.UI.LIBRARY.PATCHES`.

use crate::convert::count_to_f64;
use phaisor_engine::graph::{Algorithm, OPERATORS, Operator};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{
    AmpModSensitivity, Lfo, LfoDelay, LfoDepth, LfoRate, LfoWaveform, PitchSensitivity,
};
use phaisor_engine::op::{
    Envelope, FrequencyRatio, LevelScaling, ModulationIndex, Rate, RateScaling, Tuning,
    VelocitySensitivity,
};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Controls, Phase, Unit};
use phaisor_patch::{OperatorSetting, Patch, Transpose};

use super::{Saving, file_for, file_of, save_as};
use phaisor_patch::load_whole;
use phaisor_test_support::Scratch;

fn unit(value: f64) -> Unit {
    Unit::new(value).expect("within nothing to full")
}

fn rate(setting: u8) -> Rate {
    Rate::new(setting).expect("a setting at or below 99 is a real setting")
}

fn op(which: u8) -> Operator {
    Operator::new(which).expect("six operators exist")
}

/// A patch with nothing left at a default: a chain of three operators, two of them heard at the
/// output, six distinct envelopes and six distinct waveforms.
fn a_whole_setting() -> Patch {
    let operators = std::array::from_fn(|which| {
        let along = count_to_f64(which) / 10.0;
        let small = u8::try_from(which).expect("an operator's index fits a byte");
        OperatorSetting {
            orientation: phaisor_engine::wave::Orientation::AS_IS,
            controls: Controls {
                interior: unit(0.1 + along),
                shape: [unit(0.2 + along), unit(0.3 + along), unit(0.4 + along)],
            },
            tuning: Tuning::from_ratio(
                FrequencyRatio::new(1.0 + count_to_f64(which))
                    .expect("ratios from 1 up are positive"),
            ),
            start: Phase::new(along).expect("within the cycle"),
            amount: ModulationIndex::new(0.25 * count_to_f64(which)).expect("a real amount"),
            feedback: ModulationIndex::new(0.02 * count_to_f64(which)).expect("a real amount"),
            level: Level::new(1.0 - along).expect("a level from 0.5 to 1"),
            velocity: VelocitySensitivity::new(small % 8)
                .expect("a remainder by eight is a setting"),
            level_scaling: LevelScaling::NONE,
            // Deliberately non-zero and different on every operator, for the same reason as the
            // patch-wide settings below: the tests carry this setting through saving, loading and
            // the audio thread.
            amp_mod_sensitivity: AmpModSensitivity::new(small % 4)
                .expect("a remainder by four is a setting"),
            envelope: Envelope {
                levels: [
                    unit(1.0 - along / 20.0),
                    unit(0.5 + along / 10.0),
                    unit(0.4 + along / 10.0),
                    unit(along / 10.0),
                ],
                rates: [
                    rate(80 - small),
                    rate(60 - small),
                    rate(90 - small),
                    rate(50 - small),
                ],
                scaling: RateScaling::new(small % 8).expect("a remainder by eight is a setting"),
            },
        }
    });
    Patch {
        envelopes_linked: false,
        keyboard_scaling_linked: false,
        own_pitch_envelopes: None,
        present: [true; OPERATORS],
        algorithm: Algorithm::empty()
            .connect(op(3), op(2))
            .expect("a chain closes no loop")
            .connect(op(2), op(1))
            .expect("a chain closes no loop")
            .set_carrier(op(3), true),
        operators,
        // Deliberately not at rest, for the same reason as the transpose below: an LFO left at rest
        // would survive saving, loading and the handover to the audio thread even if each of them
        // dropped it.
        lfo: Lfo {
            rate: LfoRate::new(52).expect("a real speed"),
            delay: LfoDelay::new(9).expect("a real delay"),
            pitch_depth: LfoDepth::new(71).expect("a real depth"),
            amp_depth: LfoDepth::new(33).expect("a real depth"),
            pitch_sensitivity: PitchSensitivity::new(4).expect("a real setting"),
            waveform: LfoWaveform::Random,
            key_sync: true,
        },
        // Deliberately not flat, for the same reason as the LFO above: a flat pitch envelope would
        // round-trip even if saving dropped it altogether. All eight settings differ from the
        // flat envelope's.
        pitch_envelope: PitchEnvelope::new([84, 30, 61, 45], [72, 28, 55, 41])
            .expect("settings within range are real"),
        // Deliberately non-zero. The tests below carry this setting through saving, loading and the
        // audio thread, and a field left at its default would survive all three even if one of them
        // dropped it.
        transpose: Transpose::new(-12).expect("an octave down is within the range"),
        osc_key_sync: true,
    }
}

/// Loading gives back the whole patch as saved, keeping nothing from elsewhere, the carriers and
/// the operators' evaluation order included.
#[test]
fn loading_replaces_the_whole_setting() {
    let home = Scratch::new("ui-patches-replaces");
    let saved = a_whole_setting();
    let file = save_as(&saved, &home, "everything different", None, Saving::New)
        .expect("it can be written");

    let loaded = load_whole(&file).expect("it can be read back").patch;

    assert_eq!(
        loaded, saved,
        "what came back is not what was saved, so loading kept something from elsewhere"
    );
    for which in Operator::ALL.map(Operator::get) {
        let which = op(which);
        assert_eq!(
            loaded.algorithm.is_carrier(which),
            saved.algorithm.is_carrier(which),
            "operator {} is not heard the way it was saved",
            which.get()
        );
    }
    assert_eq!(
        loaded.algorithm.order(),
        saved.algorithm.order(),
        "the order the operators are worked out in did not survive being saved"
    );
}

/// A file that is not a valid patch is refused with an error that names the file and says why.
/// Loading returns the error in place of a patch, so nothing is replaced.
#[test]
fn a_patch_that_will_not_load_replaces_nothing() {
    let home = Scratch::new("ui-patches-refuses");
    let broken = home.join("not-a-patch.phaisor");
    std::fs::write(&broken, "this is not a patch at all\n\t- [[[\n").expect("it can be written");

    let fault = load_whole(&broken).expect_err("this should be refused");
    let said = fault.to_string();
    assert!(
        said.contains("not-a-patch"),
        "a refusal should name the file: it said {said:?}"
    );
    assert!(
        said.contains("is not a valid patch"),
        "a refusal should say why: it said {said:?}"
    );
}

/// A file that does not exist is refused, with an error naming it, rather than producing an empty
/// patch.
#[test]
fn a_patch_that_is_not_there_is_refused() {
    let home = Scratch::new("ui-patches-missing");
    let fault = load_whole(&home.join("never-saved.phaisor")).expect_err("it is not there");
    assert!(
        fault.to_string().contains("never-saved"),
        "a refusal should name the file it could not find"
    );
}

/// A patch directory lists every patch saved into it, by the names they were saved under, in a
/// fixed order.
#[test]
fn a_collection_lists_what_was_saved_into_it() {
    let home = Scratch::new("ui-patches-collection");
    let patch = a_whole_setting();
    for name in ["bright bell", "hollow wood", "thin metal"] {
        save_as(&patch, &home, name, None, Saving::New).expect("it can be written");
    }

    let phaisor_patch::Bank {
        patches: found,
        refused,
    } = phaisor_patch::bank(&home).expect("the directory can be listed");
    assert!(
        refused.is_empty(),
        "something saved here would not load back"
    );

    let names: Vec<&str> = found.iter().map(|found| found.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["bright bell", "hollow wood", "thin metal"],
        "a collection should list every patch saved into it, in a settled order"
    );
}

/// One damaged patch file does not stop the rest of its directory loading, and is reported as
/// refused.
#[test]
fn one_bad_patch_does_not_lose_the_rest() {
    let home = Scratch::new("ui-patches-one-bad");
    save_as(&a_whole_setting(), &home, "good one", None, Saving::New).expect("it can be written");
    std::fs::write(home.join("bad one.phaisor"), "rubbish\n").expect("it can be written");

    let phaisor_patch::Bank {
        patches: found,
        refused,
    } = phaisor_patch::bank(&home).expect("the directory can be listed");
    assert_eq!(found.len(), 1, "the good patch was lost with the bad one");
    assert_eq!(refused.len(), 1, "the bad patch was not reported");
}

/// Any name a player can type becomes a working file name inside the directory rather than being
/// refused.
#[test]
fn an_awkward_name_is_made_safe_rather_than_refused() {
    let home = Scratch::new("ui-patches-awkward");
    for name in ["bright bell / take 2", "../escape", "  ", "80% brass"] {
        let file = file_for(&home, name);
        assert_eq!(
            file.parent(),
            Some(home.as_path()),
            "the name {name:?} produced a file outside the collection: {}",
            file.display()
        );
        assert_eq!(
            file.extension().and_then(|ending| ending.to_str()),
            Some("phaisor"),
            "a patch saved under {name:?} would not appear in its own collection"
        );
        save_as(&a_whole_setting(), &home, name, None, Saving::New)
            .expect("an awkward name still saves");
    }

    let found = phaisor_patch::bank(&home)
        .expect("the directory can be listed")
        .patches;
    assert_eq!(
        found.len(),
        4,
        "every awkward name should have produced a patch that loads back"
    );
}

/// A patch whose name contains a full stop loads back by the name the list shows.
///
/// The file the interface opens for a listed name must be the file the importer wrote. Two rules
/// for turning a name into a file name, in two components, would disagree on full stops and
/// underscores: `E.PIANO 1`, written as `E.PIANO 1.phaisor`, would be looked for as
/// `E-PIANO 1.phaisor`.
#[test]
fn a_patch_named_with_a_full_stop_loads_back_by_the_name_shown() {
    let home = Scratch::new("ui-patches-full-stops");
    let patch = a_whole_setting();
    let mut written = Vec::new();
    for name in ["E.PIANO 1", "my_sound", "ORCH-CHIME", "plain", "TAKE OFF"] {
        // Written as the importer writes a bank's patches, by the rule `CAP.PATCH.NAME` owns rather
        // than one the interface decides.
        let stem = phaisor_patch::naming::file_stem_for(name, 1);
        let file = home.join(format!("{stem}.phaisor"));
        phaisor_patch::save(&patch, &file, None, None).expect("it can be written");
        written.push(file);
    }
    written.sort();

    let phaisor_patch::Bank {
        patches: found,
        refused,
    } = phaisor_patch::bank(&home).expect("the directory can be listed");
    assert!(
        refused.is_empty(),
        "something written here would not load back"
    );
    assert_eq!(
        found.len(),
        written.len(),
        "every patch written should be listed"
    );

    // Asserted directly: the file the interface opens when a listed name is clicked is the file on
    // disk. Asserting only that it loads would pass if both rules were wrong in the same way.
    for (shown, on_disk) in found.iter().map(|found| &found.name).zip(&written) {
        let opened = file_of(&home, shown).expect("a listed name stays inside its directory");
        assert_eq!(
            &opened,
            on_disk,
            "the list shows {shown:?}, which is {}, and clicking it opens {}",
            on_disk.display(),
            opened.display()
        );
        assert!(load_whole(&opened).is_ok(), "and it should load");
    }
}
