//! Checks run on every patch of a whole bank: the varied bank, whose voices are drawn across every
//! parameter's range, always; and the DX7 bank collection, where `PHAISOR_DX7_COLLECTION` names it.
//! Kept apart from the other tests of `CAP.UI.RUN` because each runs a bank at a time across
//! threads, and the collection's run for minutes.

use crate::run::test_support::{
    a_bank_of_the_dx7_collection, assert_plays_alike, holding, the_dx7_collection, varied_bank,
};
use phaisor_engine::op::Key;

/// Runs a check on every patch of every bank given, one bank per thread, and returns how many
/// were checked. A failing assertion in any thread fails the test and names its patch.
///
/// The banks are independent, so they run in parallel: one after another, the two checks of the
/// whole DX7 bank collection took about two minutes.
fn across(
    banks: &[(String, Vec<u8>)],
    check: impl Fn(&str, usize, phaisor_patch::Patch) + Sync,
) -> usize {
    let check = &check;
    std::thread::scope(|scope| {
        let each: Vec<_> = banks
            .iter()
            .map(|(name, bank)| {
                scope.spawn(move || {
                    let mut checked = 0_usize;
                    for voice in 1..=32 {
                        let Ok(patch) = phaisor_patch::dx7::import(bank, voice) else {
                            continue;
                        };
                        checked += 1;
                        check(name, voice, patch);
                    }
                    checked
                })
            })
            .collect();
        each.into_iter()
            .map(|bank| {
                bank.join()
                    .unwrap_or_else(|failure| std::panic::resume_unwind(failure))
            })
            .sum()
    })
}

/// The built bank of voices drawn across every parameter's range, as [`across`] takes it.
fn the_varied_bank() -> Vec<(String, Vec<u8>)> {
    vec![("the varied bank".to_owned(), varied_bank())]
}

/// Every bank of the DX7 bank collection, as [`across`] takes them.
fn every_bank_of_the_dx7_collection() -> Vec<(String, Vec<u8>)> {
    the_dx7_collection()
        .into_iter()
        .map(|path| {
            let bank = std::fs::read(&path).expect("a bank of the collection is readable");
            (path.display().to_string(), bank)
        })
        .collect()
}

/// That no audio comes out while no key has been pressed, of every patch in `banks`: each is
/// loaded, the instrument is asked for samples with no key event of any kind, and every sample
/// must be exactly zero. Returns how many patches were checked.
fn silent_with_no_key_pressed(banks: &[(String, Vec<u8>)]) -> usize {
    use phaisor_engine::render::SampleRate;
    use phaisor_io::play::{Player, Settings as PlaySettings};

    const BLOCK: usize = 512;
    const RATE: f64 = 48_000.0;
    // About a fifth of a second each. Output with no note would appear from the first block; the
    // length catches anything that takes a few blocks to build up, not a slow fault.
    const BLOCKS: u64 = 20;

    across(banks, |bank, voice, patch| {
        let state = holding(patch);
        let sound = state.voice_in_hand();
        let mut player = Player::new(
            PlaySettings {
                quality: sound.quality,
                rate: SampleRate::new(RATE).expect("a real rate"),
                largest_block: BLOCK,
            },
            &sound,
        );
        let mut block = vec![0.0; BLOCK];
        for round in 0..BLOCKS {
            player.fill_without_reading_messages(&mut block, round * BLOCK as u64);
            // Every sample exactly zero, so that a NaN anywhere in the block fails too.
            assert!(
                block.iter().all(|sample| *sample == 0.0),
                "patch {voice} of {bank} made a noise with no key ever pressed: {:?}",
                block.iter().find(|sample| **sample != 0.0)
            );
        }
    })
}

/// No audio comes out while no key has been pressed, on every patch of a bank whose voices are
/// drawn across every parameter's range.
#[test]
fn no_sound_comes_out_while_no_key_has_been_pressed() {
    let checked = silent_with_no_key_pressed(&the_varied_bank());
    assert_eq!(checked, 32, "every voice of the varied bank imports");
    println!("{checked} patches checked, every one of them silent with no key pressed");
}

/// The same, on every patch of the DX7 bank collection.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn no_sound_comes_out_of_the_dx7_collection_while_no_key_has_been_pressed() {
    let checked = silent_with_no_key_pressed(&every_bank_of_the_dx7_collection());
    assert!(
        checked > 0,
        "no patch of the collection imported, so nothing was checked"
    );
    println!("{checked} patches checked, every one of them silent with no key pressed");
}

/// A released note falls silent, and stays silent, within the release the DX7 reference gives the
/// same patch.
///
/// Checked on both `TOY PIANO` patches (one each from two ROM banks; they are different patches)
/// and on `E.PIANO 1`, each against its own figure from the reference renderer, played as the
/// reference was: middle C at velocity 100, the key held for half a second. Each is played twice:
/// with note cutoff as a new instrument opens, which ends a quiet note well before its envelopes
/// do, and with it off, when the note ends by its envelopes alone, as the reference's does. That it
/// does not stop early is covered from the other side by the audio path's tests, and the rule for
/// when a released note ends, on built patches, by the audio path's
/// `a_released_note_is_dropped_no_later_than_it_falls_silent`.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "whole sample counts of a twenty-second render at 48 kHz, exact in every type here"
)]
fn a_released_note_from_the_dx7_collection_falls_silent_within_its_own_tail() {
    use phaisor_engine::render::SampleRate;
    use phaisor_io::Events;
    use phaisor_io::notes::Message;
    use phaisor_io::play::{Player, Settings as PlaySettings};
    use phaisor_io::sound::Cutoff;

    /// A block that divides half a second at this rate, so the key is held exactly as long as the
    /// reference held it.
    const BLOCK: usize = 480;
    const RATE: f64 = 48_000.0;
    /// Each patch, with how long the reference renderer's note sounds after the key comes up: the
    /// time from the release to the end of its last sample that is not exactly zero. Measured on
    /// 2026-12-04 at 44.1 kHz with `render <bank> <voice> 60 100 0.5 25 <file>`, the reference
    /// renderer built on 2026-12-02, as 3.3937, 3.4097 and 0.6799 s.
    const REFERENCE_TAILS: [(&str, usize, &str, f64); 3] = [
        ("ROM1/ROM1B.syx", 8, "TOY PIANO", 3.394),
        ("ROM3/ROM3B.syx", 20, "TOY PIANO", 3.410),
        ("ROM1/ROM1A.syx", 11, "E.PIANO 1", 0.680),
    ];
    /// How much longer than the reference's note this instrument's may sound, as a share of the
    /// reference's tail: a twentieth.
    ///
    /// The two renderers run at different rates and step their envelopes at different moments, so
    /// a note's last sample does not land on the same instant. With note cutoff off, the largest
    /// difference measured on 2026-12-04 was 0.018 s longer than the reference's 3.394 s, about
    /// half a per cent, on the first `TOY PIANO`. A twentieth leaves ten times that for the
    /// difference between the renderers, and is still far short of a note held open past its own
    /// patch's tail, which is what this test exists to catch.
    const MARGIN: f64 = 0.05;

    for (bank, voice, name, reference) in REFERENCE_TAILS {
        let bytes = a_bank_of_the_dx7_collection(bank);
        let patch = phaisor_patch::dx7::import(&bytes, voice).expect("a factory bank imports");
        let bound = reference * (1.0 + MARGIN);
        for (cutoff, how) in [(Cutoff::OPENS_AT, "as it opens"), (Cutoff::OFF, "off")] {
            let mut state = holding(patch);
            state.cutoff = cutoff;
            let sound = state.voice_in_hand();
            let mut player = Player::new(
                PlaySettings {
                    quality: sound.quality,
                    rate: SampleRate::new(RATE).expect("a real rate"),
                    largest_block: BLOCK,
                },
                &sound,
            );
            let events = Events::new();
            let mut block = vec![0.0; BLOCK];
            events.push(Message::NoteOn {
                note: Key::MIDDLE_C,
                velocity: 100,
            });
            let held_blocks = (RATE as u64 / 2) / BLOCK as u64;
            for round in 0..held_blocks {
                player.fill(&mut block, round * BLOCK as u64, &events);
            }
            let release_at = held_blocks * BLOCK as u64;
            events.push(Message::NoteOff {
                note: Key::MIDDLE_C,
            });

            let mut last_sounding = 0.0_f64;
            let mut at = release_at;
            let until = release_at + (RATE * 20.0) as u64;
            while at < until {
                player.fill(&mut block, at, &events);
                if let Some(last) = block.iter().rposition(|sample| *sample != 0.0) {
                    last_sounding = (at + last as u64 + 1 - release_at) as f64 / RATE;
                }
                at += BLOCK as u64;
            }
            println!(
                "{name} from {bank}, note cutoff {how}: silent {last_sounding:.4} s after the key \
                 came up, against the reference's {reference} s"
            );
            assert!(
                last_sounding <= bound,
                "{name} from {bank}, with note cutoff {how}, was still sounding {last_sounding} \
                 seconds after the key came up, where the reference is silent by {reference} and \
                 this instrument must be by {bound}"
            );
        }
    }
}

/// That with every performance control at rest no patch in `banks` changes by a bit. Returns how
/// many patches were checked, and how many of them were heard.
///
/// It checks two things of every patch:
///
/// - The arithmetic is exactly neutral. With the wheels at rest the two pitch factors are exactly
///   1, the master volume is multiplied by exactly 1, and the LFO given to the engine is the
///   patch's own, bit for bit. Multiplying by 1 changes no bit of a real number, so the samples
///   cannot move.
/// - Resting controller messages change nothing. An instrument sent pitch bend at centre, the mod
///   wheel at 0 and the sustain pedal up produces exactly what an instrument sent no such message
///   produces.
///
/// What it cannot check is that the samples are the same as an instrument without these controls
/// produces: nothing in the test suite records the samples from before `CAP.IO.PERFORM`.
///
/// A patch silent at middle C with no control sent, as a voice drawn at random can be, is compared
/// too, but a resting control can show on it only by making it sound. So it is not counted as
/// heard, and a caller that finds nothing heard has compared nothing but silences.
fn unmoved_by_controls_at_rest(banks: &[(String, Vec<u8>)]) -> (usize, usize) {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use phaisor_engine::render::SampleRate;
    use phaisor_io::notes::Message;
    use phaisor_io::play::{Player, Settings as PlaySettings};

    const BLOCK: usize = 512;
    const RATE: f64 = 48_000.0;
    /// Long enough for a note to start, settle and be released, where any difference this could
    /// find would show.
    const BLOCKS: usize = 6;

    let heard = AtomicUsize::new(0);
    let checked = across(banks, |bank, voice, patch| {
        let state = holding(patch);
        let sound = state.voice_in_hand();

        let run = |resting: bool| {
            let mut player = Player::new(
                PlaySettings {
                    quality: sound.quality,
                    rate: SampleRate::new(RATE).expect("a real rate"),
                    largest_block: BLOCK,
                },
                &sound,
            );
            if resting {
                // Every controller, sent at its rest position.
                player.apply(
                    Message::Bend {
                        position: phaisor_io::perform::BEND_CENTRE,
                    },
                    0,
                );
                player.apply(Message::Modulation { position: 0 }, 0);
                player.apply(Message::Sustain { down: false }, 0);
            }
            assert!(
                player.applied().changes_nothing(),
                "with every control at rest nothing may change, and for patch {voice} of {bank} \
                 it does: {:?}",
                player.applied()
            );
            player.apply(
                Message::NoteOn {
                    note: Key::MIDDLE_C,
                    velocity: 100,
                },
                0,
            );
            let mut all = Vec::with_capacity(BLOCKS * BLOCK);
            let mut block = vec![0.0; BLOCK];
            for round in 0..BLOCKS {
                let at = (round * BLOCK) as u64;
                if round == 3 {
                    player.apply(
                        Message::NoteOff {
                            note: Key::MIDDLE_C,
                        },
                        at,
                    );
                }
                player.fill_without_reading_messages(&mut block, at);
                all.extend_from_slice(&block);
            }
            all
        };

        let untouched = run(false);
        let at_rest = run(true);
        if untouched.iter().all(|sample| *sample == 0.0) {
            assert!(
                untouched == at_rest,
                "patch {voice} of {bank}, silent at middle C, sounded when every control was sent \
                 at its resting position"
            );
        } else {
            heard.fetch_add(1, Ordering::Relaxed);
            assert_plays_alike(
                &at_rest,
                &untouched,
                &format!(
                    "patch {voice} of {bank} with every control sent at its resting position, \
                     against the same with none sent"
                ),
            );
        }
    });
    (checked, heard.into_inner())
}

/// With every performance control at rest, no patch of a bank whose voices are drawn across every
/// parameter's range changes by a bit. One of the eight tests `CAP.IO.PERFORM` names; what it
/// checks is set out at [`unmoved_by_controls_at_rest`].
#[test]
fn nothing_changes_while_every_control_is_at_rest() {
    let (checked, heard) = unmoved_by_controls_at_rest(&the_varied_bank());
    assert_eq!(checked, 32, "every voice of the varied bank imports");
    assert!(
        heard > 0,
        "no voice of the varied bank sounded at middle C, so only silences were compared"
    );
    println!(
        "{checked} patches checked, {heard} of them heard at middle C, every one of them unmoved \
         to the bit by controls at rest"
    );
}

/// The same, across the whole DX7 bank collection, because a setting can be wired to a constant in
/// a way a comparison over a few patches would not catch.
#[test]
#[ignore = "needs the DX7 bank collection PHAISOR_DX7_COLLECTION names"]
fn nothing_in_the_dx7_collection_changes_while_every_control_is_at_rest() {
    let (checked, heard) = unmoved_by_controls_at_rest(&every_bank_of_the_dx7_collection());
    assert!(
        checked > 0,
        "no patch of the collection imported, so nothing was checked"
    );
    assert!(
        heard > 0,
        "no patch of the collection sounded at middle C, so only silences were compared"
    );
    println!(
        "{checked} patches checked, {heard} of them heard at middle C, every one of them unmoved \
         to the bit by controls at rest"
    );
}
