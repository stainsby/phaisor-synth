//! The tests for `CMP.ENGINE.OP`, against the contracts in `docs/specifications/CMP.ENGINE.OP.md`.
//!
//! Every input is fixed; there are no random numbers, so a failure reproduces exactly. This file
//! holds the component's tolerance table and the helpers more than one group of tests uses; the
//! tests themselves are grouped by capability in the modules below.

use super::{Envelope, Rate, RateScaling};
use crate::test_support::unit;

mod envelope;
mod feedback;
mod rates;
mod tuning;
mod value;
mod velocity;

// The one table of numbers for this component. Every entry carries the date of the measurement it
// came from. No number here appears in the specification: the specification states the guarantee
// and names the test, and the test owns the number. Tightening a bound is ordinary work; loosening
// one weakens the test, and is recorded with the measurement that forced it.

/// How far the operator's mean square may be from the waveform's own mean square, when the
/// operator is phase-modulated.
///
/// Measured worst case 6.228e-6 on 2026-08-09, over two waveforms and modulation indices up to 2,
/// with the mean square taken over exactly one common period of carrier and modulator, and with
/// the sampling shown fine enough that the figure has converged: it is 6.160e-6 with the sampling
/// doubled. The bound is about sixteen times the measured figure.
///
/// This is much larger than the engine's other tolerances, and that is a property of the signal,
/// not of the arithmetic. Phase modulation preserves total power exactly only when carrier and
/// modulator have no common period. When they have one, components that fall on the same
/// frequency add or cancel, and a little energy moves. The test's second half demonstrates the
/// mechanism: frequencies with a common period of 1/50 s deviate by about 6 in a hundred, and
/// frequencies whose common period is a whole second by about 1 in a million.
///
/// 6.159e-6 in mean square is about 110 dB below the signal. Nothing at that level is audible,
/// and no guarantee elsewhere in the engine relies on this being tighter.
const LOUDNESS_UNDER_MODULATION_BOUND: f64 = 1e-4;

/// The same, at the largest modulation index the sweep uses.
///
/// Separate because the figure at that index is limited by the measurement rather than by the
/// engine, which one bound loose enough for both would hide. Measured worst case 1.542e-4 at
/// 100,000 samples in the second, on 2026-08-09. Quadrupling the sampling takes it to 5.79e-7,
/// which shows the limit is the measurement: an index of 8 spreads a rich waveform's spectrum
/// very wide, and resolving all of it needs sampling this test does not spend.
const LOUDNESS_AT_THE_LARGEST_AMOUNT_BOUND: f64 = 1e-3;

/// How far a phase computed from the moment may be from the exact phase, over an hour.
///
/// The exact phase is computed in integers, so the comparison is against exact arithmetic rather
/// than another approximation. Measured worst case 1.9868e-10 at one hour, 440 Hz, 48 kHz, on
/// 2026-08-09, and unchanged on 2026-12-01.
///
/// That figure is the arithmetic's floor: at one hour the phase is 1,584,000 cycles, where
/// adjacent `f64` values are 2.3e-10 of a cycle apart. The bound allows one rounding step of that
/// size more, and no more, because its job is to tell a phase computed from the moment from one
/// accumulated sample by sample: walked through the same hour, the accumulated phase drifts by
/// 1.28e-9 (measured on 2026-12-01 with the loop in the test's second half), only six times the
/// computed figure. Previous value 1e-8, which the accumulated phase also met.
const POSITION_BOUND_AT_ONE_HOUR: f64 = 5e-10;

/// How far the phase offset may be from exactly proportional to the modulation index.
///
/// A product is exact to a rounding step, so this is a relative bound of a few epsilons rather
/// than a measured physical quantity. Measured worst case exactly zero across the sweep on
/// 2026-08-09: every case happened to round the same way. The bound is not tightened to zero,
/// because that would assert a property of one set of inputs rather than the guarantee the
/// specification states.
const PROPORTIONALITY_RELATIVE_BOUND: f64 = 1e-15;

/// How far a feedback value may be from satisfying its own equation.
///
/// The residual is `waveform(position + amount × v) − v` at the returned `v`, which the
/// specification makes the contract itself: any returned value can be checked with one
/// evaluation. Measured worst case 1.523e-11 on 2026-08-13, over three waveforms, five feedback
/// amounts up to a half, three frequencies, two external phase offsets and eleven moments. The
/// figure is the arithmetic's, not the method's: quadrupling the solver's step ceiling does not
/// move it. The solved value is within a floating-point step or two of a true crossing, and the
/// residual is that distance magnified by the waveform's slope; the worst case is the steepest
/// test waveform at half a cycle of feedback, several times past its stability boundary, where
/// the slope is a few tens of thousands. The bound is more than 190 dB below the signal, and about
/// sixteen times the measured figure.
const FEEDBACK_RESIDUAL_BOUND: f64 = 2.5e-10;

/// The largest step the feedback value may take between two adjacent feedback amounts, on the
/// sweep `the_settled_value_brightens_smoothly_toward_the_boundary` makes.
///
/// The sweep takes two hundred equal steps from zero to nine tenths of the stability boundary,
/// the amount at which the waveform's steepest slope times the amount reaches one, so each step
/// in the amount is small and a well-behaved value moves by a small multiple of it. Measured worst
/// case 2.557e-3 per step across the three test waveforms at a fixed moment, on 2026-08-13. A step
/// near 1.0 would mean the solver changed branch mid-sweep. The bound is about sixteen times the
/// measured figure.
const FEEDBACK_CONTINUITY_BOUND: f64 = 0.04;

/// The largest sudden step a sounding note's level may take, as a fraction of the signal's own
/// level: the click bound.
///
/// 0.015 62 since 2026-08-17: the DX7's steepest envelope step, measured from the DX7 reference's
/// envelope trace rather than from audio. It crosses from silence to full within one 64-sample
/// block, which averages 1/64 of full per sample. Two earlier readings of that step, 0.008 91 and
/// 0.007 69, were taken through a smoothing window and under-report it.
///
/// Previous value 0.01, set by ear on 2026-08-13: the threshold lay between 0.1 of the signal's
/// level (inaudible) and 0.3 (an audible click), and the bound sat ten times below the last
/// inaudible step.
///
/// The envelope level scales the signal directly, so an envelope step of s moves the output by s
/// times the signal's level, and asserting the bound on envelope steps asserts it on the output.
const CLICK_BOUND: f64 = 0.015_62;

/// How far a settled feedback loop may be from the solved value for the same conditions, with the
/// operator's phase held still.
///
/// The two are the same value, to within this bound. Measured worst gap 1.876e-11 on 2026-12-01 by
/// `the_stepped_loop_settles_to_the_solved_value`, which runs the loop 400 steps at four fractions
/// of each waveform's stability boundary, on an AMD Ryzen 9 5950X with the code built for
/// x86-64-v3. The bound was set on 2026-08-14.
const SETTLING_BOUND: f64 = 1e-9;

/// How far the stepped value may be from the solved one at a tenth of the stability boundary, once
/// the loop's own delay is allowed for.
///
/// Measured worst case 0.069 across three waveforms and two frequencies on 2026-08-14, by
/// `the_loop_and_the_solved_value_converge_as_the_amount_shrinks`. This is not the accuracy of the
/// low feedback amounts against the DX7: that is measured against the DX7 reference's renders,
/// because the solved value is itself only an approximation to the reference.
const GENTLE_AMOUNT_GAP_BOUND: f64 = 0.1;

/// How much the gap may grow when the feedback amount rises fivefold.
///
/// Proportional growth would be five, and the measured worst is 6.35 on 2026-08-14, a little above
/// it, because the lag also grows with the amount, a second effect on top of the first. Much more
/// than this would mean the difference between the loop and the solved value is something other
/// than the loop's delay and its averaging of two past values.
const GAP_GROWTH_BOUND: f64 = 8.0;

/// How far the loop may lag the solved value, in steps of the DX7 sample grid.
///
/// The recurrence reaches back one and two grid steps, so a lag of about one is the mechanism
/// working. A much larger lag would mean something other than the delay was causing the
/// difference, which is what this bound exists to catch.
const LAG_BOUND_IN_GRID_STEPS: f64 = 2.0;

/// How far this engine's envelope may be from the DX7's, in dB, at any moment of a note.
///
/// The envelopes are judged against the DX7 by measurement, not by ear. Asserted by
/// `the_reference_envelope_is_matched_within_tolerance` against captured traces of the DX7
/// reference's envelope.
///
/// It is not tighter because the DX7 advances its envelope once every 64 samples, about 1.5 ms,
/// while this engine computes any moment directly, so the two can be up to one DX7 step out of
/// phase, and one step at the faster rates is worth several dB. Measured worst gap 1.2324 dB over
/// 236 sampled moments across four patches on 2026-08-14, and the same over the 649 moments the
/// traces hold on 2026-12-01; no previous value. Set at nearly twice the measurement so that an
/// ordinary change need not move it.
const REFERENCE_ENVELOPE_BOUND: f64 = 2.0;

/// The longest this engine may take for a full decay at the fastest rate, in seconds.
///
/// Not a promise of speed but a limit on the cost of the click bound. The DX7 decays fully in
/// about 6 ms at its fastest rate; stretching that until no step exceeds the click bound makes it
/// slower, and this records how much slower it may become before it needs attention. Measured
/// 0.015031 s against the DX7's 0.0062 on 2026-12-01, under the click bound now in force, and set
/// a little above it. Previous value 0.030, from 0.0235 s measured on 2026-08-14 under the click
/// bound of 0.01 then.
const REFERENCE_FASTEST_FALL_BOUND: f64 = 0.017;

/// A rate setting, from 0 to 99.
fn rate(setting: u8) -> Rate {
    Rate::new(setting).expect("a setting at or below 99 is a real setting")
}

/// An envelope from four levels and four rates.
fn envelope(levels: [f64; 4], rates: [u8; 4]) -> Envelope {
    Envelope {
        levels: levels.map(unit),
        rates: rates.map(rate),
        scaling: RateScaling::NONE,
    }
}
