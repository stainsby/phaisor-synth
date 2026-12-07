//! The voices the instrument reserves: how many notes sound, what the room for them costs, and
//! the feedback memory each note keeps for itself.

use std::mem::size_of;

use phaisor_engine::op::ModulationIndex;
use phaisor_engine::render::Quality;

use super::{
    BLOCK, MOST_NOTES, largest_difference, note_off, note_on, ordinary_tone, peak, plain_tone,
    play, player_at, player_for, sum_of,
};
use crate::notes::{Message, Notes, Polyphony, ROOM_FOR_NOTES};
use crate::play::memories::Remembered;
use crate::sound::Sound;

/// The keys of a full chord at the opening polyphony, a semitone apart from `first`.
fn full_chord_from(first: u8) -> impl Iterator<Item = u8> {
    (first..).take(MOST_NOTES)
}

/// Voices beyond those playing change no sample: a 16-note chord at polyphony 16 is bit for bit
/// the same chord at polyphony 128.
///
/// `ST.PLAY.12`'s third criterion, the regression case: at polyphony 16 the instrument produces
/// exactly what a fixed polyphony of 16 does. What is asserted is the property that makes it
/// true: voices are filled from the first slot onward, so a larger polyphony is the same slots
/// holding the same notes with more empty ones after them.
#[test]
fn room_reserved_for_notes_nobody_is_playing_changes_no_sample() {
    let chord = |how_many: usize| {
        let mut player = player_at(Quality::Raw);
        player.change_sound(
            &Sound {
                quality: Quality::Raw,
                polyphony: Polyphony::new(how_many).expect("a real choice"),
                ..Sound::one_operator(plain_tone())
            },
            0,
        );
        for note in full_chord_from(40) {
            player.apply(note_on(note, 100), 0);
        }
        play(&mut player, 6, |_, _| {})
    };
    assert!(
        chord(16) == chord(128),
        "a sixteen-note chord must produce the same samples whether the instrument has room for \
         sixteen more notes or a hundred and twelve more"
    );
}

/// Changing the polyphony allocates no memory: through every choice, no buffer's capacity changes.
///
/// `ST.PLAY.12`'s eighth criterion, and a constraint this component already holds: every buffer
/// is allocated when the player is built, so a change of setting cannot cause a dropout. What is
/// asserted is the change itself, not block filling, which has its own test.
#[test]
fn changing_how_many_notes_sound_asks_for_no_memory() {
    let mut player = player_at(Quality::Raw);
    let before = player.buffer_capacities();
    for choice in Polyphony::CHOICES {
        player.change_sound(
            &Sound {
                quality: Quality::Raw,
                polyphony: Polyphony::new(choice).expect("a real choice"),
                ..Sound::one_operator(plain_tone())
            },
            0,
        );
        let mut block = vec![0.0; BLOCK];
        player.fill_without_reading_messages(&mut block, 0);
        assert_eq!(
            player.buffer_capacities(),
            before,
            "changing the choice to {choice} grew a buffer, which means it asked for memory"
        );
    }
}

/// The memory the instrument reserves for voices, measured rather than estimated, and printed.
///
/// Most of the memory is the feedback memory each note needs, six loops of thirty-two values.
/// The figure is printed so that a change in it shows.
///
/// It asserts only that the reservation stays under 2 MB, because the exact figure follows from
/// the engine's own sizes and would otherwise pin them here as well.
#[test]
fn how_much_room_the_instrument_reserves_for_notes() {
    let notes = size_of::<Notes>();
    // Two sets of feedback memories, each holding one per note that can be held or in its
    // release.
    let memories = 2 * ROOM_FOR_NOTES * 2 * size_of::<Remembered>();
    let total = notes + memories;
    // What the same arrangement would take reserving only the 16 voices the instrument opens
    // with: the note store scales with the reservation, and so do the memories.
    let at_sixteen = notes / ROOM_FOR_NOTES * 16 + 2 * 16 * 2 * size_of::<Remembered>();
    println!(
        "the instrument reserves {total} bytes for {ROOM_FOR_NOTES} notes — {} KB — of which \
         {memories} bytes are the feedback memories and {notes} bytes the note store. Reserving \
         sixteen, the same arrangement takes about {at_sixteen} bytes, so the reservation costs \
         about {} KB more.",
        total / 1024,
        (total - at_sixteen) / 1024
    );
    assert!(
        total < 2 * 1024 * 1024,
        "the reservation must stay well inside two megabytes, and it is {total} bytes"
    );
}

/// A key pressed, released and pressed again within one block makes two notes that each keep their
/// own feedback memory: the block sums to the released note played alone plus the held note played
/// alone.
///
/// Every message in a block is applied at the block's start, so the two notes have the same note
/// number and the same start position. A note's bookkeeping found by those two alone would give
/// both the same slot, and one feedback loop would be stepped by both notes.
#[test]
fn a_key_played_twice_in_one_block_makes_two_notes_with_their_own_memories() {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.operators[0].feedback = ModulationIndex::new(0.6).expect("a real amount");
    sound.operators[0].envelope = crate::sound::default_envelope();
    let note = 60;
    let on = note_on(note, 100);
    let off = note_off(note);
    let render = |messages: &[Message]| {
        let mut player = player_for(&sound);
        for message in messages {
            player.apply(*message, 0);
        }
        play(&mut player, 8, |_, _| {})
    };
    let released = render(&[on, off]);
    let held = render(&[on]);
    let both = render(&[on, off, on]);
    let worst = largest_difference(&both, &sum_of(&[released, held]));
    let loudest = peak(&both);
    println!(
        "the two notes together differ from the two alone by at most {worst:e}, peak {loudest}"
    );
    assert!(
        loudest > 0.01,
        "the notes must sound for this to compare anything"
    );
    assert!(
        worst <= loudest * 1e-12,
        "the two notes together differ from the two played alone by {worst:e} against a peak of \
         {loudest}: they share one feedback memory"
    );
}
