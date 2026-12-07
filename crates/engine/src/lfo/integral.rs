//! The integrals of the LFO waveforms that LFO pitch modulation is made of.
//!
//! The DX7 multiplies an operator's frequency by `2^(d·s)`, where `s` is the LFO's bipolar value,
//! −1 to 1, and `d` the depth in octaves. As a phase offset that is the integral of `2^(d·s) − 1`,
//! written here as `e^(k·s) − 1` with `k = d·ln 2`. `k` never exceeds 0.688, since the DX7's
//! greatest depth is 255 × 255 ÷ 65,536 octaves, just under one.
//!
//! Two properties follow that the linearised response `1 + k·s` lacks:
//!
//! 1. The integral over a whole cycle is not zero. The mean of `e^(k·s)` over a cycle is above one
//!    for every waveform, because a swing symmetric in octaves is not symmetric in frequency, so
//!    deep pitch modulation runs sharp on average, as it does on the DX7. Whole cycles are counted
//!    rather than discarded.
//! 2. Five of the six waveforms integrate in closed form. The square and sample-and-hold are
//!    constant on each segment and the triangle and both sawtooths linear, and the integral of an
//!    exponential of a linear function is elementary. The sine's is not: it is summed as a series
//!    in modified Bessel functions, truncated as [`SINE_ORDERS`] says.
//!
//! The linearised form is symmetric about the centre where the true response is not, so it makes
//! the swing too wide. Measured against the reference renderer on 2026-08-20, reading the swing out
//! of both renders the same way on every waveform, it was wide by under 0.2% up to a depth of 20,
//! 1.3% at 30, 3.9% at 50, 12% at 80, and 21% to 23% at the greatest depth, where the reference
//! swings 1.98 octaves and the linear form 2.43. Of the collection of 1,312 DX7 patches described
//! in `docs/reference/dx7-parameter-coverage.md`, 571 have LFO pitch modulation, at a median depth
//! of 12, where the difference is inaudible; but 121 are above 30 and 25 above 90. The linear form,
//! `LfoWaveform::area`, is kept for the tests, which check the exact form against it as the depth
//! vanishes.

use super::dx7::RANDOM_WALK;
use super::settings::LfoWaveform;
use crate::convert::{count_to_f64, whole_count};

/// The linear segments a waveform's bipolar value is made of, each as `(phase at which the
/// segment ends, value at its start, slope across it)`.
///
/// The triangle, the square and both sawtooths are two linear segments each, which is why one
/// routine integrates them all. The segments are in order and the last ends at 1.
type Pieces = [(f64, f64, f64); 2];

impl LfoWaveform {
    // One constant per waveform made of linear segments, rather than one function returning
    // `None` for the sine and sample-and-hold, so that the match on the waveform in `exact_area`
    // has nothing left over to fail on.

    /// The triangle: starts at the bottom, reaches the top half a cycle in, and returns.
    const TRIANGLE_PIECES: Pieces = [(0.5, -1.0, 4.0), (1.0, 1.0, -4.0)];
    /// The rising sawtooth: starts at the middle, rises to the top, drops to the bottom and rises
    /// again.
    const SAWTOOTH_UP_PIECES: Pieces = [(0.5, 0.0, 2.0), (1.0, -1.0, 2.0)];
    /// The falling sawtooth, its mirror image.
    const SAWTOOTH_DOWN_PIECES: Pieces = [(0.5, 0.0, -2.0), (1.0, 1.0, -2.0)];
    /// The square: the top for half a cycle, then the bottom.
    const SQUARE_PIECES: Pieces = [(0.5, 1.0, 0.0), (1.0, -1.0, 0.0)];

    /// The integral of this waveform's bipolar value from the start of the note to a phase, in
    /// cycles rather than seconds: the first-order term in `k` of [`LfoWaveform::exact_area`].
    ///
    /// Test-only. `the_exact_area_becomes_the_linear_one_as_the_depth_vanishes` checks the exact
    /// form against it, so that the exact form is checked against more than a numerical sum.
    ///
    /// Five of the six waveforms integrate to zero over a whole cycle, so only the part-cycle
    /// counts. Sample-and-hold does not: a held random value has no reason to average out, so its
    /// integral accumulates, as on the DX7, and [`RANDOM_AREA`] makes that a lookup.
    #[cfg(test)]
    pub(super) fn area(self, cycles: f64) -> f64 {
        let round = cycles.floor();
        let along = cycles - round;
        match self {
            // Its integral is a parabola in two pieces meeting at zero, with its extreme a quarter
            // of the way through.
            Self::Triangle => {
                if along < 0.5 {
                    2.0 * along * along - along
                } else {
                    -2.0 * along * along + 3.0 * along - 1.0
                }
            }
            Self::SawtoothUp => {
                if along < 0.5 {
                    along * along
                } else {
                    (along - 1.0) * (along - 1.0)
                }
            }
            Self::SawtoothDown => -Self::SawtoothUp.area(cycles),
            // Two constant pieces, so the integral is a triangle.
            Self::Square => {
                if along < 0.5 {
                    along
                } else {
                    1.0 - along
                }
            }
            // The integral of a sine is one minus a cosine: the quarter-cycle shift between
            // frequency and phase modulation.
            Self::Sine => (1.0 - (std::f64::consts::TAU * along).cos()) / std::f64::consts::TAU,
            Self::Random => {
                let steps = whole_count(round);
                let whole = RANDOM_AREA[RANDOM_WALK.len()]
                    * count_to_f64(steps / RANDOM_WALK.len())
                    + RANDOM_AREA[steps % RANDOM_WALK.len()];
                whole + self.swing(cycles) * along
            }
        }
    }

    /// The integral of `e^(k·s) − 1` from the start to a phase, in cycles, where `s` is the
    /// bipolar value.
    ///
    /// This is the phase offset that LFO pitch modulation amounts to; the module documentation
    /// says why it is not the linear form. `k` is the depth in octaves times ln 2, with the delay
    /// fraction already applied, and never exceeds 0.688.
    pub(super) fn exact_area(self, cycles: f64, k: f64) -> f64 {
        let round = cycles.floor();
        let along = cycles - round;
        match self {
            Self::Random => {
                // Each cycle holds one value, so a whole cycle contributes `e^(k·v) − 1` and the
                // part-cycle contributes the same times the fraction of the cycle elapsed. The
                // running sums make the completed cycles a lookup.
                let held = (k * self.swing(cycles)).exp_m1();
                Self::random_area_to(whole_count(round), k) + held * along
            }
            Self::Sine => {
                // The Jacobi–Anger expansion of `e^(k·sin θ)` in modified Bessel functions,
                // integrated term by term. The order-zero term is the mean, which accumulates;
                // every other term integrates to zero over a whole cycle, so only the part-cycle
                // needs them.
                //
                // The orders share one running lead term, and each order's sine and cosine come
                // from the first order's by the angle-addition recurrence. Measured on 2026-08-22
                // on a block of 512 samples at 48 kHz, computing each order's Bessel value and
                // angle independently cost 0.222 ms a block, more than doubling the cost of a
                // voice; this form cost 0.077 ms.
                let half = k / 2.0;
                let mut lead = 1.0;
                let mean = bessel_from_lead(lead, 0, half * half) - 1.0;
                let mut oscillating = 0.0;
                let (first_sin, first_cos) = (std::f64::consts::TAU * along).sin_cos();
                let (mut sin_order, mut cos_order) = (0.0f64, 1.0f64);
                for order in 1..=SINE_ORDERS {
                    lead *= half / count_to_f64(order);
                    // This order's angle, from the previous order's.
                    let turned = (
                        sin_order * first_cos + cos_order * first_sin,
                        cos_order * first_cos - sin_order * first_sin,
                    );
                    sin_order = turned.0;
                    cos_order = turned.1;
                    let piece = if order % 2 == 1 {
                        // An odd order integrates a sine into one minus a cosine.
                        let sign = if (order - 1) / 2 % 2 == 0 { 1.0 } else { -1.0 };
                        sign * (1.0 - cos_order)
                    } else {
                        // An even order integrates a cosine into a sine.
                        let sign = if order / 2 % 2 == 0 { 1.0 } else { -1.0 };
                        sign * sin_order
                    };
                    oscillating += 2.0 * bessel_from_lead(lead, order, half * half) * piece
                        / (std::f64::consts::TAU * count_to_f64(order));
                }
                mean * cycles + oscillating
            }
            Self::Triangle => Self::over_cycles(&Self::TRIANGLE_PIECES, round, along, k),
            Self::SawtoothUp => Self::over_cycles(&Self::SAWTOOTH_UP_PIECES, round, along, k),
            Self::SawtoothDown => Self::over_cycles(&Self::SAWTOOTH_DOWN_PIECES, round, along, k),
            Self::Square => Self::over_cycles(&Self::SQUARE_PIECES, round, along, k),
        }
    }

    /// The integral of `e^(k·s) − 1` over a waveform made of linear segments, across `round`
    /// whole cycles and then up to the phase `along` within the next.
    fn over_cycles(pieces: &Pieces, round: f64, along: f64, k: f64) -> f64 {
        let whole = Self::over_pieces(pieces, 1.0, k);
        whole * round + Self::over_pieces(pieces, along, k)
    }

    /// The integral of `e^(k·s) − 1` over a waveform made of linear segments, up to a phase
    /// within one cycle.
    fn over_pieces(pieces: &Pieces, along: f64, k: f64) -> f64 {
        let mut total = 0.0;
        let mut from = 0.0;
        for &(ends, at_start, rate) in pieces {
            let to = ends.min(along);
            if to <= from {
                break;
            }
            let length = to - from;
            total += (k * at_start).exp() * exponential_run(k * rate, length) - length;
            from = to;
        }
        total
    }

    /// The integral of `e^(k·s) − 1` over the first `steps` whole cycles of sample-and-hold.
    ///
    /// Assembled from the running sums of each power of the bipolar value rather than from an
    /// exponential per cycle, because the sums do not depend on the depth and the exponential does.
    /// Each whole cycle contributes `e^(k·v) − 1` for its held value `v`, and expanding that as a
    /// series in `k` turns a sum over 128 cycles into a sum over 16 powers.
    fn random_area_to(steps: usize, k: f64) -> f64 {
        let period = RANDOM_WALK.len();
        let whole = steps / period;
        let rest = steps % period;
        let mut total = 0.0;
        let mut coefficient = 1.0;
        // The order-zero term of the series is exactly 1 per cycle, as is the −1 of
        // `e^(k·v) − 1`, so they cancel and the sum starts at order one.
        for (order, sums) in RANDOM_POWER_SUMS.iter().enumerate().skip(1) {
            coefficient *= k / count_to_f64(order);
            total += coefficient * (sums[period] * count_to_f64(whole) + sums[rest]);
        }
        total
    }
}

/// The integral of sample-and-hold's bipolar value after each whole number of cycles, up to its
/// full period.
///
/// Generated from [`RANDOM_WALK`] rather than typed, for the reason given there. Entry `n` is the
/// integral after `n` completed cycles; the last entry is the integral over the whole period,
/// which lets any number of cycles be reached in one step.
#[cfg(test)]
static RANDOM_AREA: std::sync::LazyLock<[f64; RANDOM_WALK.len() + 1]> =
    std::sync::LazyLock::new(|| {
        let mut running = [0.0; RANDOM_WALK.len() + 1];
        let mut total = 0.0;
        for (step, &value) in RANDOM_WALK.iter().enumerate() {
            running[step] = total;
            total += (f64::from(value ^ 0x80) + 1.0) / 128.0 - 1.0;
        }
        running[RANDOM_WALK.len()] = total;
        running
    });

/// ∫ from 0 to `length` of `e^(rate·u) du`.
///
/// Written to stay exact as the rate approaches zero rather than dividing by it. The plain form
/// `(e^(rate·length) − 1) / rate` loses every significant figure at small depths, which is where
/// most patches sit.
pub(super) fn exponential_run(rate: f64, length: f64) -> f64 {
    let power = rate * length;
    if power.abs() < 1e-6 {
        // Three terms of the series. The first term left out is `power³ ÷ 24` of the result,
        // below 1e-19 here and so under the rounding of the result itself.
        length * (1.0 + power / 2.0 + power * power / 6.0)
    } else {
        length * power.exp_m1() / power
    }
}

/// The modified Bessel function of the first kind, `I_n(k)`, from its first term.
///
/// The first term is passed in rather than computed, because the caller steps up through the
/// orders and each order's first term is the previous one's times `k/2` divided by the order.
///
/// Only called with `k` at most 0.688, the DX7's greatest depth as this exponent. There the series
/// converges at once: each term is smaller than the one before by `(k/2)²` divided by a product
/// of two integers, so [`BESSEL_TERMS`] terms leave a remainder below 1e-11 of the first. The loop
/// runs to a fixed count rather than to a tolerance, so the same input always has the same cost
/// and the same result.
fn bessel_from_lead(lead: f64, order: usize, half_squared: f64) -> f64 {
    let mut term = lead;
    let mut total = term;
    for step in 1..=BESSEL_TERMS {
        term *= half_squared / count_to_f64(step * (step + order));
        total += term;
    }
    total
}

/// The number of terms of the Bessel series taken.
///
/// Calculated, not chosen. At the greatest depth `(k/2)²` is 0.118, and each step divides that
/// again by a product of two integers, so the eighth term is below 1e-11 of the first and the
/// remainder after it smaller still.
const BESSEL_TERMS: usize = 8;

/// The number of orders of the sine's series summed.
///
/// The bound is measured. At the greatest depth the orders contribute 1.16e-1, 9.78e-3, 7.40e-4,
/// 4.74e-5, 2.60e-6, 1.24e-7, 5.19e-9 and 1.95e-10 to a cycle's integral, and everything past the
/// eighth sums to under 7e-12. The integral is of order 0.1, and reading the swing out of a render
/// resolves about 1e-4, so the truncation is seven orders of magnitude below anything observable.
const SINE_ORDERS: usize = 8;

/// The number of powers of the bipolar value kept for sample-and-hold.
///
/// Sample-and-hold holds one value per cycle and its sequence repeats every 128 cycles, so the
/// integral after any number of cycles is a running sum over that table; but the sum depends on
/// the depth, which rules out a table of integrals. The running sum of each power of the value
/// does not depend on the depth, so those are tabulated once and `e^(k·s)` is assembled from them.
/// Sixteen powers put the truncation below 1e-16 at the greatest depth, since the value never
/// leaves −1 to 1.
pub(super) const RANDOM_POWERS: usize = 16;

/// The running sums of each power of sample-and-hold's bipolar value, after each whole number of
/// cycles.
///
/// `[power][step]` is the sum of `s^power` over the first `step` cycles, generated from
/// [`RANDOM_WALK`] rather than typed.
///
/// Built by the compiler rather than at first use. A table built at first use is built by whichever
/// thread reads it first, here the audio thread or a render thread rendering a sample-and-hold
/// patch with pitch modulation, and a second thread reaching it at the same moment waits for the
/// first: a lock on the audio path. The compiler's arithmetic is the processor's, to the bit.
pub(super) static RANDOM_POWER_SUMS: [[f64; RANDOM_WALK.len() + 1]; RANDOM_POWERS + 1] = {
    let mut sums = [[0.0; RANDOM_WALK.len() + 1]; RANDOM_POWERS + 1];
    let mut step = 0;
    while step < RANDOM_WALK.len() {
        let swing = ((RANDOM_WALK[step] ^ 0x80) as f64 + 1.0) / 128.0 - 1.0;
        let mut power = 1.0;
        let mut order = 0;
        while order < sums.len() {
            sums[order][step + 1] = sums[order][step] + power;
            power *= swing;
            order += 1;
        }
        step += 1;
    }
    sums
};
