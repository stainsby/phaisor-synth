//! Filling a block allocates and frees no memory on the thread that fills it.
//!
//! A counting global allocator counts every allocation and every release made on the filling thread
//! while counting is switched on, and the count must stay at zero across blocks that play chords
//! through a change of patch, a change of every instrument setting, pitch bend, the mod wheel, the
//! sustain pedal, note cutoff, keyboard spread, the chorus and the reverb, with held notes handed
//! to the render threads, a key struck while a change of patch crossfades, and released notes
//! rendered on the filling thread. The player is built before counting starts, because building
//! it is where allocation belongs. Only the filling thread is counted. A render thread runs the
//! engine's renderer, whose own test counts it (`producing_samples_asks_for_no_memory` in
//! `crates/engine/tests`), between pops and pushes on rings that allocate nothing once built.
//!
//! It is its own test binary because a global allocator replaces the allocator of the whole
//! binary.

use phaisor_engine::chorus::ChorusMode;
use phaisor_engine::graph::classic;
use phaisor_engine::lfo::{Lfo, LfoDepth, LfoRate, PitchSensitivity};
use phaisor_engine::op::{Key, ModulationIndex, Transpose};
use phaisor_engine::render::spread::Spread;
use phaisor_engine::render::{Level, Quality, SampleRate};
use phaisor_engine::reverb::ReverbSettings;
use phaisor_io::notes::{Glide, GlideMode, GlideTime, Polyphony};
use phaisor_io::sound::{Cutoff, Sound, controls, default_envelope};
use phaisor_io::{Events, Message, Player, Settings};
use phaisor_test_support::allocations::{Counting, asked_for_in};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

const BLOCK: usize = 512;

/// The key with this number.
fn key(number: u8) -> Key {
    Key::new(number).expect("a key MIDI can send")
}

/// A six-operator patch with feedback, an LFO and a release, on a classic algorithm.
fn patch(algorithm: u8) -> Sound {
    let mut sound = Sound {
        algorithm: classic(algorithm).expect("one of the thirty-two"),
        lfo: Lfo {
            rate: LfoRate::new(70).expect("a real rate"),
            pitch_depth: LfoDepth::new(30).expect("a real depth"),
            pitch_sensitivity: PitchSensitivity::new(5).expect("a real setting"),
            ..Lfo::STILL
        },
        ..Sound::default()
    };
    for (which, operator) in sound.operators.iter_mut().enumerate() {
        let along = f64::from(u8::try_from(which).expect("six operators")) / 10.0;
        operator.controls = controls(0.3 + along, [0.4, 0.6 - along, 0.2 + along]);
        operator.level = Level::nearest(0.8 - along);
        operator.amount = ModulationIndex::new(0.5).expect("a real amount");
        operator.envelope = default_envelope();
    }
    sound.operators[5].feedback = ModulationIndex::new(0.4).expect("a real amount");
    sound
}

/// The same patch with every instrument setting moved from where it opens.
fn every_setting_moved(mut sound: Sound) -> Sound {
    sound.quality = Quality::Fine;
    sound.polyphony = Polyphony::new(8).expect("one of the choices");
    sound.chorus = ChorusMode::Two;
    sound.spread = Spread::nearest(0.8);
    sound.reverb = ReverbSettings::nearest(0.4, 0.7).with_width(0.6);
    sound.cutoff = Cutoff::OPENS_AT;
    sound.glide = Glide {
        mode: GlideMode::Always,
        time: GlideTime::at(15),
        glissando: true,
    };
    sound.split_point = Some(key(60));
    sound.transpose = Transpose::new(-5).expect("within two octaves");
    sound.osc_key_sync = false;
    sound
}

/// Plays a passage on a player built before counting starts, and returns the number of
/// allocations and releases made on this thread while it filled the blocks.
fn counted_while_playing() -> usize {
    let rate = SampleRate::new(48_000.0).expect("a real rate");
    let opening = patch(1);
    let mut player = Player::new(
        Settings {
            quality: opening.quality,
            rate,
            largest_block: BLOCK,
        },
        &opening,
    );
    let events = Events::new();
    let changed = every_setting_moved(patch(19));
    let upper = patch(32);
    let mut block = vec![0.0; BLOCK];
    let send = |message: Message| assert!(events.push(message), "the ring has room");

    // From the first block: in a running stream the first block is filled on the audio thread
    // too, so anything done once on first use must allocate nothing either.
    asked_for_in(|| {
        for index in 0..BLOCKS {
            let at = index * BLOCK as u64;
            match index {
                0 => {
                    for note in [40, 47, 52, 55, 59, 64, 67, 71, 76, 79] {
                        send(Message::NoteOn {
                            note: key(note),
                            velocity: 100,
                        });
                    }
                }
                5 => {
                    send(Message::Bend { position: 12_000 });
                    send(Message::Modulation { position: 100 });
                }
                // One patch on both splits, then the upper split's own.
                8 => player.change_sound(&changed, at),
                // A key struck on the upper split in the block its change begins, so that the
                // outgoing patch's bookkeeping for a new note is begun during the count too.
                10 => {
                    player.change_sounds(&changed, &upper, at);
                    send(Message::NoteOn {
                        note: key(84),
                        velocity: 100,
                    });
                }
                14 => {
                    send(Message::Sustain { down: true });
                    for note in [40, 47, 52, 55] {
                        send(Message::NoteOff { note: key(note) });
                    }
                }
                20 => send(Message::Sustain { down: false }),
                24 => player.change_sound(&opening, at),
                30 => {
                    for note in [59, 64, 67, 71, 76, 79] {
                        send(Message::NoteOff { note: key(note) });
                    }
                }
                _ => {}
            }
            player.fill(&mut block, at, &events);
        }
    })
}

/// How many blocks the passage lasts.
const BLOCKS: u64 = 80;

#[test]
fn a_block_filled_through_every_change_asks_for_no_memory() {
    let counted = counted_while_playing();
    println!(
        "filling {BLOCKS} blocks through every change, the first included: {counted} allocations \
         and releases"
    );
    assert_eq!(
        counted, 0,
        "filling a block allocated or released memory on the filling thread"
    );
}
