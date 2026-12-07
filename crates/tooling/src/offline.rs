//! The instrument's own player, `CAP.IO.PLAY`, run away from an audio device: a sound played block
//! by block, as the audio thread plays it, with each message applied on the sample it is timed
//! for.
//!
//! Every measurement here that plays through the player builds it with [`player`], so that its
//! oversampling setting is set in one place, and all but the benchmark, which times each block
//! alone, play through [`play`], so that the route to the samples is written once: the sweep, the
//! reproduction measurement and the tests that play saved patches.

use std::num::NonZeroUsize;

use phaisor_engine::render::SampleRate;
use phaisor_io::notes::Message;
use phaisor_io::play::{Player, Settings};
use phaisor_io::sound::Sound;

use crate::convert::stream_position;

#[cfg(test)]
mod tests;

/// A message to the player, and the sample it is applied on, counted from the first sample played.
pub type Cue = (usize, Message);

/// A player for `sound` at `rate`, filling blocks of at most `block` samples.
///
/// The oversampling setting is the sound's own, [`Sound::quality`]: the player's settings and the
/// sound it plays cannot disagree.
#[must_use]
pub fn player(sound: &Sound, rate: SampleRate, block: NonZeroUsize) -> Player {
    Player::new(
        Settings {
            quality: sound.quality,
            rate,
            largest_block: block.get(),
        },
        sound,
    )
}

/// Plays `cues` through `player` from the start of its stream, and returns the first `samples`
/// samples it makes.
///
/// Each block is as long as the player takes, [`Player::largest_block`], and ends early where a cue
/// falls, so that every message is applied on its own sample, as the audio thread applies one, at
/// the start of a block. Cues are taken in order of their samples, and cues on the same sample in
/// the order given. A cue at or after `samples` is not applied.
///
/// `player` has filled no block yet: its stream starts here, at position 0.
#[must_use]
pub fn play(player: &mut Player, cues: &[Cue], samples: usize) -> Vec<f64> {
    let mut cues = cues.to_vec();
    cues.sort_by_key(|&(at, _)| at);
    let mut cues = cues.into_iter().peekable();
    let block = player.largest_block();
    let mut out = vec![0.0; samples];
    let mut at = 0;
    while at < samples {
        while let Some((_, message)) = cues.next_if(|&(when, _)| when <= at) {
            player.apply(message, stream_position(at));
        }
        let next = cues.peek().map_or(samples, |&(when, _)| when);
        let end = next.min(at + block).min(samples);
        player.fill_without_reading_messages(&mut out[at..end], stream_position(at));
        at = end;
    }
    out
}
