//! Operator feedback, stepped forward in time on the DX7's own sample grid.

use super::{Frequency, ModulationIndex, Moment, value};
use crate::convert::{step_number, step_to_f64};
use crate::wave::{Phase, Waveform};

/// The DX7's sample period, in seconds.
///
/// The DX7 computes one sample every 1/49,096 s, each from the two before it, and that is the rate
/// its feedback loop runs at, whatever this instrument's sample rate. Held as a duration rather
/// than a count of this instrument's samples, it keeps the sound the same at any sample rate and
/// any oversampling setting.
///
/// The figure is the reference engine's, read from its source rather than rounded from a
/// specification sheet.
pub(crate) const REFERENCE_PERIOD: f64 = 1.0 / 49_096.0;

/// The number of reference-grid values a feedback loop keeps.
///
/// Sized from what the renderer asks for. Its blocks overlap: each starts fifteen output samples
/// before the previous one ended, so that its decimation filter has values either side. Fifteen
/// samples at 44.1 kHz is 340 µs, 16.7 steps of the reference grid; thirty-two covers that with
/// margin, and the recurrence needs two more. A loop that kept less would lose its recent history
/// at every block boundary and restart there, which clicks.
const REMEMBERED: usize = 32;

/// [`REMEMBERED`] as a distance between step numbers.
#[expect(
    clippy::cast_possible_wrap,
    reason = "32 is far inside the range of `i64`"
)]
const REMEMBERED_STEPS: i64 = REMEMBERED as i64;

/// The place in the ring buffer that holds a step's value.
#[expect(
    clippy::cast_possible_truncation,
    reason = "`rem_euclid` gives 0 to 31 for every step, negative ones included"
)]
const fn slot(step: i64) -> usize {
    step.rem_euclid(REMEMBERED_STEPS) as usize
}

/// One operator's feedback state between calls.
///
/// The one place in the engine that holds state between calls, deliberately. Everything else,
/// including this operator whenever its feedback is off, computes its value from the moment alone.
///
/// It stores the operator's output on the DX7's sample grid, with the grid step each value belongs
/// to. Nothing at this instrument's sample rate is stored, which is why nothing here changes with
/// the sample rate or the oversampling setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FeedbackHistory {
    /// The newest grid step produced, or -1 before any.
    newest: i64,
    /// The values, in a ring buffer: the value for step `n` is at [`slot`]`(n)`.
    values: [f64; REMEMBERED],
}

impl Default for FeedbackHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl FeedbackHistory {
    /// A loop that has produced nothing.
    ///
    /// The DX7 starts each note's feedback from whatever was left in its state, which is why its
    /// top setting does not reproduce even on the DX7. Starting from silence costs nothing and
    /// makes a note repeatable to the bit.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            newest: -1,
            values: [0.0; REMEMBERED],
        }
    }

    /// Clear the state, so the next value starts a fresh note.
    pub(crate) const fn forget(&mut self) {
        *self = Self::new();
    }

    /// The value at a grid step, or zero if it is not held.
    ///
    /// Steps before the note began and steps too old to be held are both silence, as the renderer
    /// treats moments before time zero, and for the same reason: an operator that was not sounding
    /// produced nothing.
    fn at(&self, step: i64) -> f64 {
        if step < 0 || step > self.newest || step <= self.newest - REMEMBERED_STEPS {
            return 0.0;
        }
        self.values[slot(step)]
    }

    /// Restart from silence just short of `step`, if `step` is too far ahead of what is held for
    /// anything continuous to connect it to the last value: a caller has jumped elsewhere in the
    /// note, or a note has begun.
    ///
    /// Restarting rather than stepping through history nobody asked for keeps the work of reaching
    /// `step` within [`REMEMBERED`] grid steps. The gap is a saturating subtraction because a
    /// moment far beyond any note puts the step at the counter's largest value, and the gap from a
    /// fresh loop's -1 to it does not fit; it is far, and restarts.
    const fn restart_if_far(&mut self, step: i64) {
        if step.saturating_sub(self.newest) > REMEMBERED_STEPS {
            self.forget();
            self.newest = step - 1;
        }
    }

    /// Compute grid values up to a step, if it is ahead of those already computed.
    ///
    /// Each grid step is computed exactly once and never revised. A step already computed is left
    /// alone, which lets the renderer revisit the moments where two blocks overlap and get the same
    /// samples back: the guarantee that one long block and two short ones give identical output.
    fn advance_to(
        &mut self,
        step: i64,
        shape: &Waveform,
        pitch: Frequency,
        start: Phase,
        modulation: f64,
        strength: f64,
    ) {
        if step <= self.newest {
            return;
        }
        self.restart_if_far(step);
        while self.newest < step {
            let next = self.newest + 1;
            let mean = 0.5 * (self.at(next - 1) + self.at(next - 2));
            let produced = match Moment::new(step_to_f64(next) * REFERENCE_PERIOD) {
                Some(at) => value(shape, pitch, start, at, modulation + strength * mean),
                None => 0.0,
            };
            self.newest = next;
            self.values[slot(next)] = produced;
        }
    }

    /// Write an operator's output at a grid step, for a loop this one cannot compute itself.
    ///
    /// This is what a feedback loop through more than one operator needs. A self-loop can
    /// regenerate its recent history from one operator's settings, which [`feedback_value`] does.
    /// A loop from one operator into another cannot: the value fed back depends on the whole
    /// chain, so whatever computes the chain must supply it.
    ///
    /// A step already written is left alone, so that a renderer revisiting the moments where two
    /// blocks overlap gets the same samples back. A step far beyond what is held restarts from
    /// silence, with the same bound on work as the self-loop.
    pub(crate) fn record(&mut self, step: i64, produced: f64) {
        if step <= self.newest {
            return;
        }
        // After a restart every value held is already silence, so this writes at most
        // `REMEMBERED` steps.
        self.restart_if_far(step);
        // A skipped step is silence rather than a guess: nothing continuous connects it to what
        // came before, and inventing a value would be inventing output.
        while self.newest < step - 1 {
            self.newest += 1;
            self.values[slot(self.newest)] = 0.0;
        }
        self.newest = step;
        self.values[slot(step)] = produced;
    }

    /// The mean of the two previous grid values, at a moment between grid steps.
    ///
    /// The quantity [`feedback_value`]'s self-loop feeds back, offered to a caller computing a
    /// feedback loop through more than one operator so that the two kinds of loop behave alike.
    ///
    /// `grid` is the moment in grid steps, so 3.5 is halfway between steps 3 and 4. At an integer
    /// this is exactly the mean the recurrence used to produce that step, so the output passes
    /// exactly through the DX7's own samples; in between, the two delayed values are linearly
    /// interpolated.
    #[must_use]
    pub(crate) fn delayed_mean_at(&self, grid: f64) -> f64 {
        let step = grid.floor();
        let along = grid - step;
        let step = step_number(step);
        let (one_before, two_before) = (step.saturating_sub(1), step.saturating_sub(2));
        let one_back = (1.0 - along) * self.at(one_before) + along * self.at(step);
        let two_back = (1.0 - along) * self.at(two_before) + along * self.at(one_before);
        0.5 * (one_back + two_back)
    }
}

/// The value of an operator with feedback, stepped forward in time as the DX7 does.
///
/// The operator's own output, delayed by one and by two DX7 sample periods and averaged, scaled
/// by `feedback`, is added to its phase:
///
/// ```text
/// this sample = waveform(phase + feedback × (the previous two samples, averaged))
/// ```
///
/// Averaging two samples rather than using one is essential: it is a filter that removes the
/// fastest oscillation the loop can produce, and it is worth about two feedback settings of
/// stability. Simulated, a loop using one previous value is already unstable at setting 4, where
/// the DX7 is stable.
///
/// The loop runs on the DX7's sample grid, [`REFERENCE_PERIOD`], not this instrument's, because its
/// rate is part of the sound: run the same loop faster and the frequencies it produces move with
/// it. A value between grid steps is the waveform evaluated with the delayed average interpolated
/// ([`FeedbackHistory::delayed_mean_at`]), so the output passes exactly through the DX7's own
/// samples and the character does not change with the oversampling setting. Each output sample
/// costs one waveform evaluation, plus one for each grid step it passes: 49,096 a second, whatever
/// the sample rate.
///
/// Past the point where the feedback amount times the waveform's steepest slope reaches one, no
/// single value is self-consistent at a moment, and the output becomes chaotic: dense, bright and
/// never exactly repeating. 63.3% of the DX7's factory patches play there. A loop stepped forward
/// in time has a value there, where a solver for the self-consistent value has none.
///
/// What is given up: this operator's values must be computed in order, with the same `memory`.
/// Every other operator, and this one whenever `feedback` is exactly zero, may still be computed at
/// any moment in any order. At a feedback amount of exactly zero this is [`value`], identical to
/// the bit, and `memory` is left untouched.
///
/// One approximation. A grid step is computed with the external phase offset and feedback amount
/// current at the call that reached it, which may be up to one grid step, about 20 µs, older than
/// the step's own moment. A modulator's future value cannot be known, and the error is bounded by
/// how far a modulator moves in that time.
///
/// implements: CAP.ENGINE.OP.FEEDBACK
/// uses: CAP.ENGINE.WAVE.EVALUATE
#[must_use]
pub(crate) fn feedback_value(
    shape: &Waveform,
    pitch: Frequency,
    start: Phase,
    at: Moment,
    modulation: f64,
    feedback: ModulationIndex,
    memory: &mut FeedbackHistory,
) -> f64 {
    let strength = feedback.get();
    if strength == 0.0 {
        return value(shape, pitch, start, at, modulation);
    }
    let grid = at.get() / REFERENCE_PERIOD;
    if !grid.is_finite() {
        return value(shape, pitch, start, at, modulation);
    }
    memory.advance_to(
        step_number(grid.floor()),
        shape,
        pitch,
        start,
        modulation,
        strength,
    );
    let mean = memory.delayed_mean_at(grid);
    value(shape, pitch, start, at, modulation + strength * mean)
}
