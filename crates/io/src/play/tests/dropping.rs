//! When a released note stops being rendered: once it is silent, at the key it sounds at, and
//! never while any of it could be heard.

use phaisor_engine::graph::FeedbackState;
use phaisor_engine::lfo::LfoClock;
use phaisor_engine::op::{Envelope, Frequency, FrequencyRatio, Key, ModulationIndex, Moment};
use phaisor_engine::op::{RateScaling, longest_tail};
use phaisor_engine::render::{Level, Quality, Renderer, SampleRate, Voice};
use phaisor_engine::wave::{Phase, prepare};

use super::{
    BLOCK, MOST_NOTES, RATE, blocks_in, built_at, falling_to, note_off, note_on, ordinary_tone,
    peak, samples_in, seconds_of, whole,
};
use crate::events::Events;
use crate::play::{FADE_MILLISECONDS, Player};
use crate::sound::{Cutoff, Sound};
use crate::test_support::semitones;

/// A patch whose carrier releases quickly and whose modulator releases very slowly.
fn quick_carrier_slow_modulator() -> Sound {
    let mut sound = Sound::two_operators(
        ordinary_tone(),
        ordinary_tone(),
        2.0,
        ModulationIndex::new(0.5).expect("half a cycle is an amount"),
    );
    sound.operators[0].envelope = falling_to(0.0, 90);
    sound.operators[1].envelope = falling_to(0.0, 1);
    sound
}

/// Plays `note` at velocity 100 through the message ring the running instrument uses, holds it
/// for `held_blocks` blocks, releases it, and plays on for `then` seconds, in whole blocks.
/// `each` sees the player and every block after the note-off, with how many samples after the
/// note-off the block begins. Gives back the stream position of the note-off.
///
/// Through the ring, not by handing the note keeper messages directly: a finished fade is retired
/// by the same call that reads the ring, so a test that bypassed it would see the note held open
/// whatever this component did.
fn released_through_the_ring(
    player: &mut Player,
    note: u8,
    held_blocks: usize,
    then: f64,
    mut each: impl FnMut(&Player, &[f64], usize),
) -> usize {
    let events = Events::new();
    let mut block = vec![0.0; BLOCK];
    events.push(note_on(note, 100));
    for index in 0..held_blocks {
        player.fill(&mut block, (index * BLOCK) as u64, &events);
    }
    let release_at = held_blocks * BLOCK;
    events.push(note_off(note));
    let until = samples_in(then);
    let mut since = 0;
    while since < until {
        player.fill(&mut block, (release_at + since) as u64, &events);
        each(player, &block, since);
        since += BLOCK;
    }
    release_at
}

/// `voice` rendered through the engine directly, from the stream's start, for `total` samples, at
/// the default oversampling setting: the note as it would be if no player ever dropped it.
fn rendered_never_dropped(voice: &Voice, total: usize) -> Vec<f64> {
    let rate = SampleRate::new(RATE).expect("a real rate");
    let mut renderer = Renderer::new(Quality::DEFAULT, BLOCK);
    let mut remembered = FeedbackState::new();
    let mut out = vec![0.0; total];
    for (index, block) in out.chunks_mut(BLOCK).enumerate() {
        let from = Moment::new(seconds_of(index * BLOCK)).expect("a real moment");
        renderer.render(
            voice,
            rate,
            from,
            LfoClock::alone(from),
            &mut remembered,
            block,
        );
    }
    out
}

/// A released note stops being rendered once it is silent, not when its modulator's release ends:
/// it sounds for no more than 0.05 s beyond its carrier's release, and is then no longer held.
///
/// A note's output is the sum of its carriers. Once every carrier is at exactly zero, the note's
/// output is exactly zero whatever its modulators are still doing, so holding it past that point
/// occupies a voice and renders silence into it, block after block. On 908 of the 1,312 patches in
/// the collection of 41 DX7 banks a released note was held for more than five seconds after it had
/// gone completely silent, and on ten of them for 355 s.
///
/// Dropping it takes away nothing that can be heard: the same two operators rendered through the
/// engine directly, never dropped, are exactly zero from the carrier's release end and the guard
/// on, while the modulator is still moving; and after the player's last sample of the note they
/// have no more than a millionth of the note's peak left, the decimation filter's last ringing
/// under the guard fade. That half is [`dropping_took_nothing_audible`].
#[test]
fn a_released_note_is_dropped_no_later_than_it_falls_silent() {
    let sound = quick_carrier_slow_modulator();
    let mut player = built_at(Quality::DEFAULT, &sound);

    // The modulator's release takes far longer than the carrier's. If the note were held for the
    // slower of the two it would outlast its own silence by a wide margin.
    let heard = longest_tail(&sound.operators[0].envelope);
    let unheard = longest_tail(&sound.operators[1].envelope);
    assert!(
        unheard > heard * 10.0,
        "the fixture is not testing anything: the part that is heard falls in {heard} seconds and \
         the part that is not in {unheard}"
    );

    // Rendered past the point the carrier is silent, but well short of the end of the modulator's
    // release.
    let mut after = Vec::new();
    let mut last_sounding = None;
    let release_at = released_through_the_ring(
        &mut player,
        60,
        blocks_in(0.25),
        f64::midpoint(heard, unheard),
        |_, block, since| {
            after.extend_from_slice(block);
            if block.iter().any(|sample| *sample != 0.0) {
                last_sounding = Some(since);
            }
        },
    );
    let sounded_for = seconds_of(last_sounding.expect("the note was produced at all"));
    assert!(
        sounded_for <= heard + 0.05,
        "the note went on being produced for {sounded_for} seconds after the key came up, when \
         the part that is heard is silent after {heard}"
    );
    assert!(
        player.notes().released().next().is_none(),
        "the note was still being held open after it had gone silent, occupying one of the \
         {MOST_NOTES} places the instrument has"
    );

    // The player's last sample of the note, at the stream position it was made for: the output
    // peak limiter delays everything by its lookahead.
    let player_last = release_at
        + after
            .iter()
            .rposition(|sample| *sample != 0.0)
            .expect("the note was produced after its note-off")
        - player.limiter.delay_in_samples();
    dropping_took_nothing_audible(&sound, release_at, player_last);
}

/// What dropping the note of [`a_released_note_is_dropped_no_later_than_it_falls_silent`] took
/// away: the same two operators, released at `release_at` and never dropped, rendered on through
/// the engine past the carrier's silence, are exactly zero from the drop on, and after
/// `player_last`, the player's last sample of the note, hold no more than a millionth of its peak.
fn dropping_took_nothing_audible(sound: &Sound, release_at: usize, player_last: usize) {
    let heard = longest_tail(&sound.operators[0].envelope);
    let shape = prepare(sound.operators[0].controls);
    let modulator = prepare(sound.operators[1].controls);
    let held = seconds_of(release_at);
    let mut voice = Voice::carrier_and_modulator(
        &shape,
        Frequency::new(261.625_565_300_598_6).expect("middle C"),
        Phase::new(0.0).expect("the start of a cycle"),
        Level::DX7_FULL,
        &modulator,
        FrequencyRatio::new(2.0).expect("a positive ratio"),
        ModulationIndex::new(0.5).expect("an amount"),
    );
    voice.operators[0].envelope = sound.operators[0].envelope;
    voice.operators[1].envelope = sound.operators[1].envelope;
    voice.released = Some(Moment::new(held).expect("a real moment"));
    let total = whole((held + heard * 3.0 + 0.1) * RATE);
    let out = rendered_never_dropped(&voice, total);

    let dropped_at = whole((held + heard + FADE_MILLISECONDS / 1000.0) * RATE);
    assert!(dropped_at < total);
    assert!(
        out[..dropped_at].iter().any(|sample| *sample != 0.0),
        "the note made no sound before it was dropped, so this compares nothing"
    );
    assert!(
        out[dropped_at..].iter().all(|sample| *sample == 0.0),
        "the note, never dropped, still sounded after the point it is dropped"
    );
    // And the player did not drop it while it could be heard: what the note, never dropped,
    // still had to produce after the player's last sample of it is the decimation filter's
    // last ringing, under the guard fade: 3.8e-7 of the peak, measured 2026-12-01. Dropped at
    // 60% of its tail it was 8.8e-4, past the bound of 1e-6.
    let left_after = peak(&out[player_last + 1..]) / peak(&out);
    println!(
        "after the player's last sample of the note, the note never dropped had at most \
         {left_after:.3e} of its peak left"
    );
    assert!(
        left_after < 1e-6,
        "the player stopped producing the note at sample {player_last}, when it still had \
         {left_after:.3e} of its peak to come: it was dropped while it could still be heard"
    );
    let modulator_moving = phaisor_engine::op::envelope_level(
        &sound.operators[1].envelope,
        Moment::new(held + heard * 3.0).expect("a real moment"),
        Some(Moment::new(held).expect("a real moment")),
    );
    assert!(
        modulator_moving > 0.0,
        "the modulator had stopped too, so the drop is not tested against a part still moving"
    );
}

/// A note whose carrier never falls silent is never cut off: for a minute after the note-off, no
/// block is silent.
///
/// The DX7's fourth envelope level is where an operator sits once the key is up, and a patch may
/// set it high: nineteen of the collection's 1,312 patches do, `TRAIN` among them, and the DX7
/// plays them for as long as the note lives. Cutting such a note off at a fixed time steps to
/// silence: on `TRAIN`, about eighteen seconds after the note-off, a step of 0.032 on a patch
/// whose own level there was 0.02, the click `CMP.IO`'s constraint on note endings forbids.
#[test]
fn a_note_whose_heard_part_never_falls_silent_is_not_cut_off() {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.operators[0].level = Level::DX7_FULL;
    // Full level while the key is down, and full level after the note-off.
    sound.operators[0].envelope = falling_to(1.0, 50);
    let mut player = built_at(Quality::DEFAULT, &sound);

    // For a minute after the note-off it is still sounding, and no block in that minute is
    // silent, which is what a cut would produce.
    let mut silent_blocks = 0_u64;
    let mut loudest = 0.0_f64;
    released_through_the_ring(&mut player, 60, blocks_in(0.25), 60.0, |_, block, _| {
        let peak = peak(block);
        if peak == 0.0 {
            silent_blocks += 1;
        }
        loudest = loudest.max(peak);
    });
    assert!(
        loudest > 0.0,
        "a sound written to go on after the key comes up produced nothing at all"
    );
    assert_eq!(
        silent_blocks, 0,
        "a sound written to go on after the key comes up was cut off: {silent_blocks} of the \
         blocks in the minute after the key came up were silent"
    );
}

/// An envelope that falls at a stated rate, with rate scaling making it faster towards the top of
/// the keyboard.
fn falling_to_with_scaling(level: f64, speed: u8, scaling: u8) -> Envelope {
    Envelope {
        scaling: RateScaling::new(scaling).expect("a scaling under 8 is a setting"),
        ..falling_to(level, speed)
    }
}

/// One carrier at full level whose release, at rate 40, rate scaling makes far faster at the top
/// of the keyboard than as written.
fn scaled_release() -> Sound {
    let mut sound = Sound::one_operator(ordinary_tone());
    sound.operators[0].level = Level::DX7_FULL;
    sound.operators[0].envelope = falling_to_with_scaling(0.0, 40, 7);
    sound
}

/// A released note is dropped when its own release has ended at the key played, not when the
/// patch's longest release could: at key 96 with rate scaling at 7, the note stops sounding and is
/// no longer rendered within 0.05 s of its release at that key.
///
/// Rate scaling makes an envelope run faster towards the top of the keyboard. A release length
/// taken from the envelope as written, which is how it runs at the bottom of the keyboard, renders
/// a high note for several times as long as its own release lasts, every one of those samples
/// exactly zero. `STRINGS 8`, a short pizzicato patch, was rendered for 3.70 s at an octave above
/// middle C, where its own release takes 0.82 s and it is inaudible after 0.58 s, enough under a
/// rapid trill to make the audio stutter. Across the collection's 1,312 patches the correction
/// takes a median of 0.93 s and a mean of 3.61 s off how long a note is rendered.
#[test]
fn a_released_note_is_dropped_when_its_own_fall_has_ended() {
    let sound = scaled_release();

    // The fixture tests something only if the key makes a real difference to the release.
    let written = longest_tail(&sound.operators[0].envelope);
    let high = Key::new(96).expect("96 is a key");
    let at_the_key = longest_tail(&sound.operators[0].envelope.played_at(high));
    assert!(
        written > at_the_key * 3.0,
        "the fixture is not testing anything: the fall is {written} seconds as written and \
         {at_the_key} at the key it is played at"
    );

    // Rendered well past the release at this key, and stopping short of the release as written.
    let mut player = built_at(Quality::DEFAULT, &sound);
    let mut last_sounding = None;
    let mut still_fading_at = None;
    released_through_the_ring(
        &mut player,
        96,
        blocks_in(0.05),
        f64::midpoint(written, at_the_key),
        |player, block, since| {
            if block.iter().any(|sample| *sample != 0.0) {
                last_sounding = Some(seconds_of(since));
            }
            if player.notes().released().next().is_some() {
                still_fading_at = Some(seconds_of(since));
            }
        },
    );

    let last_sounding = last_sounding.expect("the note sounded at all");
    assert!(
        last_sounding <= at_the_key + 0.05,
        "the note was still sounding {last_sounding} seconds after the key came up, where its own \
         fall at this key takes {at_the_key}"
    );
    let held_for = still_fading_at.expect("the note was fading at all");
    assert!(
        held_for <= at_the_key + 0.05,
        "the note was still being produced {held_for} seconds after the key came up, where its \
         own fall at this key takes {at_the_key} and the fall as written takes {written} — the \
         sound is being measured at the bottom of the keyboard rather than at the key played"
    );
}

/// Dropping a note early drops only exact zeros.
///
/// The companion to the test above, showing that the correction changes no sample. It renders one
/// note through the engine directly, past the moment this component stops rendering it, and
/// asserts that every sample from that moment on is exactly zero, so a listener cannot tell the
/// two apart.
#[test]
fn what_is_dropped_early_was_already_exactly_zero() {
    let sound = scaled_release();
    let note = 96_u8;
    let key = Key::new(note).expect("96 is a key");
    let at_the_key = longest_tail(&sound.operators[0].envelope.played_at(key));
    let held = 0.05;

    let shape = prepare(ordinary_tone());
    let hertz = 440.0 * 2.0_f64.powf((f64::from(note) - 69.0) / 12.0);
    let mut voice = Voice::single(
        &shape,
        Frequency::new(hertz).expect("a real note has a real pitch"),
        Phase::new(0.0).expect("the start of a cycle is a position"),
        Level::DX7_FULL,
    );
    voice.operators[0].envelope = sound.operators[0].envelope;
    voice.released = Some(Moment::new(held).expect("a real moment"));
    let total = whole((held + at_the_key * 3.0) * RATE);
    let out = rendered_never_dropped(&voice, total);

    // Everything from the moment this component stops rendering the note: the envelope's own end,
    // plus the 3 ms guard every note ending carries.
    let guard = 0.003;
    let stops_at = whole((held + at_the_key + guard) * RATE);
    assert!(
        stops_at < total,
        "the fixture did not render past the point the note is dropped"
    );
    let after: Vec<(usize, f64)> = out[stops_at..]
        .iter()
        .enumerate()
        .filter(|(_, sample)| **sample != 0.0)
        .map(|(index, sample)| (index + stops_at, *sample))
        .collect();
    assert!(
        after.is_empty(),
        "{} samples after the note is dropped were not zero; the first is {:?} — dropping the \
         note would therefore cut something a listener could hear",
        after.len(),
        after.first()
    );
    assert!(
        out[..stops_at].iter().any(|sample| *sample != 0.0),
        "the fixture produced nothing at all before the note is dropped, so it asserts nothing"
    );
}

/// A transposed note is dropped when its fall has ended at the key it sounds at, not at the key
/// played: key 96 transposed down two octaves sounds after its note-off for exactly as long as key
/// 72 played with no transpose.
///
/// The renderer scales an envelope's rates by the key a note sounds at, its transpose applied, as
/// the DX7 does. Rate scaling makes the release faster towards the top of the keyboard, so a note
/// transposed down and judged at the key played is judged by a faster release than the one being
/// rendered, and is dropped while it still sounds: a step to silence. Note cutoff is off, so that
/// the note ends by its envelope alone.
#[test]
fn a_transposed_note_is_dropped_when_its_fall_has_ended_at_the_key_it_sounds() {
    let (pressed, sounds, transpose) = (96_u8, 72_u8, -24_i8);
    let envelope = scaled_release().operators[0].envelope;
    let fall_at = |note: u8| longest_tail(&envelope.played_at(Key::new(note).expect("a key")));
    // The fixture tests something only if the key makes a real difference to the release.
    assert!(
        fall_at(sounds) > fall_at(pressed) * 2.0,
        "the fixture is not testing anything: the fall takes {} s at the key played and {} s at \
         the key it sounds",
        fall_at(pressed),
        fall_at(sounds)
    );
    let last_sounding = |note: u8, transpose: i8| {
        let sound = Sound {
            transpose: semitones(transpose),
            cutoff: Cutoff::OFF,
            ..scaled_release()
        };
        let mut player = built_at(Quality::DEFAULT, &sound);
        let mut last = None;
        released_through_the_ring(
            &mut player,
            note,
            blocks_in(0.05),
            fall_at(sounds) + 0.1,
            |_, block, since| {
                if let Some(index) = block.iter().rposition(|sample| *sample != 0.0) {
                    last = Some(since + index);
                }
            },
        );
        last.expect("the note sounded after its note-off")
    };
    let transposed = last_sounding(pressed, transpose);
    let untransposed = last_sounding(sounds, 0);
    println!(
        "key {pressed} transposed down to {sounds} last sounds {:.4} s after its note-off, key \
         {sounds} with no transpose {:.4} s; the fall takes {:.4} s at {pressed} and {:.4} s at \
         {sounds}",
        seconds_of(transposed),
        seconds_of(untransposed),
        fall_at(pressed),
        fall_at(sounds)
    );
    assert!(
        transposed == untransposed,
        "key {pressed} transposed down to {sounds} stopped sounding {:.4} s after its note-off, \
         where key {sounds} with no transpose sounds for {:.4} s: it was dropped while it still \
         sounded",
        seconds_of(transposed),
        seconds_of(untransposed)
    );
}
