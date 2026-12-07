//! Tests for reading DX7 voice banks.

use phaisor_engine::graph::{OPERATORS, Operator};

use super::{
    Error, Loss, Unpacked, VOICES, feedback_operator, headroom_for, import, into_patch,
    loudness_of, name_of, raised_to_full_velocity, scaled_output, under_the_dx7s_rule, unpack,
    what_was_lost,
};
use crate::Patch;
use crate::tests::support::{PER_OPERATOR, Voice, bank_of, small, the_dx7_collection, varied_bank};

/// The operator an algorithm puts the feedback loop on.
fn feedback_carrier(algorithm: u8) -> Operator {
    feedback_operator(algorithm)
        .and_then(Operator::new)
        .expect("every algorithm names one")
}

/// The operators of a voice set to fixed frequency, numbered 1 to 6.
fn operators_with_fixed_pitch(sound: &Unpacked) -> Vec<usize> {
    sound
        .operators
        .iter()
        .enumerate()
        .filter(|(_, operator)| operator.fixed)
        .map(|(stored, _)| OPERATORS - stored)
        .collect()
}

/// The operator stored at each position of a packed voice, numbered 1 to 6: the file stores
/// operator 6 first.
fn storage_order() -> [usize; OPERATORS] {
    core::array::from_fn(|stored| OPERATORS - stored)
}

/// A bank holding this packed voice first.
fn bank_holding(voice: Vec<u8>) -> Vec<u8> {
    bank_of(&[voice])
}

/// This voice, imported from a bank that holds it first.
fn converted(voice: &Voice) -> Patch {
    import(&bank_holding(voice.packed()), 1).expect("a well-formed voice converts")
}

/// Every voice of a bank file, unpacked and imported, with the two checked against each other by
/// `check`; returns how many voices were checked. A voice that cannot be unpacked or imported is
/// passed over, as the import passes over nothing it can read.
fn every_voice_of(bank: &[u8], check: &mut dyn FnMut(usize, &Unpacked, &Patch)) -> usize {
    let mut checked = 0;
    for voice in 1..=VOICES {
        let (Ok(unpacked), Ok(patch)) = (unpack(bank, voice), import(bank, voice)) else {
            continue;
        };
        check(voice, &unpacked, &patch);
        checked += 1;
    }
    checked
}

#[test]
fn a_bank_of_the_wrong_size_is_refused_saying_what_size_it_was() {
    assert_eq!(
        unpack(&[0xf0; 10], 1).unwrap_err(),
        Error::WrongSize { found: 10 }
    );
}

#[test]
fn a_file_that_is_not_a_bank_is_refused() {
    let mut bank = bank_holding(Voice::named("X").packed());
    bank[1] = 0x00; // not the Yamaha manufacturer ID
    assert_eq!(unpack(&bank, 1).unwrap_err(), Error::NotABank);
}

#[test]
fn asking_for_a_sound_outside_the_thirty_two_is_refused() {
    let bank = bank_holding(Voice::named("X").packed());
    assert_eq!(
        unpack(&bank, 0).unwrap_err(),
        Error::NoSuchVoice { asked: 0 }
    );
    assert_eq!(
        unpack(&bank, 33).unwrap_err(),
        Error::NoSuchVoice { asked: 33 }
    );
    assert!(unpack(&bank, 1).is_ok());
    assert!(unpack(&bank, VOICES).is_ok());
}

/// Each refusal's words are a clause the caller sets in its own sentence, naming what was wrong.
#[test]
fn each_refusal_says_what_was_wrong_in_words() {
    for (error, said) in [
        (
            Error::WrongSize { found: 10 },
            "not a DX7 32-voice bank (10 bytes; expected 4104)",
        ),
        (
            Error::NotABank,
            "not a DX7 32-voice bank (unrecognised SysEx header)",
        ),
        (
            Error::NoSuchVoice { asked: 33 },
            "a bank holds voices 1 to 32, and 33 was asked for",
        ),
        (
            Error::NoSuchAlgorithm { asked: 33 },
            "the voice names algorithm 33, and there are 1 to 32",
        ),
    ] {
        assert_eq!(error.to_string(), said);
    }
}

/// The algorithm and the feedback are read from their own bytes, at every combination of the two.
/// They are one byte apart, and reading them one byte out fails silently, with operators simply
/// not sounding.
#[test]
fn the_algorithm_and_the_feedback_are_read_from_their_own_bytes() {
    for algorithm in 1..=32u8 {
        for feedback in 0..=7u8 {
            let bank = bank_holding(
                Voice {
                    algorithm,
                    feedback,
                    ..Voice::named("X")
                }
                .packed(),
            );
            let sound = unpack(&bank, 1).expect("a well-formed bank reads");
            assert_eq!(
                sound.algorithm, algorithm,
                "algorithm {algorithm} with feedback {feedback} read back wrongly"
            );
            assert_eq!(
                sound.feedback, feedback,
                "feedback {feedback} in algorithm {algorithm} read back wrongly"
            );
        }
    }
}

/// Imported operators are numbered 1 to 6 as on the DX7. The file stores operator 6 first, and
/// getting that backwards silently mirrors every patch; one operator at full output and the rest
/// silent catches it.
#[test]
fn the_operators_come_back_in_the_order_a_person_numbers_them() {
    for loud in 1..=OPERATORS {
        let mut output = [0u8; OPERATORS];
        output[loud - 1] = 99;
        let patch = converted(&Voice {
            algorithm: 32,
            output,
            ..Voice::named("X")
        });
        for which in 1..=OPERATORS {
            let level = patch.operators[which - 1].level.get();
            if which == loud {
                assert!(
                    (level - 1.0).abs() < 1e-9,
                    "operator {which} should be at full level and is at {level}"
                );
            } else {
                assert!(
                    level.abs() < 1e-9,
                    "operator {which} should be silent and is at {level}"
                );
            }
        }
    }
}

/// A fixed-frequency operator is read at the frequency the DX7 gives it, here 10 Hz at coarse 1
/// and fine 0, and the other operators stay ratio operators.
///
/// The frequency comes from the coarse setting's lowest two bits as a power of ten and the fine
/// setting as a hundredth of the next decade, as measured against the reference renderer's output
/// on 2026-08-15.
#[test]
fn a_fixed_pitch_operator_is_read_at_the_pitch_it_names() {
    use phaisor_engine::op::Tuning;
    let mut fixed = [false; OPERATORS];
    fixed[2] = true; // operator 3
    let bank = bank_holding(
        Voice {
            fixed,
            ..Voice::named("X")
        }
        .packed(),
    );
    let sound = unpack(&bank, 1).expect("it still unpacks");
    assert_eq!(operators_with_fixed_pitch(&sound), vec![3]);

    let patch = import(&bank, 1).expect("a voice with a fixed operator imports");
    let Tuning::Fixed { at: frequency, .. } = patch.operators[2].tuning else {
        panic!(
            "operator 3 should be at a fixed pitch and is {:?}",
            patch.operators[2].tuning
        );
    };
    // The bank this test builds sets coarse to 1 and fine to 0, so 10 Hz.
    assert!(
        (frequency.get() - 10.0).abs() < 1e-9,
        "a fixed operator at coarse 1 and fine 0 should sound at 10 Hz, and gave {}",
        frequency.get()
    );

    // Every other operator is still a ratio operator.
    for (which, operator) in patch.operators.iter().enumerate() {
        if which == 2 {
            continue;
        }
        assert!(
            operator.tuning.ratio().is_some(),
            "operator {} should still follow the note",
            which + 1
        );
    }
}

/// Every value of the algorithm byte, 0 to 255, reads as algorithm `(byte & 0x1f) + 1` and
/// imports: the field is five bits and there are exactly thirty-two algorithms, so every value
/// names one and the bits above are ignored.
#[test]
fn the_bits_above_the_algorithm_number_are_ignored() {
    for raw in 0..=255u8 {
        let mut sound = Voice::named("X").packed();
        sound[110] = raw;
        let bank = bank_holding(sound);
        let read = unpack(&bank, 1).expect("a well-formed bank reads");
        assert_eq!(
            read.algorithm,
            (raw & 0x1f) + 1,
            "byte {raw} should name algorithm {}",
            (raw & 0x1f) + 1
        );
        assert!(import(&bank, 1).is_ok(), "byte {raw} should still convert");
    }
}

/// A voice naming an algorithm outside 1 to 32 is refused, saying which, rather than stopping the
/// program.
///
/// `unpack` masks the stored byte, so a voice read from a bank always names one of the thirty-two.
/// The unpacked voice's fields are public, though, so a caller can build or change one, and the
/// conversion's signature accepts it.
#[test]
fn an_algorithm_outside_the_thirty_two_is_refused_rather_than_stopping_the_program() {
    let bank = bank_holding(Voice::named("X").packed());
    let read = unpack(&bank, 1).expect("a well-formed bank reads");
    for algorithm in [0, 33, 255] {
        let sound = Unpacked { algorithm, ..read };
        for (route, converted) in [
            (
                "into_patch",
                std::panic::catch_unwind(|| into_patch(&sound).map(|_| ())),
            ),
            (
                "under_the_dx7s_rule",
                std::panic::catch_unwind(|| under_the_dx7s_rule(&sound).map(|_| ())),
            ),
        ] {
            assert_eq!(
                converted.unwrap_or_else(|_| panic!("{route} stopped at algorithm {algorithm}")),
                Err(Error::NoSuchAlgorithm { asked: algorithm }),
                "{route} must refuse algorithm {algorithm}"
            );
        }
    }
    for algorithm in 1..=32 {
        assert!(
            into_patch(&Unpacked { algorithm, ..read }).is_ok(),
            "algorithm {algorithm} converts"
        );
    }
}

#[test]
fn the_name_comes_back_without_its_padding() {
    let bank = bank_holding(Voice::named("BRASS").packed());
    let sound = unpack(&bank, 1).expect("a well-formed bank reads");
    assert_eq!(name_of(&sound), "BRASS");
}

/// Feedback goes on the operator the algorithm puts the feedback loop on, and nowhere else, in all
/// thirty-two algorithms.
#[test]
fn feedback_lands_on_the_operator_the_algorithm_names() {
    for algorithm in 1..=32u8 {
        let patch = converted(&Voice {
            algorithm,
            feedback: 7,
            ..Voice::named("X")
        });
        let carrying = feedback_carrier(algorithm);
        for which in Operator::ALL {
            let amount = patch.operators[which.index()].feedback.get();
            if which == carrying {
                assert!(
                    amount > 0.0,
                    "algorithm {algorithm} puts feedback on operator {which} and it has none"
                );
            } else {
                assert!(
                    amount.abs() < 1e-12,
                    "algorithm {algorithm} gave operator {which} feedback it should not have"
                );
            }
        }
    }
}

/// A feedback operator's own output level is part of its loop gain, in all thirty-two algorithms.
///
/// The DX7 computes one gain-scaled value per operator and passes the same value both to the
/// operators it modulates and to its own feedback path, where the feedback setting is a bit shift
/// on that value. So two patches with the same feedback setting but different output levels on the
/// feedback operator have different loop gains; ignoring this renders patches such as
/// `CHIME-STRG` 3.66 octaves too bright.
///
/// The test names no constant. It asserts the relationship: lowering the output level strictly
/// lowers the feedback, and the ratio of feedback to the operator's Modulation does not change with
/// the output level. An importer that ignores the output level fails the first assertion.
#[test]
fn a_feedback_operators_own_output_level_is_part_of_its_loop_gain() {
    for algorithm in 1..=32u8 {
        let carrying = feedback_carrier(algorithm);
        let slot = carrying.index();
        let voice = Voice {
            algorithm,
            feedback: 7,
            ..Voice::named("X")
        };
        let at_full = converted(&voice);
        let mut quieter_levels = [99u8; OPERATORS];
        quieter_levels[slot] = 70;
        let quieter = converted(&Voice {
            output: quieter_levels,
            ..voice
        });

        let full_feedback = at_full.operators[slot].feedback.get();
        let quiet_feedback = quieter.operators[slot].feedback.get();
        assert!(
            quiet_feedback < full_feedback,
            "algorithm {algorithm}: dropping operator {carrying}'s output level from 99 to 70 left \
             its feedback at {quiet_feedback} against {full_feedback} — the operator's own \
             output level is not reaching its loop gain"
        );

        // The same setting, so the ratio to the operator's own Modulation must be the same.
        let full_ratio = full_feedback / at_full.operators[slot].amount.get();
        let quiet_ratio = quiet_feedback / quieter.operators[slot].amount.get();
        assert!(
            (full_ratio - quiet_ratio).abs() < 1e-12,
            "algorithm {algorithm}: one feedback setting gave two different ratios to the \
             operator's own Modulation, {full_ratio} at full output level and {quiet_ratio} at 70"
        );
    }
}

/// At full output level the feedback settings 1 to 7 give strictly increasing amounts, so all eight
/// are reachable and distinct, and an operator at output level 0 feeds back nothing.
///
/// Feedback is multiplied by the feedback operator's Modulation, which the measured table holds at
/// very small values for low output levels (exactly 0 below 9), so a low-level operator gets little
/// or no feedback whatever the setting. That matches the DX7: of the 1,115 factory voices that use
/// feedback, fifteen have the feedback operator at output level 35 or below; several are at level
/// 0, where no feedback is the only right answer, and of the eight with a non-silent operator,
/// seven render within 0.3 octaves of the reference renderer, whose own gain is tiny there too.
#[test]
fn every_feedback_setting_is_reachable_and_a_silent_operator_feeds_back_nothing() {
    let algorithm = 1u8;
    let slot = feedback_carrier(algorithm).index();

    let mut previous = 0.0;
    for step in 1..=7u8 {
        let patch = converted(&Voice {
            algorithm,
            feedback: step,
            ..Voice::named("X")
        });
        let amount = patch.operators[slot].feedback.get();
        assert!(
            amount > previous,
            "at full output level feedback setting {step} gave {amount}, not more than setting \
             {}'s {previous} — the eight settings must stay distinct and increasing or some of \
             them are unreachable",
            step - 1
        );
        previous = amount;
    }

    // An operator at output level 0 produces nothing, so it feeds nothing back; this is correct
    // behaviour, not a defect.
    let mut silent = [99u8; OPERATORS];
    silent[slot] = 0;
    let patch = converted(&Voice {
        algorithm,
        feedback: 7,
        output: silent,
        ..Voice::named("X")
    });
    assert!(
        patch.operators[slot].feedback.get().abs() < 1e-12,
        "an operator at output level 0 emits nothing, so it must feed back nothing, and it fed \
         back {}",
        patch.operators[slot].feedback.get()
    );
}

/// Feedback 0 in the voice means no feedback on any operator of the patch, in all thirty-two
/// algorithms.
#[test]
fn a_sound_with_no_feedback_gets_none() {
    for algorithm in 1..=32u8 {
        let patch = converted(&Voice {
            algorithm,
            ..Voice::named("X")
        });
        for setting in &patch.operators {
            assert!(setting.feedback.get().abs() < 1e-12);
        }
    }
}

/// An imported patch is routed exactly as the algorithm it names, checked against the engine's own
/// thirty-two algorithms rather than a copy made here, with feedback on as well as off.
#[test]
fn an_imported_sound_is_wired_as_its_algorithm_is_wired() {
    for algorithm in 1..=32u8 {
        for feedback in [0, 7] {
            let patch = converted(&Voice {
                algorithm,
                feedback,
                ..Voice::named("X")
            });
            let expected = phaisor_engine::graph::classic(algorithm).expect("thirty-two exist");
            assert_eq!(
                patch.algorithm, expected,
                "algorithm {algorithm} with feedback {feedback} imported as different wiring"
            );
        }
    }
}

/// A higher envelope rate never gives a longer segment, over the whole range from 0 to 99.
#[test]
fn a_faster_envelope_rate_is_always_a_shorter_time() {
    let mut previous = f64::INFINITY;
    for rate in 0..=99u8 {
        let mut sound = Voice::named("X").packed();
        // Operator 1 is stored last, and its first rate is the first byte of its block.
        sound[5 * PER_OPERATOR] = rate;
        let patch = import(&bank_holding(sound), 1).expect("a well-formed sound converts");
        let setting = patch.operators[0].envelope.rates[0];
        let seconds = phaisor_engine::op::seconds_between(
            phaisor_engine::wave::Unit::new(0.0).expect("nothing is a real level"),
            phaisor_engine::wave::Unit::new(1.0).expect("full is a real level"),
            setting,
        );
        assert!(
            seconds <= previous + 1e-12,
            "rate {rate} gave {seconds} seconds, longer than the slower rate before it"
        );
        previous = seconds;
    }
}

/// Rate scaling is imported per operator, at every setting from 0 to 7.
///
/// It shares a byte with detune, so this also checks, at detune 0, 7 and 14, that the two do not
/// read each other's bits: that mistake would be silent, both being small numbers that still give a
/// playable patch.
#[test]
fn an_imported_sound_keeps_how_much_it_speeds_up_towards_the_top() {
    use phaisor_engine::op::RateScaling;

    for setting in 0..=7u8 {
        for detune in [0u8, 7, 14] {
            let mut sound = Voice::named("X").packed();
            for stored in 0..OPERATORS {
                // The byte that packs both, byte 12 of each operator's seventeen. The operators'
                // settings count down from the one under test, stopping at 0, so that a reader
                // taking one operator's value for all six fails here.
                let mine = setting.saturating_sub(small(stored));
                sound[stored * PER_OPERATOR + 12] = mine | (detune << 3);
            }
            let patch = import(&bank_holding(sound), 1).expect("a well-formed sound converts");
            for which in 0..OPERATORS {
                // Operator 1 is stored last, so the stored position of operator `which`, counting
                // from 0, is its mirror.
                let stored = OPERATORS - 1 - which;
                let expected = setting.saturating_sub(small(stored));
                assert_eq!(
                    patch.operators[which].envelope.scaling,
                    RateScaling::new(expected).expect("0 to 7 are the settings there are"),
                    "operator {} of a sound set to {setting} with detune {detune}",
                    which + 1
                );
            }
        }
    }
}

/// Every segment of an imported envelope, at every rate from 0 to 99, lasts at least the shortest
/// segment the engine allows, so an import cannot reintroduce the click that floor prevents.
///
/// The engine owns the floor and applies it to whatever it is given, so this asserts that an
/// import cannot get past it: however fast a rate the voice asks for, the segment the engine plays
/// is at or above the floor.
#[test]
fn every_imported_envelope_segment_is_at_or_above_the_shortest_this_engine_allows() {
    use phaisor_engine::op::seconds_between;
    use phaisor_engine::wave::Unit;
    let level = |value: f64| Unit::new(value).expect("a real level");
    for rate in 0..=99u8 {
        let mut sound = Voice::named("X").packed();
        for offset in 0..4 {
            sound[5 * PER_OPERATOR + offset] = rate;
        }
        let patch = import(&bank_holding(sound), 1).expect("a well-formed sound converts");
        let envelope = patch.operators[0].envelope;
        for (name, which) in [
            ("first", 0usize),
            ("second", 1),
            ("third", 2),
            ("fourth", 3),
        ] {
            let from = if which == 0 {
                level(0.0)
            } else {
                envelope.levels[which - 1]
            };
            let to = envelope.levels[which];
            if from == to {
                continue;
            }
            let seconds = seconds_between(from, to, envelope.rates[which]);
            // The envelope's own floor, one DX7 envelope block, not the guard ramp at note end:
            // the two are separate, so that the attack can match the DX7's without moving the
            // guard ramp.
            let floor = phaisor_engine::op::SHORTEST_SEGMENT;
            assert!(
                seconds >= floor - 1e-12,
                "rate {rate} gave a {name} segment of {seconds} seconds, under the floor of \
                 {floor}"
            );
        }
    }
}

/// The envelope level table the importer uses agrees with the one the engine's tests hold, at all
/// hundred settings.
///
/// They are separate copies on purpose, because the engine may not depend on this crate and a
/// crate's tests cannot reach another crate's tests. Separate copies drift, so this fails if they
/// do; the table is therefore written twice by design.
#[test]
fn the_two_level_tables_agree() {
    // In sixteenths of an octave of amplitude (3/8 dB), as the DX7 stores them: the same
    // measurement the engine's tests hold, read the other way round.
    const SIXTEENTHS: [u16; 100] = [
        1, 1, 4, 12, 20, 28, 32, 36, 40, 44, //
        48, 52, 56, 60, 64, 68, 72, 72, 76, 80, //
        84, 84, 88, 88, 92, 92, 96, 96, 100, 100, //
        104, 104, 108, 108, 112, 112, 116, 116, 120, 120, //
        124, 124, 128, 128, 132, 132, 136, 136, 140, 140, //
        144, 144, 148, 148, 152, 152, 156, 156, 160, 160, //
        164, 164, 168, 168, 172, 172, 176, 176, 180, 180, //
        184, 184, 188, 188, 192, 192, 196, 196, 200, 200, //
        204, 204, 208, 208, 212, 212, 216, 216, 220, 220, //
        224, 224, 228, 228, 232, 232, 236, 236, 240, 240, //
    ];
    for setting in 0..=99u8 {
        let mut sound = Voice::named("X").packed();
        // Operator 1 is stored last; its four levels follow its four rates.
        sound[5 * PER_OPERATOR + 4] = setting;
        let patch = import(&bank_holding(sound), 1).expect("a well-formed sound converts");
        let theirs = patch.operators[0].envelope.levels[0].get();
        let ours = (f64::from(SIXTEENTHS[usize::from(setting)]) / 16.0 - 15.0).exp2();
        assert!(
            (ours - theirs).abs() <= theirs * 1e-9,
            "level {setting} came out as {theirs} here and {ours} in the engine's own table"
        );
    }
}

/// Velocity sensitivity is imported per operator, at every setting from 0 to 7.
///
/// It shares a byte with amplitude modulation sensitivity, so this also checks, at every amplitude
/// modulation sensitivity, that the two do not read each other's bits: that mistake would be
/// silent, both being small numbers that still give a playable patch.
#[test]
fn an_imported_sound_keeps_its_velocity_sensitivity() {
    use phaisor_engine::op::VelocitySensitivity;

    for setting in 0..=7u8 {
        for ams in 0..=3u8 {
            let mut sound = Voice::named("X").packed();
            for stored in 0..OPERATORS {
                // Byte 13 of each operator's seventeen. The operators' settings count down from the
                // one under test, stopping at 0, so that a reader taking one operator's value for
                // all six fails here.
                let mine = setting.saturating_sub(small(stored));
                sound[stored * PER_OPERATOR + 13] = (mine << 2) | ams;
            }
            let patch = import(&bank_holding(sound), 1).expect("a well-formed sound converts");
            for which in 0..OPERATORS {
                let stored = OPERATORS - 1 - which;
                let expected = setting.saturating_sub(small(stored));
                assert_eq!(
                    patch.operators[which].velocity,
                    VelocitySensitivity::new(expected).expect("0 to 7 are the settings"),
                    "operator {} of a sound set to {setting} with amplitude modulation \
                     sensitivity {ams}",
                    which + 1
                );
            }
        }
    }
}

/// The file stores operator 6 first and operator 1 last, and that is the order the importer reads
/// the operators in.
///
/// It states the main trap of the format as something a test checks rather than a comment.
#[test]
fn the_stored_order_is_the_one_the_importer_reads() {
    assert_eq!(storage_order(), [6, 5, 4, 3, 2, 1]);

    // And it is the order the importer reads, not only what this function says: one operator at
    // full output at each stored position in turn, checked against the operator number.
    for (position, operator) in storage_order().iter().enumerate() {
        let mut sound = Voice {
            algorithm: 32,
            output: [0; OPERATORS],
            ..Voice::named("X")
        }
        .packed();
        sound[position * PER_OPERATOR + 14] = 99; // the output level of the operator stored here
        let patch = import(&bank_holding(sound), 1).expect("a well-formed sound converts");
        let loud: Vec<usize> = (0..OPERATORS)
            .filter(|which| patch.operators[*which].level.get() > 0.5)
            .map(|which| which + 1)
            .collect();
        assert_eq!(
            loud,
            vec![*operator],
            "the operator stored at position {position} should be operator {operator}"
        );
    }
}

/// Transpose is imported as `setting - 24` semitones over its whole range, 0 to 48, and the
/// unpacked form keeps the DX7's numbering.
///
/// Measured against the reference renderer at nine settings on three factory voices on
/// 2026-08-15, agreeing to within a tenth of a semitone. 43.5% of the voices in the collection of
/// 41 DX7 banks (1,312 patches) set a transpose, and all four factory basses are an octave down.
#[test]
fn the_whole_sound_shift_is_read_as_semitones_either_side_of_nought() {
    for setting in 0..=48u8 {
        let mut sound = Voice::named("X").packed();
        sound[117] = setting;
        let bank = bank_holding(sound);
        let read = unpack(&bank, 1).expect("a well-formed bank reads");
        assert_eq!(
            read.transpose, setting,
            "the unpacked form keeps the DX7's own numbering"
        );

        let patch = import(&bank, 1).expect("a sound with a transpose still loads");
        let expected = i8::try_from(i16::from(setting) - 24).expect("within a byte");
        assert_eq!(
            patch.transpose.get(),
            expected,
            "setting {setting} should be {expected} semitones from 0"
        );
    }
}

/// A transpose byte above 48 (49, 90 and 127 are tried) is clamped to 48, two octaves up, rather
/// than applied.
///
/// The field is seven bits wide and the range is 0 to 48, so a damaged byte can name a transpose of
/// four octaves. No voice in the DX7 bank collection does; this asserts what happens if one did.
#[test]
fn a_shift_beyond_the_range_is_held_at_the_top() {
    for setting in [49u8, 90, 127] {
        let mut sound = Voice::named("X").packed();
        sound[117] = setting;
        let patch = import(&bank_holding(sound), 1).expect("it still loads");
        assert_eq!(
            patch.transpose.get(),
            24,
            "a byte of {setting} should be held at two octaves up, not obeyed"
        );
    }
}

/// Keyboard level scaling, which the importer carries, is not reported as lost: the imported patch
/// carries it, and no report line mentions "across the keyboard".
///
/// The report of what an import could not honour is written in one place and the importing in
/// another, so nothing fails when the two disagree. This pairs the two accounts for keyboard level
/// scaling; either half alone passes while the pair is wrong.
#[test]
fn a_setting_that_is_honoured_is_not_reported_as_thrown_away() {
    use phaisor_engine::op::ScalingDepth;

    // A voice whose operator 1 has keyboard level scaling: a break point part-way up the keyboard
    // and depth on both sides of it. Operator 1 is the sixth stored; within an operator, byte 8 is
    // the break point and bytes 9 and 10 the left and right depths.
    let mut sound = Voice::named("SCALED").packed();
    let first_operator_starts = (OPERATORS - 1) * PER_OPERATOR;
    sound[first_operator_starts + 8] = 40;
    sound[first_operator_starts + 9] = 60;
    sound[first_operator_starts + 10] = 45;
    let bank = bank_holding(sound);

    // First half: the setting reaches the imported patch.
    let imported = import(&bank, 1).expect("a sound built here imports");
    let carried = imported
        .operators
        .iter()
        .filter(|operator| {
            operator.level_scaling.left != ScalingDepth::NONE
                || operator.level_scaling.right != ScalingDepth::NONE
        })
        .count();
    assert!(
        carried > 0,
        "the sound was built with keyboard level scaling and no operator carries it"
    );

    // Second half: the report does not call it lost.
    let lost = what_was_lost(&unpack(&bank, 1).expect("a bank built here can be read"));
    for item in &lost {
        println!("reported: {}", item.what);
    }
    assert!(
        !lost
            .iter()
            .any(|item| item.what.contains("across the keyboard")),
        "the list says keyboard level scaling is not honoured, and {carried} operator(s) of this \
         sound honour it — the two accounts have parted company again"
    );
}

/// The rate from which the import report calls a voice's envelope rates approximated is the rate
/// from which the engine lengthens a full rise or a full fall, and the report says so for a voice
/// exactly where one of its rates is among them.
///
/// At its natural length a full rise and a full fall both shorten in proportion as the rate rises,
/// so the ratio of their durations is the same at every rate the engine plays as the DX7 does, and
/// moves at the first rate where either is lengthened. Every rate is checked, so the report's
/// threshold cannot drift from the engine's. Then every rate is given, in each of the four places
/// in turn, to one operator of a voice whose other rates are all 0, and the report is read: a
/// report that compared the rates with the threshold in another way fails here.
#[test]
fn the_fastest_rates_reported_are_those_the_engine_lengthens() {
    use phaisor_engine::op::{Rate, seconds_between};
    use phaisor_engine::wave::Unit;

    let (silence, full) = (
        Unit::new(0.0).expect("silence is a level"),
        Unit::new(1.0).expect("full is a level"),
    );
    let rise_over_fall = |rate: u8| {
        let rate = Rate::new(rate).expect("0 to 99 are rates");
        seconds_between(silence, full, rate) / seconds_between(full, silence, rate)
    };
    let natural = rise_over_fall(0);
    let lengthened: Vec<u8> = (0..=99)
        .filter(|rate| (rise_over_fall(*rate) / natural - 1.0).abs() > 1e-9)
        .collect();
    assert_eq!(
        lengthened,
        (super::losses::FASTER_THAN_THE_FLOOR..=99).collect::<Vec<u8>>(),
        "the engine lengthens a full segment from another rate than the import report says"
    );

    let mut slow = unpack(&bank_holding(Voice::named("RATES").packed()), 1)
        .expect("a voice built here unpacks");
    for operator in &mut slow.operators {
        operator.rates = [0; 4];
    }
    let reports_fast_rates = |sound: &Unpacked| {
        what_was_lost(sound)
            .iter()
            .any(|item| item.what.contains("fastest envelope rates"))
    };
    assert!(
        !reports_fast_rates(&slow),
        "a voice with every rate at 0 is reported as using the fastest rates"
    );
    for place in 0..4 {
        let reported: Vec<u8> = (0..=99)
            .filter(|rate| {
                let mut sound = slow;
                sound.operators[OPERATORS - 1].rates[place] = *rate;
                reports_fast_rates(&sound)
            })
            .collect();
        assert_eq!(
            reported,
            lengthened,
            "with rate {} of operator 1 set, the report names the fastest rates at other rates \
             than the engine lengthens",
            place + 1
        );
    }
}

/// `headroom_for` gives the DX7's own headroom, `127 - scaled output level`, to the unit, at every
/// output level and every Vel sens, both for a raw level and for an imported, quantised one.
///
/// If the two disagreed, an imported patch's keyboard level scaling would differ from the DX7's.
/// The DX7's arithmetic is written out here rather than called: a test that called the same
/// function twice would pass whatever it did.
///
/// An operator's Level includes what its Vel sens adds at maximum velocity, while the DX7 clamps
/// level plus keyboard level scaling at its ceiling before velocity is applied. So the headroom is
/// computed from the Level less that raise, and an operator at full output with keyboard level
/// scaling that would raise it gets no more than the DX7 gives it, at any Vel sens.
#[test]
fn the_headroom_rule_is_the_imports_own_rule() {
    use phaisor_engine::op::{Velocity, VelocitySensitivity};
    use phaisor_engine::render::Level;
    for output in 0..=99u8 {
        let dx7s = 127u8.saturating_sub(scaled_output(output));
        for setting in 0..=7u8 {
            let velocity = VelocitySensitivity::new(setting).expect("0 to 7 are the settings");
            let strength = loudness_of(output) * velocity.dx7_gain_at(Velocity::MAX);
            let given = headroom_for(strength, velocity);
            assert_eq!(
                dx7s, given,
                "output level {output} at Vel sens {setting} is written at a level of \
                 {strength}, where the DX7 gives a headroom of {dx7s} and this rule gives {given}"
            );
            let mut operator = crate::OperatorSetting::unused();
            operator.level =
                Level::new(loudness_of(output)).expect("a DX7 output level is a level");
            operator.velocity = velocity;
            let imported = raised_to_full_velocity(operator);
            let held = headroom_for(imported.level.get(), velocity);
            assert_eq!(
                dx7s,
                held,
                "output level {output} at Vel sens {setting}, imported and held on the Level \
                 dial's steps at {}, gives a headroom of {held} where the DX7 gives {dx7s}",
                imported.level.get()
            );
        }
    }
    println!(
        "all 100 output levels at all eight Vel sens settings give the same headroom by both routes"
    );
}

/// An operator at full output has headroom 0, headroom never falls as the level falls, and an
/// operator at half amplitude has headroom 8.
///
/// Headroom 0 is correct for an operator at full output, so a rule that gave every operator 0
/// would look right for any single value; this test checks that it grows as the level falls.
#[test]
fn room_above_a_part_grows_as_it_is_written_quieter() {
    use phaisor_engine::op::VelocitySensitivity;
    let headroom_for = |level: f64| headroom_for(level, VelocitySensitivity::NONE);
    assert_eq!(
        headroom_for(1.0),
        0,
        "an operator at full output cannot be made louder, on this instrument or on the DX7"
    );
    let mut before = 0;
    for level in [1.0, 0.5, 0.25, 0.125, 0.01, 0.001] {
        let room = headroom_for(level);
        assert!(
            room >= before,
            "an operator at {level} has {room} of headroom where a louder one had {before}"
        );
        before = room;
    }
    // Eight of the DX7's level units are a factor of two, so an operator at half amplitude is
    // exactly one factor of two below full and has headroom 8.
    assert_eq!(
        headroom_for(0.5),
        8,
        "half amplitude is one factor of two below full, which is eight of the DX7's units"
    );
}

/// An imported operator's output level follows the DX7's exponential scale, not a linear one.
///
/// A linear mapping, `level / 99`, puts output level 20 at a fifth of full output where the DX7
/// puts it near a thousandth, a 45 dB error. Every figure below is read from the reference
/// renderer and recorded in `docs/reference/dx7-comparison.md`; a linear mapping fails by orders of
/// magnitude.
#[test]
fn loudness_follows_the_reference_scale() {
    // Output level, and the amplitude the reference renderer gives it, relative to full output.
    let measured = [
        (99u8, 1.0_f64),
        (91, 0.500_000),
        (83, 0.250_000),
        (75, 0.125_000),
        (67, 0.062_500),
        (51, 0.015_625),
        (35, 0.003_906_25),
        (20, 0.001_064_95),
        (10, 0.000_244_14),
    ];
    for (level, want) in measured {
        let got = loudness_of(level);
        let relative = (got - want).abs() / want;
        assert!(
            relative < 0.01,
            "output level {level} should be heard at {want} of full and is heard at {got}"
        );
    }

    // The scale itself: eight steps is a factor of two (6 dB), from level 20 to 99.
    for level in 20..=91u8 {
        let here = loudness_of(level);
        let eight_louder = loudness_of(level + 8);
        let ratio = eight_louder / here;
        assert!(
            (ratio - 2.0).abs() < 0.001,
            "eight units above {level} should be twice as loud, and is {ratio} times"
        );
    }

    // Output level 0 is silence here, where the DX7 floors at about -90 dB, which is inaudible.
    assert!(
        loudness_of(0) == 0.0,
        "output level 0 means silence in this instrument"
    );

    // A linear mapping fails this by more than a factor of 100 at level 20.
    let straight = f64::from(20u8) / 99.0;
    assert!(
        straight / loudness_of(20) > 100.0,
        "the straight line this replaced should be wildly louder at level 20, or this test is \
         not pinning what it claims"
    );
}

/// The imported patch carries the oscillator key sync the packed voice holds, in every voice of
/// `bank`; returns how many voices had it on and how many off. `name` names the bank in a failure.
///
/// The imported patch is checked against the unpacked voice, so that a bit read into the wrong
/// field would fail rather than agree with itself.
fn osc_key_sync_as_packed(name: &str, bank: &[u8]) -> (usize, usize) {
    let (mut on, mut off) = (0, 0);
    every_voice_of(bank, &mut |voice, unpacked, patch| {
        assert_eq!(
            patch.osc_key_sync, unpacked.osc_key_sync,
            "{name} voice {voice}: the imported sound must carry what the packed voice said"
        );
        if unpacked.osc_key_sync {
            on += 1;
        } else {
            off += 1;
        }
    });
    (on, off)
}

/// An imported patch takes oscillator key sync from the voice, byte 111 bit 3, rather than from a
/// default, in both states and beside every feedback setting, which shares its byte.
///
/// Story `ST.TONE.09`, criterion 6.
#[test]
fn an_imported_sound_reads_its_osc_key_sync() {
    let mut voices = Vec::new();
    for feedback in 0..=7u8 {
        for sync in [false, true] {
            let mut sound = Voice {
                feedback,
                ..Voice::named("SYNC")
            }
            .packed();
            sound[111] = feedback | (u8::from(sync) << 3);
            voices.push(sound);
        }
    }
    let bank = bank_of(&voices);
    for (at, sound) in voices.iter().enumerate() {
        let patch = import(&bank, at + 1).expect("a voice built here imports");
        assert_eq!(
            patch.osc_key_sync,
            sound[111] & 0x08 != 0,
            "voice {}: oscillator key sync must be read from bit 3 of byte 111",
            at + 1
        );
    }
    let (on, off) = osc_key_sync_as_packed("the bank built here", &bank);
    assert!(on > 0 && off > 0, "{on} on and {off} off");
    let (on, off) = osc_key_sync_as_packed("the varied bank", &varied_bank());
    assert!(
        on > 0 && off > 0,
        "the varied bank must hold voices in both states: {on} on and {off} off"
    );
}

/// [`an_imported_sound_reads_its_osc_key_sync`], over every voice of every bank in the DX7 bank
/// collection, which holds voices in both states.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn an_imported_sound_in_the_dx7_collection_reads_its_osc_key_sync() {
    let banks = the_dx7_collection();
    let (mut on, mut off) = (0, 0);
    for bank in &banks {
        let Ok(bytes) = std::fs::read(bank) else {
            continue;
        };
        let (here_on, here_off) = osc_key_sync_as_packed(&bank.display().to_string(), &bytes);
        on += here_on;
        off += here_off;
    }
    assert!(
        on > 0 && off > 0,
        "the collection must hold sounds in both states for this to have checked both: {on} on \
         and {off} off"
    );
    println!(
        "{} sounds across {} banks: {on} with oscillator key sync on, {off} with it off",
        on + off,
        banks.len()
    );
}

/// A fixed-frequency operator's upward detune is carried, and the import report does not call it
/// dropped.
///
/// The importer carries that detune (`tuning_of` builds `Tuning::Fixed` with it), so a report line
/// saying the operator is left undetuned would tell the player something false.
#[test]
fn an_upward_detune_on_a_fixed_frequency_operator_is_not_reported_as_dropped() {
    use phaisor_engine::op::Tuning;

    let mut fixed = [false; OPERATORS];
    fixed[0] = true;
    let mut sound = Voice {
        fixed,
        ..Voice::named("FIXED")
    }
    .packed();
    // Operator 1 is stored last; its detune is bits 3 to 6 of byte 12 of its 17, 7 being none.
    sound[(OPERATORS - 1) * PER_OPERATOR + 12] = 10 << 3;
    let bank = bank_holding(sound);

    let patch = import(&bank, 1).expect("a bank built here can be imported");
    let Tuning::Fixed { detune, .. } = patch.operators[0].tuning else {
        panic!(
            "operator 1 should be at a fixed pitch and is {:?}",
            patch.operators[0].tuning
        );
    };
    assert_eq!(
        detune.get(),
        3,
        "detune 10 is three steps above none, and the importer must carry it"
    );

    let lost = what_was_lost(&unpack(&bank, 1).expect("a bank built here can be read"));
    assert!(
        lost.iter()
            .all(|item| !item.what.contains("detuned upward")),
        "the importer carries a fixed-frequency operator's detune, so the report must not say it \
         is left where it is: {lost:?}"
    );
}

/// The import report names the LFO's restart differences from the DX7 hardware only where they
/// apply.
///
/// The DX7 hardware and this instrument both have one LFO for all voices, and with key sync off
/// both run it freely. In poly mode the hardware restarts the LFO at every note-on when key sync
/// is on, and the LFO delay at every note-on whatever key sync is set to; this instrument restarts
/// both only at the first note of a phrase (`ST.TONE.07` criterion 7). Dexed behaves as this
/// instrument does.
#[test]
fn the_lfo_restart_differences_are_reported_only_where_they_apply() {
    let with_lfo = |sync: bool, delay: u8, depth: u8| {
        let mut sound = Voice::named("LFO").packed();
        sound[113] = delay; // LFO delay
        sound[114] = depth; // LFO pitch modulation depth
        sound[116] = u8::from(sync); // key sync in bit 0; triangle, no pitch sensitivity
        what_was_lost(&unpack(&bank_holding(sound), 1).expect("a bank built here can be read"))
    };
    let names = |lost: &[Loss], what: &str| lost.iter().any(|item| item.what.contains(what));

    let free = with_lfo(false, 0, 20);
    assert!(
        !names(&free, "LFO key sync") && !names(&free, "LFO delay"),
        "with key sync off and no delay the LFO runs freely here as on the DX7: {free:?}"
    );
    let synced = with_lfo(true, 0, 20);
    assert!(
        names(&synced, "LFO key sync") && !names(&synced, "LFO delay"),
        "with key sync on the DX7 restarts the LFO at every note-on, which the report must name: \
         {synced:?}"
    );
    let delayed = with_lfo(false, 40, 20);
    assert!(
        names(&delayed, "LFO delay") && !names(&delayed, "LFO key sync"),
        "with a delay the DX7 restarts it at every note-on, which the report must name: {delayed:?}"
    );
    let unheard = with_lfo(true, 40, 0);
    assert!(
        !names(&unheard, "LFO key sync") && !names(&unheard, "LFO delay"),
        "with both LFO depths at zero there is no LFO to differ: {unheard:?}"
    );
}
