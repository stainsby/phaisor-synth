//! The output peak limiter: the last stage of `CAP.IO.PLAY`, which keeps every sample the device
//! receives inside full scale.
//!
//! A brick-wall lookahead limiter, stereo-linked. The signal is delayed by the lookahead; the gain
//! each input sample needs to stay at the ceiling is held at its minimum over a window one sample
//! longer than the lookahead, released exponentially, and smoothed by a moving average over the
//! same window. The average reaches each peak's gain by the time that peak leaves the delay, so
//! the attack is a linear ramp as long as the lookahead and no sample passes the ceiling. A final
//! clamp catches only the rounding of the running average.
//!
//! Below the ceiling the gain is exactly 1, so the output is the input delayed by the lookahead,
//! bit for bit. Both channels take one gain, so a peak in one channel does not move the stereo
//! image.
//!
//! Every buffer is allocated when the limiter is built, sized from the sample rate, so applying it
//! allocates nothing.

use phaisor_engine::render::SampleRate;

use crate::convert::count_to_f64;

#[cfg(test)]
mod tests;

/// The largest absolute sample value the limiter lets through: full scale.
///
/// Structural, not measured: it is the bound the audio device converts to its own format at. Set
/// at full scale rather than below it so that nothing already inside full scale is touched.
pub const CEILING: f64 = 1.0;

/// How far ahead the limiter looks, in milliseconds.
///
/// It is also the latency the limiter adds and the length of its attack ramp. Chosen, not
/// measured: long enough that the attack is a ramp rather than a step, short against the block's
/// own latency of about 11 ms at 48 kHz. Whether it sounds right is judged by ear.
pub const LOOKAHEAD_MILLISECONDS: f64 = 1.5;

/// The release time constant, in milliseconds: how fast the gain returns to 1 once the peaks
/// stop.
///
/// Chosen, not measured. Short enough that a single loud chord does not hold the instrument down
/// for long, long enough that a held chord whose notes beat in and out of phase is not pumped at
/// the beat rate.
pub const RELEASE_MILLISECONDS: f64 = 150.0;

/// How close to 1 a releasing gain must come before it is taken as exactly 1.
///
/// The exponential release never reaches 1 on its own. Snapping it there once it is within a
/// millionth (under 0.00001 dB) lets the moving average settle at exactly 1, which is what makes
/// the limiter transparent, bit for bit, once it has finished releasing.
const SETTLED_WITHIN: f64 = 1.0e-6;

/// The output peak limiter.
#[derive(Debug)]
pub(crate) struct Limiter {
    /// The lookahead, in samples: the delay the signal is given, at least 1.
    lookahead: usize,
    /// The left, or only, channel's delay line.
    left: Vec<f64>,
    /// The right channel's delay line. Current only while `right_current` is set.
    right: Vec<f64>,
    /// Where the next sample is written in both delay lines.
    written_at: usize,
    /// Whether the right delay line holds the right channel's last `lookahead` samples. A mono
    /// block writes the left line only, so the right line is copied from the left at the next
    /// stereo block, which is correct because a mono output is the same in both channels.
    right_current: bool,
    /// How many consecutive stereo input samples have had identical channels, up to the
    /// lookahead. At the lookahead the two delay lines hold the same samples, and the output can
    /// return to mono without dropping anything still in the right line.
    alike_for: usize,
    /// The sliding minimum of the gain each input sample needs, over the last `window` samples:
    /// the values of a monotonic queue, smallest at the front, in a ring of `window` slots.
    needed: Vec<f64>,
    /// The sample count at which each value in `needed` arrived.
    needed_at: Vec<u64>,
    /// The front of the queue in its ring.
    first: usize,
    /// How many values the queue holds.
    queued: usize,
    /// The input samples taken so far.
    count: u64,
    /// The held, released gain at the last sample.
    held: f64,
    /// The release, as the factor the gain's distance below 1 is multiplied by each sample.
    release: f64,
    /// The last `window` held gains, averaged to give the gain applied.
    recent: Vec<f64>,
    /// Where the next held gain is written in `recent`.
    recent_at: usize,
    /// The sum of `recent`, kept running.
    sum: f64,
    /// How many consecutive held gains have been exactly 1, up to `window`. At `window` the
    /// average is exactly 1 and `sum` is reset to remove any rounding it has gathered.
    unity_for: usize,
    /// For the tests: how many samples the final clamp brought back by more than rounding, which
    /// shows the gain failing to do its work. It is zero on a sound limiter.
    #[cfg(test)]
    pub(crate) overs: usize,
    /// For the tests: the largest peak taken in, so that a measurement through the instrument can
    /// say how far past full scale the limiter was asked to hold.
    #[cfg(test)]
    pub(crate) loudest_taken: f64,
}

impl Limiter {
    /// A limiter for the granted sample rate, with every buffer it will use allocated here.
    #[must_use]
    pub(crate) fn new(rate: SampleRate) -> Self {
        let lookahead = lookahead_samples_for(rate);
        let window = lookahead + 1;
        Self {
            lookahead,
            left: vec![0.0; lookahead],
            right: vec![0.0; lookahead],
            written_at: 0,
            right_current: false,
            alike_for: lookahead,
            needed: vec![1.0; window],
            needed_at: vec![0; window],
            first: 0,
            queued: 0,
            count: 0,
            held: 1.0,
            release: (-1000.0 / (RELEASE_MILLISECONDS * rate.get())).exp(),
            recent: vec![1.0; window],
            recent_at: 0,
            sum: count_to_f64(window),
            unity_for: window,
            #[cfg(test)]
            overs: 0,
            #[cfg(test)]
            loudest_taken: 0.0,
        }
    }

    /// The latency the limiter adds, in samples.
    pub(crate) const fn delay_in_samples(&self) -> usize {
        self.lookahead
    }

    /// Whether the right channel's delay line still holds samples that differ from the left's.
    ///
    /// While it does, a block with no right channel of its own must still be given one, a copy of
    /// its left, and passed to [`Self::apply_to_both`], or the right channel's last samples would
    /// be dropped where the output returns to mono.
    #[must_use]
    pub(crate) const fn right_differs(&self) -> bool {
        self.right_current && self.alike_for < self.lookahead
    }

    /// Limits a mono block in place.
    ///
    /// Call only where [`Self::right_differs`] is false.
    pub(crate) fn apply(&mut self, left: &mut [f64]) {
        self.right_current = false;
        for sample in left.iter_mut() {
            let gain = self.gain_for(sample.abs());
            let delayed = self.left[self.written_at];
            self.left[self.written_at] = *sample;
            *sample = self.within_the_ceiling(delayed * gain);
            self.advance();
        }
    }

    /// Limits a stereo block in place, with one gain for both channels.
    ///
    /// The two slices are the same length; any excess in the longer is left untouched.
    pub(crate) fn apply_to_both(&mut self, left: &mut [f64], right: &mut [f64]) {
        if !self.right_current {
            self.right.copy_from_slice(&self.left);
            self.right_current = true;
            self.alike_for = self.lookahead;
        }
        for (left, right) in left.iter_mut().zip(right.iter_mut()) {
            #[expect(
                clippy::float_cmp,
                reason = "whether the two delay lines hold the same samples is an exact question"
            )]
            let alike = *left == *right;
            self.alike_for = if alike {
                (self.alike_for + 1).min(self.lookahead)
            } else {
                0
            };
            let gain = self.gain_for(left.abs().max(right.abs()));
            let delayed_left = self.left[self.written_at];
            let delayed_right = self.right[self.written_at];
            self.left[self.written_at] = *left;
            self.right[self.written_at] = *right;
            *left = self.within_the_ceiling(delayed_left * gain);
            *right = self.within_the_ceiling(delayed_right * gain);
            self.advance();
        }
    }

    /// Takes one input sample's peak across the channels and returns the gain for the sample
    /// leaving the delay line now.
    fn gain_for(&mut self, peak: f64) -> f64 {
        let window = self.recent.len();
        // The gain this input sample needs. Exactly 1 at or below the ceiling, and for a value that
        // is not a number, which is passed through rather than turned into silence.
        let needs = if peak > CEILING { CEILING / peak } else { 1.0 };
        #[cfg(test)]
        {
            self.loudest_taken = self.loudest_taken.max(peak);
        }

        // The sliding minimum over the last `window` input samples, this one included. First drop
        // from the front the value that has left the window, so that the queue never holds more
        // than the window's values and fits its ring; then drop from the back every value no
        // smaller than this one, since it can never again be the minimum; then add this one.
        if self.queued > 0 && self.count - self.needed_at[self.first] >= window as u64 {
            self.first = (self.first + 1) % window;
            self.queued -= 1;
        }
        while self.queued > 0 {
            let last = (self.first + self.queued - 1) % window;
            if self.needed[last] >= needs {
                self.queued -= 1;
            } else {
                break;
            }
        }
        let slot = (self.first + self.queued) % window;
        self.needed[slot] = needs;
        self.needed_at[slot] = self.count;
        self.queued += 1;
        self.count += 1;
        let lowest = self.needed[self.first];

        // Released towards 1, and never above the minimum the window needs.
        let released = 1.0 - (1.0 - self.held) * self.release;
        let released = if 1.0 - released < SETTLED_WITHIN {
            1.0
        } else {
            released
        };
        self.held = lowest.min(released);

        // The moving average over the same window, which ramps the gain down across the
        // lookahead and reaches each peak's gain by the time the peak leaves the delay line.
        self.sum += self.held - self.recent[self.recent_at];
        self.recent[self.recent_at] = self.held;
        self.recent_at = (self.recent_at + 1) % window;
        #[expect(
            clippy::float_cmp,
            reason = "transparency below the ceiling rests on the gain being exactly 1"
        )]
        let unity = self.held == 1.0;
        self.unity_for = if unity {
            (self.unity_for + 1).min(window)
        } else {
            0
        };
        if self.unity_for == window {
            self.sum = count_to_f64(window);
            1.0
        } else {
            (self.sum / count_to_f64(window)).min(1.0)
        }
    }

    /// The final clamp, which catches only the rounding of the running average.
    #[cfg_attr(
        not(test),
        expect(clippy::unused_self, reason = "the tests count through it")
    )]
    fn within_the_ceiling(&mut self, value: f64) -> f64 {
        #[cfg(test)]
        if value.abs() > CEILING * (1.0 + 1e-12) {
            self.overs += 1;
        }
        value.clamp(-CEILING, CEILING)
    }

    /// Moves both delay lines on by one sample.
    const fn advance(&mut self) {
        self.written_at += 1;
        if self.written_at == self.lookahead {
            self.written_at = 0;
        }
    }
}

/// The lookahead in samples at this rate, never less than one.
fn lookahead_samples_for(rate: SampleRate) -> usize {
    let samples = LOOKAHEAD_MILLISECONDS / 1000.0 * rate.get();
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "positive and a few hundred at most at any rate a device offers"
    )]
    let samples = samples.round().max(1.0) as usize;
    samples
}
