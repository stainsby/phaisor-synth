//! A patch saved and loaded back: every setting comes back exactly, and a setting at its default
//! writes nothing.

use phaisor_engine::graph::{Algorithm, Operator};
use phaisor_engine::lfo::pitch_envelope::PitchEnvelope;
use phaisor_engine::lfo::{Lfo, PitchSensitivity};
use phaisor_engine::op::{Curve, Key, LevelScaling};
use phaisor_engine::wave::Orientation;

use super::support::patch_from_text;
use super::{AWKWARD_NAMES, a_patch, op, scratch, without_lines};
use crate::{Patch, bank, load, load_whole, save};

/// A saved patch loads back exactly as it was saved.
///
/// The test the component rests on. It compares the loaded patch with the saved one for equality,
/// and then every operator's floats by their bits: anything short of exact equality means
/// something was lost.
#[test]
fn a_saved_sound_loads_back_identical() {
    let directory = scratch("identical");
    let file = directory.join("bright bell.phaisor");
    let patch = a_patch();
    save(&patch, &file, None, None).expect("saving to a scratch directory works");

    let read = load(&file).expect("what was just written can be read");
    assert_eq!(read, patch, "a saved sound must load back exactly");

    // Every number came back bit for bit, not merely close.
    for (index, (before, after)) in patch
        .operators
        .iter()
        .zip(read.operators.iter())
        .enumerate()
    {
        assert_eq!(
            before.tuning.ratio().map(|ratio| ratio.get().to_bits()),
            after.tuning.ratio().map(|ratio| ratio.get().to_bits()),
            "operator {}'s ratio changed on the way through the file",
            index + 1
        );
        assert_eq!(before.level.get().to_bits(), after.level.get().to_bits());
        assert_eq!(before.start.get().to_bits(), after.start.get().to_bits());
        assert_eq!(before.amount.get().to_bits(), after.amount.get().to_bits());
        assert_eq!(
            before.feedback.get().to_bits(),
            after.feedback.get().to_bits(),
            "operator {}'s feedback changed on the way through the file",
            index + 1
        );

        // The `assert_eq!` on the whole patch is already exact for finite floats. This loop
        // repeats the comparison for the waveform, envelope, rate scaling and Vel sens, so that a
        // failure names the field; keyboard level scaling, amplitude modulation sensitivity and the
        // waveform switches are left to the whole-patch comparison.
        assert_eq!(
            before.controls.interior.get().to_bits(),
            after.controls.interior.get().to_bits(),
            "operator {}'s waveform interior point changed on the way through the file",
            index + 1
        );
        for (which, (was, now)) in before
            .controls
            .shape
            .iter()
            .zip(after.controls.shape.iter())
            .enumerate()
        {
            assert_eq!(
                was.get().to_bits(),
                now.get().to_bits(),
                "operator {}'s shape control {} changed on the way through the file",
                index + 1,
                which + 1
            );
        }
        for which in 0..4 {
            assert_eq!(
                before.envelope.levels[which].get().to_bits(),
                after.envelope.levels[which].get().to_bits(),
                "operator {}'s envelope level {} changed on the way through the file",
                index + 1,
                which + 1
            );
            assert_eq!(
                before.envelope.rates[which].get(),
                after.envelope.rates[which].get(),
                "operator {}'s envelope rate {} changed on the way through the file",
                index + 1,
                which + 1
            );
        }
        assert_eq!(
            before.envelope.scaling.get(),
            after.envelope.scaling.get(),
            "operator {}'s rate scaling changed on the way through the file",
            index + 1
        );
        assert_eq!(
            before.velocity.get(),
            after.velocity.get(),
            "operator {}'s Vel sens changed on the way through the file",
            index + 1
        );
    }
}

/// A saved patch loads back identically in a process that never saw it saved.
///
/// `CMP.PATCH` requires the round trip in a separate process, because anything held in memory from
/// the save would hide the fault being looked for; the test above saves and loads in one process.
///
/// The separate process is this test binary run again, running this test alone with
/// `PHAISOR_PATCH_FILE` naming the file saved: in the child, the test loads that file and prints a
/// canonical form of the patch for the parent to compare. This gives a second process without a
/// program whose only purpose is to be spawned by a test.
#[test]
fn a_saved_sound_loads_back_identical_in_a_fresh_process() {
    if let Some(file) = std::env::var_os("PHAISOR_PATCH_FILE") {
        let read = load(std::path::Path::new(&file)).expect("the file the parent wrote loads");
        println!("loaded: {}", canonical(&read));
        return;
    }
    let directory = scratch("fresh-process");
    let file = directory.join("across a process.phaisor");
    let patch = a_patch();
    save(&patch, &file, None, None).expect("saving to a scratch directory works");

    let child = std::process::Command::new(std::env::current_exe().expect("this test binary"))
        // The full path, because `--exact` matches the whole name: the bare function name matches
        // nothing, and the child would run no test.
        .arg("tests::round_trip::a_saved_sound_loads_back_identical_in_a_fresh_process")
        .arg("--exact")
        .arg("--nocapture")
        .env("PHAISOR_PATCH_FILE", &file)
        .output()
        .expect("the test binary can run itself");

    let said = String::from_utf8_lossy(&child.stdout);
    assert!(
        child.status.success(),
        "the fresh process could not load the sound: {said}{}",
        String::from_utf8_lossy(&child.stderr)
    );
    let reported = said
        .lines()
        .find_map(|line| line.strip_prefix("loaded: "))
        .expect("the fresh process reports what it loaded");
    assert_eq!(
        reported,
        canonical(&patch),
        "a sound loaded in a process that never saw it saved is not the sound that was saved"
    );
}

/// The whole patch, every field, written out on one line so two processes can compare them
/// exactly.
///
/// The derived `Debug` form, so that a field added to a patch is covered without anyone
/// remembering to add it. It is exact: a float prints as the shortest decimal that reads back to
/// the same bits, so two different values never print the same.
fn canonical(patch: &Patch) -> String {
    format!("{patch:?}")
}

/// A patch with only some operators present loads back with the same ones present, and their
/// feedback unchanged.
///
/// The round-trip fixture has all six operators present, so on its own it cannot tell a save that
/// drops `present` from one that keeps it. Only the present operators are compared, because a file
/// holds no others.
#[test]
fn a_sound_with_some_operators_absent_keeps_the_same_ones_present() {
    let directory = scratch("some-absent");
    let file = directory.join("three voices.phaisor");
    let mut patch = a_patch();
    patch.present = [true, false, true, false, false, true];
    // The algorithm may not name an operator the file will not hold, so it is cleared and rebuilt
    // among the three that remain.
    patch.algorithm = Algorithm::empty()
        .connect(op(3), op(1))
        .expect("a single connection cannot loop")
        .set_carrier(op(1), true)
        .set_carrier(op(6), true);
    save(&patch, &file, None, None).expect("saving to a scratch directory works");

    let read = load(&file).expect("what was just written can be read");
    assert_eq!(
        read.present, patch.present,
        "the operators a sound says are present changed on the way through the file"
    );
    for (index, present) in patch.present.iter().enumerate() {
        if !present {
            continue;
        }
        assert_eq!(
            read.operators[index].feedback.get().to_bits(),
            patch.operators[index].feedback.get().to_bits(),
            "present operator {}'s feedback changed on the way through the file",
            index + 1
        );
    }
}

/// The saved file is text with the settings' names in it, and its first line is a comment.
///
/// A weak check: whether a person finds the file readable cannot be judged by a test, which can
/// only confirm that the keys are there and the file is not opaque.
#[test]
fn a_saved_sound_is_readable_text() {
    let directory = scratch("readable");
    let file = directory.join("hollow wood.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("the file can be read as text");
    println!("{}", &text[..text.len().min(400)]);
    for word in ["contents", "modulates", "carriers", "levels", "rates"] {
        assert!(
            text.contains(word),
            "a person should find {word} in the file"
        );
    }
    assert!(
        text.starts_with('#'),
        "the file should say what it is on its first line"
    );
}

/// The algorithm survives the round trip exactly: every modulation connection, every carrier and
/// the operators' evaluation order.
#[test]
fn the_algorithm_survives_the_round_trip() {
    let directory = scratch("algorithm");
    let file = directory.join("wired.phaisor");
    let patch = a_patch();
    save(&patch, &file, None, None).expect("saving works");
    let read = load(&file).expect("loading works");

    for from in Operator::ALL {
        for to in Operator::ALL {
            assert_eq!(
                patch.algorithm.modulates(from, to),
                read.algorithm.modulates(from, to),
                "operator {from} modulating operator {to} did not survive the file"
            );
        }
    }
    for which in Operator::ALL {
        assert_eq!(
            patch.algorithm.is_carrier(which),
            read.algorithm.is_carrier(which),
            "whether operator {which} is a carrier did not survive the file"
        );
    }
    assert_eq!(patch.algorithm.order(), read.algorithm.order());
}

/// A feedback loop through more than one operator survives the round trip: DX7 algorithms 4 and
/// 6, whose feedback is taken from operator 4 or 5 and returns into operator 6.
///
/// The routing and the carriers alone do not say where the loop returns. Read back without it, the
/// feedback on operator 4 or 5 returns into that operator itself, and the patch sounds different:
/// of the 1,312 voices in the DX7 bank collection this project measures against, all 110 on
/// algorithm 4 or 6 with feedback above 0 rendered differently after a save and a load (measured on
/// 2026-11-29).
#[test]
fn a_feedback_loop_through_several_operators_survives_the_round_trip() {
    let directory = scratch("long loop");
    for which in [4, 6] {
        let mut patch = a_patch();
        patch.algorithm =
            phaisor_engine::graph::classic(which).expect("algorithms 4 and 6 are among the 32");
        let file = directory.join(format!("algorithm {which}.phaisor"));
        save(&patch, &file, None, None).expect("saving works");
        let read = load(&file).expect("loading works");
        assert_eq!(
            read.algorithm.long_loop(),
            patch.algorithm.long_loop(),
            "algorithm {which}: where the feedback loop returns did not survive the file"
        );
        assert_eq!(read, patch, "algorithm {which} must load back exactly");
    }
    // A routing edited from algorithm 4 or 6 keeps its loop on the screen, so it must keep it in
    // the file too, with its order of computation: a connection taken away, and a connection added
    // that the ready-made algorithm does not have with a carrier changed.
    let classic = |which| phaisor_engine::graph::classic(which).expect("among the 32");
    let edited = [
        ("connection removed", classic(4).disconnect(op(4), op(3))),
        (
            "connection added and carrier changed",
            classic(6)
                .connect(op(3), op(1))
                .expect("3 into 1 closes no loop in algorithm 6")
                .set_carrier(op(5), false),
        ),
    ];
    for (what, algorithm) in edited {
        let mut patch = a_patch();
        patch.algorithm = algorithm;
        let file = directory.join(format!("{what}.phaisor"));
        save(&patch, &file, None, None).expect("saving works");
        assert_eq!(
            load(&file).expect("loading works"),
            patch,
            "a routing edited with {what} must keep its loop"
        );
    }
}

/// An operator's keyboard level scaling survives the round trip with both depths at 0: its break
/// point, its curves and its headroom come back as they were, so a depth raised after loading
/// starts from them.
///
/// Written only where a depth was above 0, these came back as C4, −LIN, −LIN and headroom 0 on
/// 5,001 operators of the 1,312 voices in the DX7 bank collection (measured on 2026-11-29).
#[test]
fn keyboard_level_scaling_without_depth_survives_the_round_trip() {
    let directory = scratch("scaling without depth");
    let file = directory.join("written.phaisor");
    let mut patch = a_patch();
    for operator in &mut patch.operators {
        operator.level_scaling = LevelScaling {
            break_point: Key::new(39).expect("a key"),
            left_curve: Curve::PositiveLinear,
            right_curve: Curve::NegativeExponential,
            headroom: 17,
            ..LevelScaling::NONE
        };
    }
    save(&patch, &file, None, None).expect("saving works");
    assert_eq!(load(&file).expect("it loads"), patch);

    // Without the block, a file reads the headroom that follows from Level and Vel sens.
    let mut plain = a_patch();
    for operator in &mut plain.operators {
        operator.level_scaling = LevelScaling {
            headroom: crate::dx7::headroom_for(operator.level.get(), operator.velocity),
            ..LevelScaling::NONE
        };
    }
    assert!(
        plain
            .operators
            .iter()
            .any(|operator| operator.level_scaling.headroom > 0),
        "the fixture must have an operator below full, or reading a file without the block is not \
         tested"
    );
    let unscaled = directory.join("unscaled.phaisor");
    save(&plain, &unscaled, None, None).expect("saving works");
    let text = std::fs::read_to_string(&unscaled).expect("readable");
    assert!(!text.contains("keyboard level scaling"), "{text}");
    assert_eq!(load(&unscaled).expect("it loads"), plain);
}

/// A patch with operators absent survives the round trip with the same operators present.
///
/// A file holds only the operators present, so it must also number them, or a patch with
/// operators 1 and 4 would come back with operators 1 and 2.
#[test]
fn a_sound_with_operators_missing_comes_back_the_same() {
    let mut patch = a_patch();
    // Operators 1 and 4 only. Every connection in the fixture that involves an absent operator is
    // removed with it, or the patch is not one this instrument could produce.
    patch.present = [true, false, false, true, false, false];
    patch.algorithm = Algorithm::empty();
    for which in Operator::ALL {
        patch.algorithm = patch
            .algorithm
            .set_carrier(which, which.get() == 1 || which.get() == 4);
    }

    let text = crate::format::text_of(&patch, None, None);
    assert!(
        text.contains("number: 1") && text.contains("number: 4"),
        "the file must say which operators it describes:\n{text}"
    );
    assert!(
        !text.contains("number: 2"),
        "the file must not describe an operator that is not present:\n{text}"
    );

    let back = patch_from_text(&text, "gaps.patch.yaml").expect("it must read back");
    assert_eq!(
        back.present, patch.present,
        "which operators are present changed"
    );
    assert_eq!(
        back.operators[0], patch.operators[0],
        "operator 1's settings changed"
    );
    assert_eq!(
        back.operators[3], patch.operators[3],
        "operator 4's settings changed"
    );
    assert_eq!(back.algorithm, patch.algorithm, "the wiring changed");
}

/// Keyboard level scaling is not written for an operator without it, and the shorter file still
/// loads back exactly.
///
/// An operator without it has no scaling and the headroom that follows from its Level and Vel
/// sens, which is what the screen gives every operator. A file is meant to be repairable by hand,
/// which is why the format was chosen; six lines per operator that change nothing would work
/// against that.
#[test]
fn no_keyboard_level_scaling_is_not_written_at_all() {
    let directory = scratch("level scaling omitted");
    let file = directory.join("plain.phaisor");
    let mut patch = a_patch();
    for operator in &mut patch.operators {
        operator.level_scaling = LevelScaling {
            headroom: crate::dx7::headroom_for(operator.level.get(), operator.velocity),
            ..LevelScaling::NONE
        };
    }
    save(&patch, &file, None, None).expect("saving works");

    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        !text.contains("keyboard level scaling"),
        "a sound that does not change across the keyboard should not say so six times per operator"
    );
    assert_eq!(
        load(&file).expect("it loads"),
        patch,
        "the shorter form must still come back exactly"
    );
}

/// A setting that is inaudible on its own still survives a save: the LFO's pitch modulation
/// sensitivity with both depths at 0, and the pitch envelope's rates with every level at 50. A
/// patch with the LFO at rest and a flat pitch envelope writes neither block.
///
/// What is written is decided by whether a setting differs from rest, not by whether it is
/// audible; a setting kept while inaudible is heard as soon as the person raises the depth.
#[test]
fn a_setting_that_is_silent_on_its_own_still_survives_being_saved() {
    let directory = scratch("silent-settings");

    // The LFO: both depths at 0, so nothing is heard, but pitch modulation sensitivity at 7.
    let mut patch = a_patch();
    patch.lfo = Lfo {
        pitch_sensitivity: PitchSensitivity::new(7).expect("seven is the strongest"),
        ..Lfo::STILL
    };
    assert!(
        patch.lfo.moves_nothing(),
        "this fixture is meant to be inaudible — that is the whole point of it"
    );
    let file = directory.join("silent oscillator.phaisor");
    save(&patch, &file, None, None).expect("saving to a scratch directory works");
    assert_eq!(
        load(&file).expect("what was just written can be read").lfo,
        patch.lfo,
        "the LFO's pitch modulation sensitivity was lost on the way to the file"
    );

    // The pitch envelope: every level at 50, so the pitch does not move, but the rates are set.
    let mut patch = a_patch();
    patch.pitch_envelope = PitchEnvelope::new([12, 34, 56, 78], [50, 50, 50, 50])
        .expect("every setting is within range");
    assert!(
        patch.pitch_envelope.moves_nothing(),
        "this fixture is meant to be inaudible too"
    );
    let file = directory.join("silent pitch envelope.phaisor");
    save(&patch, &file, None, None).expect("saving to a scratch directory works");
    assert_eq!(
        load(&file)
            .expect("what was just written can be read")
            .pitch_envelope,
        patch.pitch_envelope,
        "the pitch envelope's rates were lost on the way to the file"
    );

    // A patch genuinely at rest writes neither block, which keeps an ordinary file short and
    // readable by hand, the property the format was chosen for.
    let mut patch = a_patch();
    patch.lfo = Lfo::STILL;
    patch.pitch_envelope = PitchEnvelope::FLAT;
    let file = directory.join("at rest.phaisor");
    save(&patch, &file, None, None).expect("saving to a scratch directory works");
    let written = std::fs::read_to_string(&file).expect("the file can be read as text");
    assert!(
        !written.contains("lfo:") && !written.contains("pitch envelope:"),
        "a sound at rest must still carry neither block"
    );
    assert_eq!(
        load(&file).expect("what was just written can be read"),
        patch,
        "a sound at rest must still load back exactly"
    );
}

/// A patch without detune writes no `detune:` line.
///
/// Adding a setting must not change the file of every patch that does not use it.
#[test]
fn a_sound_with_nothing_detuned_writes_no_detune_line() {
    let directory = scratch("nothing detuned");
    let file = directory.join("plain.phaisor");
    save(&a_patch(), &file, None, None).expect("saving to a scratch directory works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        !text.contains("detune:"),
        "a sound with nothing detuned must not name the setting at all"
    );
}

/// Oscillator key sync survives a save and a reload, on and off, and is written only where it is
/// off.
///
/// Story `ST.TONE.09`, criterion 4.
#[test]
fn osc_key_sync_is_saved_and_reloaded() {
    let directory = scratch("osc key sync");

    for sync in [true, false] {
        let mut patch = a_patch();
        patch.osc_key_sync = sync;
        let file = directory.join(format!("sync {sync}.phaisor"));
        save(&patch, &file, None, None).expect("saving to a scratch directory works");
        let back = load(&file).expect("what was just written can be read");
        assert_eq!(
            back.osc_key_sync, sync,
            "a sound saved with oscillator key sync {sync} must come back that way"
        );
        assert_eq!(
            back, patch,
            "nothing else may have changed in the round trip"
        );
    }

    // Written only where it is off, which keeps every file already saved unchanged. Without this
    // check the test would pass whether or not the default case wrote a new line.
    let mut resting = a_patch();
    resting.osc_key_sync = true;
    let file = directory.join("resting.phaisor");
    save(&resting, &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(
        !text.contains("oscillator key sync"),
        "a sound with oscillator key sync on must not write the line at all, and wrote:\n{text}"
    );
}

/// A name a file name cannot hold survives a save and a reload, a bank lists a patch by the name
/// it carries rather than its file name, and a file that carries no name takes its name from its
/// file.
#[test]
fn a_name_a_file_name_cannot_hold_survives_a_save_and_a_reload() {
    let directory = scratch("a name a file name cannot hold");

    for (which, name) in AWKWARD_NAMES.iter().enumerate() {
        let file = directory.join(format!("sound-{which}.phaisor"));
        save(&a_patch(), &file, Some(name), None).expect("saving to a scratch directory works");
        let called = load_whole(&file)
            .expect("what was just written can be read")
            .name;
        assert_eq!(
            called.as_deref(),
            Some(*name),
            "a sound named {name:?} came back called {called:?}"
        );
    }

    // A bank reports the name inside the patch, not the file name. The file here has a different
    // name, so a version that read the file name would fail.
    let file = directory.join("sound-1.phaisor");
    let opened = bank(&directory).expect("the directory can be listed");
    assert!(
        opened.refused.is_empty(),
        "nothing in this directory should refuse"
    );
    assert!(
        opened.patches.iter().any(|named| named.name == "BASS/LEAD"),
        "the bank should call the sound in {} what it calls itself, and listed {:?}",
        file.display(),
        opened
            .patches
            .iter()
            .map(|named| &named.name)
            .collect::<Vec<_>>()
    );

    // A file that carries no name, as one written by hand may not, takes its name from its file.
    let recent = directory.join("named.phaisor");
    save(&a_patch(), &recent, Some("INSIDE"), None).expect("saving works");
    let text = std::fs::read_to_string(&recent).expect("readable");
    assert!(
        text.contains("name: \"INSIDE\""),
        "a named sound must write the line, or this fixture proves nothing"
    );
    let unnamed_file = directory.join("OLD NAME.phaisor");
    std::fs::write(&unnamed_file, without_lines(&text, "name:"))
        .expect("writing a scratch file works");
    let called = load_whole(&unnamed_file)
        .expect("a file without a name loads")
        .name;
    assert_eq!(called, None, "the file carries no name of its own");
    let opened = bank(&directory).expect("the directory can be listed");
    assert!(
        opened.patches.iter().any(|named| named.name == "OLD NAME"),
        "such a file takes its name from its file, and the bank listed {:?}",
        opened
            .patches
            .iter()
            .map(|named| &named.name)
            .collect::<Vec<_>>()
    );
}

/// The two waveform switches are written only where they are on and come back as saved, and a
/// switch that is neither true nor false is refused, naming it.
#[test]
fn the_waveform_switches_are_saved_and_reloaded() {
    let directory = scratch("waveform switches");
    let file = directory.join("switched.phaisor");
    let patch = a_patch();
    save(&patch, &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    let on = |name: &str| text.matches(&format!("    {name}: true")).count();
    let wanted = |which: fn(&Orientation) -> bool| {
        patch
            .operators
            .iter()
            .zip(patch.present.iter())
            .filter(|(own, here)| **here && which(&own.orientation))
            .count()
    };
    assert!(wanted(|o| o.inverted) > 0 && wanted(|o| o.reversed) > 0);
    assert_eq!(on("invert"), wanted(|o| o.inverted));
    assert_eq!(on("reverse"), wanted(|o| o.reversed));
    assert!(!text.contains("invert: false") && !text.contains("reverse: false"));
    let loaded = load(&file).expect("loads");
    for (which, (was, now)) in patch
        .operators
        .iter()
        .zip(loaded.operators.iter())
        .enumerate()
    {
        if patch.present[which] {
            assert_eq!(was.orientation, now.orientation, "operator {}", which + 1);
        }
    }

    // A switch that is neither on nor off is refused rather than guessed at, naming the operator
    // and the switch by its key in the file. Operator 1 is the first with Invert on.
    std::fs::write(&file, text.replacen("invert: true", "invert: perhaps", 1)).expect("written");
    let refused = load(&file);
    assert!(
        refused
            .as_ref()
            .is_err_and(|fault| fault.to_string().contains("operator 1's invert")),
        "a switch that is not true or false must be refused, naming it: {refused:?}"
    );
}

/// Both All Ops switches survive a save and a reload: each operator's own pitch envelope, and the
/// link between the operators' envelopes.
#[test]
fn both_all_ops_switches_survive_a_save_and_a_reload() {
    let directory = scratch("all ops");
    let file = directory.join("own envelopes.phaisor");
    let mut patch = a_patch();
    patch.own_pitch_envelopes = Some(std::array::from_fn(|which| {
        let step = super::small(which) * 9;
        PitchEnvelope::new(
            [99 - step, 50, 20 + step, 70],
            [80, 50 + step, 40, 50 - step],
        )
        .expect("settings within 0 to 99")
    }));
    patch.envelopes_linked = true;
    save(&patch, &file, None, None).expect("saving works");
    let read = load(&file).expect("what was just written can be read");
    assert_eq!(read.own_pitch_envelopes, patch.own_pitch_envelopes);
    assert!(read.envelopes_linked, "the envelope link did not survive");
    assert_eq!(
        read, patch,
        "a sound with both switches set must load back exactly"
    );
}

/// The Keyboard scaling group's All Ops switch is saved with the patch, as a line written only
/// where it is on; a patch with it off writes no such line and loads with it off.
#[test]
fn the_keyboard_scaling_link_is_saved_and_loaded() {
    let directory = scratch("keyboard link");
    let unlinked = directory.join("unlinked.phaisor");
    let file = directory.join("linked.phaisor");
    let mut patch = a_patch();
    save(&patch, &unlinked, None, None).expect("saving works");
    let text = std::fs::read_to_string(&unlinked).expect("readable");
    assert!(
        !text.contains("keyboard scaling linked"),
        "a sound with the switch off wrote its line"
    );
    assert!(!load(&unlinked).expect("readable").keyboard_scaling_linked);
    patch.keyboard_scaling_linked = true;
    save(&patch, &file, None, None).expect("saving works");
    let read = load(&file).expect("what was just written can be read");
    assert!(
        read.keyboard_scaling_linked,
        "the keyboard scaling link did not survive"
    );
    assert_eq!(read, patch, "a linked sound must load back exactly");
}

/// A patch is written at the lowest contents version that holds everything it uses
/// (`CAP.PATCH.SAVE`), so that a saved patch, HOME's presets among them, is written the same when
/// the format gains a setting it does not use. Every setting the format holds today is version 1's,
/// so this patch, which sets every one of them away from its default, is written as version 1
/// whatever the newest version the reader reads. A version that adds a setting raises the version
/// written only for a patch that uses it, and this test then gains such a patch.
#[test]
fn a_patch_is_written_at_the_lowest_contents_version_it_needs() {
    let text = crate::format::text_of(&a_patch(), Some("Every setting"), None);
    let written: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("contents:"))
        .collect();
    assert_eq!(
        written,
        ["contents: 1"],
        "a patch using only version 1's settings must be written as version 1"
    );
}
