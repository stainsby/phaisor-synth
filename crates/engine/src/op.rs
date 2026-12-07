//! One operator: an oscillator at a set frequency whose phase other operators may modulate.
//!
//! Component `CMP.ENGINE.OP`, specified in `docs/specifications/CMP.ENGINE.OP.md`. The module also
//! holds the operator's envelope generator, keyboard level scaling and velocity sensitivity.
//!
//! An operator does not know about sample rates, oversampling, or how often it is asked for a
//! value. It answers "what is your value at this moment?" and nothing else, which is what makes
//! oversampling a cheap and unconstrained choice in [`crate::render`] rather than a property built
//! into the oscillator. Feedback is the one thing here that depends on a rate, and that rate is
//! the DX7's, never this instrument's; see `REFERENCE_PERIOD`.

use crate::wave::{Phase, Waveform};

mod envelope;
mod feedback;
mod keyboard;
#[cfg(test)]
mod settled;
#[cfg(test)]
mod tests;
mod transpose;
mod tuning;
mod velocity;

pub use envelope::{
    CLICK_BOUND, Envelope, Key, Rate, RateScaling, SHORTEST_SEGMENT, envelope_level, longest_tail,
    seconds_between, stage_ends, tail_after, time_to_settle,
};
pub(crate) use envelope::{ENVELOPE_FULL, PreparedEnvelope};
pub(crate) use feedback::{FeedbackHistory, REFERENCE_PERIOD, feedback_value};
pub use keyboard::{Curve, LevelScaling, ScalingDepth};
pub use transpose::Transpose;
pub use tuning::{Detune, FrequencyRatio, Tuning};
pub use velocity::{Velocity, VelocitySensitivity};

crate::bounded! {
    /// A frequency in hertz: finite and greater than zero.
    ///
    /// The type enforces the specification's precondition, so that [`value`] has no runtime
    /// failure to report or recover from: a bad frequency is rejected once, at the boundary, as
    /// [`crate::wave::Unit`] and [`crate::wave::Phase`] reject theirs.
    pub struct Frequency(f64) where |cycles_per_second| cycles_per_second > 0.0;
}

impl Frequency {
    /// A4, the A above middle C, at concert pitch: 440 Hz.
    pub const A4: Self = Self(440.0);
}

crate::bounded! {
    /// A moment in seconds: finite and not negative.
    pub struct Moment(f64) where |seconds| seconds >= 0.0;
}

impl Moment {
    /// The start of a note.
    pub const ZERO: Self = Self(0.0);
}

crate::bounded! {
    /// A modulation index: how far one operator offsets another's phase.
    ///
    /// Finite and not negative, in cycles of the modulated operator: the RMS phase deviation it
    /// causes. `modulate` multiplies the index by the modulator's waveform, whose mean square
    /// over a cycle is one, so an index of 1 gives an RMS phase deviation of one cycle. The peak
    /// deviation is the index times the modulator waveform's crest factor, about √2 for the
    /// near-sine.
    ///
    /// It is in the same terms as output level. Every waveform this engine produces has the same
    /// RMS level by construction, so an operator's level is its loudness, and as a modulator its
    /// level is its modulation index. That is simpler than the DX7, where the same number means
    /// subtly different things depending on whether the operator is a carrier or a modulator.
    pub struct ModulationIndex(f64) where |cycles| cycles >= 0.0;
}

impl ModulationIndex {
    /// No modulation.
    pub const NONE: Self = Self(0.0);
}

/// The number of the DX7's level steps in one doubling of amplitude.
///
/// Derived from the DX7 rather than measured: its envelope holds 2^24 per doubling and shifts its
/// target level left by 16, so the level its output-level, velocity and keyboard-scaling arithmetic
/// works in has 2^8 per doubling. Velocity sensitivity and keyboard level scaling both work in this
/// unit. The DX7 adds the two, so here their gains multiply, which composes correctly only because
/// both are exponentials of this one unit.
const STEPS_PER_DOUBLING: f64 = 256.0;

/// The operator's value at a moment.
///
/// Given a prepared waveform, a frequency, a starting phase, a moment and a phase offset
/// (`modulation`) from its modulators, this is exactly the waveform's value at the offset phase:
/// no table, no interpolation, no rounding of the phase to a grid. The whole design rests on that
/// guarantee, and it is what makes oversampling cheap.
///
/// Pass a phase offset of zero for an unmodulated operator; `modulate` produces one for a
/// modulated operator.
///
/// The phase is computed from the moment, never accumulated. An operator running for an hour is
/// as accurate at the end as at the start, because no rounding error is added once per sample.
/// `position_does_not_drift_over_an_hour` asserts it.
///
/// It holds no state. The same inputs give the same value, and moments may be asked for in any
/// order, which is what makes a block of values computable at once. The single exception in the
/// engine is `feedback_value`, where an operator with feedback must step forward in time,
/// because the DX7 defines feedback that way.
///
/// implements: CAP.ENGINE.OP.VALUE
/// uses: CAP.ENGINE.WAVE.EVALUATE
#[must_use]
pub fn value(shape: &Waveform, pitch: Frequency, start: Phase, at: Moment, modulation: f64) -> f64 {
    shape.evaluate(position(pitch, start, at, modulation))
}

/// The operator's phase at a moment, after any phase offset.
///
/// Separate from [`value`] so that the drift test can examine the phase itself rather than infer
/// it from a waveform value, and so that the renderer can be checked against it.
///
/// Two values could be out of range, and each is handled here rather than left to panic on the
/// audio path. A non-finite phase offset is treated as zero, because the alternative is a value
/// that corrupts every later sample. A wrapped phase that rounds up to exactly 1, which can happen
/// when the phase is a very small negative number, is rejected by [`Phase::new`] and replaced by
/// `start`, the operator's starting phase. Both choices are recorded here because the
/// specification requires a recorded choice wherever a value is clamped.
#[must_use]
pub(crate) fn position(pitch: Frequency, start: Phase, at: Moment, modulation: f64) -> Phase {
    let modulation = if modulation.is_finite() {
        modulation
    } else {
        0.0
    };
    let raw = start.get() + pitch.get() * at.get() + modulation;
    if !raw.is_finite() {
        // Reachable only if the frequency times the moment overflows, which needs a frequency
        // and a moment that are each finite but whose product is not. There is no sensible
        // phase to report, and the operator's starting phase is the one least likely to surprise
        // a caller.
        return start;
    }
    let wrapped = raw - raw.floor();
    Phase::new(wrapped).unwrap_or(start)
}

/// One operator modulating another.
///
/// Given the modulator's value and its modulation index, this is the phase offset to pass to
/// [`value`] for the modulated operator.
///
/// An index of exactly zero gives an offset of exactly zero, so an unmodulated operator is
/// exactly the waveform at its frequency.
///
/// implements: CAP.ENGINE.OP.MODULATE
#[must_use]
pub(crate) fn modulate(modulator_value: f64, amount: ModulationIndex) -> f64 {
    amount.get() * modulator_value
}

crate::bounded! {
    /// A duration in seconds: finite and not negative.
    ///
    /// A separate type from [`Moment`] because the two are different quantities and easily
    /// confused: a moment is a point in a note, a span is a length of time.
    pub struct Span(f64) where |seconds| seconds >= 0.0;
}

impl Span {
    /// The floor on this engine's spans, in seconds. A span set shorter, including zero, which the
    /// type allows, is played as this.
    ///
    /// It is the floor under a fade the caller applies to a note it ends, such as the audio
    /// device's. It is not the envelope's floor, [`SHORTEST_SEGMENT`], which holds the same number
    /// as a constant of its own so that a change meant for one cannot move the other.
    ///
    /// 3 ms, measured rather than chosen, in two ways. The signal path's guard ramp was measured at
    /// 3 ms as the shortest step it takes without clicking. And a full-scale crossing stays within
    /// the click bound, [`CLICK_BOUND`], only when it takes at least about 1.3 ms at 48 kHz:
    /// crossing in 3 ms steps about 0.007 of full level per sample, inside the bound, where 1 ms
    /// steps 0.021, outside it.
    pub const SHORTEST: f64 = 0.003;
}
