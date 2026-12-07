//! How long a released note is rendered, and the ramps that keep every ending and every change of
//! setting free of steps.

use phaisor_engine::graph::Operator;
use phaisor_engine::op::{
    Envelope, Moment, SHORTEST_SEGMENT, envelope_level, longest_tail, tail_after,
};
use phaisor_engine::render::SampleRate;

use super::FADE_MILLISECONDS;
use super::voice::PreparedSound;
use crate::convert::{position_to_f64, whole_samples};
use crate::notes::ReleasedNote;

/// The guard ramp's length in samples at this rate.
///
/// At the rates audio devices commonly offer this is between about a hundred and a few hundred
/// (144 at 48 kHz), and it is never zero, because a ramp of no length would be no ramp.
pub(super) fn fade_samples_for(rate: SampleRate) -> u32 {
    let samples = FADE_MILLISECONDS / 1000.0 * rate.get();
    whole_samples(samples.round().max(1.0)).max(1)
}

/// The moment this many samples into a note.
///
/// Computed as an integer sample count over the rate, never by accumulating a step, so that the
/// same absolute sample reached by two routes gets the same moment. That keeps consecutive blocks
/// joining exactly.
pub(super) fn moment_of(samples_into_the_note: u64, rate: SampleRate) -> Moment {
    // A count of samples over a positive rate is finite and not negative, so this is always a
    // moment and the fallback is never taken; it is there so that no step on the audio thread can
    // panic.
    Moment::new(position_to_f64(samples_into_the_note) / rate.get()).unwrap_or(Moment::ZERO)
}

/// How far through a crossfade of `over` samples starting at `from` the stream is at this
/// position: 0 at the start, 1 when done.
pub(super) fn crossed_by(from: u64, over: u32, position: u64) -> f64 {
    if over == 0 {
        return 1.0;
    }
    let done = position.saturating_sub(from);
    if done >= u64::from(over) {
        return 1.0;
    }
    position_to_f64(done) / f64::from(over)
}

/// The shortest a release may actually be, in seconds.
///
/// A floor, not a setting. An envelope with a release of zero takes the output from wherever it
/// had reached straight to silence between one sample and the next, and that step is a click, the
/// fault the ramp of [`FADE_MILLISECONDS`] prevents. So a release shorter than that ramp is played
/// as the ramp.
///
/// The two floors agree. This one is pinned by the measurement of the step it achieves without
/// clicking; `SHORTEST_SEGMENT`, the engine's floor under every envelope segment, is the same 3 ms.
/// Taking the larger of the two keeps this component rendering a released note for at least as
/// long as the engine's envelope takes to reach zero, whichever figure changes next.
fn shortest_release_seconds() -> f64 {
    (FADE_MILLISECONDS / 1000.0).max(SHORTEST_SEGMENT)
}

/// Whether a released note has already reached silence by this stream position.
///
/// The exact answer for the note actually played, where [`release_samples_for`] gives only an
/// upper bound for the patch. Two things make the true release shorter than that bound, and both
/// are properties of the note rather than of the patch:
///
/// - The key. Rate scaling makes an envelope run faster towards the top of the keyboard, applied
///   in `Envelope::played_at`. The bound is taken from the envelope as written, which is how it
///   runs at the bottom of the keyboard.
/// - The moment of note-off. The bound is taken from the highest level the operator can reach. A
///   note released before it gets there starts its release from lower and reaches zero sooner.
///   `tail_after` answers for the note; `longest_tail` answers for the worst case.
///
/// The key is the one the note sounds at, its transpose applied, because that is the key the
/// renderer scales the envelope by. Pitch bend, master tuning and glide do not move it: they reach
/// the engine as phase offsets rather than by changing the pitch the voice was built with. So the
/// envelope this evaluates is the envelope being rendered, and for a carrier at its full level the
/// output is exactly zero from this moment on: this corrects bookkeeping and does not change the
/// output.
///
/// A carrier below its full level is the exception. Its release can end on a constant level just
/// above zero, which this does not see, and the note is dropped from there with a step: measured
/// on 2026-12-05 at 1.5e-6 of full scale, about -116 dBFS, on `GLOKENSPL` (ROM2A) at key 84 and
/// velocity 60, where at velocity 127 its last sample is 3.6e-11.
///
/// Measured across the collection of 41 DX7 banks (1,312 patches), for a 20 ms note an octave above
/// middle C: this takes a median of 0.93 s and a mean of 3.61 s off how long a note is rendered,
/// and on `STRINGS 8` it takes 3.70 s to 0.82 s.
pub(super) fn has_fallen_silent(
    prepared: &PreparedSound,
    fade: &ReleasedNote,
    at: u64,
    rate: SampleRate,
) -> bool {
    let key = prepared.key_sounded(fade.note.pitch);
    let released = moment_of(fade.from.saturating_sub(fade.note.began_at), rate);
    let mut longest = 0.0_f64;
    for (which, operator) in Operator::ALL.into_iter().zip(&prepared.operators) {
        if !prepared.algorithm.is_carrier(which) {
            continue;
        }
        let played = operator.envelope.played_at(key);
        // A carrier that never reaches silence keeps the note alive, exactly as the bound does.
        if !falls_silent(&played) {
            return false;
        }
        longest = longest.max(tail_after(&played, released));
    }
    // The guard ramp is added after the envelope's end, not used as a floor under it. The
    // envelope reaches exactly zero, but the renderer's decimation filter carries a few samples of
    // tail past that, so stopping at the envelope's own end leaves a residue at the join: measured
    // at 8.1e-6, about two thousand times below the click bound and inaudible, but a step where
    // there should be none. The same 3 ms that guards every note ending covers the filter's tail
    // many times over and costs a hundredth of what is saved.
    position_to_f64(at.saturating_sub(fade.from)) / rate.get()
        >= longest + shortest_release_seconds()
}

/// Whether this operator's envelope reaches silence after note-off.
///
/// Asked of the engine rather than computed here, by evaluating the envelope well past the end of
/// the release and testing for exactly zero. The engine returns exactly zero at or below the DX7's
/// envelope floor, and it alone defines where that floor is: a second copy of the release
/// arithmetic here would drift from it by a rounding step.
///
/// Not every envelope reaches silence. On the DX7, Level 4 is where the envelope sits after
/// note-off, and a patch can set it high: 19 of the collection's 1,312 patches do, `TRAIN` among
/// them. Such a note sounds for as long as it is allowed to.
fn falls_silent(envelope: &Envelope) -> bool {
    // Twice the tail plus a second: the tail is the longest the release can take from the
    // envelope's highest level, so anything past it has settled at Level 4.
    let settled = Moment::new(longest_tail(envelope).mul_add(2.0, 1.0)).unwrap_or(Moment::ZERO);
    // Exactly zero: the engine returns exactly zero at or below the DX7's floor, and anything
    // else is still sound.
    envelope_level(envelope, settled, Some(Moment::ZERO)) == 0.0
}

/// How long, in samples, a released note must be rendered before it is silent.
///
/// The longest release of any carrier, floored by this component's guard ramp. A note's output is
/// the sum of its carriers, so once every carrier is at exactly zero the note produces exactly
/// zero, whatever the modulators feeding them are still doing.
///
/// Carriers only, not all six operators. A modulator is audible through its carrier only while the
/// carrier sounds. Measured with all six counted: on 908 of the collection's 1,312 patches a
/// released note was held for more than five seconds after it had gone completely silent, and on
/// ten for 355 s, each occupying a voice and rendered every block.
/// `a_released_note_is_dropped_no_later_than_it_falls_silent` asserts the samples are unchanged.
///
/// A note whose carriers do not all reach silence never ends, and this returns [`u32::MAX`] for
/// it, which at any real sample rate is longer than any session. Cutting such a note off at a fixed
/// time steps to silence: measured at 0.032 on a patch whose own level was 0.02, the click this
/// component's constraint forbids.
///
/// Rounded up, and then one sample further. The envelope reaches exactly zero at the end of its
/// release; a note stopped at the sample before that would end on whatever the envelope had left.
/// One extra sample guarantees the last sample rendered is at or past the envelope's zero.
pub(super) fn release_samples_for(prepared: &PreparedSound, rate: SampleRate) -> u32 {
    let mut longest = shortest_release_seconds();
    for (which, operator) in Operator::ALL.into_iter().zip(&prepared.operators) {
        if !prepared.algorithm.is_carrier(which) {
            continue;
        }
        if !falls_silent(&operator.envelope) {
            return u32::MAX;
        }
        // Floored here as well as in the engine, so that this component renders a released note
        // for at least as long as its own guard ramp, whichever of the two figures changes next.
        longest = longest.max(longest_tail(&operator.envelope));
    }
    // Saturating: a release long enough to reach `u32::MAX` samples would last a day.
    whole_samples(((longest * rate.get()).ceil() + 1.0).max(1.0))
}
