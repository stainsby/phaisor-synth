//! What the routed operators produce over a run of moments.
//!
//! The renderer prepares the algorithm once per block ([`PreparedAlgorithm::new`]) and then asks
//! for a chunk of moments at a time ([`PreparedAlgorithm::values`]). A chunk is computed one
//! operator at a time, in the algorithm's order, so the inner loops run over independent moments;
//! the dependency between operators holds because an operator's modulators come before it.

use super::{Algorithm, LongLoop, OPERATORS, Operator};
use crate::convert::step_number;
use crate::op::{self, FeedbackHistory, Frequency, ModulationIndex, Moment, Tuning};
use crate::wave::{Phase, Waveform};

/// The most moments one call to [`PreparedAlgorithm::values`] computes.
///
/// A chunk rather than a whole block, so that the working set stays in L1 cache: the operators'
/// outputs (`OPERATORS × CHUNK` values, 3 KB), one modulation row, and the levels the renderer
/// fills (9 KB). Reasoned from the sizes, not measured against other chunk lengths.
pub(crate) const CHUNK: usize = 64;

/// The feedback state one voice keeps between calls: one feedback history per operator.
///
/// It belongs to the voice, not to the renderer, which renders every sounding voice in turn. A
/// note started from a fresh state sounds the same every time it is played, which the DX7 does not
/// guarantee.
///
/// Deliberately not [`Copy`]: it is about 1.5 KB, and a copy on the audio path would cost with no
/// sign of it in the code.
#[derive(Debug, Clone, PartialEq)]
pub struct FeedbackState {
    pub(super) histories: [FeedbackHistory; OPERATORS],
}

impl Default for FeedbackState {
    fn default() -> Self {
        Self::new()
    }
}

impl FeedbackState {
    /// A state that has produced nothing: every note starts here.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            histories: [FeedbackHistory::new(); OPERATORS],
        }
    }

    /// Clear the state, so that the next value starts a fresh note.
    pub const fn forget(&mut self) {
        *self = Self::new();
    }
}

/// What the carrier sum is divided by: the total of the carriers' Level settings over one carrier
/// at full Level, and never less than one.
///
/// Carriers whose Levels total no more than one full carrier are summed undivided, as the DX7 sums
/// them, so a single carrier plays exactly as it would undivided. A total above that is scaled back
/// to one full carrier, so no patch is louder than one carrier at full Level and none overloads.
/// Divided by the number of carriers instead, a quiet second carrier would halve a full first one;
/// divided by the total Level, it barely changes it. The cost is that an imported patch whose
/// carriers total more than one full carrier plays quieter than on the DX7, by that total.
///
/// From the Level settings, never from the level at each moment, which includes the envelope and
/// velocity: dividing by that would cancel the envelope wherever the total passed one. So it is
/// computed once per block, where the patch is known.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Divisor(f64);

impl Divisor {
    /// The divisor for this routing and these Level settings, one per operator, where a Level of
    /// `full` (above zero) is one carrier at full Level.
    ///
    /// An operator that is not a carrier counts for nothing. The carriers' Levels are added lowest
    /// operator first and the total divided by `full`.
    #[must_use]
    pub(crate) fn of(algorithm: &Algorithm, levels: &[f64; OPERATORS], full: f64) -> Self {
        let mut total = 0.0;
        for which in Operator::ALL {
            if algorithm.is_carrier(which) {
                total += levels[which.index()];
            }
        }
        Self((total / full).max(1.0))
    }

    /// The number the sum is divided by, one or more.
    #[must_use]
    pub(crate) const fn get(self) -> f64 {
        self.0
    }
}

/// One operator's settings that hold for a whole block.
///
/// The waveform is borrowed, because preparing one is expensive and operators may share one.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OperatorParams<'shape> {
    /// The operator's waveform.
    pub shape: &'shape Waveform,
    /// Whether its frequency follows the key or is fixed.
    pub tuning: Tuning,
    /// Its starting phase.
    pub start: Phase,
    /// Its feedback setting. Only whether it is zero is read here: an operator with feedback
    /// carries state from one moment to the next. The amount at each moment, scaled by the
    /// envelope, is in [`OperatorLevels::feedback`].
    pub feedback: ModulationIndex,
}

/// One operator's levels over a chunk of moments: the envelope, velocity sensitivity, keyboard
/// level scaling and LFO amplitude modulation, already combined into the three values that change
/// from one moment to the next.
#[derive(Debug, Clone, Copy)]
pub(crate) struct OperatorLevels {
    /// The output level as a carrier.
    pub level: [f64; CHUNK],
    /// The modulation index applied to every operator it modulates.
    pub amount: [ModulationIndex; CHUNK],
    /// The feedback amount.
    pub feedback: [ModulationIndex; CHUNK],
}

impl OperatorLevels {
    /// Zero output level and no modulation.
    pub(crate) const SILENT: Self = Self {
        level: [0.0; CHUNK],
        amount: [ModulationIndex::NONE; CHUNK],
        feedback: [ModulationIndex::NONE; CHUNK],
    };

    /// Whether the first `span` moments send nothing anywhere: no output level and no modulation
    /// index.
    fn is_silent(&self, span: usize) -> bool {
        self.level[..span].iter().all(|&level| level == 0.0)
            && self.amount[..span].iter().all(|amount| amount.get() == 0.0)
    }
}

/// The inputs that change from moment to moment, for one chunk.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Chunk<'a> {
    /// The moments, in increasing order, at most [`CHUNK`] of them.
    pub at: &'a [Moment],
    /// Each operator's levels at those moments.
    pub levels: &'a [OperatorLevels; OPERATORS],
    /// The pitch modulation every key-tracking operator receives at each moment, as a phase offset
    /// per hertz of the operator's frequency: the LFO, the shared pitch envelope and portamento.
    pub pitch_offset: &'a [f64],
    /// Each operator's own pitch envelope, as the same kind of phase offset, where the patch gives
    /// each operator its own; `None` where they share one.
    pub own_pitch_offset: Option<&'a [[f64; CHUNK]; OPERATORS]>,
}

/// An algorithm with one voice's block settings, ready to evaluate.
///
/// Everything that holds for a block is worked out here once: which operators modulate each
/// operator, the frequency each sounds at, which carry state and must be computed while silent,
/// and which may be skipped.
#[derive(Debug, Clone)]
pub(crate) struct PreparedAlgorithm<'shape> {
    order: [Operator; OPERATORS],
    carriers: [bool; OPERATORS],
    long_loop: Option<LongLoop>,
    operators: [OperatorParams<'shape>; OPERATORS],
    /// Each operator's frequency for this note, or `None` where the product is not a valid
    /// frequency, which leaves the operator silent rather than stopping the audio.
    frequencies: [Option<Frequency>; OPERATORS],
    /// Each operator's modulators in operator order, the first `count` of them in use. Found once
    /// per block: looked up in the routing at every sample, the thirty-six lookups measured as the
    /// most expensive single line in a block.
    modulators: [([Operator; OPERATORS], usize); OPERATORS],
    /// Operators the caller has found cannot change the output; never computed.
    working: [bool; OPERATORS],
    /// Operators that carry state from one moment to the next: those with feedback and both ends
    /// of a long loop. They are computed even while silent, so that their history is the one a
    /// continuous computation would have.
    keeps_a_history: [bool; OPERATORS],
    divisor: Divisor,
}

impl<'shape> PreparedAlgorithm<'shape> {
    /// The algorithm prepared for one block of a note at `pitch`.
    ///
    /// `working` marks the operators that can change the output; the rest are never computed.
    /// Skipping is exact only if every operator unmarked is silent where it is summed and sends
    /// nothing to an operator that is marked, and carries no feedback state, which
    /// [`Algorithm::reaching`] and [`Algorithm::feeding`] establish.
    #[must_use]
    pub(crate) fn new(
        algorithm: &Algorithm,
        operators: [OperatorParams<'shape>; OPERATORS],
        pitch: Frequency,
        divisor: Divisor,
        working: [bool; OPERATORS],
    ) -> Self {
        let long_loop = algorithm.long_loop();
        let in_the_long_loop = |which: Operator| {
            long_loop.is_some_and(|LongLoop { tapped, into }| tapped == which || into == which)
        };
        Self {
            order: algorithm.order(),
            carriers: Operator::ALL.map(|which| algorithm.is_carrier(which)),
            long_loop,
            operators,
            frequencies: operators.map(|own| own.tuning.sounding_at(pitch)),
            modulators: Operator::ALL.map(|which| algorithm.modulators_of(which)),
            working,
            keeps_a_history: Operator::ALL.map(|which| {
                operators[which.index()].feedback.get() != 0.0 || in_the_long_loop(which)
            }),
            divisor,
        }
    }

    /// The voice's output at each moment of a chunk, written to `out`.
    ///
    /// Each operator is computed in the settled order, given the sum of the phase offsets from
    /// every operator that modulates it; the carriers are summed and the sum divided by the
    /// [`Divisor`]. Every sum runs over the same terms in the same order whatever the chunk's
    /// length, so a chunk of many moments gives the same bits as the same moments one at a time;
    /// `a_chunk_gives_what_one_moment_at_a_time_gives` asserts it.
    ///
    /// Where the routing has a long loop, the operator it returns into reads what the tapped
    /// operator produced at the previous step of the feedback grid, which does not exist yet if
    /// the first operator's whole chunk is computed first. Such a voice must be evaluated one
    /// moment at a time, a chunk of one.
    ///
    /// `history` is the voice's feedback state. An operator with feedback steps forward in time,
    /// so where any operator has feedback the moments must be asked for in order. Without
    /// feedback the output is a pure function of the inputs and `history` is untouched.
    ///
    /// Nothing is allocated and no lock is taken: the working values are fixed-size arrays on the
    /// stack.
    ///
    /// implements: CAP.ENGINE.GRAPH.VALUE
    /// uses: CAP.ENGINE.OP.VALUE
    /// uses: CAP.ENGINE.OP.MODULATE
    /// uses: CAP.ENGINE.OP.FEEDBACK
    /// uses: CAP.ENGINE.GRAPH.ORDER
    pub(crate) fn values(&self, chunk: &Chunk<'_>, history: &mut FeedbackState, out: &mut [f64]) {
        let span = chunk
            .at
            .len()
            .min(chunk.pitch_offset.len())
            .min(out.len())
            .min(CHUNK);
        if span == 0 {
            return;
        }
        let mut produced = [[0.0f64; CHUNK]; OPERATORS];
        for here in self.order {
            let mine = here.index();
            if !self.working[mine] {
                continue;
            }
            // An operator whose levels are exactly zero contributes exactly zero, which is what
            // `produced` already holds for it, unless it carries state. Across the DX7's factory
            // patches a third of operator computation is on operators already at zero, and on a
            // percussive patch such as a marimba nearly two thirds. Skipped a whole chunk at a
            // time, so the loops below carry no per-moment test; an operator that falls silent
            // partway through a chunk is computed to its end.
            if !self.keeps_a_history[mine] && chunk.levels[mine].is_silent(span) {
                continue;
            }
            let Some(frequency) = self.frequencies[mine] else {
                continue;
            };
            let mut modulation = [0.0f64; CHUNK];
            self.modulation(here, frequency, chunk, &produced, &mut modulation[..span]);
            let modulation = &modulation[..span];
            let own = &self.operators[mine];
            let at = &chunk.at[..span];
            let row = &mut produced[mine][..span];
            match self.long_loop {
                Some(LongLoop { tapped, into }) if into == here => {
                    let fed_back = &chunk.levels[tapped.index()].feedback[..span];
                    returning(
                        own,
                        frequency,
                        at,
                        modulation,
                        fed_back,
                        &history.histories[tapped.index()],
                        row,
                    );
                }
                Some(LongLoop { tapped, .. }) if tapped == here => {
                    tapped_off(
                        own,
                        frequency,
                        at,
                        modulation,
                        &mut history.histories[mine],
                        row,
                    );
                }
                _ => {
                    let feedback = &chunk.levels[mine].feedback[..span];
                    if feedback.iter().any(|amount| amount.get() != 0.0) {
                        with_feedback(
                            own,
                            frequency,
                            at,
                            modulation,
                            feedback,
                            &mut history.histories[mine],
                            row,
                        );
                    } else {
                        plain(own, frequency, at, modulation, row);
                    }
                }
            }
        }
        self.sum_carriers(chunk.levels, &produced, &mut out[..span]);
    }

    /// The phase offset `here` receives at each moment: from its modulators, then the pitch
    /// modulation, then its own pitch envelope, added in that order.
    fn modulation(
        &self,
        here: Operator,
        frequency: Frequency,
        chunk: &Chunk<'_>,
        produced: &[[f64; CHUNK]; OPERATORS],
        out: &mut [f64],
    ) {
        let (modulators, count) = &self.modulators[here.index()];
        for which in &modulators[..*count] {
            let theirs = &produced[which.index()];
            let index = &chunk.levels[which.index()].amount;
            for (t, offset) in out.iter_mut().enumerate() {
                *offset += op::modulate(theirs[t], index[t]);
            }
        }
        // Pitch modulation is a phase offset per hertz, so the operator's frequency scales it. A
        // fixed-frequency operator takes its frequency from its own setting alone, as on the DX7,
        // so the LFO, the shared pitch envelope and portamento do not reach it; its own pitch
        // envelope does, which is what one is for (a fixed-frequency drum operator with its own
        // pitch drop).
        //
        // Where nothing moves the pitch the term added is zero, which leaves every offset as it
        // was: each starts at +0, and no sum of finite values starting there is -0.
        if self.operators[here.index()].tuning.ratio().is_some() {
            for (offset, &pitch) in out.iter_mut().zip(chunk.pitch_offset) {
                *offset += frequency.get() * pitch;
            }
        }
        if let Some(rows) = chunk.own_pitch_offset {
            for (offset, &pitch) in out.iter_mut().zip(&rows[here.index()]) {
                *offset += frequency.get() * pitch;
            }
        }
    }

    /// The carriers summed, lowest operator first, and divided by the [`Divisor`].
    ///
    /// One carrier over every moment at a time, which keeps the inner loop a straight run over
    /// independent moments; for any one moment the additions are still in operator order.
    fn sum_carriers(
        &self,
        levels: &[OperatorLevels; OPERATORS],
        produced: &[[f64; CHUNK]; OPERATORS],
        out: &mut [f64],
    ) {
        out.fill(0.0);
        if !self.carriers.contains(&true) {
            return;
        }
        for which in Operator::ALL {
            if !self.carriers[which.index()] {
                continue;
            }
            let theirs = &produced[which.index()];
            let level = &levels[which.index()].level;
            for (t, sample) in out.iter_mut().enumerate() {
                *sample += theirs[t] * level[t];
            }
        }
        let divisor = self.divisor.get();
        for sample in out {
            *sample /= divisor;
        }
    }
}

/// The moment's position on the DX7's feedback grid, in grid steps.
fn grid_position(at: Moment) -> f64 {
    at.get() / op::REFERENCE_PERIOD
}

/// An operator without feedback: each moment independent of the others.
fn plain(
    own: &OperatorParams<'_>,
    frequency: Frequency,
    at: &[Moment],
    modulation: &[f64],
    out: &mut [f64],
) {
    for ((value, &moment), &offset) in out.iter_mut().zip(at).zip(modulation) {
        *value = op::value(own.shape, frequency, own.start, moment, offset);
    }
}

/// An operator with self-feedback, stepping its history forward in time.
fn with_feedback(
    own: &OperatorParams<'_>,
    frequency: Frequency,
    at: &[Moment],
    modulation: &[f64],
    feedback: &[ModulationIndex],
    history: &mut FeedbackHistory,
    out: &mut [f64],
) {
    for (t, value) in out.iter_mut().enumerate() {
        *value = op::feedback_value(
            own.shape,
            frequency,
            own.start,
            at[t],
            modulation[t],
            feedback[t],
            history,
        );
    }
}

/// The operator a long loop returns into: its phase is offset by the tapped operator's two
/// previous grid values, averaged, at the tapped operator's feedback amount.
///
/// The one-step delay follows from the order rather than being imposed: this operator heads the
/// chain that leads to the tapped one, so it is computed first, and reads the tapped operator's
/// value from the previous grid step. That is the delay and the two-step mean of the DX7's
/// self-feedback, so the two kinds of loop behave alike.
fn returning(
    own: &OperatorParams<'_>,
    frequency: Frequency,
    at: &[Moment],
    modulation: &[f64],
    fed_back: &[ModulationIndex],
    tapped: &FeedbackHistory,
    out: &mut [f64],
) {
    for (t, value) in out.iter_mut().enumerate() {
        let mean = tapped.delayed_mean_at(grid_position(at[t]));
        *value = op::value(
            own.shape,
            frequency,
            own.start,
            at[t],
            modulation[t] + fed_back[t].get() * mean,
        );
    }
}

/// The operator a long loop taps: computed without feedback of its own, its output recorded on the
/// feedback grid for the operator the loop returns into. Its feedback amount is the loop's gain,
/// applied where the loop arrives.
fn tapped_off(
    own: &OperatorParams<'_>,
    frequency: Frequency,
    at: &[Moment],
    modulation: &[f64],
    history: &mut FeedbackHistory,
    out: &mut [f64],
) {
    for (t, value) in out.iter_mut().enumerate() {
        let made = op::value(own.shape, frequency, own.start, at[t], modulation[t]);
        history.record(step_number(grid_position(at[t]).floor()), made);
        *value = made;
    }
}
