//! Tests for `CAP.IO.NOTES`.
//!
//! Every test here feeds MIDI messages in as bytes or values from software; no keyboard is
//! involved. `CMP.IO` requires MIDI behaviour to be verifiable by machine, with only the physical
//! cable and keyboard exempt.

use phaisor_engine::render::SampleRate;

use super::{
    Message, Notes, Polyphony, REFERENCE_NOTE, REFERENCE_PITCH, ROOM_FOR_NOTES, frequency_of,
    velocity_of,
};
use crate::test_support::{key, note_off, note_on};

/// The polyphony a new instrument opens at, which is what these tests mean by filling the
/// instrument. More voices are reserved (`ROOM_FOR_NOTES`), deliberately: the polyphony is the
/// player's choice.
const AT_ONCE: usize = Polyphony::OPENS_AT.get();

/// A fade length to test with. The player's own is `crate::play::FADE_MILLISECONDS` at the
/// device's sample rate.
const FADE: u32 = 96;

/// The sample rate the note keeper converts glide times at.
const RATE: f64 = 48_000.0;

/// A note keeper at [`FADE`] and [`RATE`].
fn a_note_keeper() -> Notes {
    Notes::new(FADE, SampleRate::new(RATE).expect("a real rate"))
}

/// The number of the key `offset` keys above the lowest, for a test playing keys in turn.
fn nth_key(offset: usize) -> u8 {
    u8::try_from(offset).expect("a test plays no more keys than a keyboard has")
}

/// The A above middle C sounds at 440 Hz, every other note follows twelve-tone equal temperament
/// from it, and every note number from 0 to 127 gives a finite, positive frequency.
///
/// Criterion 1 of `ST.PLAY.01`.
#[test]
fn middle_a_is_the_reference_pitch() {
    assert!((frequency_of(key(REFERENCE_NOTE)).get() - REFERENCE_PITCH).abs() < 1e-12);

    // An octave up is exactly twice the frequency, and an octave down exactly half. The ear is
    // most sensitive to these intervals, and they are exact in this arithmetic.
    assert!((frequency_of(key(REFERENCE_NOTE + 12)).get() - 2.0 * REFERENCE_PITCH).abs() < 1e-12);
    assert!((frequency_of(key(REFERENCE_NOTE - 12)).get() - 0.5 * REFERENCE_PITCH).abs() < 1e-12);

    // Middle C at its standard frequency.
    assert!((frequency_of(key(60)).get() - 261.625_565_300_598_6).abs() < 1e-9);

    // Every note number a keyboard can send gives a usable frequency, including both ends.
    for note in 0..=127u8 {
        let pitch = frequency_of(key(note)).get();
        assert!(pitch.is_finite() && pitch > 0.0, "note {note} gave {pitch}");
    }
}

/// A note-on for a key already sounding retriggers that note rather than sounding it twice: one
/// note sounds, started at the second note-on, the first is in its release, and one note-off ends
/// it.
///
/// Criterion 5 of `ST.PLAY.01`. A keyboard produces this case when a key is played again before
/// its note-off arrives.
#[test]
fn a_repeated_key_restarts_rather_than_doubling() {
    let mut notes = a_note_keeper();
    notes.apply(note_on(60, 100), 0);
    notes.apply(note_on(60, 100), 1_000);

    let sounding = notes.held().next().expect("a note is sounding");
    assert_eq!(sounding.note, key(60));
    assert_eq!(
        sounding.began_at, 1_000,
        "the second press should have restarted the note, not left the first one running"
    );

    // The first note is in its release from the retrigger rather than still sounding at full
    // level, so the key has one sounding note, not two.
    let fading = notes
        .released()
        .next()
        .expect("the first note is fading out");
    assert_eq!(fading.from, 1_000);

    // One note-off stops it. No second note is left held.
    notes.apply(note_off(60), 2_000);
    assert!(notes.held().next().is_none());
}

/// A note-off for a key that is not sounding is ignored rather than being an error, and does not
/// stop another key's note.
///
/// Criterion 5 of `ST.PLAY.01` again, from the other side. It is the ordinary case in legato
/// playing: the earlier key comes up after a later one has started its note.
#[test]
fn a_note_off_for_a_silent_key_is_ignored() {
    let mut notes = a_note_keeper();

    // Nothing sounding at all.
    notes.apply(note_off(64), 0);
    assert!(notes.held().next().is_none());
    assert!(notes.released().next().is_none());

    // Sounding, but a different key.
    notes.apply(note_on(60, 80), 100);
    notes.apply(note_off(64), 200);
    let sounding = notes
        .held()
        .next()
        .expect("the note it did not release still sounds");
    assert_eq!(sounding.note, key(60));
    assert_eq!(sounding.began_at, 100);

    // Legato: 64 is played while 60 is held, then 60 comes up. Note 64 must keep sounding.
    notes.apply(note_on(64, 80), 300);
    notes.apply(note_off(60), 400);
    assert_eq!(
        notes.held().next().expect("64 still sounds").note,
        key(64),
        "releasing the key that was taken over must not stop the note that took it over"
    );
}

/// Messages this component does not use, and malformed ones, read as `Ignored` and leave the
/// sounding note undisturbed, starting no fade.
///
/// Criterion 8 of `ST.PLAY.01`: a controller keyboard's knobs send control changes, and an
/// instrument that fails when an unread control is touched cannot be played live.
///
/// What is ignored, and why, is in [`Message`]'s own documentation;
/// `the_wheels_and_the_pedal_are_read` is the converse of this test.
#[test]
fn an_unknown_message_is_ignored() {
    let ignored: [&[u8]; 8] = [
        &[0xB0, 0x4A, 0x40], // a knob turned: control change
        &[0xB0, 0x02, 0x40], // the breath controller, which this instrument does not read
        &[0xD0, 0x40, 0x00], // aftertouch
        &[0xC0, 0x05, 0x00], // a program change
        &[0xF8],             // a clock tick, one byte
        &[],                 // nothing at all
        &[0x90],             // a note-on with its data bytes missing
        &[0x90, 0xFF, 0x40], // a note number that cannot exist
    ];
    for bytes in ignored {
        assert_eq!(Message::read(bytes), Message::Ignored, "bytes {bytes:?}");
    }

    let mut notes = a_note_keeper();
    notes.apply(note_on(60, 80), 0);
    let before: Vec<_> = notes.held().collect();
    for bytes in ignored {
        notes.apply(Message::read(bytes), 500);
    }
    let after: Vec<_> = notes.held().collect();
    assert_eq!(after, before, "an ignored message changed the sound");
    assert!(
        notes.released().next().is_none(),
        "an ignored message started a fade"
    );
}

/// Note-on and note-off bytes are read as those messages on every MIDI channel, and a note-on at
/// velocity zero is read as a note-off.
#[test]
fn the_messages_a_keyboard_sends_are_understood() {
    assert_eq!(Message::read(&[0x90, 60, 100]), note_on(60, 100));
    assert_eq!(Message::read(&[0x80, 60, 64]), note_off(60));

    // A note-on at velocity zero is a note-off. Many keyboards send it in place of a note-off,
    // and reading it as a note-on would leave notes held, silent, indefinitely.
    assert_eq!(Message::read(&[0x90, 60, 0]), note_off(60));

    // The channel in the low four bits is not read, so the same message on any of the sixteen
    // channels reads the same, whichever channel a keyboard is set to send on.
    for channel in 0..16u8 {
        assert_eq!(Message::read(&[0x90 | channel, 60, 100]), note_on(60, 100));
    }
}

/// Velocity reaches the sounding note unchanged, for every velocity from 1 to 127.
///
/// Half of criterion 7 of `ST.PLAY.01`. Velocity acts only through each operator's velocity
/// sensitivity, the DX7's only route for it, so this component owes only that velocity arrives
/// intact. That a higher velocity is louder is asserted where the samples are rendered, by
/// `a_higher_velocity_is_louder` in this component's block-filling tests.
#[test]
fn a_keys_velocity_reaches_the_note() {
    for velocity in 1..=127u8 {
        assert_eq!(
            velocity_of(velocity).get(),
            velocity,
            "the velocity was changed on the way through"
        );
    }
    // Velocity 0 is a note-off and never reaches here: `Message::read` turns it into one. It is
    // clamped into the range rather than refused, because the audio thread applies it and has no
    // one to report a refusal to.
    assert_eq!(velocity_of(0).get(), 1);

    let mut notes = a_note_keeper();
    notes.apply(note_on(60, 40), 0);
    let soft = notes.held().next().expect("sounding").velocity;
    notes.apply(note_on(60, 120), 1_000);
    let hard = notes.held().next().expect("sounding").velocity;
    assert_eq!(soft.get(), 40);
    assert_eq!(hard.get(), 120);
    assert!(hard > soft);
}

/// A note-off stops the sounding note, and the fade that ends it falls from full gain to zero
/// without rising, and is retired once finished.
///
/// Criterion 3 of `ST.PLAY.01`.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the fade promises exactly zero at its end, and a tolerance would pass the residual \
              step it exists to remove"
)]
fn a_note_off_stops_the_sounding_note() {
    let mut notes = a_note_keeper();
    notes.apply(note_on(72, 90), 0);
    notes.apply(note_off(72), 4_800);

    assert!(
        notes.held().next().is_none(),
        "the note is no longer sounding"
    );
    let fade = notes
        .released()
        .next()
        .expect("it is fading rather than simply gone");

    // Full gain at the note-off, so the output is continuous there, and zero by the end.
    assert!((fade.gain_at(4_800) - 1.0).abs() < f64::EPSILON);
    assert_eq!(fade.gain_at(4_800 + u64::from(FADE)), 0.0);
    assert_eq!(fade.gain_at(u64::MAX), 0.0);

    // Never rising in between, and within 0 to 1.
    let mut previous = 1.0;
    for step in 0..FADE {
        let gain = fade.gain_at(4_800 + u64::from(step));
        assert!(gain <= previous, "the ramp rose at step {step}");
        assert!((0.0..=1.0).contains(&gain));
        previous = gain;
    }

    // Once finished it is retired, so an instrument left running for hours does not carry a
    // fade that ended long before.
    notes.retire_finished_fades(4_800 + u64::from(FADE));
    assert!(notes.released().next().is_none());
}

/// Eight notes released together each take a release slot of their own, so none is cut short and
/// all eight fade at once.
///
/// A fade is cut short only when every release slot is taken. With one slot per reserved voice,
/// ordinary playing cannot reach that: a whole chord released at once ends every note through its
/// full fade. The limit is real, so it is counted rather than claimed impossible.
#[test]
fn overlapping_fades_do_not_cut_each_other_short() {
    let mut notes = a_note_keeper();

    // Eight notes, released together, all within one fade length of each other.
    for (index, note) in (60u8..68).enumerate() {
        notes.apply(note_on(note, 90), index as u64);
    }
    for note in 60u8..68 {
        notes.apply(note_off(note), 1_000);
    }

    assert_eq!(
        notes.truncated_fades(),
        0,
        "eight notes released together each have a fading place of their own; none should have \
         been cut short"
    );
    assert_eq!(
        notes.released().count(),
        8,
        "all eight should be fading at once"
    );
}

/// With every release slot holding an unfinished fade, one more note-off cuts the oldest fade
/// short and is counted; once the fades finish, a note-off is not counted.
///
/// Reaching this needs as many notes as there are reserved voices to end within a couple of
/// milliseconds of one another, faster than a keyboard can be played. It is asserted rather than
/// assumed, because this component cannot claim what a player will never do.
///
/// The polyphony is set to its largest choice, so that note-offs alone fill every release slot,
/// there being one per reserved voice; at a smaller choice it would take stolen notes as well.
#[test]
fn filling_every_fading_place_cuts_the_oldest_short_and_counts_it() {
    let mut notes = a_note_keeper();
    notes.choose_how_many(ROOM_FOR_NOTES, 0);

    // Strike and release as many notes as there are slots, at the same instant, filling every
    // release slot.
    for offset in 0..ROOM_FOR_NOTES {
        notes.apply(note_on(nth_key(offset), 90), 0);
    }
    for offset in 0..ROOM_FOR_NOTES {
        notes.apply(note_off(nth_key(offset)), 100);
    }
    assert_eq!(
        notes.truncated_fades(),
        0,
        "every place was free, so nothing was cut short"
    );
    assert_eq!(notes.released().count(), ROOM_FOR_NOTES);

    // One more note, released while all of those are still fading, has no free slot. It is the
    // lowest key again rather than a new one, because the loop above used all 128 note numbers;
    // a key whose note is fading rather than sounding starts a new note, which makes this
    // reachable.
    notes.apply(note_on(0, 90), 110);
    notes.apply(note_off(0), 120);
    assert_eq!(
        notes.truncated_fades(),
        1,
        "with every fading place occupied by an unfinished ramp, one had to be cut short"
    );

    // Once the fades have finished the slots are free, and nothing more is cut short.
    notes.retire_finished_fades(100 + u64::from(FADE) + 1);
    notes.apply(note_on(1, 90), 10_000);
    notes.apply(note_off(1), 20_000);
    assert_eq!(
        notes.truncated_fades(),
        1,
        "a fade with a free place to go into must not add to the count"
    );
}

/// Several keys held together each sound at their own pitch.
///
/// Criterion 6 of `ST.PLAY.01`.
#[test]
fn several_keys_each_sound_at_their_own_pitch() {
    let mut notes = a_note_keeper();
    let held = [60u8, 64, 67];
    for (index, note) in held.iter().enumerate() {
        notes.apply(note_on(*note, 90), index as u64);
    }

    assert_eq!(
        notes.how_many_held(),
        held.len(),
        "every held key should sound"
    );

    let mut pitches: Vec<f64> = notes.held().map(|note| note.pitch.get()).collect();
    pitches.sort_by(f64::total_cmp);
    let mut expected: Vec<f64> = held
        .iter()
        .map(|note| frequency_of(key(*note)).get())
        .collect();
    expected.sort_by(f64::total_cmp);
    assert_eq!(
        pitches, expected,
        "each note must sound at the pitch of its own key, not at a shared one"
    );
}

/// Releasing one key of three stops only that note, which goes into its release.
///
/// The other half of criterion 6 of `ST.PLAY.01`, and the half easier to get wrong: a note-off
/// must not end the other keys' notes.
#[test]
fn letting_one_key_go_stops_only_that_note() {
    let mut notes = a_note_keeper();
    for note in [60u8, 64, 67] {
        notes.apply(note_on(note, 90), 0);
    }

    notes.apply(note_off(64), 100);

    assert_eq!(
        notes.how_many_held(),
        2,
        "only the released key should have stopped"
    );
    let still: Vec<u8> = {
        let mut keys: Vec<u8> = notes.held().map(|note| note.note.get()).collect();
        keys.sort_unstable();
        keys
    };
    assert_eq!(still, vec![60, 67], "the wrong notes were left sounding");
    assert_eq!(
        notes.released().count(),
        1,
        "the released note should be fading out rather than simply gone"
    );
}

/// With every voice in use, a new key steals the oldest note, which goes into its release rather
/// than stopping dead, and the steal is counted.
///
/// Oldest-note stealing is chosen over the alternatives: stealing the quietest note needs a
/// per-note level the engine does not report, and ignoring the new key makes the instrument feel
/// broken under the fingers.
#[test]
fn running_out_of_room_stops_a_note_cleanly() {
    let mut notes = a_note_keeper();
    let first: u8 = 40;
    for offset in 0..AT_ONCE {
        notes.apply(note_on(first + nth_key(offset), 90), offset as u64);
    }
    assert_eq!(
        notes.how_many_held(),
        AT_ONCE,
        "every place should be in use"
    );
    assert_eq!(notes.stolen(), 0, "nothing has been displaced yet");

    // One more key than there are voices.
    notes.apply(note_on(100, 90), 1_000);

    assert_eq!(
        notes.how_many_held(),
        AT_ONCE,
        "the count of sounding notes must not exceed what the component allows"
    );
    assert_eq!(
        notes.stolen(),
        1,
        "one note was stopped to make room and it must be counted"
    );
    assert!(
        notes.held().all(|note| note.note.get() != first),
        "the oldest note should be the one that gave way"
    );
    assert!(
        notes.held().any(|note| note.note.get() == 100),
        "the newly pressed key must be sounding"
    );
    assert!(
        notes.released().any(|fade| fade.note.note.get() == first),
        "the displaced note must fade out rather than stop dead, or it leaves a step"
    );
}

/// A note-on for a key already sounding retriggers it rather than sounding it twice, and is not
/// counted as voice stealing.
#[test]
fn pressing_a_sounding_key_again_restarts_it() {
    let mut notes = a_note_keeper();
    notes.apply(note_on(60, 90), 0);
    notes.apply(note_on(60, 90), 500);

    assert_eq!(notes.how_many_held(), 1, "one key means one sounding note");
    assert_eq!(
        notes.held().next().expect("it is sounding").began_at,
        500,
        "the note should have restarted from the second press"
    );
    assert_eq!(
        notes.stolen(),
        0,
        "restarting the same key is not a note being stopped to make room"
    );
}

// ------------------------------------------------- the performance controls

/// Pitch bend, the mod wheel and the sustain pedal are read, the pedal by a stated threshold, and
/// aftertouch and the breath and foot controllers are still ignored.
#[test]
fn the_wheels_and_the_pedal_are_read() {
    // Pitch bend carries 14 bits, the most significant 7 in the second data byte.
    assert_eq!(
        Message::read(&[0xE0, 0x00, 0x40]),
        Message::Bend { position: 8192 },
        "the middle of the wheel's travel"
    );
    assert_eq!(
        Message::read(&[0xE3, 0x7F, 0x7F]),
        Message::Bend { position: 16383 },
        "fully up, on another channel — this instrument listens on all of them"
    );
    assert_eq!(
        Message::read(&[0xE0, 0x00, 0x00]),
        Message::Bend { position: 0 },
        "fully down"
    );

    assert_eq!(
        Message::read(&[0xB0, super::MOD_WHEEL, 100]),
        Message::Modulation { position: 100 },
        "the mod wheel is control change 1, by the standard every keyboard follows"
    );

    assert_eq!(
        Message::read(&[0xB0, super::SUSTAIN_PEDAL, 127]),
        Message::Sustain { down: true },
        "the sustain pedal is control change 64"
    );
    assert_eq!(
        Message::read(&[0xB0, super::SUSTAIN_PEDAL, 0]),
        Message::Sustain { down: false },
        "and nought is up"
    );

    // A pedal that sends a continuous position rather than on or off is down or up by a stated
    // threshold. `ST.PLAY.10`'s sixth criterion: half-pedalling is not required, predictability
    // is.
    for position in 0..super::PEDAL_IS_DOWN_AT {
        assert_eq!(
            Message::read(&[0xB0, super::SUSTAIN_PEDAL, position]),
            Message::Sustain { down: false },
            "below half the travel the pedal is up"
        );
    }
    for position in super::PEDAL_IS_DOWN_AT..=127 {
        assert_eq!(
            Message::read(&[0xB0, super::SUSTAIN_PEDAL, position]),
            Message::Sustain { down: true },
            "at or above half the travel it is down"
        );
    }

    // Everything else is still ignored, deliberately: aftertouch, the breath and foot
    // controllers, and every other control change.
    assert_eq!(
        Message::read(&[0xD0, 64, 0]),
        Message::Ignored,
        "pressure on the keys is not read"
    );
    assert_eq!(
        Message::read(&[0xB0, 2, 100]),
        Message::Ignored,
        "the breath controller is not read"
    );
    assert_eq!(
        Message::read(&[0xB0, 4, 100]),
        Message::Ignored,
        "the foot controller is not read"
    );
}

/// The sustain pedal holds notes whose keys have come up, and lifting it releases them all at
/// that moment.
///
/// `ST.PLAY.10`'s first and second criteria, from the note keeper's side. Whether such a note
/// sounds the same as one held by its key is `a_note_held_by_the_pedal_matches_a_note_held_by_
/// the_key`, which compares samples.
#[test]
fn the_pedal_holds_notes_whose_keys_have_come_up() {
    let mut notes = a_note_keeper();
    assert!(!notes.pedal_down(), "the pedal starts up");

    notes.apply(Message::Sustain { down: true }, 0);
    assert!(notes.pedal_down(), "and goes down when told to");

    for note in [60, 64, 67] {
        notes.apply(note_on(note, 100), 0);
    }
    for note in [60, 64, 67] {
        notes.apply(note_off(note), 100);
    }
    assert_eq!(
        notes.how_many_held(),
        3,
        "with the pedal down, letting the keys go leaves every note sounding"
    );
    assert_eq!(
        notes.how_many_held_by_pedal(),
        3,
        "and all three are held by the pedal rather than by a finger"
    );
    assert_eq!(notes.released().count(), 0, "nothing has begun to release");

    notes.apply(Message::Sustain { down: false }, 200);
    assert_eq!(
        notes.how_many_held(),
        0,
        "lifting the pedal releases everything it was holding"
    );
    assert_eq!(
        notes.released().count(),
        3,
        "and all three begin to release at that moment"
    );
    for fade in notes.released() {
        assert_eq!(
            fade.from, 200,
            "each one releases when the pedal came up, not when its key did"
        );
    }
}

/// Lifting the sustain pedal releases what the pedal is holding and nothing else: a key still down
/// keeps sounding.
///
/// `ST.PLAY.10`'s fourth criterion, the case a careless implementation gets wrong.
#[test]
fn lifting_the_pedal_leaves_a_key_that_is_still_down_alone() {
    let mut notes = a_note_keeper();
    notes.apply(Message::Sustain { down: true }, 0);
    notes.apply(note_on(60, 100), 0);
    notes.apply(note_on(64, 100), 0);
    // One key comes up; the other is held.
    notes.apply(note_off(60), 100);
    notes.apply(Message::Sustain { down: false }, 200);

    assert_eq!(
        notes.how_many_held(),
        1,
        "the key still down goes on sounding after the pedal comes up"
    );
    assert_eq!(
        notes.held().next().expect("one is sounding").note,
        key(64),
        "and it is the one whose key is down"
    );
    assert_eq!(
        notes.how_many_held_by_pedal(),
        0,
        "nothing is held by the pedal any more"
    );
}

/// Striking a key the sustain pedal is holding retriggers that note, held by its key again, and a
/// later pedal release leaves it sounding.
///
/// `ST.PLAY.10`'s third criterion: what a piano does, and what a player expects on repeating a
/// note in a sustained chord.
#[test]
fn a_key_the_pedal_is_holding_starts_again_when_pressed() {
    let mut notes = a_note_keeper();
    notes.apply(Message::Sustain { down: true }, 0);
    notes.apply(note_on(60, 100), 0);
    notes.apply(note_off(60), 100);
    assert_eq!(notes.how_many_held_by_pedal(), 1);

    notes.apply(note_on(60, 100), 200);
    assert_eq!(
        notes.how_many_held(),
        1,
        "one key means one sounding note, not two"
    );
    assert_eq!(
        notes.held().next().expect("it is sounding").began_at,
        200,
        "and it has started again from the second press"
    );
    assert_eq!(
        notes.how_many_held_by_pedal(),
        0,
        "it is held by its key again rather than by the pedal"
    );
    assert_eq!(
        notes.stolen(),
        0,
        "restarting the same key is not a note being stopped to make room"
    );

    // And lifting the pedal now must not release a key that is down.
    notes.apply(Message::Sustain { down: false }, 300);
    assert_eq!(
        notes.how_many_held(),
        1,
        "the key is still down, so the note goes on"
    );
}

/// With no pedal message yet received, the sustain pedal is taken as up, so a released key releases
/// its note.
///
/// `ST.PLAY.10`'s seventh criterion. A keyboard sends a pedal message when the pedal changes, not
/// when a program starts listening, so a pedal already down at the start cannot be known; holding
/// notes indefinitely on a state never seen is the fault this prevents.
#[test]
fn a_pedal_already_held_at_the_start_is_not_seen_until_it_moves() {
    let mut notes = a_note_keeper();
    notes.apply(note_on(60, 100), 0);
    notes.apply(note_off(60), 100);
    assert_eq!(
        notes.how_many_held(),
        0,
        "with no pedal message ever seen, a released key releases its note"
    );
}

/// With the sustain pedal holding more notes than the polyphony allows, the oldest are stolen, as
/// with held keys, and each steal is counted.
///
/// `ST.PLAY.10`'s fifth criterion.
#[test]
fn the_pedal_runs_out_of_room_the_same_way_keys_do() {
    let mut notes = a_note_keeper();
    notes.apply(Message::Sustain { down: true }, 0);
    for step in 0..(AT_ONCE + 4) {
        let note = 40 + nth_key(step);
        notes.apply(note_on(note, 100), step as u64 * 100);
        notes.apply(note_off(note), step as u64 * 100 + 50);
    }
    assert_eq!(
        notes.how_many_held(),
        AT_ONCE,
        "the instrument holds what it holds and no more"
    );
    assert_eq!(
        notes.stolen(),
        4,
        "and the four that did not fit stopped the oldest four, counted rather than assumed"
    );
    assert!(
        notes.held().all(|note| note.note.get() >= 44),
        "the oldest notes are the ones that gave way"
    );
}

// ------------------------------------------------------- polyphony

/// The instrument sounds the number of notes the polyphony allows and no more, stealing the oldest
/// and counting each steal, at every polyphony choice.
///
/// `ST.PLAY.12`'s first and second criteria. Every choice is tried, not a sample, and each is
/// played past its limit so that voice stealing is exercised at every size, including 1, where a
/// new key takes over from the one before.
#[test]
fn the_instrument_holds_the_number_of_notes_chosen_and_no_more() {
    for choice in Polyphony::CHOICES {
        let mut notes = a_note_keeper();
        notes.choose_how_many(choice, 0);
        assert_eq!(notes.limit(), choice, "the choice of {choice} did not take");

        // Four more keys than the choice allows, or all 128 note numbers, whichever is fewer. At
        // the largest choice there are no four spare keys, and playing one twice retriggers its
        // note rather than stealing, so at that choice this asserts instead that all 128 notes
        // sound.
        let extra = 4_usize;
        let keys = (choice + extra).min(128);
        for step in 0..keys {
            notes.apply(note_on(nth_key(step), 90), step as u64 * 100);
        }
        assert_eq!(
            notes.how_many_held(),
            keys.min(choice),
            "at a choice of {choice} the instrument must hold what it was asked for and no more"
        );
        assert_eq!(
            notes.stolen(),
            keys.saturating_sub(choice) as u64,
            "and each key that did not fit must have stopped one, counted rather than assumed"
        );
        // The oldest was stolen each time.
        let lowest = notes
            .held()
            .map(|note| note.began_at)
            .min()
            .expect("something is sounding");
        assert_eq!(
            lowest,
            keys.saturating_sub(choice) as u64 * 100,
            "at a choice of {choice} the notes left must be the newest ones"
        );
    }
}

/// Lowering the polyphony from 16 to 4 while 16 notes sound leaves the newest 4 sounding and puts
/// the other 12 into their release at that moment, and the new limit then holds.
///
/// `ST.PLAY.12`'s fifth criterion, its unwanted case, which decides whether the control is usable
/// while playing rather than only between pieces. Nothing is cut off: every note removed goes into
/// the same fade a released key uses, which is what prevents a click.
#[test]
fn lowering_the_choice_while_playing_comes_down_to_it_without_cutting_anything_off() {
    let mut notes = a_note_keeper();
    notes.choose_how_many(16, 0);
    for step in 0..16_u8 {
        notes.apply(note_on(40 + step, 90), u64::from(step) * 100);
    }
    assert_eq!(notes.how_many_held(), 16);

    notes.choose_how_many(4, 2_000);
    assert_eq!(
        notes.how_many_held(),
        4,
        "lowering the choice to four must leave four sounding"
    );
    assert_eq!(
        notes.released().count(),
        12,
        "and the twelve that gave way must be releasing rather than gone"
    );
    for fade in notes.released() {
        assert_eq!(
            fade.from, 2_000,
            "each one begins its release at the moment the choice changed"
        );
    }
    // The newest four are the ones left, by the same rule as voice stealing.
    let lowest = notes
        .held()
        .map(|note| note.began_at)
        .min()
        .expect("something is sounding");
    assert_eq!(lowest, 1_200, "the four left must be the newest four");

    // The instrument still sounds exactly four afterwards, which shows the remaining notes were
    // moved into the voices the new limit covers rather than left above it.
    for step in 0..4_u8 {
        notes.apply(note_on(90 + step, 90), 3_000 + u64::from(step) * 100);
    }
    assert_eq!(
        notes.how_many_held(),
        4,
        "four more keys at a choice of four must still leave four sounding"
    );
}

/// Raising the polyphony while notes sound moves, releases and steals nothing.
#[test]
fn raising_the_choice_while_playing_disturbs_nothing() {
    let mut notes = a_note_keeper();
    notes.choose_how_many(4, 0);
    for step in 0..4_u8 {
        notes.apply(note_on(40 + step, 90), u64::from(step) * 100);
    }
    let before: Vec<_> = notes.held().collect();
    notes.choose_how_many(32, 1_000);
    let after: Vec<_> = notes.held().collect();
    assert_eq!(after, before, "raising the choice must move nothing");
    assert_eq!(notes.released().count(), 0, "and release nothing");
    assert_eq!(notes.stolen(), 0, "and stop nothing");
}

/// At a polyphony of 1 the instrument is monophonic: a new key takes over from the one before,
/// which goes into its release.
///
/// `ST.PLAY.12`'s fourth criterion.
#[test]
fn at_one_note_a_new_key_takes_over_from_the_one_before() {
    let mut notes = a_note_keeper();
    notes.choose_how_many(Polyphony::ONE.get(), 0);
    notes.apply(note_on(60, 90), 0);
    notes.apply(note_on(64, 90), 500);
    assert_eq!(notes.how_many_held(), 1, "at one note only one may sound");
    assert_eq!(
        notes.held().next().expect("one sounds").note,
        key(64),
        "and it is the key just pressed"
    );
    assert_eq!(
        notes.released().count(),
        1,
        "the one it took over from is releasing rather than cut off"
    );
}

/// Only the listed polyphony choices are accepted, and a number off the list is refused rather
/// than taken as the nearest; and a new instrument opens at 16.
///
/// A control that offers a list must not be reachable off the list, or a setting exists that no
/// control can show and no test can name.
#[test]
fn only_the_listed_choices_are_choices() {
    for choice in Polyphony::CHOICES {
        assert!(
            Polyphony::new(choice).is_some(),
            "{choice} is on the list and must be a choice"
        );
    }
    for off_the_list in [0_usize, 5, 7, 17, 100, 129, 10_000] {
        assert!(
            Polyphony::new(off_the_list).is_none(),
            "{off_the_list} is not on the list and must not be a choice"
        );
    }
    assert_eq!(
        Polyphony::OPENS_AT.get(),
        16,
        "a new instrument opens at sixteen notes"
    );
}
