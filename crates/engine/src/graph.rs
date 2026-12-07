//! The algorithm: how six operators are routed, and what they produce together.
//!
//! Component `CMP.ENGINE.GRAPH`, specified in `docs/specifications/CMP.ENGINE.GRAPH.md`.
//!
//! Any operator may modulate any other and any may be a carrier. A modulator offsets the phase of
//! the operator it modulates; a carrier is summed to the output; an operator that is not a carrier
//! is heard only through the operators it modulates.
//!
//! The routing cannot contain a loop, because an operator's value needs the values of every
//! operator that modulates it, and a loop leaves no order in which the six can be computed. A
//! connection that would close one is refused when it is made, the one point where refusing is
//! cheap. Self-feedback is a per-operator amount, not a connection, and the two DX7 algorithms
//! whose feedback runs through more than one operator record that loop separately
//! ([`Algorithm::long_loop`]).
//!
//! This module knows nothing of sample rates, oversampling or envelopes: it routes, and it
//! evaluates the routed operators at the moments the renderer gives it. The thirty-two DX7
//! algorithms are in [`classic`].

use core::fmt;

mod classic;
mod evaluate;
#[cfg(test)]
mod tests;

pub use classic::{CLASSIC_ALGORITHMS, Classic, classic, classic_detail};
pub use evaluate::FeedbackState;
pub(crate) use evaluate::{
    CHUNK, Chunk, Divisor, OperatorLevels, OperatorParams, PreparedAlgorithm,
};

/// The number of operators in an algorithm: a structural constant of the instrument.
pub const OPERATORS: usize = 6;

/// One of the six operators, numbered from 1 as on the panel.
///
/// A type rather than a number, so that an operator out of range cannot be built and nothing that
/// runs while audio is produced has one to handle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Operator(u8);

impl Operator {
    /// All six, in order.
    pub const ALL: [Self; OPERATORS] = [Self(1), Self(2), Self(3), Self(4), Self(5), Self(6)];

    /// Operator `which`, numbered from 1, or `None` outside 1 to 6.
    ///
    /// There is no clamping: a different operator from the one asked for would connect the wrong
    /// operators.
    #[must_use]
    pub const fn new(which: u8) -> Option<Self> {
        if which >= 1 && which as usize <= OPERATORS {
            Some(Self(which))
        } else {
            None
        }
    }

    /// Its number, from 1.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    /// Its index in arrays of one entry per operator, from 0.
    #[must_use]
    pub const fn index(self) -> usize {
        self.0 as usize - 1
    }
}

impl fmt::Display for Operator {
    /// The operator's number, as the panel shows it.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{}", self.0)
    }
}

/// A connection refused because it would close a modulation loop.
///
/// A refusal is an answer, not a failure: a sound designer trying a connection that cannot work is
/// doing something reasonable, and needs both operators named to see the loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WouldLoop {
    /// The operator that would have been the modulator.
    pub from: Operator,
    /// The operator that would have been modulated: `from` itself, or one that already modulates
    /// `from`, directly or through other operators.
    pub to: Operator,
}

impl fmt::Display for WouldLoop {
    /// The refusal as an error message. The interface words it for the player itself.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { from, to } = *self;
        if from == to {
            write!(
                out,
                "connecting operator {from} to itself would make a loop"
            )
        } else {
            write!(
                out,
                "connecting operator {from} to operator {to} would make a loop"
            )
        }
    }
}

impl std::error::Error for WouldLoop {}

/// A feedback loop through more than one operator: the operator whose output is taken, and the
/// operator it returns into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LongLoop {
    /// The operator whose output is fed back. Its feedback amount is the loop's gain.
    pub tapped: Operator,
    /// The operator the output returns into, at the head of the chain that leads to `tapped`.
    pub into: Operator,
}

/// Which operators modulate which, which are carriers, and the order of computation.
///
/// The order is settled when the routing changes, never while audio is produced, which is why an
/// algorithm is built by [`Algorithm::empty`] and [`Algorithm::connect`] rather than assembled by
/// a caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Algorithm {
    /// `modulates[a][b]` is true when operator `a + 1` modulates operator `b + 1`.
    modulates: [[bool; OPERATORS]; OPERATORS],
    /// Which operators are carriers.
    carriers: [bool; OPERATORS],
    /// The six operators in an order where none comes before one that modulates it.
    order: [Operator; OPERATORS],
    /// The feedback loop through more than one operator, which only DX7 algorithms 4 and 6 have.
    /// A self-loop needs nothing recorded here: the operator's feedback amount says everything
    /// about it.
    long_loop: Option<LongLoop>,
}

impl Default for Algorithm {
    fn default() -> Self {
        Self::empty()
    }
}

impl Algorithm {
    /// Six operators, nothing connected, operator 1 a carrier.
    ///
    /// Operator 1 is a carrier so that an empty algorithm produces output: one that produces
    /// nothing cannot be told from a broken one.
    #[must_use]
    pub const fn empty() -> Self {
        let mut carriers = [false; OPERATORS];
        carriers[0] = true;
        Self {
            modulates: [[false; OPERATORS]; OPERATORS],
            carriers,
            order: Operator::ALL,
            long_loop: None,
        }
    }

    /// Whether `from` modulates `to`.
    #[must_use]
    pub const fn modulates(&self, from: Operator, to: Operator) -> bool {
        self.modulates[from.index()][to.index()]
    }

    /// Whether this operator is a carrier.
    #[must_use]
    pub const fn is_carrier(&self, which: Operator) -> bool {
        self.carriers[which.index()]
    }

    /// The order of computation: no operator comes before one that modulates it.
    ///
    /// implements: CAP.ENGINE.GRAPH.ORDER
    #[must_use]
    pub const fn order(&self) -> [Operator; OPERATORS] {
        self.order
    }

    /// The feedback loop through more than one operator, if this algorithm has one.
    #[must_use]
    pub const fn long_loop(&self) -> Option<LongLoop> {
        self.long_loop
    }

    /// Make `from` modulate `to`.
    ///
    /// Connecting operators already connected changes nothing and is not an error.
    ///
    /// implements: CAP.ENGINE.GRAPH.CONNECT
    /// uses: CAP.ENGINE.GRAPH.ORDER
    ///
    /// # Errors
    ///
    /// [`WouldLoop`] when `to` already reaches `from`, or is `from`: the connection would close a
    /// loop. Nothing is changed.
    pub fn connect(&self, from: Operator, to: Operator) -> Result<Self, WouldLoop> {
        if self.reaches(to, from) {
            return Err(WouldLoop { from, to });
        }
        let mut next = *self;
        next.modulates[from.index()][to.index()] = true;
        next.settle();
        Ok(next)
    }

    /// Stop `from` modulating `to`. Removing a connection that is not there changes nothing.
    ///
    /// Removing a connection cannot create a loop, so this cannot be refused.
    ///
    /// implements: CAP.ENGINE.GRAPH.CONNECT
    #[must_use]
    pub fn disconnect(&self, from: Operator, to: Operator) -> Self {
        let mut next = *self;
        next.modulates[from.index()][to.index()] = false;
        next.settle();
        next
    }

    /// Set whether this operator is a carrier.
    ///
    /// implements: CAP.ENGINE.GRAPH.CONNECT
    #[must_use]
    pub const fn set_carrier(&self, which: Operator, carrier: bool) -> Self {
        let mut next = *self;
        next.carriers[which.index()] = carrier;
        next
    }

    /// The operators that modulate `here`, in operator order, and how many there are.
    ///
    /// The order is the one phase offsets are summed in, which fixes the bits of the sum.
    pub(crate) fn modulators_of(&self, here: Operator) -> ([Operator; OPERATORS], usize) {
        let mut found = Operator::ALL;
        let mut count = 0;
        for other in Operator::ALL {
            if self.modulates(other, here) {
                found[count] = other;
                count += 1;
            }
        }
        (found, count)
    }

    /// Whether `from` reaches `to` by any chain of connections, including `from` being `to`.
    ///
    /// A depth-first walk with fixed-size arrays: six operators need six places, so nothing is
    /// allocated.
    fn reaches(&self, from: Operator, to: Operator) -> bool {
        if from == to {
            return true;
        }
        let mut seen = [false; OPERATORS];
        let mut stack = [from; OPERATORS];
        let mut depth = 1;
        seen[from.index()] = true;
        while depth > 0 {
            depth -= 1;
            let here = stack[depth];
            for next in Operator::ALL {
                if !self.modulates(here, next) || seen[next.index()] {
                    continue;
                }
                if next == to {
                    return true;
                }
                seen[next.index()] = true;
                stack[depth] = next;
                depth += 1;
            }
        }
        false
    }

    /// Which operators can change the output, given what travels along the routing.
    ///
    /// Found by walking backwards from the carriers that add anything to the sum, along
    /// connections that carry anything. The routing alone is not enough: every DX7 algorithm
    /// connects all six operators to a carrier, so a walk that read only the routing would skip
    /// nothing on an imported patch, where a modulation index or an output level of exactly zero
    /// is common.
    ///
    /// - `carries`: whether an operator sends anything to those it modulates. One whose modulation
    ///   index is exactly zero adds exactly zero to every phase offset, so its connections are not
    ///   routes.
    /// - `adds`: whether a carrier adds anything to the sum. One at an output level of exactly zero
    ///   adds exactly zero. Nor does it change the [`Divisor`], which is computed from the Level
    ///   settings, to which a Level of zero adds nothing.
    ///
    /// Feedback is the caller's to add: an operator with feedback carries state from one moment to
    /// the next and is computed however inaudible it is.
    #[must_use]
    pub(crate) fn reaching(
        &self,
        carries: [bool; OPERATORS],
        adds: [bool; OPERATORS],
    ) -> [bool; OPERATORS] {
        let seeds: [bool; OPERATORS] =
            core::array::from_fn(|which| self.carriers[which] && adds[which]);
        self.feeding(carries, seeds)
    }

    /// Which operators reach a given set, walking backwards along the routing.
    ///
    /// The walk [`reaching`](Self::reaching) makes, from the seeds given rather than from the
    /// carriers. The renderer needs it from the operators with feedback, which are often not
    /// carriers and so are never starting points for `reaching`. The seeds are always in the
    /// answer.
    #[must_use]
    pub(crate) fn feeding(
        &self,
        carries: [bool; OPERATORS],
        seeds: [bool; OPERATORS],
    ) -> [bool; OPERATORS] {
        let mut reaches = seeds;
        // The longest chain six operators can form has five links, and each pass carries the mark
        // back at least one link, so six passes always suffice.
        for _ in 0..OPERATORS {
            for from in Operator::ALL {
                if reaches[from.index()] || !carries[from.index()] {
                    continue;
                }
                if Operator::ALL
                    .iter()
                    .any(|&to| self.modulates(from, to) && reaches[to.index()])
                {
                    reaches[from.index()] = true;
                }
            }
        }
        reaches
    }

    /// Recompute the order after the connections change.
    ///
    /// A topological sort: repeatedly place an operator that no unplaced operator modulates. One
    /// always exists, because [`connect`](Self::connect), the only way to add a connection, refuses
    /// any that would close a loop.
    fn settle(&mut self) {
        let mut placed = [false; OPERATORS];
        let mut order = Operator::ALL;
        for slot in &mut order {
            let unplaced = Operator::ALL
                .into_iter()
                .filter(|candidate| !placed[candidate.index()]);
            let mut ready = unplaced.clone().filter(|&candidate| {
                !Operator::ALL
                    .iter()
                    .any(|&other| !placed[other.index()] && self.modulates(other, candidate))
            });
            // Without a loop `ready` always has an operator, which
            // `every_algorithm_has_a_workable_order` asserts. The fallback keeps the order a
            // permutation, rather than panicking, if that were ever not so.
            if let Some(chosen) = ready.next().or_else(|| unplaced.clone().next()) {
                placed[chosen.index()] = true;
                *slot = chosen;
            }
        }
        self.order = order;
    }
}
