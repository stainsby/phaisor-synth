//! Note cutoff: ending a released note that has fallen inaudibly quiet. `CMP.IO`'s
//! `CAP.IO.CUTOFF`.
//!
//! Both triggers decide the same thing, when to start a short ramp to zero, and differ only in
//! what the note is measured against: its own peak, or the instrument's total output (masking).
//! While note cutoff is off no level is tracked and no gain applied; the ramp length and the hold
//! factor are still worked out once a block, and the trigger test returns at its first flag.

use phaisor_engine::render::SampleRate;

use super::memories::Remembered;
use crate::convert::{count_to_f64, position_to_f64, whole_samples};
use crate::sound::{Cutoff, ReleaseCurve};

/// A note's cutoff ramp, once it has begun.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ramp {
    /// The stream position the ramp began at.
    pub(super) from: u64,
    /// Its length in samples. Never 0.
    pub(super) over: u32,
    /// Its curve.
    pub(super) curve: ReleaseCurve,
}

impl Ramp {
    /// The gain at this position: 1 where the ramp began, 0 once it has finished.
    ///
    /// implements: CAP.IO.CUTOFF
    pub(super) fn gain_at(self, position: u64) -> f64 {
        self.curve
            .gain_at(position_to_f64(position.saturating_sub(self.from)) / f64::from(self.over))
    }

    /// Whether the ramp has finished by this position.
    pub(super) const fn finished_by(self, position: u64) -> bool {
        position.saturating_sub(self.from) >= self.over as u64
    }
}

/// A note's level as note cutoff reads it, recorded for the next block.
///
/// Two readings are kept. The peak is the highest the note has ever reached, which the first
/// trigger measures a fall against. The held reading is the recent peak, allowed to fall by at
/// most `hold_settles` across a block, and that is the answer to LFO dips: a patch with LFO
/// amplitude modulation dips below any threshold once a cycle and comes back, and reading the last
/// block alone would end such a note in its first dip.
///
/// A rate rather than a fixed wait: a fixed wait delays every ending, while a rate costs nothing on
/// a note falling more slowly than it, and delays only one falling faster.
///
/// implements: CAP.IO.CUTOFF
pub(super) fn remember_how_loud(slot: &mut Remembered, loudest: f64, hold_settles: f64) {
    slot.peak = slot.peak.max(loudest);
    slot.slow = loudest.max(slot.slow * hold_settles);
}

/// Whether this released note has fallen far enough to be ended.
///
/// One test with two triggers, because the note ends at whichever is reached first. One reading
/// for both, the held reading of [`remember_how_loud`], because both test the same thing: that the
/// note is inaudible.
///
/// The masking trigger cannot end a note that is the only thing sounding, because that note is the
/// level it is judged against, so it is a second trigger and never a replacement.
///
/// implements: CAP.IO.CUTOFF
pub(super) fn starts_its_cutoff(slot: &Remembered, cutoff: Cutoff, sounding_total: f64) -> bool {
    let heard_as = slot.slow;
    let own = cutoff.on && slot.peak > 0.0 && heard_as <= slot.peak * cutoff.below_its_own_peak();
    let masked = cutoff.masks()
        && sounding_total > 0.0
        && heard_as <= sounding_total * cutoff.below_everything_sounding();
    own || masked
}

/// The cutoff ramp's length in samples at this rate.
///
/// Never 0, so that a ramp always has a length and a note being cut off never stops between one
/// sample and the next.
///
/// And never shorter than the curve needs at the threshold in force: the player chooses the ramp
/// length but cannot choose one that clicks. The floor applies only at the aggressive end. At
/// 60 dB a note is ended at a thousandth of its own peak and any ramp is smooth; at 10 dB, the
/// bottom of the range, it is ended at about a third of its peak, and the quarter-circle curve
/// needs about 17 ms there against the 2 ms the control's minimum offers. The other two curves
/// need under 1 ms even then, so nothing the player sets is overridden except in the one case
/// that would click.
pub(super) fn cutoff_release_samples(cutoff: Cutoff, rate: SampleRate) -> u32 {
    let asked = (cutoff.release / 1000.0 * rate.get()).round();
    let needed = cutoff
        .curve
        .shortest_ramp_for(cutoff.below_its_own_peak(), phaisor_engine::op::CLICK_BOUND)
        .ceil();
    let samples = if needed.is_finite() {
        asked.max(needed)
    } else {
        asked
    };
    if samples.is_finite() && samples >= 1.0 {
        // Saturating: a ramp long enough to reach `u32::MAX` would last a day, and the control's
        // range tops out at 50 ms.
        whole_samples(samples)
    } else {
        1
    }
}

/// The factor by which note cutoff's reading of a note's level may fall across one block of this
/// many samples: [`Cutoff::FALL_PER_HOLD`] over each hold time.
///
/// 0 means it follows the note down exactly, as a hold time of zero requires.
pub(super) fn hold_decay_over(cutoff: Cutoff, samples: usize, rate: SampleRate) -> f64 {
    if cutoff.hold <= 0.0 || !cutoff.hold.is_finite() {
        return 0.0;
    }
    let seconds = count_to_f64(samples) / rate.get();
    let fall = Cutoff::FALL_PER_HOLD / 20.0 * seconds / (cutoff.hold / 1000.0);
    10.0_f64.powf(-fall)
}
