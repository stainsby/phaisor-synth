//! The thirty-two DX7 algorithms, as fixed data.
//!
//! Source: the diagram of all thirty-two at
//! `https://static.righto.com/images/dx7-alg/algorithms.jpg`, checked against the algorithm chart
//! printed on the DX7's front panel, from Ken Shirriff's account of the DX7's chips read directly,
//! `https://www.righto.com/2021/12/yamaha-dx7-chip-reverse-engineering.html`. Each algorithm was
//! read from that diagram (a box above modulates the box below it; shaded boxes are carriers) and
//! transcribed here: a wrong routing would pass every other test and sound like a different
//! instrument. `every_classic_algorithm_matches_the_reference_document` compares the
//! table with the transcription in `docs/reference/dx7-algorithms.md`.

use super::{Algorithm, LongLoop, Operator};

/// The number of DX7 algorithms: a structural constant, like [`super::OPERATORS`].
pub const CLASSIC_ALGORITHMS: usize = 32;

/// One of the thirty-two DX7 algorithms, as data, for anything that needs the routing as drawn
/// rather than as an [`Algorithm`], such as a drawing of it.
///
/// Each has one operator whose output is fed back, [`Classic::feedback`], which the algorithm
/// picker gives the patch's feedback amount. The routing carries no self-connection: self-feedback
/// is a per-operator amount.
#[derive(Debug, Clone, Copy)]
pub struct Classic {
    /// Which operators modulate which, as (modulator, modulated) pairs.
    connections: &'static [(Operator, Operator)],
    /// The carriers.
    carriers: &'static [Operator],
    /// The operator whose output is fed back.
    feedback: Operator,
    /// The operator that output returns into.
    feedback_into: Operator,
}

impl Classic {
    /// Which operators modulate which, as (modulator, modulated) pairs.
    #[must_use]
    pub const fn connections(&self) -> &'static [(Operator, Operator)] {
        self.connections
    }

    /// The carriers.
    #[must_use]
    pub const fn carriers(&self) -> &'static [Operator] {
        self.carriers
    }

    /// The operator whose output is fed back; its feedback amount is the loop's gain.
    #[must_use]
    pub const fn feedback(&self) -> Operator {
        self.feedback
    }

    /// The operator that output returns into.
    ///
    /// The same operator in thirty of the thirty-two: a self-loop. In algorithms 4 and 6 the DX7
    /// draws a loop through three operators and through two, returning to the head of the chain
    /// rather than to the operator it left. A self-loop on the tapped operator in their place is
    /// not what the DX7 does, and steps audibly.
    #[must_use]
    pub const fn feedback_into(&self) -> Operator {
        self.feedback_into
    }

    /// An algorithm whose fed-back operator feeds back into itself.
    const fn looped(
        connections: &'static [(Operator, Operator)],
        carriers: &'static [Operator],
        feedback: Operator,
    ) -> Self {
        Self {
            connections,
            carriers,
            feedback,
            feedback_into: feedback,
        }
    }

    /// An algorithm whose feedback returns to a different operator, as algorithms 4 and 6 do.
    const fn returning(
        connections: &'static [(Operator, Operator)],
        carriers: &'static [Operator],
        feedback: Operator,
        feedback_into: Operator,
    ) -> Self {
        Self {
            connections,
            carriers,
            feedback,
            feedback_into,
        }
    }
}

const OP1: Operator = Operator(1);
const OP2: Operator = Operator(2);
const OP3: Operator = Operator(3);
const OP4: Operator = Operator(4);
const OP5: Operator = Operator(5);
const OP6: Operator = Operator(6);

/// The thirty-two, in the DX7's numbering: the connections as (modulator, modulated) pairs, the
/// carriers, the operator with feedback, and, where the loop returns to a different operator, that
/// operator.
static CLASSICS: [Classic; CLASSIC_ALGORITHMS] = [
    Classic::looped(
        &[(OP6, OP5), (OP5, OP4), (OP4, OP3), (OP2, OP1)],
        &[OP1, OP3],
        OP6,
    ),
    Classic::looped(
        &[(OP6, OP5), (OP5, OP4), (OP4, OP3), (OP2, OP1)],
        &[OP1, OP3],
        OP2,
    ),
    Classic::looped(
        &[(OP3, OP2), (OP2, OP1), (OP6, OP5), (OP5, OP4)],
        &[OP1, OP4],
        OP6,
    ),
    // 6 into 5 into 4, and 4's output back into 6: a loop through three operators.
    Classic::returning(
        &[(OP3, OP2), (OP2, OP1), (OP6, OP5), (OP5, OP4)],
        &[OP1, OP4],
        OP4,
        OP6,
    ),
    Classic::looped(&[(OP2, OP1), (OP4, OP3), (OP6, OP5)], &[OP1, OP3, OP5], OP6),
    // 6 into 5, and 5's output back into 6: a loop through two operators.
    Classic::returning(
        &[(OP2, OP1), (OP4, OP3), (OP6, OP5)],
        &[OP1, OP3, OP5],
        OP5,
        OP6,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP6, OP5), (OP5, OP3)],
        &[OP1, OP3],
        OP6,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP6, OP5), (OP5, OP3)],
        &[OP1, OP3],
        OP4,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP6, OP5), (OP5, OP3)],
        &[OP1, OP3],
        OP2,
    ),
    Classic::looped(
        &[(OP3, OP2), (OP2, OP1), (OP5, OP4), (OP6, OP4)],
        &[OP1, OP4],
        OP3,
    ),
    Classic::looped(
        &[(OP3, OP2), (OP2, OP1), (OP5, OP4), (OP6, OP4)],
        &[OP1, OP4],
        OP6,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP5, OP3), (OP6, OP3)],
        &[OP1, OP3],
        OP2,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP5, OP3), (OP6, OP3)],
        &[OP1, OP3],
        OP6,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP5, OP4), (OP6, OP4)],
        &[OP1, OP3],
        OP6,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP4, OP3), (OP5, OP4), (OP6, OP4)],
        &[OP1, OP3],
        OP2,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP3, OP1), (OP5, OP1), (OP4, OP3), (OP6, OP5)],
        &[OP1],
        OP6,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP3, OP1), (OP5, OP1), (OP4, OP3), (OP6, OP5)],
        &[OP1],
        OP2,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP3, OP1), (OP4, OP1), (OP5, OP4), (OP6, OP5)],
        &[OP1],
        OP3,
    ),
    Classic::looped(
        &[(OP3, OP2), (OP2, OP1), (OP6, OP4), (OP6, OP5)],
        &[OP1, OP4, OP5],
        OP6,
    ),
    Classic::looped(
        &[(OP3, OP1), (OP3, OP2), (OP5, OP4), (OP6, OP4)],
        &[OP1, OP2, OP4],
        OP3,
    ),
    Classic::looped(
        &[(OP3, OP1), (OP3, OP2), (OP6, OP4), (OP6, OP5)],
        &[OP1, OP2, OP4, OP5],
        OP3,
    ),
    Classic::looped(
        &[(OP2, OP1), (OP6, OP3), (OP6, OP4), (OP6, OP5)],
        &[OP1, OP3, OP4, OP5],
        OP6,
    ),
    Classic::looped(
        &[(OP3, OP2), (OP6, OP4), (OP6, OP5)],
        &[OP1, OP2, OP4, OP5],
        OP6,
    ),
    Classic::looped(
        &[(OP6, OP3), (OP6, OP4), (OP6, OP5)],
        &[OP1, OP2, OP3, OP4, OP5],
        OP6,
    ),
    Classic::looped(&[(OP6, OP4), (OP6, OP5)], &[OP1, OP2, OP3, OP4, OP5], OP6),
    Classic::looped(&[(OP3, OP2), (OP5, OP4), (OP6, OP4)], &[OP1, OP2, OP4], OP6),
    Classic::looped(&[(OP3, OP2), (OP5, OP4), (OP6, OP4)], &[OP1, OP2, OP4], OP3),
    Classic::looped(&[(OP2, OP1), (OP5, OP4), (OP4, OP3)], &[OP1, OP3, OP6], OP5),
    Classic::looped(&[(OP4, OP3), (OP6, OP5)], &[OP1, OP2, OP3, OP5], OP6),
    Classic::looped(&[(OP5, OP4), (OP4, OP3)], &[OP1, OP2, OP3, OP6], OP5),
    Classic::looped(&[(OP6, OP5)], &[OP1, OP2, OP3, OP4, OP5], OP6),
    Classic::looped(&[], &[OP1, OP2, OP3, OP4, OP5, OP6], OP6),
];

/// DX7 algorithm `which`, counted from 1 in the DX7's numbering, ready to compute; `None` outside
/// 1 to 32.
///
/// There is no clamping: a different algorithm from the one asked for would give a different
/// timbre from the one chosen.
///
/// implements: CAP.ENGINE.GRAPH.CLASSIC
/// uses: CAP.ENGINE.GRAPH.CONNECT
#[must_use]
pub fn classic(which: u8) -> Option<Algorithm> {
    let entry = classic_detail(which)?;
    let mut algorithm = Algorithm::empty().set_carrier(OP1, false);
    for &(from, to) in entry.connections {
        // Every one of the thirty-two is free of loops, which
        // `every_classic_algorithm_can_be_worked_out` asserts. A refusal here would mean the table
        // was transcribed wrongly; the connection is then dropped and that test fails.
        algorithm = algorithm.connect(from, to).unwrap_or(algorithm);
    }
    for &carrier in entry.carriers {
        algorithm = algorithm.set_carrier(carrier, true);
    }
    if entry.feedback != entry.feedback_into {
        algorithm.long_loop = Some(LongLoop {
            tapped: entry.feedback,
            into: entry.feedback_into,
        });
    }
    Some(algorithm)
}

/// The data for DX7 algorithm `which`, counted from 1; `None` outside 1 to 32.
#[must_use]
pub fn classic_detail(which: u8) -> Option<&'static Classic> {
    CLASSICS.get(usize::from(which).checked_sub(1)?)
}
