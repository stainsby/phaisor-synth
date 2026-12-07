//! Tests for an operator's panels: the waveform and its switches, Level, Modulation, Feedback, LFO
//! depth and the envelope, shared across a selection. `CAP.UI.OPERATOR.CONTROLS` and
//! `CAP.UI.OPERATOR.ENVELOPE`.

use crate::convert::count_to_f64;
use phaisor_engine::graph::OPERATORS;
use phaisor_engine::lfo::AmpModSensitivity;
use phaisor_engine::op::{FrequencyRatio, Tuning};
use phaisor_engine::render::Level;
use phaisor_engine::wave::{Orientation, Phase, fold, prepare_oriented};

use super::Switch;
use crate::envelope;
use crate::run::Setting;
use crate::run::opening::{handles_for, raw_controls};
use crate::run::test_support::{op, peak_at, playing_into_the_discard_output, with_every_operator};

/// The feedback dial sets what the audio thread plays, and the screen shows what is set.
///
/// Drives `set_feedback_amount`, the method the `set_feedback` command calls, never an extracted
/// helper the program does not call. The dial's range is 0 to 1.3, so that every imported DX7
/// feedback amount is within reach once raised for the hardest velocity, and a value outside it is
/// held at the edge like every other control.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "an amount below the range, or not a number, is held at exactly nothing"
)]
fn the_feedback_dial_reaches_the_sound_and_the_screen() {
    let mut state = Setting::default();

    state.set_feedback_amount(op(1), 0.3);
    assert!(
        (state.voice_in_hand().operators[0].feedback.get() - 0.3).abs() < 1e-15,
        "the audio thread should hold the feedback the dial set"
    );
    let view = state.view(None);
    assert!(
        (view.panels.operators[0].feedback - 0.3).abs() < 1e-15,
        "the screen should show the feedback the instrument holds, and showed {}",
        view.panels.operators[0].feedback
    );

    // Held inside the range, not refused: above the top gives the top, below zero gives zero, and
    // NaN gives zero.
    state.set_feedback_amount(op(1), 7.0);
    assert!((state.voice_in_hand().operators[0].feedback.get() - 1.3).abs() < 1e-15);
    state.set_feedback_amount(op(1), -1.0);
    assert_eq!(state.voice_in_hand().operators[0].feedback.get(), 0.0);
    state.set_feedback_amount(op(1), f64::NAN);
    assert_eq!(state.voice_in_hand().operators[0].feedback.get(), 0.0);
}

/// A movement on one panel reaches every selected operator, and does not disturb the other panel.
///
/// `ST.VOICE.03` criteria 2, 3 and 4; criterion 4 needs both halves: the envelope becoming shared
/// must not undo a waveform already shared. Driven through the methods the interface's own commands
/// call.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "criterion 4 needs both halves in one sequence: the envelope becoming shared must not undo a waveform already shared"
)]
fn moving_one_control_shares_that_whole_panel_across_the_picking() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    for place in 0..OPERATORS {
        state.patch_mut().operators[place].controls = raw_controls([
            0.1 * count_to_f64(place),
            0.9 - 0.1 * count_to_f64(place),
            0.3,
            0.5,
        ]);
        state.in_hand_mut().panels[place] = handles_for(&state.patch().operators[place]);
        state.patch_mut().operators[place].envelope = envelope::set(
            &state.patch().operators[place].envelope,
            envelope::Part::ALL[0],
            0.2 + 0.1 * count_to_f64(place),
        );
        // Two settings `ST.VOICE.03` keeps each operator's own, the output level and the
        // frequency, each different, so a stray copy shows.
        state.patch_mut().operators[place].level =
            Level::new(0.3 + 0.1 * count_to_f64(place)).expect("a level from 0.3 to 0.8");
        state.patch_mut().operators[place].tuning = Tuning::from_ratio(
            FrequencyRatio::new(1.0 + count_to_f64(place)).expect("ratios from 1 up are positive"),
        );
    }
    // Operators 1, 3 and 5 selected; 1 is the one being edited.
    state.also[2] = true;
    state.also[4] = true;
    let picked = [0usize, 2, 4];
    let untouched = [1usize, 3, 5];

    let envelopes_before: Vec<_> = (0..OPERATORS)
        .map(|place| state.patch().operators[place].envelope)
        .collect();
    let levels_before: Vec<f64> = (0..OPERATORS)
        .map(|place| state.patch().operators[place].level.get())
        .collect();
    let pitches_before: Vec<_> = (0..OPERATORS)
        .map(|place| state.patch().operators[place].tuning)
        .collect();

    // Move a waveform control: every selected operator takes the whole waveform of the one being
    // edited.
    state.in_hand_mut().panels[0].set(0, 0.72);
    state.patch_mut().operators[0].controls = state.in_hand().panels[0].as_controls();
    state.share_waveform();

    let shared_wave = state.patch().operators[0].controls;
    for place in picked {
        assert_eq!(
            state.patch().operators[place].controls,
            shared_wave,
            "operator {} did not take the shared waveform",
            place + 1
        );
        // What the audio thread is given, not only what the settings say, since the two can
        // disagree; and the handles, which the rings draw from.
        assert_eq!(
            state.voice_in_hand().operators[place].controls,
            shared_wave,
            "operator {}'s shared waveform did not reach the sound",
            place + 1
        );
    }
    for place in untouched {
        assert_ne!(
            state.patch().operators[place].controls,
            shared_wave,
            "operator {} was not picked and took the waveform anyway",
            place + 1
        );
    }
    for (place, was) in envelopes_before.iter().enumerate() {
        assert_eq!(
            state.patch().operators[place].envelope,
            *was,
            "sharing a waveform disturbed operator {}'s envelope",
            place + 1
        );
    }

    // Then move an envelope control: the envelope becomes shared and the shared waveform stays.
    state.move_envelope(op(1), 2, 0.61);

    let shared_envelope = state.patch().operators[0].envelope;
    for place in picked {
        assert_eq!(
            state.patch().operators[place].envelope,
            shared_envelope,
            "operator {} did not take the shared envelope",
            place + 1
        );
        assert_eq!(
            state.patch().operators[place].controls,
            shared_wave,
            "sharing the envelope undid operator {}'s shared waveform — the case ST.VOICE.03 \
             criterion 4 exists for",
            place + 1
        );
    }
    for place in untouched {
        assert_eq!(
            state.patch().operators[place].envelope,
            envelopes_before[place],
            "operator {} was not picked and took the envelope anyway",
            place + 1
        );
    }

    // The output level and the frequency are unchanged throughout.
    for place in 0..OPERATORS {
        assert!(
            (state.patch().operators[place].level.get() - levels_before[place]).abs()
                < f64::EPSILON,
            "operator {}'s level was shared and should not have been",
            place + 1
        );
        assert_eq!(
            state.patch().operators[place].tuning,
            pitches_before[place],
            "operator {}'s pitch was shared and should not have been",
            place + 1
        );
    }
}

/// The rate scaling dial is shared across the selection with the rest of the envelope, because it
/// is part of the envelope; an operator not selected keeps its own.
#[test]
fn the_rate_scaling_dial_shares_with_the_rest_of_the_envelope() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    state.also[1] = true;
    state.set_rate_scaling(op(1), 6.0);
    assert_eq!(state.patch().operators[1].envelope.scaling.get(), 6);
    assert_eq!(
        state.patch().operators[2].envelope.scaling.get(),
        0,
        "operator 3 was not picked"
    );
}

/// An operator's LFO depth (amplitude modulation sensitivity) acts on every selected operator. The
/// operators not selected keep what they had.
#[test]
fn lfo_depth_acts_on_every_picked_operator() {
    const BEFORE: [u8; OPERATORS] = [0, 1, 2, 1, 0, 2];
    let mut state = Setting::default();
    with_every_operator(&mut state);
    for (place, setting) in BEFORE.iter().enumerate() {
        state.patch_mut().operators[place].amp_mod_sensitivity =
            AmpModSensitivity::new(*setting).expect("a real setting");
    }
    state.also[1] = true;
    state.also[3] = true;
    state.set_operator_amp_mod_sensitivity(op(1), 3.0);
    for place in [0usize, 1, 3] {
        assert_eq!(
            state.patch().operators[place].amp_mod_sensitivity.get(),
            3,
            "operator {} was picked and did not take the new LFO depth",
            place + 1
        );
    }
    for place in [2usize, 4, 5] {
        assert_eq!(
            state.patch().operators[place].amp_mod_sensitivity.get(),
            BEFORE[place],
            "operator {} was not picked and its LFO depth changed",
            place + 1
        );
    }
}

/// Plays keys from the computer keyboard into the discard output and returns the envelope graph
/// the screen draws after each, the first entry being the graph before any key.
///
/// It waits until the audio path has taken each key, counted in blocks, rather than for the graph
/// to change, so a graph that should not change is read as late as one that should.
fn graphs_after_playing(mut state: Setting, keys: &[u8]) -> Vec<String> {
    state.playing = Some(playing_into_the_discard_output(&state));
    state.computer_keys = true;
    let blocks = |state: &Setting| {
        state
            .playing
            .as_ref()
            .map_or(0, |playing| playing.progress().blocks())
    };
    let mut graphs = vec![state.view(None).panels.envelope];
    for key in keys {
        let before = blocks(&state);
        assert!(state.computer_key(*key, 100, true), "key {key} was sent");
        assert!(state.computer_key(*key, 0, false), "key {key} let go");
        let waited = std::time::Instant::now();
        while blocks(&state) < before + 4 && waited.elapsed() < std::time::Duration::from_secs(3) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(
            blocks(&state) >= before + 4,
            "the discard output stopped asking for blocks"
        );
        graphs.push(state.view(None).panels.envelope);
    }
    if let Some(instrument) = state.playing.take() {
        instrument.stop();
    }
    graphs
}

/// The operator being edited with every rate at the middle, so that a key's faster envelope would
/// show, and keyboard rate scaling at the setting given.
fn with_rate_scaling(mut state: Setting, scaling: f64) -> Setting {
    let which = state.selected;
    for part in 0..4 {
        state.move_envelope(which, part, 0.5);
    }
    state.set_rate_scaling(which, scaling);
    state
}

/// The envelope graph as the screen draws it, for an envelope given here.
fn drawn(envelope: &phaisor_engine::op::Envelope) -> String {
    envelope::draw(envelope, super::GRAPH_WIDTH, super::GRAPH_HEIGHT)
}

/// A key by number.
fn key(number: u8) -> phaisor_engine::op::Key {
    phaisor_engine::op::Key::new(number).expect("a real key")
}

/// Playing never moves the envelope graph. With keyboard rate scaling at its maximum, so that every
/// key above the bottom of the keyboard runs the envelope faster, a low key and a high key leave
/// the graph exactly as set, as it was before any key; so do keys on both sides of a split.
///
/// Drives what the running program drives: keys from the computer keyboard into a playing
/// instrument, and the graph read from the view the page is sent.
#[test]
fn playing_keys_never_moves_the_envelope_graph() {
    let scaled = with_rate_scaling(Setting::default(), 7.0);
    let envelope = scaled.patch().operators[scaled.selected.index()].envelope;
    assert!(
        envelope.played_at(key(96)) != envelope,
        "the test needs a high key to run this envelope faster, or it shows nothing"
    );
    let graphs = graphs_after_playing(scaled, &[36, 96]);
    for (after, graph) in ["no key", "a low key", "a high key"].iter().zip(&graphs) {
        assert!(
            *graph == drawn(&envelope),
            "after {after} the graph must be the envelope as set, unscaled"
        );
    }

    let mut split = Setting {
        split_point: Some(key(60)),
        ..Setting::default()
    };
    split.edit_side(super::super::Side::Lower);
    let split = with_rate_scaling(split, 7.0);
    let envelope = split.patch().operators[split.selected.index()].envelope;
    let graphs = graphs_after_playing(split, &[36, 96]);
    for graph in &graphs {
        assert!(
            *graph == drawn(&envelope),
            "a key on either side of a split must leave the graph as set"
        );
    }
}

/// The samples of one operator's waveform as the audio path is given it.
fn heard_waveform(state: &Setting, place: usize) -> Vec<f64> {
    let voice = state.voice_in_hand().operators[place];
    let shape = prepare_oriented(voice.controls, voice.orientation);
    (0..256)
        .map(|step| shape.evaluate(Phase::new(f64::from(step) / 256.0).expect("in the cycle")))
        .collect()
}

/// `CAP.UI.OPERATOR.CONTROLS`: the Invert switch inverts the operator's waveform and Reverse plays
/// it backwards, nothing else changes, the screen shows each switch as it is, and turning both off
/// again restores exactly the waveform there was.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "no dial may move at all, and negation is exact, so the inverted waveform is the plain one negated exactly"
)]
fn the_switches_turn_the_waveform_over_and_play_it_backwards_and_nothing_else() {
    let mut state = Setting::default();
    let before = state.patch().operators[0];
    let panel = state.in_hand().panels[0].values();
    let plain = heard_waveform(&state, 0);

    state.throw_switch(op(1), Switch::Invert, true);
    let shown = &state.view(None).panels.operators[0];
    assert!(
        shown.inverted && !shown.reversed,
        "the screen shows Invert on and Reverse off"
    );
    assert_eq!(state.in_hand().panels[0].values(), panel, "no dial moved");
    assert_eq!(state.patch().operators[0].controls, before.controls);
    for (now, was) in heard_waveform(&state, 0).iter().zip(plain.iter()) {
        assert!(*now == -*was, "the sound heard is the waveform upside down");
    }

    state.throw_switch(op(1), Switch::Reverse, true);
    let shown = &state.view(None).panels.operators[0];
    assert!(shown.inverted && shown.reversed, "both on");
    let both = heard_waveform(&state, 0);
    for step in 1..256 {
        let backwards = -plain[256 - step];
        assert!(
            (both[step] - backwards).abs() < 1e-11,
            "both on is the waveform upside down and backwards"
        );
    }

    // A dial moved with a switch on leaves the switch on.
    state.move_control(op(1), 1, 0.3);
    assert!(state.patch().operators[0].orientation.inverted);
    assert!(state.patch().operators[0].orientation.reversed);
    state.move_control(op(1), 1, panel[1]);

    state.throw_switch(op(1), Switch::Invert, false);
    state.throw_switch(op(1), Switch::Reverse, false);
    assert_eq!(state.patch().operators[0].orientation, Orientation::AS_IS);
    assert_eq!(
        heard_waveform(&state, 0),
        plain,
        "both off gives back exactly the sound there was"
    );
}

/// `CAP.UI.OPERATOR.CONTROLS`: a patch whose waveform lies beyond the narrowed dials' travel comes
/// onto them with the switches that reach it, and its waveform is unchanged until a dial or a
/// switch is moved. Throwing Invert then inverts the waveform that was heard.
#[test]
fn a_patch_from_beyond_the_narrowed_dials_comes_onto_them_with_its_switches() {
    let mut state = Setting::default();
    // The Knot in the second half of the cycle and a Departure past the quarter turn.
    let raw = raw_controls([0.8, 0.3, 0.7, 0.2]);
    state.patch_mut().operators[0].controls = raw;
    state.patch_mut().operators[0].orientation = Orientation::AS_IS;
    state.in_hand_mut().panels[0] = handles_for(&state.patch().operators[0]);
    let (_, needed) = fold(raw);
    assert!(needed.reversed, "a Knot in the second half needs Reverse");

    let shown = &state.view(None).panels.operators[0];
    assert_eq!(
        (shown.inverted, shown.reversed),
        (needed.inverted, needed.reversed)
    );
    for (which, value) in state.in_hand().panels[0].values().iter().enumerate() {
        assert!(
            (0.0..=crate::controls::TOPS[which]).contains(value),
            "dial {which} at {value} is off the narrowed dials"
        );
    }
    let as_loaded = heard_waveform(&state, 0);
    assert_eq!(
        state.patch().operators[0].controls,
        raw,
        "showing the patch did not touch it"
    );

    state.throw_switch(op(1), Switch::Invert, !needed.inverted);
    let turned = heard_waveform(&state, 0);
    for (now, was) in turned.iter().zip(as_loaded.iter()) {
        assert!(
            (now + was).abs() < 1e-11,
            "throwing Invert turned over the sound that was heard: {now} against {was}"
        );
    }
}

/// The Level dial is a fader in decibels. The operator's amplitude is the travel cubed times an
/// operator's maximum, held on a step the dial reads: a quarter, a half and three quarters of the
/// travel read −36.2, −18.1 and −7.5 dB, the top 0.0 dB and the bottom `off`. A level typed in
/// decibels sets exactly the amplitude its reading names, a level above the top is held at the top,
/// which is an operator's maximum, and one below the floor is off. The ring goes back to where the
/// travel put it.
///
/// The steps are tenths of a decibel relative to the DX7's full output level, which the top sits
/// 5.268 dB above, so a reading names its step 0.03 dB low; hence −36.2 dB at a quarter.
#[test]
fn the_level_dial_is_a_fader_in_decibels() {
    let mut state = Setting::default();
    for (travel, reads) in [
        (0.0, "off"),
        (0.25, "-36.2 dB"),
        (0.5, "-18.1 dB"),
        (0.75, "-7.5 dB"),
        (1.0, "0.0 dB"),
    ] {
        state.set_level(op(1), travel);
        let shown = &state.view(None).panels.operators[0];
        assert_eq!(shown.level_reads, reads, "at {travel} of the travel");
        assert!(
            (shown.level - travel).abs() < 0.002,
            "the ring sits where the travel put it: {} against {travel}",
            shown.level
        );
        let strength = state.patch().operators[0].level;
        if travel > 0.0 {
            let decibels: f64 = reads.trim_end_matches(" dB").parse().expect("a number");
            let mut typed = Setting::default();
            typed.set_level_decibels(op(1), decibels);
            assert_eq!(
                typed.patch().operators[0].level,
                strength,
                "{reads} typed back is exactly the strength it was read from"
            );
            assert!(
                (20.0 * (strength.get() / (Level::LOUDEST.get() * travel.powi(3))).log10()).abs()
                    <= 0.05,
                "the strength is the travel cubed times the loudest, to a tenth of a decibel"
            );
        } else {
            assert_eq!(
                strength,
                Level::SILENT,
                "the bottom of the travel is silent"
            );
        }
    }
    // The fine ring's smallest turn moves the level: a wheel notch on it is a thousandth of the
    // travel, under a tenth of a decibel near the top, and it must still move by a tenth rather
    // than snap back to where it was.
    for (from, up, down) in [(0.95, "-1.3 dB", "-1.5 dB"), (0.5, "-18.0 dB", "-18.2 dB")] {
        state.set_level(op(1), from);
        let at = state.view(None).panels.operators[0].level;
        state.set_level(op(1), at + 0.001);
        assert_eq!(
            state.view(None).panels.operators[0].level_reads,
            up,
            "a notch up from {from}"
        );
        state.set_level(op(1), from);
        let at = state.view(None).panels.operators[0].level;
        state.set_level(op(1), at - 0.001);
        assert_eq!(
            state.view(None).panels.operators[0].level_reads,
            down,
            "a notch down from {from}"
        );
    }
    state.set_level(op(1), 0.0);
    state.set_level(op(1), 0.001);
    assert_eq!(
        state.view(None).panels.operators[0].level_reads,
        "-95.3 dB",
        "a notch up from off reaches the quietest reading, 90 dB below the DX7's full output level"
    );
    state.set_level_decibels(op(1), 6.0);
    assert_eq!(
        state.patch().operators[0].level,
        Level::LOUDEST,
        "above the top is held at the top, the loudest an operator can be"
    );
    state.set_level_decibels(op(1), -120.0);
    assert_eq!(
        state.patch().operators[0].level,
        Level::SILENT,
        "below the floor is off"
    );
}

/// What the Level dial reads is what is heard: the opening patch, one operator, rendered by the
/// engine at a quarter, a half and three quarters of the Level dial's travel, peaks that many
/// decibels below the same patch at the top of the travel, within a tenth of a decibel.
#[test]
fn the_level_dial_reads_what_is_heard() {
    let peak = |state: &Setting| peak_at(state.patch(), phaisor_engine::op::Key::MIDDLE_C);
    let mut state = Setting::default();
    state.set_level(op(1), 1.0);
    let full = peak(&state);
    assert!(
        full > 0.0,
        "the opening patch is heard at the top of the travel"
    );
    for travel in [0.25, 0.5, 0.75] {
        state.set_level(op(1), travel);
        let reads = state.view(None).panels.operators[0].level_reads.clone();
        let decibels: f64 = reads.trim_end_matches(" dB").parse().expect("a number");
        let heard = 20.0 * (peak(&state) / full).log10();
        println!(
            "Level at {travel} of its travel reads {reads}; the engine's peak is {heard:.2} dB"
        );
        assert!(
            (heard - decibels).abs() <= 0.1,
            "at {travel} of the travel the dial reads {reads} and the engine gives {heard:.2} dB"
        );
    }
}

/// The envelope's four level dials are faders in decibels, like Level.
/// The travel cubed is the amplitude asked for, and the amplitude set is the nearest of the DX7's
/// own envelope levels, so a quarter, a half and three quarters of the travel read as Level does
/// there, the top 0.0 dB and the bottom `off`. Every reading typed back sets exactly the amplitude
/// it was read from; a wheel notch moves one DX7 level, and stops at either end.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "every strength set is one of the DX7's envelope levels exactly, and a reading typed back gives exactly the strength it was read from"
)]
fn the_envelope_level_dials_are_faders_in_decibels() {
    use phaisor_patch::dx7::{envelope_setting, envelope_strength};
    let level_of =
        |state: &Setting, part: usize| state.patch().operators[0].envelope.levels[part - 4];
    let reads_of = |state: &mut Setting, part: usize| {
        state.view(None).panels.operators[0].envelope_level_reads[part - 4].clone()
    };
    let mut state = Setting::default();
    for part in 4..8 {
        for (travel, reads) in [
            (0.0, "off"),
            (0.25, "-36.1 dB"),
            (0.5, "-18.1 dB"),
            (0.75, "-7.5 dB"),
            (1.0, "0.0 dB"),
        ] {
            state.move_envelope(op(1), part, travel);
            assert_eq!(
                reads_of(&mut state, part),
                reads,
                "level {} at {travel} of the travel",
                part - 3
            );
            let strength = level_of(&state, part).get();
            assert_eq!(
                strength,
                envelope_strength(envelope_setting(strength)),
                "the strength set is one of the DX7's own envelope levels"
            );
            let place = state.view(None).panels.operators[0].envelope[part];
            if travel > 0.0 {
                assert!(
                    (place / travel).log2().abs() <= 1.0 / 24.0 + 1e-9,
                    "the ring sits within half a level of where the travel put it: {place} against \
                     {travel}"
                );
            }
            let decibels = if reads == "off" {
                -1000.0
            } else {
                reads.trim_end_matches(" dB").parse().expect("a number")
            };
            let mut typed = Setting::default();
            typed.set_envelope_level_decibels(op(1), part, decibels);
            assert_eq!(
                level_of(&typed, part).get(),
                strength,
                "{reads} typed back is exactly the strength it was read from"
            );
        }
    }
    // A wheel notch moves one DX7 level. The DX7's levels are about 1.5 dB apart, a twentieth of
    // the travel near the top, so a notch that moved the travel and took the nearest level would
    // snap back to where it was, and the wheel would do nothing.
    let part = 6;
    state.move_envelope(op(1), part, 1.0);
    for (steps, reads) in [
        (-1, "-1.5 dB"),
        (1, "0.0 dB"),
        (1, "0.0 dB"),
        (-2, "-3.0 dB"),
    ] {
        state.step_envelope_level(op(1), part, steps);
        assert_eq!(reads_of(&mut state, part), reads, "{steps} notches");
    }
    state.move_envelope(op(1), part, 0.0);
    for (steps, reads) in [(1, "-88.8 dB"), (-1, "off"), (-1, "off")] {
        state.step_envelope_level(op(1), part, steps);
        assert_eq!(
            reads_of(&mut state, part),
            reads,
            "{steps} notches from the bottom"
        );
    }
    // A typed level goes to the nearest DX7 level: above full is full, far below is off.
    for (decibels, reads) in [(6.0, "0.0 dB"), (-5.0, "-4.5 dB"), (-120.0, "off")] {
        state.set_envelope_level_decibels(op(1), part, decibels);
        assert_eq!(reads_of(&mut state, part), reads, "{decibels} dB typed");
    }
    assert_eq!(level_of(&state, part).get(), envelope_strength(0));
}

/// The Envelope group's All Ops switch. Turned on, every operator takes the selected operator's
/// envelope at once, and an edit to one is then made to all, including an operator added later.
/// Turned off, each is edited alone again.
#[test]
fn the_envelopes_all_ops_switch_links_every_operator() {
    let mut state = Setting::default();
    state.add_operator();
    state.add_operator();
    state.move_envelope(op(1), 0, 0.2);
    let first = state.patch().operators[0].envelope;
    assert_ne!(
        first,
        state.patch().operators[1].envelope,
        "the operators start unlinked"
    );
    assert!(
        !state.view(None).panels.envelopes_linked,
        "the link opens off"
    );

    // The selected operator is operator 1, whose envelope the others take.
    state.selected = op(1);
    state.set_envelopes_linked(true);
    assert!(state.view(None).panels.envelopes_linked);
    for place in 0..3 {
        assert_eq!(
            state.patch().operators[place].envelope,
            first,
            "operator {} not linked",
            place + 1
        );
    }
    state.selected = op(2);
    state.move_envelope(op(2), 5, 0.3);
    state.set_rate_scaling(op(2), 4.0);
    let moved = state.patch().operators[1].envelope;
    for place in 0..3 {
        assert_eq!(
            state.patch().operators[place].envelope,
            moved,
            "an edit missed operator {}",
            place + 1
        );
    }
    state.add_operator();
    assert_eq!(
        state.patch().operators[3].envelope,
        moved,
        "an added operator broke the link"
    );

    state.set_envelopes_linked(false);
    state.selected = op(1);
    state.move_envelope(op(1), 0, 0.9);
    assert_ne!(
        state.patch().operators[0].envelope,
        state.patch().operators[1].envelope,
        "unlinked, an edit still reached another operator"
    );
}

/// The operator actions that cannot act are greyed out rather than refused with a message: the
/// view says there is one operator (Remove greyed out), no room for another (Add greyed out), and
/// that a selection of more than one cannot be cloned (Clone greyed out).
#[test]
fn the_view_says_which_operator_controls_are_greyed() {
    let mut state = Setting::default();
    let view = state.view(None);
    assert_eq!(
        view.algorithm.how_many, 1,
        "with one operator, Remove is greyed"
    );
    assert!(
        view.algorithm.room_for_another,
        "with one operator there is room for another"
    );
    while state.view(None).algorithm.room_for_another {
        state.add_operator();
    }
    let view = state.view(None);
    assert_eq!(view.algorithm.how_many, OPERATORS);
    assert!(
        !view.algorithm.room_for_another,
        "with six operators, Add is greyed"
    );
    state.selected = op(1);
    state.also[1] = true;
    assert!(
        !state.view(None).algorithm.can_clone,
        "a picking of two cannot be copied, so Copy is greyed"
    );
}

/// Every operator the instrument creates opens with Level at the top of its dial. Read off the
/// screen: the opening patch's operator, an operator added with the plus, and one reset with Reset,
/// each with Level's ring at the end of its travel and reading 0.0 dB.
#[test]
fn a_new_operator_opens_at_full_level() {
    let mut state = Setting::default();
    let at_the_top = |state: &mut Setting, which: usize, how: &str| {
        let shown = &state.view(None).panels.operators[which];
        assert!(
            (shown.level - 1.0).abs() < 1e-9 && shown.level_reads == "0.0 dB",
            "{how}, operator {} opens with Level at {} of its travel, reading {}",
            which + 1,
            shown.level,
            shown.level_reads
        );
    };
    at_the_top(&mut state, 0, "on the opening patch");
    state.add_operator();
    at_the_top(&mut state, 1, "added with the plus");
    state.set_level(op(2), 0.4);
    state.reset_picking();
    at_the_top(&mut state, 1, "put back with Reset");
}

/// An envelope setting the page names past the eighth changes nothing at all, by whichever of the
/// three movements names it.
#[test]
fn an_envelope_setting_that_does_not_exist_changes_nothing() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    let before = *state.patch();
    for part in [8, 9, usize::MAX] {
        state.move_envelope(op(1), part, 0.5);
        state.set_envelope_level_decibels(op(1), part, -6.0);
        state.step_envelope_level(op(1), part, 1);
    }
    assert_eq!(
        *state.patch(),
        before,
        "an envelope setting that does not exist must change nothing"
    );
}
