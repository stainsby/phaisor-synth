//! Tests for the Instrument pane's settings: Volume, the transpose, the Performance dials, the
//! wheels and glide. `CAP.UI.PERFORMANCE.INSTRUMENT` and `CAP.UI.PERFORMANCE.SETTINGS`.

use crate::convert::{count_to_f64, whole_count};
use crate::patches::Saving;
use crate::run::test_support::told;
use phaisor_engine::lfo::AmpModSensitivity;
use phaisor_engine::op::Moment;
use phaisor_io::sound::Volume;

use crate::envelope::Part;
use crate::instrument::{LfoPart, ModDestination, PerformPart, pitch_envelope_at};
use crate::pitch;
use crate::run::constants::constants;
use crate::run::test_support::{a_second_at, holding, op, opened_on_my_sounds, semitones};
use crate::run::{Setting, clamped};
use crate::side::Side;

/// The volume control's position and the gain it means are exactly reversible.
///
/// A control whose position does not survive a round trip drifts every time the page redraws. The
/// page sends a position and is given a position back; if the two differ even slightly, a control
/// left alone creeps along its travel.
#[test]
fn the_volume_controls_travel_and_its_gain_are_exactly_reversible() {
    for step in 0..=1000 {
        let travel = f64::from(step) / 1000.0;
        let there_and_back = super::volume_travel(super::volume_gain(travel));
        assert!(
            (there_and_back - travel).abs() < 1e-12,
            "a position of {travel} came back as {there_and_back}"
        );
    }
}

/// The volume control reaches silence, unity gain and its maximum, each exactly.
///
/// These are the settings with names, checked so that a taper chosen for feel cannot silently put
/// any of them out of reach.
#[test]
fn the_volume_control_reaches_the_settings_that_have_names() {
    assert!(
        super::volume_gain(0.0) == 0.0,
        "the bottom of the travel must be silence"
    );
    assert!(
        (super::volume_gain(1.0) - Volume::LOUDEST).abs() < 1e-12,
        "the top of the travel must be the loudest setting the instrument offers"
    );
    for named in [Volume::UNITY.get(), Volume::OPENS_AT.get()] {
        let travel = super::volume_travel(named);
        assert!(
            (0.0..=1.0).contains(&travel),
            "the setting {named} sits at {travel} along the travel, which is off the control"
        );
        assert!(
            (super::volume_gain(travel) - named).abs() < 1e-12,
            "the setting {named} is not exactly reachable"
        );
    }
    // The opening setting must not sit close to either end, or the control is hard to use where it
    // is most used.
    let opens = super::volume_travel(Volume::OPENS_AT.get());
    assert!(
        (0.3..=0.85).contains(&opens),
        "the opening setting sits at {opens} along the travel, which is too near an end to use"
    );
}

/// Every control on the Instrument panel reaches the audio thread.
///
/// A setting can be stored, shown and tested and still be inert if any place that passes the patch
/// on holds a default instead of the patch's own value. So each setting is moved through the method
/// the running command calls and then read back out of what the audio thread is given.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "a setting must reach the sound and the view with no arithmetic between"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one sweep over every control on the pane, which the specification names as one test for both of its guarantees"
)]
fn every_control_on_the_instrument_pane_reaches_the_sound() {
    // Each of the LFO's five settings, at a value other than its opening one.
    for part in 0..LfoPart::ALL.len() {
        let mut state = Setting::default();
        let top = LfoPart::ALL[part].top();
        state.move_lfo(part, f64::from(top));
        assert_eq!(
            LfoPart::ALL[part].at(state.voice_in_hand().lfo),
            top,
            "oscillator setting {part} did not reach the sound"
        );
    }

    // Each of the pitch envelope's eight settings.
    for part in 0..Part::ALL.len() {
        let mut state = Setting::default();
        state.move_pitch_envelope(part, 17.0);
        assert_eq!(
            pitch_envelope_at(state.voice_in_hand().pitch_envelope, Part::ALL[part]),
            17,
            "pitch envelope setting {part} did not reach the sound"
        );
    }

    // The LFO waveform and LFO key sync, which are switched rather than turned.
    let mut state = Setting::default();
    state.choose_lfo_shape(4);
    assert_eq!(
        u8::from(state.voice_in_hand().lfo.waveform),
        4,
        "the shape did not reach the sound"
    );
    state.set_lfo_restarts(true);
    assert!(
        state.voice_in_hand().lfo.key_sync,
        "the restart did not reach the sound"
    );

    // Oscillator key sync, a different switch from LFO key sync. Both positions are asserted,
    // because a switch wired to a constant would pass one of them.
    for restarts in [false, true] {
        let mut state = Setting::default();
        state.set_osc_key_sync(restarts);
        assert_eq!(
            state.voice_in_hand().osc_key_sync,
            restarts,
            "asking the operators to restart together {restarts} did not reach the sound"
        );
    }

    // Keyboard spread, beside the chorus, at both ends and between, so that a spread wired to a
    // constant would fail one of them.
    for amount in [0.0, 0.4, 1.0] {
        let mut state = Setting {
            spread: phaisor_engine::render::spread::Spread::nearest(amount),
            ..Setting::default()
        };
        assert_eq!(
            state.sound_of(Side::Lower).spread.get(),
            amount,
            "the spread at {amount} did not reach the sound"
        );
        assert_eq!(
            state.view(None).instrument.spread,
            amount,
            "nor the next view"
        );
    }
    // Their opening values: spread a third of the way to each side, and reverb width at 50%.
    let mut opened = Setting::default();
    assert_eq!(
        opened.sound_of(Side::Lower).spread,
        phaisor_engine::render::spread::Spread::OPENS_AT
    );
    assert_eq!(opened.view(None).instrument.spread_reads, "33%");
    assert_eq!(
        opened.sound_of(Side::Lower).reverb.width,
        phaisor_engine::reverb::OPENING_WIDTH
    );
    assert_eq!(opened.view(None).instrument.reverb_width_reads, "50%");
    // Reverb width, at both ends and between, and kept when the reverb's level or size is moved,
    // which is a different command.
    for width in [0.0, 0.3, 1.0] {
        let mut state = Setting::default();
        state.reverb = state.reverb.with_width(width);
        state.set_reverb_at(0.5, 0.6);
        assert_eq!(
            state.sound_of(Side::Lower).reverb.width.get(),
            width,
            "the room's width at {width} did not reach the sound"
        );
        assert_eq!(
            state.view(None).instrument.reverb_width,
            width,
            "nor the next view"
        );
    }

    // The master volume, a setting of the instrument rather than of the patch, which travels beside
    // the patch.
    let state = Setting {
        volume: Volume::new(2.0).expect("two is a real gain"),
        ..Setting::default()
    };
    assert!(
        (state.voice_in_hand().volume.get() - 2.0).abs() < 1e-12,
        "the volume did not reach the sound"
    );

    // Each of the four performance settings: master tuning, pitch bend range and step, and mod
    // wheel range. They travel beside the patch as the volume does.
    for (part, wanted) in [(0_usize, 40.0_f64), (1, 7.0), (2, 3.0), (3, 55.0)] {
        let mut state = Setting::default();
        state.move_performance(part, wanted);
        let performance = state.voice_in_hand().performance;
        let got = match part {
            0 => f64::from(performance.tune.get()),
            1 => f64::from(performance.bend_range.get()),
            2 => f64::from(performance.bend_step.get()),
            _ => f64::from(performance.mod_range.get()),
        };
        assert!(
            (got - wanted).abs() < 1e-12,
            "performance setting {part} did not reach the sound: {got} rather than {wanted}"
        );
    }

    // Polyphony, which travels beside the patch as the volume does.
    for (which, count) in phaisor_io::notes::Polyphony::CHOICES.iter().enumerate() {
        let mut state = Setting::default();
        state.choose_polyphony(which);
        assert_eq!(
            state.voice_in_hand().polyphony.get(),
            *count,
            "choosing {count} notes at once did not reach the sound"
        );
    }

    // Glide, over every glide mode and every glide time offered.
    for which in 0..5usize {
        for travel in 0..phaisor_io::notes::GlideTime::CHOICES.len() {
            let mut state = Setting::default();
            state.glide = crate::instrument::set_glide(state.glide, which);
            state.glide = crate::instrument::set_glide_time(state.glide, travel);
            let got = state.voice_in_hand().glide;
            assert_eq!(
                crate::instrument::glide_place(got),
                which,
                "the way of sliding did not reach the sound"
            );
            assert_eq!(
                got.time.place(),
                travel,
                "how long a slide takes did not reach the sound"
            );
        }
    }

    // The split point, over every position the control offers.
    for which in 0..13usize {
        let mut state = Setting::default();
        state.split_point = crate::instrument::set_split_point(state.split_point, which);
        assert_eq!(
            state.voice_in_hand().split_point,
            state.split_point,
            "the dividing point did not reach the sound"
        );
        assert_eq!(
            crate::instrument::split_point_place(state.voice_in_hand().split_point),
            which,
            "and it did not come back as the place it was set from"
        );
    }

    // Both positions of each mod wheel destination, because one wired to a constant would pass the
    // other.
    for which in 0..3usize {
        for on in [false, true] {
            let mut state = Setting::default();
            state.point_the_mod_wheel(which, on);
            let assign = state.voice_in_hand().performance.mod_assign;
            let got = match which {
                0 => assign.pitch,
                1 => assign.amp,
                _ => assign.volume,
            };
            assert_eq!(
                got, on,
                "pointing the mod wheel at destination {which} ({on}) did not reach the sound"
            );
        }
    }
}

/// A mod wheel destination that does not exist changes nothing at all, rather than falling back to
/// one that does, by `CAP.UI.PERFORMANCE.SETTINGS`' rule: silently changing the instrument is a
/// worse response to a faulty page than changing nothing.
#[test]
fn a_mod_wheel_destination_that_does_not_exist_changes_nothing() {
    let mut state = Setting::default();
    let before = state.performance;
    state.point_the_mod_wheel(3, true);
    state.point_the_mod_wheel(9, true);
    assert_eq!(
        state.performance, before,
        "a destination that does not exist must change nothing at all"
    );
}

/// Concert tuning typed in hertz, the unit it reads in, sets the tuning that reads so.
///
/// Every tuning the control holds is read off the view and its number typed back into a fresh
/// instrument through the command's own method, and must be the tuning it was read from
/// (`ST.SCREEN.04` criterion 2). Read as cents, 442 typed would set the top of the range. A
/// frequency below the range stops at its bottom, and one that is not a number sets concert pitch,
/// as the dial does.
#[test]
fn concert_tuning_read_in_hertz_types_back_exactly() {
    use phaisor_io::perform::Tune;
    for cents in -Tune::FURTHEST..=Tune::FURTHEST {
        let mut from = Setting::default();
        from.performance.tune = Tune::new(cents).expect("a tuning inside the range");
        let reads = from.view(None).instrument.perform.tune_hertz;
        let typed: f64 = reads
            .trim_end_matches(" Hz")
            .parse()
            .expect("the reading is a number and its unit");
        let mut fresh = Setting::default();
        fresh.tune_in_hertz(typed);
        assert_eq!(
            fresh.performance.tune, from.performance.tune,
            "{reads} typed back is not the tuning it was read from"
        );
    }
    let mut state = Setting::default();
    state.tune_in_hertz(442.0);
    assert_eq!(
        state.view(None).instrument.perform.tune_hertz,
        "442.0 Hz",
        "442 typed reads 442.0 Hz"
    );
    state.tune_in_hertz(5.0);
    assert_eq!(
        state.performance.tune.get(),
        -Tune::FURTHEST,
        "a frequency below the range stops at its bottom"
    );
    state.tune_in_hertz(f64::NAN);
    assert_eq!(
        state.performance.tune,
        Tune::CONCERT,
        "a value that is not a number sets concert pitch"
    );
    state.tune_in_hertz(-440.0);
    assert_eq!(
        state.performance.tune.get(),
        -Tune::FURTHEST,
        "a negative frequency, below the range, stops at its bottom"
    );
}

/// Every control on the Instrument panel comes back on the next screen at the value it was set to.
///
/// The page draws from what it is given and nothing else, so a setting that reaches the audio
/// thread but never reaches the view is a control that springs back the moment it is released.
#[test]
fn every_control_on_the_instrument_pane_reaches_the_next_view() {
    let mut state = Setting::default();
    for part in 0..LfoPart::ALL.len() {
        state.move_lfo(part, 3.0);
    }
    for part in 0..Part::ALL.len() {
        state.move_pitch_envelope(part, 21.0);
    }
    state.choose_lfo_shape(5);
    state.set_lfo_restarts(true);
    for part in 0..PerformPart::ALL.len() {
        state.move_performance(part, 9.0);
    }
    for which in 0..ModDestination::ALL.len() {
        state.point_the_mod_wheel(which, true);
    }

    let view = state.view(None);
    let perform = &view.instrument.perform;
    assert!(
        perform.dials.len() == PerformPart::ALL.len()
            && perform
                .dials
                .iter()
                .all(|dial| (dial.setting - 9.0).abs() < f64::EPSILON),
        "the performance settings did not come back onto the pane"
    );
    assert!(
        perform.destinations.len() == ModDestination::ALL.len()
            && perform
                .destinations
                .iter()
                .all(|destination| destination.pointed_at),
        "what the mod wheel is pointed at did not come back onto the pane"
    );
    state.choose_polyphony(0);
    assert_eq!(
        state.view(None).instrument.polyphony,
        0,
        "how many notes sound at once did not come back onto the screen"
    );
    state.set_glide(3);
    state.set_glide_time(7);
    let view = state.view(None);
    assert_eq!(
        (view.instrument.glide, view.instrument.glide_time),
        (3, 7),
        "how a note joins the one before it did not come back onto the screen"
    );
    assert!(
        view.instrument.lfo.dials.len() == LfoPart::ALL.len()
            && view
                .instrument
                .lfo
                .dials
                .iter()
                .all(|dial| dial.setting == 3),
        "the oscillator's settings did not come back"
    );
    assert!(
        view.instrument.pitch_envelope.dials.len() == Part::ALL.len()
            && view
                .instrument
                .pitch_envelope
                .dials
                .iter()
                .all(|dial| dial.setting == 21),
        "the pitch envelope's settings did not come back"
    );
    assert_eq!(view.instrument.lfo.shape, 5);
    assert!(view.instrument.lfo.sync);
    assert!(
        !state.patch().pitch_envelope.moves_nothing(),
        "an envelope with every place off fifty moves the pitch"
    );
}

/// The Instrument panel is given every bound it needs and carries none of its own.
///
/// Among them, six LFO waveforms, so that every one of the DX7's is reachable from the screen.
#[test]
fn the_pane_is_handed_every_bound_it_needs() {
    let view = Setting::default().view(None);
    assert_eq!(
        constants().lfo_shapes.len(),
        6,
        "there are six shapes to choose from"
    );
    assert_eq!(view.instrument.lfo.dials.len(), LfoPart::ALL.len());
    assert_eq!(view.instrument.pitch_envelope.dials.len(), Part::ALL.len());
    // Every control opens at its default, and double-clicking returns it there.
    assert!(
        view.instrument
            .lfo
            .dials
            .iter()
            .all(|dial| dial.setting == dial.opens_at)
    );
    assert!(
        view.instrument
            .pitch_envelope
            .dials
            .iter()
            .all(|dial| dial.setting == dial.opens_at)
    );
    // The instrument opens with pitch modulation sensitivity at its maximum and both LFO depths at
    // 0, so the LFO modulates nothing and yet raising either depth is heard at once.
    assert_eq!(
        view.instrument.lfo.dials[3].setting, view.instrument.lfo.dials[3].top,
        "the pitch sensitivity opens fully open, or the pitch dial beside it does nothing"
    );
    assert_eq!(
        view.instrument.lfo.dials[2].setting, 0,
        "and nothing moves under the LFO until a depth is raised"
    );
    assert_eq!(view.instrument.lfo.dials[4].setting, 0);
    assert!(Setting::default().patch().pitch_envelope.moves_nothing());
    // The pitch envelope level that shifts nothing lies between the two ends, a centre rather than
    // a bottom, which is what lets the panel fill those four rings from it.
    assert!(
        view.instrument.pitch_envelope.resting > 0
            && view.instrument.pitch_envelope.resting < view.instrument.pitch_envelope.top
    );
}

/// A gain typed into the volume reading is taken as a gain, held inside the control's range, and
/// placed on its travel.
///
/// The page sends a gain here, never a position, because typing `3.00x` names a gain. Inverting
/// the taper on the page to place the ring would make a second copy of one rule.
#[test]
fn a_loudness_typed_into_the_volume_reading_is_held_inside_the_control() {
    for (typed, expected) in [
        (3.0, 3.0),
        (0.0, 0.0),
        (-5.0, 0.0),
        (Volume::LOUDEST, Volume::LOUDEST),
        (400.0, Volume::LOUDEST),
    ] {
        let gain = clamped(typed, 0.0, Volume::LOUDEST);
        assert!(
            (gain - expected).abs() < 1e-12,
            "a typed {typed} became {gain} rather than {expected}"
        );
        let travel = super::volume_travel(gain);
        assert!(
            (0.0..=1.0).contains(&travel),
            "{typed} sits off the control"
        );
    }
}

/// Transposing the patch moves the pitch heard by that many semitones (`ST.PATCH.03` criterion 3),
/// and a fixed-frequency operator is unmoved by it.
///
/// Measured as a pitch, not asserted as a stored number: a test that the control writes the right
/// integer would say nothing about whether the pitch moves. So this renders and measures.
#[test]
fn transposing_the_patch_moves_the_pitch_and_leaves_a_fixed_part_alone() {
    use phaisor_tooling::spectrum::{Block, Taper, spectrum};
    use phaisor_tooling::sweep::{RATE, render_ours_how};

    const MIDDLE_C: phaisor_engine::op::Key = phaisor_engine::op::Key::MIDDLE_C;
    const AN_OCTAVE: f64 = 12.0;
    /// A power of two, as the FFT needs, and long enough for the note to have settled.
    const SAMPLES: usize = 16_384;

    // The frequency of a rendering's spectral peak, in Hz.
    let pitch_of = |state: &Setting| -> f64 {
        let how = phaisor_tooling::sweep::How::compared(
            phaisor_engine::op::Span::new(1.5).expect("a length of time"),
            Moment::new(1.0).expect("a time after note-on"),
        );
        let rendered = render_ours_how(state.patch(), MIDDLE_C, how);
        assert!(
            rendered.len() >= SAMPLES,
            "the rendering must be long enough to measure"
        );
        // From 0.25 s in, so the attack is over and the note is steady.
        let from = whole_count(RATE / 4.0);
        let block = Block::new(&rendered[from..from + SAMPLES]).expect("a power of two of samples");
        // Hann window: middle C at this sample rate falls between bins, so the block is not
        // periodic and would leak across the whole spectrum without a window.
        let measured = spectrum(block, RATE, Taper::Hann);
        let energies = measured.energies();
        let loudest = energies
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.partial_cmp(b).expect("energies are real numbers"))
            .map(|(place, _)| place)
            .expect("a spectrum has frequencies in it");
        count_to_f64(loudest) * measured.spacing()
    };

    // An octave up doubles the frequency, within two bins either way, which is the resolution of
    // the measurement and not a slack tolerance.
    let unshifted = Setting::default();
    let heard = pitch_of(&unshifted);
    let mut up = Setting::default();
    up.set_transpose(AN_OCTAVE);
    assert_eq!(
        up.patch().transpose,
        semitones(12),
        "an octave up is twelve semitones"
    );
    let shifted = pitch_of(&up);
    let spacing = RATE / count_to_f64(SAMPLES);
    assert!(
        (shifted - heard * 2.0).abs() <= spacing * 2.0,
        "an octave up should double the pitch: {heard:.1} Hz became {shifted:.1} Hz, wanted about \
         {:.1} Hz",
        heard * 2.0
    );

    // An octave down halves it, so the control works in both directions.
    let mut down = Setting::default();
    down.set_transpose(-AN_OCTAVE);
    assert_eq!(down.patch().transpose, semitones(-12));
    let lowered = pitch_of(&down);
    assert!(
        (lowered - heard / 2.0).abs() <= spacing * 2.0,
        "an octave down should halve the pitch: {heard:.1} Hz became {lowered:.1} Hz, wanted about \
         {:.1} Hz",
        heard / 2.0
    );
    println!(
        "no shift {heard:.1} Hz, an octave up {shifted:.1} Hz, an octave down {lowered:.1} Hz"
    );

    // A fixed-frequency operator is unmoved by transpose, criterion 3's other half. Bit for bit:
    // the operator ignores the key played, and transpose changes the key played.
    let mut fixed = Setting::default();
    fixed.set_fixed_cycles(op(1), pitch::FIXED_OPENS_AT);
    let still = *fixed.patch();
    let mut fixed_and_shifted = holding(still);
    fixed_and_shifted.set_transpose(AN_OCTAVE);
    let plain = a_second_at(fixed.patch(), MIDDLE_C);
    let moved = a_second_at(fixed_and_shifted.patch(), MIDDLE_C);
    assert_eq!(
        plain, moved,
        "an operator at a fixed pitch must be unmoved by the whole patch's shift"
    );
}

/// Transpose reads in musical terms: `ST.PATCH.03` criterion 4.
///
/// The panel must say what the setting means rather than show a raw number. These are the readings
/// across the whole range, both ends included, with the singular and plural of each unit.
#[test]
fn the_shift_reads_in_a_musicians_words() {
    for (semitones, reads) in [
        (0_i8, "no shift"),
        (1, "1 semitone up"),
        (-1, "1 semitone down"),
        (2, "2 semitones up"),
        (-11, "11 semitones down"),
        (12, "1 octave up"),
        (-12, "1 octave down"),
        (13, "1 octave and 1 semitone up"),
        (-13, "1 octave and 1 semitone down"),
        (14, "1 octave and 2 semitones up"),
        (24, "2 octaves up"),
        (-24, "2 octaves down"),
    ] {
        assert_eq!(
            crate::instrument::shift_reads(semitones),
            reads,
            "a shift of {semitones} should read as {reads}"
        );
    }
}

/// Transpose is held inside the range the patch format allows, the screen shows the value settled
/// on, and the dial is given the whole range.
///
/// The limits are read from the format rather than written here again, because two copies of a
/// range drift apart.
#[test]
fn the_shift_is_held_inside_the_range_the_format_allows() {
    let furthest = phaisor_patch::Transpose::FURTHEST;
    for (typed, expected) in [
        (0.0, 0),
        (5.4, 5),
        (5.6, 6),
        (-5.6, -6),
        (f64::from(furthest), furthest),
        (f64::from(-furthest), -furthest),
        (1_000.0, furthest),
        (-1_000.0, -furthest),
        (f64::NAN, 0),
    ] {
        let mut state = Setting::default();
        state.set_transpose(typed);
        assert_eq!(
            state.patch().transpose.get(),
            expected,
            "a typed {typed} should settle at {expected}"
        );
        let view = state.view(None);
        assert_eq!(
            view.instrument.transpose, expected,
            "and the screen should show what it settled at"
        );
        assert_eq!(
            view.instrument.transpose_reads,
            crate::instrument::shift_reads(expected),
            "and should read it in a musician's words"
        );
        assert_eq!(
            view.instrument.transpose_furthest, furthest,
            "and the dial should reach the whole range"
        );
    }
}

/// Transpose survives a save and a reload (`ST.PATCH.03` criterion 11), and a loaded patch puts its
/// own transpose on the panel (criterion 9 for this setting).
#[test]
fn the_shift_is_saved_and_comes_back_onto_the_pane() {
    let directory = phaisor_test_support::Scratch::new("ui-run-shift-round-trip");

    let mut state = opened_on_my_sounds(&directory);
    state.set_transpose(-12.0);
    assert!(told(state.save_into("an-octave-down", None, Saving::New)).is_none());

    let mut fresh = opened_on_my_sounds(&directory);
    assert_eq!(
        fresh.view(None).instrument.transpose,
        0,
        "a fresh instrument is unshifted"
    );
    assert!(told(fresh.load_saved(Side::Lower, "an-octave-down")).is_none());
    let after = fresh.view(None);
    assert_eq!(
        after.instrument.transpose, -12,
        "the loaded patch's shift must reach the pane"
    );
    assert_eq!(after.instrument.transpose_reads, "1 octave down");
}

/// Selecting a glide mode makes the instrument glide.
///
/// The instrument opens with glide time at zero, and at zero no glide mode changes a single sample,
/// so the control a player reaches for first would do nothing on its own. A control that does
/// nothing when used the obvious way is a fault whatever the control beside it is set to.
#[test]
fn choosing_a_glide_mode_makes_the_instrument_glide() {
    for which in 1..5usize {
        let mut state = Setting::default();
        assert!(
            state.voice_in_hand().glide.changes_nothing(),
            "the instrument must open not sliding"
        );
        state.glide = crate::instrument::set_glide(state.glide, which);
        let glide = state.voice_in_hand().glide;
        assert!(
            !glide.changes_nothing(),
            "choosing way {which} of sliding left the instrument sliding by nothing: {glide:?}"
        );
    }
}

/// A glide time the player chose is kept, the shortest included.
///
/// `ST.PLAY.13`'s eighth criterion says the shortest glide time is the same as glide off, so the
/// instrument must let a player choose it and must not override it. The rule that gives a glide
/// mode a time to work with applies only where the player has not chosen one.
#[test]
fn a_travel_the_player_chose_is_left_alone() {
    let mut state = Setting::default();
    state.glide = crate::instrument::set_glide(state.glide, 1);
    for travel in 0..phaisor_io::notes::GlideTime::CHOICES.len() {
        state.glide = crate::instrument::set_glide_time(state.glide, travel);
        assert_eq!(
            state.voice_in_hand().glide.time.place(),
            travel,
            "the travel the player chose was not the travel the instrument took"
        );
        // Changing the glide mode afterwards keeps that time, zero included.
        state.glide =
            crate::instrument::set_glide(state.glide, if travel % 2 == 0 { 2 } else { 3 });
        assert_eq!(
            state.voice_in_hand().glide.time.place(),
            travel,
            "changing the way of sliding moved a travel the player had already chosen"
        );
    }
}

/// The glide time control reads as inactive only while glide is off.
///
/// The screen greys it out and says "Inactive: Glide is off." That is true only while glide is
/// off; shown whenever the setting changes nothing, it would also appear with glide on at zero
/// time, where it is false and points the player away from the control that would make the
/// instrument glide.
#[test]
fn the_glide_time_reads_as_inert_only_while_glide_is_off() {
    let mut state = Setting::default();
    assert!(
        state.view(None).instrument.glide_idle,
        "with sliding off the travel does nothing and must say so"
    );
    for which in 1..5usize {
        state.glide = crate::instrument::set_glide(state.glide, which);
        assert!(
            !state.view(None).instrument.glide_idle,
            "with way {which} of sliding chosen the travel is live, and the screen said it was not"
        );
    }
    state.glide = crate::instrument::set_glide(state.glide, 0);
    assert!(
        state.view(None).instrument.glide_idle,
        "turning sliding off again must dim the travel once more"
    );
}

/// A mod wheel destination the loaded patch will not respond to is marked idle, so the screen can
/// grey it out.
///
/// Greying out must not impair function, which is the last assertion here: a greyed-out
/// destination stays fully settable, because the patch can change at any moment.
///
/// Two of the three destinations scale the patch's own LFO modulation rather than adding any: the
/// wheel raises the LFO's pitch and amplitude modulation depths, so neither depth decides this.
/// What decides it is the patch's pitch modulation sensitivity, and whether any operator present
/// has amplitude modulation sensitivity above 0. Volume acts directly and is never idle.
#[test]
fn a_mod_wheel_destination_the_patch_cannot_answer_is_marked_idle() {
    use phaisor_engine::lfo::PitchSensitivity;

    let mut state = Setting::default();

    // The opening patch responds to all three, deliberately: it carries pitch modulation
    // sensitivity at its maximum and an operator with amplitude modulation sensitivity, so that
    // raising a depth dial is heard.
    let drawn = state.view(None);
    assert!(
        drawn
            .instrument
            .perform
            .destinations
            .iter()
            .all(|destination| !destination.idle),
        "the opening patch answers every destination, so none of them should be marked idle"
    );

    // Pitch modulation sensitivity at 0 makes LFO Pitch do nothing, whatever the wheel is set to.
    state.patch_mut().lfo.pitch_sensitivity = PitchSensitivity::NONE;
    let drawn = state.view(None);
    assert!(
        drawn.instrument.perform.destinations[0].idle,
        "with pitch modulation sensitivity at nothing, LFO Pitch reaches nothing and must be \
         marked idle"
    );
    assert!(
        !drawn.instrument.perform.destinations[1].idle,
        "taking the pitch sensitivity down must not mark LFO Level idle as well"
    );

    // No operator present with amplitude modulation sensitivity makes LFO Level do nothing.
    for operator in &mut state.patch_mut().operators {
        operator.amp_mod_sensitivity = AmpModSensitivity::NONE;
    }
    let drawn = state.view(None);
    assert!(
        drawn.instrument.perform.destinations[1].idle,
        "with no operator following the LFO, LFO Level reaches nothing and must be marked idle"
    );
    assert!(
        !drawn.instrument.perform.destinations[2].idle,
        "Volume reaches the instrument directly and is never idle"
    );

    // An operator that is not present does not count, a case a test of only the expected path
    // would miss: its amplitude modulation sensitivity does nothing because the operator itself is
    // not heard.
    let unused = state
        .patch()
        .present
        .iter()
        .position(|here| !here)
        .expect("the opening patch uses one operator of six");
    state.patch_mut().operators[unused].amp_mod_sensitivity = AmpModSensitivity::STRONGEST;
    let drawn = state.view(None);
    assert!(
        drawn.instrument.perform.destinations[1].idle,
        "an operator that is not part of the patch cannot make the wheel do anything"
    );

    // Idle never means unreachable: the wheel can still be assigned to a destination the current
    // patch does not respond to, because the next patch may respond to it.
    state.point_the_mod_wheel(0, true);
    let drawn = state.view(None);
    assert!(
        drawn.instrument.perform.destinations[0].idle
            && drawn.instrument.perform.destinations[0].pointed_at,
        "a destination the patch cannot answer must still be settable, and must still read as set"
    );
}

/// Each chorus setting's hover text says its sweep in the engine's own figures, so that the words
/// on the screen and the delay the engine sweeps come from one place.
#[test]
fn each_chorus_settings_hover_text_states_the_engines_sweep() {
    let words: Vec<String> = phaisor_engine::chorus::ChorusMode::ALL
        .into_iter()
        .map(super::chorus_explains)
        .collect();
    assert_eq!(
        words,
        [
            "Chorus off",
            "Chorus I: delay swept by \u{b1}0.9 ms at 0.5 Hz",
            "Chorus II: delay swept by \u{b1}1.8 ms at 0.83 Hz",
        ],
        "the chorus settings' hover text"
    );
}

/// Each chorus setting can be chosen by its place, and a place past them changes nothing, as a
/// place past the LFO waveforms changes nothing: a setting named that does not exist leaves
/// everything as it was. The chorus is set to one that is not off first, so that a place past the
/// list read as off is caught.
#[test]
fn every_chorus_setting_can_be_chosen_and_a_place_past_them_changes_nothing() {
    use phaisor_engine::chorus::ChorusMode;
    let mut state = Setting::default();
    for (place, setting) in ChorusMode::ALL.into_iter().enumerate() {
        state.set_chorus(place);
        assert_eq!(state.chorus, setting, "place {place} chooses {setting:?}");
    }
    state.set_chorus(1);
    for past in [ChorusMode::ALL.len(), 256, usize::MAX] {
        state.set_chorus(past);
        assert_eq!(
            state.chorus,
            ChorusMode::ALL[1],
            "place {past} names no chorus setting, and must change nothing"
        );
    }
}

/// A glide time or a number of voices typed into its reading is the offered choice at or below it,
/// and a choice's own reading typed back is that choice; a cleared box or a word is refused rather
/// than read as the first choice. Run through the page's own rules under Node, on the lists and
/// names the constants send, so that a change to either is followed.
#[test]
fn a_glide_time_or_voice_count_typed_is_the_choice_at_or_below_it() {
    let fixed = constants();
    let times = &fixed.glide_times;
    let counts = &fixed.note_counts;
    let seconds: Vec<f64> = times.iter().map(|time| time.seconds).collect();
    let names: Vec<&str> = times.iter().map(|time| time.name.as_str()).collect();
    let voices: Vec<usize> = counts.iter().map(|count| count.voices).collect();
    let counted: Vec<f64> = voices.iter().map(|&count| count_to_f64(count)).collect();
    let at_or_below = |values: &[f64], wanted: f64| {
        values
            .iter()
            .rposition(|&value| value <= wanted + 1e-9)
            .unwrap_or(0)
    };

    // Each reading typed back as it shows and in capitals, then texts typed by hand: a number with
    // no unit is milliseconds, one marked `s` is seconds.
    let mut glide_texts: Vec<String> = names
        .iter()
        .flat_map(|name| [(*name).to_owned(), name.to_uppercase()])
        .collect();
    let mut glide_wanted: Vec<Option<usize>> = (0..names.len())
        .flat_map(|place| [Some(place); 2])
        .collect();
    for (text, wanted) in [
        ("", None),
        ("   ", None),
        ("abc", None),
        ("ms", None),
        ("0", Some(0.0)),
        ("2", Some(0.002)),
        ("7", Some(0.007)),
        ("120", Some(0.12)),
        ("0.12 s", Some(0.12)),
        ("1.3s", Some(1.3)),
        ("100 s", Some(100.0)),
    ] {
        glide_texts.push(text.to_owned());
        glide_wanted.push(wanted.map(|typed| at_or_below(&seconds, typed)));
    }
    let mut voice_texts: Vec<String> = counts.iter().map(|count| count.name.clone()).collect();
    let mut voice_wanted: Vec<Option<usize>> = (0..counts.len()).map(Some).collect();
    for (text, wanted) in [
        ("", None),
        ("abc", None),
        ("voices", None),
        ("0", Some(0.0)),
        ("5", Some(5.0)),
        ("7 voices", Some(7.0)),
        ("1000", Some(1000.0)),
    ] {
        voice_texts.push(text.to_owned());
        voice_wanted.push(wanted.map(|typed| at_or_below(&counted, typed)));
    }

    let json = |value: serde_json::Value| value.to_string();
    let script = format!(
        "const Dials = require(process.argv[2]);\n\
         const seconds = {};\nconst names = {};\nconst counts = {};\n\
         for (const t of {}) console.log(String(Dials.glideTimeTyped(t, seconds, names)));\n\
         for (const t of {}) console.log(String(Dials.voicesTyped(t, counts)));\n",
        json(seconds.into()),
        json(names.into()),
        json(voices.into()),
        json(glide_texts.clone().into()),
        json(voice_texts.clone().into()),
    );
    let answers = crate::node::run_under_node(&script, "js/dials.js");
    let expected: Vec<String> = glide_wanted
        .iter()
        .chain(&voice_wanted)
        .map(|wanted| wanted.map_or_else(|| "null".to_owned(), |place| place.to_string()))
        .collect();
    let texts: Vec<&String> = glide_texts.iter().chain(&voice_texts).collect();
    assert_eq!(
        answers.lines().count(),
        texts.len(),
        "the page must answer every text"
    );
    let disagreements: Vec<String> = texts
        .iter()
        .zip(answers.lines())
        .zip(&expected)
        .filter(|((_, page), wanted)| page != wanted)
        .map(|((text, page), wanted)| {
            format!("typing {text:?}: the page chose {page}, the rule {wanted}")
        })
        .collect();
    assert!(
        disagreements.is_empty(),
        "a typed glide time or voice count is not the choice at or below it:\n{}",
        disagreements.join("\n")
    );
}
