//! What the interface costs audio rendering, measured rather than argued.

use phaisor_engine::op::Key;
use phaisor_engine::render::Quality;
use phaisor_engine::wave::{Controls, FromSine, Travel, Unit, sine_of};
use phaisor_io::notes::Message;
use phaisor_io::sound::Sound;

use super::{Benchmark, Standing};
use crate::convert::{count_to_f64, stream_position};
use crate::offline;

/// The interface's cost to audio rendering.
///
/// The condition on the interface is that audio takes priority over it and the interface must not
/// slow it appreciably. Two things are timed here, and they answer different questions:
///
/// - The cost of a block while a control is being moved, against its cost while nothing is. This
///   is the audio side of the trade, and the half the condition is about.
/// - The cost of computing one control's even travel, which is the interface's own work and what
///   would make a control feel slow under the hand.
#[derive(Debug, Clone)]
pub struct Interference {
    /// The worst block's time, in seconds, with nothing being moved.
    pub undisturbed: f64,
    /// The worst block's time, in seconds, with a new waveform setting arriving every block.
    ///
    /// The worst and not the fastest, deliberately. Elsewhere in this module the fastest run is
    /// reported, because the question is what the work costs and a slow run measures the machine's
    /// load. Here the question is whether a block can miss its deadline, and a deadline concerns
    /// the worst block, not the typical one. Crossfading a change costs extra in exactly one
    /// block, the one the change landed in, so the fastest would report the blocks where nothing
    /// happened.
    pub while_moving: f64,
    /// The worst time, in seconds, to compute one control's even travel, which the interface does
    /// per movement.
    pub laying_out_a_control: f64,
    /// The duration of the block being filled, in seconds.
    pub block_lasts: f64,
    /// The standing of these figures.
    pub standing: Standing,
}

impl Interference {
    /// The block's cost while a control is moving, as a multiple of the undisturbed cost.
    #[must_use]
    pub fn extra_while_moving(&self) -> f64 {
        if self.undisturbed <= 0.0 {
            return f64::INFINITY;
        }
        self.while_moving / self.undisturbed
    }

    /// The fraction of the time available that a block takes while a control is moving.
    #[must_use]
    pub fn worst_fraction_of_real_time(&self) -> f64 {
        self.while_moving / self.block_lasts
    }
}

/// The lowest key played, C3. Each further note is the next key up, so at most 80 notes sound.
const LOWEST_KEY: u8 = 48;

impl Benchmark {
    /// Times the audio thread's block with and without a control being moved, and the interface's
    /// own work of laying out one control.
    ///
    /// `notes` notes are held, one per key from C3 upward; none is taken as one, and more than the
    /// 80 keys from there to the top of the MIDI range as 80.
    ///
    /// implements: CAP.TOOLING.BENCHMARK
    /// uses: CAP.IO.PLAY
    #[must_use]
    pub fn interface_cost(&self, notes: usize, quality: Quality) -> Interference {
        let block = self.block.get();
        // Clamped into range, so that this cannot fail.
        let unit = |value: f64| Unit::new(value.clamp(0.0, 1.0)).unwrap_or(Unit::ZERO);
        let controls_at = |first: f64| Controls {
            interior: unit(0.05),
            shape: [unit(first), unit(0.1), unit(0.6)],
        };
        // Every patch, the first included, carries the oversampling setting being measured, which
        // the player is built at. `Sound::one_operator` sets the opening setting, and
        // `change_sound` obeys the delivered patch's setting, so without this the while-moving
        // loop would measure the opening setting from its first change onward, whatever this
        // function was asked to measure, and read faster under disturbance than without.
        let sound_at = |first: f64| {
            let mut sound = Sound::one_operator(controls_at(first));
            sound.quality = quality;
            sound
        };
        let playing = || {
            let mut player = offline::player(&sound_at(0.9), self.rate, self.block);
            for note in (LOWEST_KEY..=127).take(notes.max(1)).filter_map(Key::new) {
                player.apply(
                    Message::NoteOn {
                        note,
                        velocity: 100,
                    },
                    0,
                );
            }
            player
        };
        let start_of_block = |run: usize| stream_position(run * block);
        let mut out = vec![0.0; block];

        let mut player = playing();
        let undisturbed = self.timed(|run| {
            player.fill_without_reading_messages(&mut out, start_of_block(run));
        });
        std::hint::black_box(&out);

        // The same, with a new waveform setting arriving before every block: faster than any hand
        // can move a control, so this is the worst the interface can do to the audio.
        let mut player = playing();
        let while_moving = self.timed(|run| {
            let at = start_of_block(run);
            let along = 0.9 - count_to_f64(run % 40) * 0.02;
            player.change_sound(&sound_at(along.clamp(0.0, 1.0)), at);
            player.fill_without_reading_messages(&mut out, at);
        });
        std::hint::black_box(&out);

        // The interface's own work: laying out the Knot's even travel for where the other three
        // dials sit, which it does per movement of any of them.
        let others = sine_of(
            controls_at(0.9),
            FromSine {
                departure: Unit::ZERO,
                bearing: Unit::ZERO,
                tilt: Unit::HALF,
            },
        );
        let laying_out = self.timed(|_| {
            let travel = Travel::along_the_narrowed_knot(others);
            std::hint::black_box(travel.value_at(0.5));
        });

        Interference {
            undisturbed: undisturbed.slowest,
            while_moving: while_moving.slowest,
            laying_out_a_control: laying_out.slowest,
            block_lasts: self.block_lasts(),
            standing: self.standing,
        }
    }
}
