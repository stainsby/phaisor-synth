//! Tests of the player run offline.

use std::num::NonZeroUsize;

use phaisor_engine::op::{Key, ModulationIndex};
use phaisor_engine::render::{Quality, SampleRate};
use phaisor_io::notes::Message;
use phaisor_io::play::{Player, Settings};
use phaisor_io::sound::{Sound, controls};

use super::{Cue, play, player};
use crate::convert::stream_position;

/// The player is built at the sound's own oversampling setting: at every setting, a sound plays the
/// same to the bit as through a player built at that setting by hand. The settings are seen to play
/// differently from one another, so that a player built at any one setting whatever the sound's
/// would fail.
#[test]
fn the_player_takes_the_sounds_oversampling_setting() {
    let rate = SampleRate::new(48_000.0).expect("48 kHz is a rate");
    let block = NonZeroUsize::new(512).expect("512 is not zero");
    let high = Key::new(96).expect("a key MIDI can send");
    let note_on: [Cue; 1] = [(
        0,
        Message::NoteOn {
            note: high,
            velocity: 127,
        },
    )];
    let mut heard: Vec<Vec<f64>> = Vec::new();
    for quality in Quality::ALL {
        // A bright modulated tone high up, where the oversampling setting changes the output.
        let mut sound = Sound::two_operators(
            controls(0.5, [0.5; 3]),
            controls(0.5, [0.5; 3]),
            3.0,
            ModulationIndex::new(3.0).expect("a real amount"),
        );
        sound.quality = quality;
        let ours = play(&mut player(&sound, rate, block), &note_on, 2_048);
        let mut built_at_the_setting = Player::new(
            Settings {
                quality,
                rate,
                largest_block: block.get(),
            },
            &sound,
        );
        let theirs = play(&mut built_at_the_setting, &note_on, 2_048);
        assert!(
            ours.iter()
                .zip(&theirs)
                .all(|(one, other)| one.to_bits() == other.to_bits()),
            "at {quality:?}, the player does not play as one built at the sound's setting"
        );
        heard.push(ours);
    }
    assert!(
        heard.windows(2).any(|pair| pair[0] != pair[1]),
        "every oversampling setting plays alike here, so this cannot tell which one the player is \
         built at"
    );
}

/// Every message is applied on its own sample, whatever the block size and in whatever order the
/// cues are given: played in blocks of 512 samples from cues out of order, the output is the same
/// to the bit as the player's own, driven by hand one sample at a time, with each message applied
/// at the sample it is timed for.
///
/// Two of the messages fall inside a block of 512, and the two notes overlap, so a message held
/// over to the start of the next block, applied a sample early or late, or applied out of order,
/// changes the output.
#[test]
fn every_message_is_applied_on_its_own_sample() {
    let rate = SampleRate::new(48_000.0).expect("48 kHz is a rate");
    let key = |number| Key::new(number).expect("a key MIDI can send");
    let in_order: [Cue; 3] = [
        (
            0,
            Message::NoteOn {
                note: key(60),
                velocity: 100,
            },
        ),
        (
            333,
            Message::NoteOn {
                note: key(64),
                velocity: 80,
            },
        ),
        (1_001, Message::NoteOff { note: key(60) }),
    ];
    let [first, second, third] = in_order;
    let sound = Sound::default();
    let samples = 4_000;

    let mut by_hand = player(&sound, rate, NonZeroUsize::MIN);
    let mut one_at_a_time = vec![0.0; samples];
    for at in 0..samples {
        for &(_, message) in in_order.iter().filter(|&&(when, _)| when == at) {
            by_hand.apply(message, stream_position(at));
        }
        by_hand.fill_without_reading_messages(&mut one_at_a_time[at..=at], stream_position(at));
    }
    let in_blocks = play(
        &mut player(
            &sound,
            rate,
            NonZeroUsize::new(512).expect("512 is not zero"),
        ),
        &[third, first, second],
        samples,
    );

    assert_eq!(in_blocks.len(), samples, "as many samples as asked for");
    assert!(
        one_at_a_time.iter().any(|sample| sample.abs() > 0.01),
        "the notes must sound, or the comparison shows nothing"
    );
    let first_difference = in_blocks
        .iter()
        .zip(&one_at_a_time)
        .position(|(blocks, single)| blocks.to_bits() != single.to_bits());
    assert_eq!(
        first_difference, None,
        "played in blocks, the output departs from the one played a sample at a time"
    );
}
