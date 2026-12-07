//! An envelope prepared once per block, and read at each moment.

use super::Envelope;
use super::dx7::{FLOOR, FULL, hold_seconds};
use super::segment::{Segment, doublings_of};
use crate::op::Moment;
use crate::wave::Unit;

/// An envelope with everything independent of the moment already computed.
///
/// Finding where a segment has reached needs its duration first, which needs its start and target
/// levels and how far the click bound stretched it. Those depend only on the envelope and the
/// key-release time, which hold for a whole block, so they are computed here once per block rather
/// than for every sample of every operator.
///
/// Every value is the one [`envelope_level`] would give, to the bit.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PreparedEnvelope {
    /// The three held stages, then the release stage, on the DX7's scale; see
    /// [`PreparedEnvelope::with_output_level`].
    stages: [Segment; 4],
    /// The key-release time, or `None` while the key is held.
    released: Option<f64>,
    /// The envelope's position once the three held stages are done, in doublings, on the stages'
    /// scale.
    settled: f64,
    /// How far below this engine's scale the stages sit, in doublings: zero or less.
    shift: f64,
    /// When the three held stages end, in seconds from the note's onset.
    settles_at: f64,
    /// The level once settled, already computed.
    ///
    /// Most of a held note is this one value. Converting doublings to a level costs a power of
    /// two, and a note held for a second at 48 kHz with 16× oversampling asks for it three quarters
    /// of a million times for the same answer. Computed once, the settled part of a note costs a
    /// comparison.
    settled_level: f64,
}

impl PreparedEnvelope {
    /// Compute everything about an envelope that does not depend on the moment.
    ///
    /// `released` is the key-release time, measured from the note's onset, or `None` while the key
    /// is held. It is fixed for a whole block, so the release stage is computed here too.
    #[must_use]
    pub(crate) fn of(envelope: &Envelope, released: Option<Moment>) -> Self {
        Self::with_output_level(envelope, released, 1.0)
    }

    /// The same, for an operator at a level below full: its output level, velocity sensitivity and
    /// keyboard level scaling combined as one fraction of full (`output_level`).
    ///
    /// The DX7 runs the envelope with that level already in it, and only a rise shows the
    /// difference. A decay moves the same number of doublings per second at any level, so applying
    /// the level afterwards gives the same decay. A rise does not: it starts from the same point
    /// whatever the operator's level, and speeds up by its distance from a fixed point above full.
    /// So on the DX7 a slow rise climbs the same path at output level 87 as at 99 and stops sooner,
    /// where applying the level afterwards climbs a path 9 dB lower throughout; measured on
    /// 2026-11-03, that alone put `STRINGS 5` 6.5 dB under the DX7's balance.
    ///
    /// The level returned is still a fraction of the operator's own full, so callers multiply by
    /// `output_level` as before; only the path is the DX7's.
    ///
    /// A level above full is treated as full. Keyboard level scaling can lift an operator above
    /// its output level, and following the DX7 there would lengthen a decay past what
    /// [`longest_tail`](super::longest_tail) guarantees the audio thread. Treated as full, every
    /// guarantee about how long a note lasts holds; a rise on such an operator follows the
    /// level-afterwards path, a known, small difference from the DX7.
    #[must_use]
    pub(crate) fn with_output_level(
        envelope: &Envelope,
        released: Option<Moment>,
        output_level: f64,
    ) -> Self {
        let shift = if output_level > 0.0 {
            output_level.log2().min(0.0)
        } else {
            0.0
        };
        // Every level below is on the DX7's scale: this engine's, lowered by how far below full
        // the operator's level is, and never below the DX7's floor.
        let place = |level: Unit| (doublings_of(level) + shift).max(FLOOR);
        let mut from = FLOOR;
        let mut starts = 0.0;
        let mut stages = [Segment::still(FLOOR, 0.0); 4];
        for (stage, (level, rate)) in envelope.levels[..3]
            .iter()
            .zip(envelope.rates[..3].iter())
            .enumerate()
        {
            let to = place(*level);
            // A stage between two equal levels is held, not skipped, and a first stage whose level
            // is zero waits before anything else happens. One exception follows the DX7: after a
            // first stage that waited at zero for any time, the DX7's envelope is below its own
            // floor, so a second stage to zero is a movement up to the floor and takes no time. A
            // first stage at rate 99 waits for no time, does not count as waiting, and leaves the
            // envelope at the floor, so a second stage to zero is then held.
            #[expect(
                clippy::float_cmp,
                reason = "levels placed by the same arithmetic are equal exactly when the patch \
                          sets them equal, which makes a held stage"
            )]
            let built = if stage == 0 && doublings_of(*level) == FLOOR {
                Segment::held(to, starts, hold_seconds(*rate, true))
            } else if to != from {
                Segment::of(from, to, *rate, starts, shift)
            } else if stage == 0 {
                // A level 1 above zero that the operator's low level puts at the floor: the DX7
                // arrives there at once.
                Segment::still(to, starts)
            } else if stage == 1 && to == FLOOR && stages[0].played > 0.0 {
                Segment::still(to, starts)
            } else {
                Segment::held(to, starts, hold_seconds(*rate, false))
            };
            starts += built.played;
            from = built.to;
            stages[stage] = built;
        }
        let settled = from;
        let released = released.map(Moment::get);
        if let Some(when) = released {
            let at_release = Self::held_at(&stages, settled, when);
            stages[3] = Segment::of(
                at_release,
                place(envelope.levels[3]),
                envelope.rates[3],
                when,
                shift,
            );
        }
        let mut shaped = Self {
            stages,
            released,
            settled,
            settles_at: starts,
            settled_level: 0.0,
            shift,
        };
        shaped.settled_level = shaped.level_of(settled - shift);
        shaped
    }

    /// A position on this engine's scale, as a level from zero to its own full.
    ///
    /// Silence is decided on the DX7's scale, where the floor is, so an operator at a low output
    /// level reaches exactly zero where the DX7's envelope reaches its floor.
    fn level_of(&self, doublings: f64) -> f64 {
        if doublings + self.shift <= FLOOR {
            // Exactly zero, not merely small; see `FLOOR`.
            0.0
        } else {
            (doublings - FULL).exp2().min(1.0)
        }
    }

    /// The envelope's position while the key is held.
    fn held_at(stages: &[Segment; 4], settled: f64, at: f64) -> f64 {
        for stage in &stages[..3] {
            if at < stage.starts + stage.played {
                return stage.at(at - stage.starts);
            }
        }
        settled
    }

    /// Whether `at`, in seconds, is in the settled part of a held note: after the three held
    /// stages and not after key release.
    fn is_settled_at(&self, at: f64) -> bool {
        at >= self.settles_at && self.released.is_none_or(|when| at <= when)
    }

    /// The operator's envelope level at a moment in a note, from zero to full.
    ///
    /// implements: CAP.ENGINE.OP.STRENGTH
    #[must_use]
    pub(crate) fn level_at(&self, at: Moment) -> f64 {
        // The settled part of a held note, which is most of it, with no computation; see
        // `settled_level`. Here rather than in `doublings`, which must return the count itself.
        if self.is_settled_at(at.get()) {
            return self.settled_level;
        }
        self.level_of(self.doublings(at))
    }

    /// The envelope's position at a moment, in doublings above silence.
    ///
    /// The same answer as [`level_at`](Self::level_at) before conversion to a level. LFO amplitude
    /// modulation needs it this way: the DX7 subtracts a fraction of an operator's whole count of
    /// doublings rather than a number of decibels, so a caller holding the level would have to
    /// take its logarithm again.
    ///
    /// [`ENVELOPE_FULL`](super::ENVELOPE_FULL) is the top of this scale, and
    /// [`modulated_level_at`](Self::modulated_level_at) converts a count back to a level once
    /// amplitude modulation is applied.
    #[must_use]
    pub(crate) fn doublings(&self, at: Moment) -> f64 {
        self.placed(at) - self.shift
    }

    /// The envelope's position at a moment, on the scale its stages are computed on.
    fn placed(&self, at: Moment) -> f64 {
        let at = at.get();
        if self.is_settled_at(at) {
            return self.settled;
        }
        match self.released {
            Some(when) if at > when => {
                let falling = &self.stages[3];
                // Compared against the end time, not against the difference. Subtracting one moment
                // from another is not exact: at the moment a caller computes as the end (release
                // time plus duration), the difference can come out a rounding step short, leaving
                // the note just above silence rather than at it. Adding is the caller's own
                // arithmetic, so the two agree exactly.
                // `a_released_note_reaches_silence_and_stays_there` asserts it.
                if at >= when + falling.played {
                    falling.to
                } else {
                    falling.at(at - when)
                }
            }
            _ => Self::held_at(&self.stages, self.settled, at),
        }
    }

    /// The moment after which this envelope is exactly zero, if it ever is.
    ///
    /// An operator at exactly zero contributes exactly zero, and the engine already skips one, but
    /// it finds out only by computing the envelope at every sample and reading zeros, which
    /// measured about half the cost of a percussive patch once the rest of it has decayed. This
    /// answers the same question once per block.
    ///
    /// `None` where the envelope never reaches silence, which is most sustained patches: a held
    /// note whose level 3 is above zero never goes silent, and nor does a released one whose
    /// level 4 is above zero.
    ///
    /// It answers for this envelope alone. LFO amplitude modulation is applied on top by
    /// [`PreparedEnvelope::modulated_level_at`] and is not accounted for here, so a caller using
    /// this must know that amplitude modulation is not acting on the operator.
    /// `an_envelope_that_says_it_is_quiet_is` asserts the answer against the level itself.
    #[must_use]
    pub(crate) fn silent_from(&self) -> Option<f64> {
        match self.released {
            None => (self.settled_level == 0.0).then_some(self.settles_at),
            Some(released_at) => {
                let fall = &self.stages[3];
                (self.level_of(fall.to - self.shift) == 0.0).then_some(released_at + fall.played)
            }
        }
    }

    /// The operator's level at a moment, after LFO amplitude modulation.
    ///
    /// The DX7 subtracts a fraction of an operator's whole count of doublings, not a number of
    /// decibels, so the same setting attenuates a loud operator more than a quiet one. That is its
    /// own arithmetic, which its source calls untuned; it is reproduced because every DX7 patch was
    /// voiced against it. [`crate::lfo::PreparedLfo::amp_attenuation`] supplies the fraction.
    ///
    /// `offset` converts this engine's count to the DX7's for this operator, and the caller
    /// computes it once per block: how far the DX7's ceiling sits above
    /// [`ENVELOPE_FULL`](super::ENVELOPE_FULL), plus the operator's output level, velocity scaling
    /// and keyboard level scaling, in doublings.
    ///
    /// At an `amp_attenuation` of exactly zero this is [`level_at`](Self::level_at), to the bit, so
    /// a patch without amplitude modulation is unchanged. The early return guarantees that, rather
    /// than the arithmetic.
    #[must_use]
    pub(crate) fn modulated_level_at(&self, at: Moment, offset: f64, amp_attenuation: f64) -> f64 {
        if amp_attenuation <= 0.0 {
            return self.level_at(at);
        }
        // On the DX7's scale, where the count is never negative.
        let theirs = (self.doublings(at) + offset).max(0.0);
        self.level_of(theirs * (1.0 - amp_attenuation) - offset)
    }
}

/// The operator's envelope level at a moment in a note, from zero to full.
///
/// `at` is measured from the note's onset. `released` is the key-release time, measured the same
/// way, or `None` while the key is held.
///
/// A note released before it has finished its attack decays from wherever it has reached. Fast
/// playing creates this case, and a stage-by-stage envelope most often gets it wrong: the release
/// does not wait for the earlier stages to finish, and does not jump to the held level first.
///
/// The same inputs always give the same value, bit for bit. Nothing is carried between calls and
/// nothing depends on the sample rate, so any moment in a note can be computed directly, in any
/// order.
///
/// implements: CAP.ENGINE.OP.STRENGTH
#[must_use]
pub fn envelope_level(envelope: &Envelope, at: Moment, released: Option<Moment>) -> f64 {
    PreparedEnvelope::of(envelope, released).level_at(at)
}

/// How long a note sounds after key release, in seconds, if released at a given moment.
///
/// Needed by everything that decides when a note has finished: the audio thread, the envelope
/// drawing, and the tools that render a note to a file. It depends on how far the envelope had
/// risen at key release, so it is computed rather than read from a setting.
///
/// Computed by the same code that produces the level, deliberately: a separate implementation of
/// the same arithmetic can disagree by a rounding step and leave a released note just above
/// silence at the moment this says it has ended, which
/// `a_released_note_reaches_silence_and_stays_there` catches.
#[must_use]
pub fn tail_after(envelope: &Envelope, released: Moment) -> f64 {
    PreparedEnvelope::of(envelope, Some(released)).stages[3].played
}

/// How long the envelope takes to reach level 3, in seconds.
///
/// The first three stages added together. A drawing of the envelope needs it to know how much of
/// the note to show before key release.
///
/// Computed by the same code that produces the level, for the reason given on [`tail_after`].
#[must_use]
pub fn time_to_settle(envelope: &Envelope) -> f64 {
    let shaped = PreparedEnvelope::of(envelope, None);
    shaped.stages[..3].iter().map(|stage| stage.played).sum()
}

/// When each of the three held stages ends, in seconds from the note's onset.
///
/// For a drawing's corners, which must fall where the audio's do. Summing
/// [`seconds_between`](super::seconds_between) for each stage misses a stage held between two
/// equal levels, which takes time without moving; this is the engine's own answer.
#[must_use]
pub fn stage_ends(envelope: &Envelope) -> [f64; 3] {
    let shaped = PreparedEnvelope::of(envelope, None);
    std::array::from_fn(|which| shaped.stages[which].starts + shaped.stages[which].played)
}
