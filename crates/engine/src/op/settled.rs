//! The value a feedback loop settles to, solved for directly: the mathematics the stepped loop of
//! [`super::feedback_value`] is checked against. Compiled for tests only, since that check is its
//! one use.

use super::{Frequency, ModulationIndex, Moment, value};
use crate::wave::{Phase, Waveform};

/// Which end of the bracket the last step of the solver replaced.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Replaced {
    /// No step has been taken.
    Neither,
    /// The lower end.
    Below,
    /// The upper end.
    Above,
}

/// The value a feedback loop settles to, where it settles at all.
///
/// It is the exact answer [`super::feedback_value`] must converge to at every setting where the
/// loop is stable, and `the_stepped_loop_settles_to_the_solved_value` asserts that the two agree.
/// That is the only check that the stepped loop is numerically right rather than only plausible;
/// without it the low settings would rest on a comparison with a render rather than with the
/// mathematics. It produces no audio.
///
/// It finds the `v` that satisfies
///
/// ```text
/// v = waveform(phase + feedback × v)
/// ```
///
/// where the phase is computed as [`value`] computes it, external phase offset included. The
/// equation is solved afresh at each moment, with no history, so this function holds no state and
/// may be asked for any moment in any order. At a feedback amount of exactly zero this is
/// [`value`], identical to the bit; the early return below is that guarantee, not an optimisation.
///
/// While `feedback` times the waveform's steepest slope stays below one, exactly one value
/// satisfies the equation, and a loop stepping forward in time settles to precisely that value.
/// Beyond that boundary (measured at 0.111 for the waveform imported patches use, where the DX7's
/// top settings ask for 0.25 and 0.5) more than one value satisfies it, the true system has no
/// single value at a moment, and which root the solver finds is its own deterministic choice
/// rather than the DX7's output. That is why this does not produce audio: 63.3% of the DX7's
/// factory patches play in that region.
///
/// The solver cannot fail. The residual `waveform(...) − v` is positive once `v` is below every
/// value the waveform can take and negative once `v` is above every one, and waveform values are
/// bounded (the waveform's crest-factor test bounds them). So a sign change is always bracketed,
/// and false position with the Illinois modification, which needs no derivative and keeps the root
/// enclosed at every step, narrows the bracket to the precision of the arithmetic. Everything is
/// on the stack.
///
/// implements: CAP.ENGINE.OP.SETTLED
/// uses: CAP.ENGINE.WAVE.EVALUATE
#[must_use]
pub(super) fn settled_feedback_value(
    shape: &Waveform,
    pitch: Frequency,
    start: Phase,
    at: Moment,
    modulation: f64,
    feedback: ModulationIndex,
) -> f64 {
    let strength = feedback.get();
    if strength == 0.0 {
        return value(shape, pitch, start, at, modulation);
    }
    let residual = |v: f64| value(shape, pitch, start, at, modulation + strength * v) - v;

    // Bracket the sign change by doubling outward. The limit of 1024 is far beyond any value a
    // prepared waveform can reach and exists only so that the loop provably ends. Leaving through
    // it would mean the boundedness guarantee had failed, and the plain value is then the answer
    // least likely to surprise a caller, as `position` does for an impossible phase offset.
    let mut below = -1.0;
    let mut at_below = residual(below);
    while at_below < 0.0 && below > -1024.0 {
        below *= 2.0;
        at_below = residual(below);
    }
    let mut above = 1.0;
    let mut at_above = residual(above);
    while at_above > 0.0 && above < 1024.0 {
        above *= 2.0;
        at_above = residual(above);
    }
    if at_below < 0.0 || at_above > 0.0 {
        return value(shape, pitch, start, at, modulation);
    }

    // False position with the Illinois modification: propose where the straight line between the
    // two ends crosses zero; keep the end whose sign the proposal did not share; and when the
    // same end survives twice running, halve its stored residual so that the next proposal moves
    // towards it. The limit of 64 steps only makes the loop provably end: it almost always leaves
    // through the exact-zero return, or by narrowing the bracket to the arithmetic's precision,
    // well before.
    let mut replaced = Replaced::Neither;
    let mut best = 0.5 * (below + above);
    let mut best_size = f64::INFINITY;
    for _ in 0..64 {
        #[expect(
            clippy::float_cmp,
            reason = "guards the division below, which is by exactly their difference"
        )]
        let proposal = if at_below == at_above {
            0.5 * (below + above)
        } else {
            (below * at_above - above * at_below) / (at_above - at_below)
        };
        let proposal = if proposal > below && proposal < above {
            proposal
        } else {
            0.5 * (below + above)
        };
        let at_proposal = residual(proposal);
        if at_proposal.abs() < best_size {
            best = proposal;
            best_size = at_proposal.abs();
        }
        if at_proposal == 0.0 {
            return proposal;
        }
        if at_proposal > 0.0 {
            below = proposal;
            at_below = at_proposal;
            if replaced == Replaced::Below {
                // The upper end has survived twice running.
                at_above *= 0.5;
            }
            replaced = Replaced::Below;
        } else {
            above = proposal;
            at_above = at_proposal;
            if replaced == Replaced::Above {
                // The lower end has survived twice running.
                at_below *= 0.5;
            }
            replaced = Replaced::Above;
        }
        if above - below <= f64::EPSILON * (above.abs() + below.abs() + 1.0) {
            break;
        }
    }
    best
}
