//! Tests for `CAP.UI.RUN`, and for the guarantees that hold only once the operators are wired
//! together.
//!
//! They test across the seam between the screen and the audio thread, where the interface could
//! play a patch it never shows while every test of a single module passes.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use crate::convert::count_to_f64;
use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::{OPERATORS, Operator};
use phaisor_engine::op::Key;
use phaisor_engine::render::spread::Spread;
use phaisor_engine::render::{Level, Quality};
use phaisor_engine::reverb::ReverbSettings;
use phaisor_engine::wave::{Phase, Unit, prepare_oriented};
use phaisor_io::notes::{Glide, GlideMode, GlideTime, Polyphony};
use phaisor_io::perform::Performance;
use phaisor_io::sound::{Cutoff, InstrumentSettings, Sound, Volume};
use phaisor_patch::testing::every_setting_moved;
use phaisor_patch::{OperatorSetting, Patch};

use super::opening::raw_controls;
use super::test_support::{op, opened_on_my_sounds, semitones, with_every_operator};
use super::{Setting, Side, clamped, hand_over_what_was_held};
use crate::patches::Saving;
use crate::show::samples_of_oriented;
use crate::{envelope, wire};

mod whole_banks;

/// What the instrument plays is what the interface draws.
///
/// The waveform panel shows the selected operator, and that operator's waveform is what the audio
/// path is given for it. Compared bit for bit, because a tolerance would hide the substitution this
/// test exists to catch.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a tolerance would hide the substitution this test exists to catch"
)]
fn what_is_played_is_what_is_drawn() {
    for values in [
        [0.05, 0.9, 0.1, 0.6],
        [0.5, 0.5, 0.5, 0.5],
        [1.0, 0.125, 0.0, 0.75],
        [0.0, 1.0, 0.0, 1.0],
    ] {
        for which in Operator::ALL.map(Operator::get) {
            let mut state = Setting {
                selected: op(which),
                ..Setting::default()
            };
            let place = usize::from(which - 1);
            state.patch_mut().operators[place].controls = raw_controls(values);
            // With the two waveform switches in every combination across the six, so the drawing
            // is shown to be of the waveform actually sounding.
            state.patch_mut().operators[place].orientation = phaisor_engine::wave::Orientation {
                inverted: which % 2 == 0,
                reversed: which % 3 == 0,
            };

            let drawn = samples_of_oriented(
                &state.patch().operators[place].controls,
                state.patch().operators[place].orientation,
            );
            let voice = state.voice_in_hand().operators[place];
            let played = prepare_oriented(voice.controls, voice.orientation);

            for (index, expected) in drawn.iter().enumerate() {
                let along = count_to_f64(index) / count_to_f64(drawn.len());
                let at =
                    Phase::new(along).expect("a fraction below one is a position in the cycle");
                let actual = played.evaluate(at);
                assert!(
                    actual == *expected,
                    "operator {which}: at {along:.4} through the cycle the drawing shows \
                     {expected} and the sound is {actual}. The picture and the sound are \
                     different shapes."
                );
            }
        }
    }
}

/// The routing drawn is the routing played.
///
/// The guarantee `CAP.UI.ALGORITHM.WIRE` exists for, checked across the whole seam rather than
/// inside one module: the algorithm on screen is read back as data and compared with the algorithm
/// the audio thread is given.
#[test]
fn the_wiring_drawn_is_the_wiring_played() {
    let mut state = Setting::default();
    with_every_operator(&mut state);

    // A chain, a second modulator on the same carrier, and two carriers.
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(3), op(2))
        .expect("a chain closes no loop")
        .connect(op(2), op(1))
        .expect("a chain closes no loop")
        .connect(op(5), op(1))
        .expect("a second modulator closes no loop")
        .set_carrier(op(4), true);

    let drawn = wire::picture::read_back(&state.view(None).algorithm.algorithm);
    let played = state.voice_in_hand().algorithm;

    for from in Operator::ALL.map(Operator::get) {
        for to in Operator::ALL.map(Operator::get) {
            assert_eq!(
                drawn.modulates(op(from), op(to)),
                played.modulates(op(from), op(to)),
                "the screen and the engine disagree about whether operator {from} modulates \
                 operator {to}"
            );
        }
    }
    for which in Operator::ALL.map(Operator::get) {
        assert_eq!(
            drawn.is_carrier(op(which)),
            played.is_carrier(op(which)),
            "the screen and the engine disagree about whether operator {which} is heard"
        );
    }
}

/// The envelope drawn is the envelope the audio thread is given.
///
/// Nothing is adjusted between the two: the engine applies its own minimum times wherever it is
/// asked, so the panel and the engine read the same eight settings, and the test asserts that they
/// still do.
#[test]
fn the_envelope_drawn_is_the_envelope_played() {
    let mut state = Setting::default();
    // Every one of the eight controls moved, so no part of the envelope is left at its default.
    for (which, part) in envelope::Part::ALL.into_iter().enumerate() {
        state.patch_mut().operators[0].envelope = envelope::set(
            &state.patch().operators[0].envelope,
            part,
            (count_to_f64(which) + 1.0) / 9.0,
        );
    }

    let drawn = envelope::strengths(&state.patch().operators[0].envelope);
    let played = envelope::strengths(&state.voice_in_hand().operators[0].envelope);
    assert_eq!(
        drawn, played,
        "the envelope on screen and the envelope in the sound are different shapes"
    );
    assert_eq!(
        state.patch().operators[0].envelope,
        state.voice_in_hand().operators[0].envelope,
        "the audio thread was given a different envelope from the one on screen"
    );
}

/// What the interface shows about the engine is what the engine is set to: the sample rate
/// granted and the oversampling factor.
#[test]
fn the_readouts_follow_the_setting() {
    let mut state = Setting::default();

    // Before an output is open there is no granted sample rate, and the reading says so.
    let view = state.view(None);
    assert!(
        view.setup.rate.contains("no output"),
        "with nothing open the interface should say so, not show a guess: it said {:?}",
        view.setup.rate
    );

    for quality in Quality::ALL {
        state.quality = quality;
        state.granted = Some(44_100.0);
        let view = state.view(None);
        assert_eq!(
            super::constants::constants().quality_factors[view.setup.quality],
            quality.factor(),
            "the oversampling factor shown is not the setting in force"
        );
        assert!(
            view.setup.rate.contains("44") && view.setup.rate.contains("100"),
            "the interface should show the rate the device granted: it said {:?}",
            view.setup.rate
        );
        assert_eq!(
            state.voice_in_hand().quality,
            quality,
            "the setting shown and the setting played are different"
        );
    }
}

/// Values outside the controls' range are held inside it rather than refused.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a value held at an end of its range is that end exactly"
)]
fn values_outside_the_range_are_held_inside_it() {
    let panel = super::opening::handles_for_held(
        &raw_controls([-1.0, 2.0, 0.5, f64::NAN]),
        phaisor_engine::wave::Orientation::AS_IS,
        crate::controls::Panel::default(),
    );
    for value in panel.values() {
        assert!(
            (0.0..=1.0).contains(&value),
            "a control value of {value} escaped the range"
        );
    }

    assert_eq!(clamped(f64::NAN, 0.01, 32.0), 0.01);
    assert_eq!(clamped(1e9, 0.01, 32.0), 32.0);
    assert_eq!(clamped(-5.0, 0.0, 1.0), 0.0);
}

/// A command naming an operator the instrument does not have is refused before it runs, with the
/// reason, so no command's work is ever handed an operator outside one to six.
#[test]
fn an_operator_number_outside_one_to_six_is_refused_before_the_command_runs() {
    for number in 1..=6_u8 {
        let named: super::OperatorNumber =
            serde_json::from_str(&number.to_string()).expect("operators one to six are named");
        assert_eq!(named.operator(), op(number));
    }
    for number in [0_u8, 7, 9, 255] {
        let refused = serde_json::from_str::<super::OperatorNumber>(&number.to_string())
            .expect_err("a number naming no operator must be refused");
        assert!(
            refused
                .to_string()
                .contains(&format!("There is no operator {number}")),
            "the refusal should say why: {refused}"
        );
    }
}

/// Every screen the interface can draw has something drawn: with a six-deep chain and each operator
/// selected in turn, the view carries the algorithm, waveform and envelope drawings and describes
/// all six operators.
///
/// It does not measure whether the drawings fit their space; the drawings' own tests assert that,
/// by keeping every point clear of the edge of its box.
#[test]
fn every_screen_draws_something_that_fits() {
    let mut state = Setting::default();
    with_every_operator(&mut state);
    state.patch_mut().algorithm = state
        .patch()
        .algorithm
        .connect(op(6), op(5))
        .expect("closes no loop")
        .connect(op(5), op(4))
        .expect("closes no loop")
        .connect(op(4), op(3))
        .expect("closes no loop")
        .connect(op(3), op(2))
        .expect("closes no loop")
        .connect(op(2), op(1))
        .expect("closes no loop");

    for which in Operator::ALL.map(Operator::get) {
        state.selected = op(which);
        let view = state.view(None);
        assert!(
            view.algorithm.algorithm.contains("<svg")
                && view.algorithm.algorithm.contains("</svg>"),
            "the algorithm did not draw for operator {which}"
        );
        assert!(
            view.panels.waveform.contains("<svg"),
            "the waveform did not draw for operator {which}"
        );
        assert!(
            view.panels.envelope.contains("<svg"),
            "the envelope did not draw for operator {which}"
        );
        assert_eq!(
            view.panels.operators.len(),
            OPERATORS,
            "the screen should describe every operator, not only the selected one"
        );
    }
}

// ----------------------------------------------------------------------- a patch on either split

/// A patch plays the same on the upper split as on the lower.
///
/// Both splits' patches are built for the audio thread by one function, so that a setting added
/// later cannot reach one split and not the other. This guards that they stay one: a patch with
/// every setting away from its default is read on the upper split while the lower split holds a
/// different patch, then loaded onto the lower split, and the two readings must be equal. A route
/// for the upper split that missed a setting, or took it from the lower split, reads differently.
#[test]
fn a_patch_plays_the_same_on_either_side() {
    let directory = phaisor_test_support::Scratch::new("ui-run-same-either-side");

    let mut state = opened_on_my_sounds(&directory);
    state.edit_side(crate::run::Side::Lower);
    let _ = state.save_into("plain", None, Saving::New);
    state.patch_mut().transpose = semitones(-12);
    state.patch_mut().osc_key_sync = !state.patch().osc_key_sync;
    state.patch_mut().lfo.key_sync = !state.patch().lfo.key_sync;
    state.patch_mut().operators[0].level = Level::new(0.3).expect("0.3 is a level");
    let _ = state.save_into("unusual", None, Saving::New);

    state.split_point = crate::instrument::set_split_point(state.split_point, 4);
    state.edit_side(crate::run::Side::Lower);
    let _ = state.load_saved(Side::Lower, "plain");
    let _ = state.load_saved(Side::Upper, "unusual");
    let on_the_upper_side = state.sound_of(Side::Upper);
    assert_eq!(
        on_the_upper_side.transpose.get(),
        -12,
        "the fixture must hold the unusual patch"
    );
    assert_ne!(
        on_the_upper_side,
        state.sound_of(Side::Lower),
        "the two sides must hold different patches, or this proves nothing"
    );

    state.edit_side(crate::run::Side::Lower);
    let _ = state.load_saved(Side::Lower, "unusual");
    assert_eq!(
        on_the_upper_side,
        state.sound_of(Side::Lower),
        "a patch must play identically on either side"
    );
}

// ---------------------------------------------------- a setting the audio thread had no room for

/// The thread that offers a held setting again ends once nothing is held, and clears the mark that
/// says it is running, so that a setting held later starts another.
///
/// With no instrument playing nothing is held, so the thread ends at its first offer. A mark left
/// set would leave every later held setting waiting for the next change of a control.
#[test]
fn the_thread_that_offers_a_held_setting_again_ends_once_nothing_is_held() {
    let shared = Arc::new(Mutex::new(Setting {
        handing_over: true,
        ..Setting::default()
    }));
    assert!(
        hand_over_what_was_held(Arc::clone(&shared)),
        "the thread did not start"
    );
    let started = Instant::now();
    while shared
        .lock()
        .expect("no test panicked holding the setting")
        .handing_over
    {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the thread was still running five seconds after its first offer was due"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

// ------------------------------------------------------------------- a patch reaching the player

/// Each split plays its own whole patch with every instrument setting the screen holds.
///
/// The screen passes each split's patch through the audio crate's one conversion, `Sound::of`,
/// whose own test checks that every setting of a patch and of the instrument reaches the player.
/// This checks what the screen hands it: the whole patch of the split asked for, not the other's
/// and not one with any setting changed on the way, and the screen's own instrument settings, not
/// defaults.
///
/// One split holds a patch with every setting moved and the other the patch the instrument opens
/// with, and the two are checked to differ in every setting the player reads. A screen that set any
/// setting of a patch to one value, or rebuilt a patch on top of another, would then give at least
/// one split something other than its own patch.
#[test]
fn each_split_plays_its_own_patch_with_every_instrument_setting() {
    let moved = every_instrument_setting_moved();
    let InstrumentSettings {
        reverb,
        volume,
        quality,
        performance,
        polyphony,
        chorus,
        spread,
        glide,
        split_point,
        cutoff,
    } = moved;
    let mut state = Setting {
        quality,
        volume,
        reverb,
        performance,
        polyphony,
        chorus,
        spread,
        glide,
        split_point,
        cutoff,
        ..Setting::default()
    };
    state.splits[Side::Upper].patch = every_setting_moved();
    let alike = alike(
        &state.splits[Side::Upper].patch,
        &state.splits[Side::Lower].patch,
    );
    assert!(
        alike.is_empty(),
        "the two splits' patches must differ in every setting the player reads, or a setting \
         changed on the way would not show; they share {alike:?}"
    );

    for side in [Side::Lower, Side::Upper] {
        assert!(
            state.sound_of(side) == Sound::of(&state.splits[side].patch, &moved),
            "the {side:?} split is not given its own patch with the screen's instrument settings"
        );
    }
}

/// The settings the player reads in which two patches are alike, named.
///
/// Taken apart with no `..`, so a setting added to `Patch` or `OperatorSetting` does not compile
/// here until it is compared. Which operators are present, and whether envelopes and keyboard
/// scaling are linked, are read by the editor and not by the player, and are not compared.
fn alike(one: &Patch, other: &Patch) -> Vec<String> {
    let Patch {
        algorithm,
        operators,
        lfo,
        pitch_envelope,
        transpose,
        osc_key_sync,
        own_pitch_envelopes,
        present: _,
        envelopes_linked: _,
        keyboard_scaling_linked: _,
    } = *one;
    let mut same = Vec::new();
    let mut compare = |what: String, equal: bool| {
        if equal {
            same.push(what);
        }
    };
    compare("the algorithm".into(), algorithm == other.algorithm);
    compare("the LFO".into(), lfo == other.lfo);
    compare(
        "the pitch envelope".into(),
        pitch_envelope == other.pitch_envelope,
    );
    compare("the transpose".into(), transpose == other.transpose);
    compare(
        "oscillator key sync".into(),
        osc_key_sync == other.osc_key_sync,
    );
    compare(
        "each operator's own pitch envelope".into(),
        own_pitch_envelopes == other.own_pitch_envelopes,
    );
    for (which, (setting, theirs)) in operators.iter().zip(&other.operators).enumerate() {
        let OperatorSetting {
            orientation,
            controls,
            tuning,
            start,
            amount,
            feedback,
            level,
            velocity,
            level_scaling,
            amp_mod_sensitivity,
            envelope,
        } = *setting;
        let on = |what: &str| format!("operator {}'s {what}", which + 1);
        compare(on("orientation"), orientation == theirs.orientation);
        compare(on("waveform"), controls == theirs.controls);
        compare(on("tuning"), tuning == theirs.tuning);
        compare(on("start"), start == theirs.start);
        compare(on("amount"), amount == theirs.amount);
        compare(on("feedback"), feedback == theirs.feedback);
        compare(on("level"), level == theirs.level);
        compare(on("Vel sens"), velocity == theirs.velocity);
        compare(on("level scaling"), level_scaling == theirs.level_scaling);
        compare(on("AMS"), amp_mod_sensitivity == theirs.amp_mod_sensitivity);
        compare(on("envelope"), envelope == theirs.envelope);
    }
    same
}

/// Every instrument setting away from where a new instrument opens it and from where the audio
/// crate's default holds it, so that a setting the screen leaves out, or replaces by either, shows.
///
/// Taken apart with no `..`, so a setting added to `InstrumentSettings` does not compile here until
/// it is moved.
fn every_instrument_setting_moved() -> InstrumentSettings {
    let opening = Setting::default();
    let unit = |value: f64| Unit::new(value).expect("within nothing to full");
    let moved = InstrumentSettings {
        reverb: ReverbSettings {
            amount: unit(0.3),
            size: unit(0.7),
            width: unit(0.9),
        },
        volume: Volume::new(0.5).expect("half is a volume"),
        quality: *Quality::ALL
            .iter()
            .find(|setting| **setting != opening.quality && **setting != Quality::DEFAULT)
            .expect("there are more than two oversampling settings"),
        performance: Performance {
            bend_on: !opening.performance.bend_on,
            ..opening.performance
        },
        polyphony: Polyphony::new(4).expect("four is a choice"),
        chorus: ChorusMode::Two,
        spread: Spread::new(0.5).expect("half is a spread"),
        glide: Glide {
            mode: GlideMode::Always,
            time: GlideTime::new(0.25).expect("a quarter of a second is a choice"),
            glissando: true,
        },
        split_point: Some(Key::MIDDLE_C),
        cutoff: Cutoff {
            threshold: opening.cutoff.threshold + 10.0,
            ..opening.cutoff
        },
    };
    let resting = InstrumentSettings::default();
    let InstrumentSettings {
        reverb,
        volume,
        quality,
        performance,
        polyphony,
        chorus,
        spread,
        glide,
        split_point,
        cutoff,
    } = moved;
    for (moved_away, what) in [
        (
            away(&reverb, &opening.reverb, &resting.reverb),
            "the reverb",
        ),
        (
            away(&volume, &opening.volume, &resting.volume),
            "the volume",
        ),
        (
            away(&quality, &opening.quality, &resting.quality),
            "the oversampling",
        ),
        (
            away(&performance, &opening.performance, &resting.performance),
            "the performance controls",
        ),
        (
            away(&polyphony, &opening.polyphony, &resting.polyphony),
            "the polyphony",
        ),
        (
            away(&chorus, &opening.chorus, &resting.chorus),
            "the chorus",
        ),
        (
            away(&spread, &opening.spread, &resting.spread),
            "keyboard spread",
        ),
        (away(&glide, &opening.glide, &resting.glide), "glide"),
        (
            away(&split_point, &opening.split_point, &resting.split_point),
            "the split point",
        ),
        (
            away(&cutoff, &opening.cutoff, &resting.cutoff),
            "note cutoff",
        ),
    ] {
        assert!(
            moved_away,
            "{what} is not moved from both of its defaults, so the test cannot tell whether the \
             screen passes it"
        );
    }
    moved
}

/// Whether a moved setting differs both from where a new instrument opens it and from the audio
/// crate's default.
fn away<T: PartialEq>(moved: &T, opening: &T, resting: &T) -> bool {
    moved != opening && moved != resting
}

/// The list of commands names each command once. Tauri's handler takes a command listed twice
/// without a warning, and dispatches to the first; the list would then count it twice.
#[test]
fn every_command_is_listed_once() {
    let mut seen = std::collections::BTreeSet::new();
    let twice: Vec<&str> = super::COMMANDS
        .iter()
        .copied()
        .filter(|name| !seen.insert(*name))
        .collect();
    assert!(twice.is_empty(), "listed more than once: {twice:?}");
    assert!(
        super::COMMANDS.contains(&"view"),
        "a command is listed by the name the page calls it by, not by its path"
    );
}
