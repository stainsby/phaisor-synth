//! The decimation filter: oversampled values down to the output rate.

use super::Quality;
use crate::convert::count_to_f64;

/// The filter's length in output samples: `FILTER_SPAN × factor + 1` taps at each setting.
///
/// The same in output samples at every setting, so the filter's delay is the same everywhere and
/// is compensated once; that is half of why changing setting during a note does not click.
pub(super) const FILTER_SPAN: usize = 16;

/// The largest oversampling factor any setting offers, which sizes every buffer.
pub(super) const LARGEST_FACTOR: usize = 16;

/// The cutoff, as a fraction of the output rate: a little below its Nyquist frequency, 0.5,
/// because a finite filter's transition band has to fit beneath it.
const CUTOFF: f64 = 0.45;

/// The four-term Blackman–Harris window's coefficients (Harris, "On the use of windows for harmonic
/// analysis with the discrete Fourier transform", Proc. IEEE, 1978), whose sidelobes are below
/// −92 dB.
const BLACKMAN_HARRIS: [f64; 4] = [0.35875, 0.48829, 0.14128, 0.011_68];

/// The decimation filter's coefficients for one setting.
///
/// Allocated once, for the largest factor, so that changing the setting allocates nothing.
#[derive(Debug)]
pub(super) struct Decimator {
    /// `FILTER_SPAN × factor + 1` of them in use.
    kernel: Box<[f64]>,
}

impl Decimator {
    /// A filter for `quality`, with room for every setting.
    pub(super) fn new(quality: Quality) -> Self {
        let mut decimator = Self {
            kernel: vec![0.0; FILTER_SPAN * LARGEST_FACTOR + 1].into_boxed_slice(),
        };
        decimator.set(quality);
        decimator
    }

    /// Compute the coefficients for `quality`: a windowed sinc, the ideal lowpass truncated and
    /// tapered by a Blackman–Harris window, normalised to unity gain at DC. Nothing at a factor of
    /// one, which passes values through untouched.
    pub(super) fn set(&mut self, quality: Quality) {
        let factor = quality.factor();
        if factor == 1 {
            return;
        }
        let taps = FILTER_SPAN * factor + 1;
        let half = (taps - 1) / 2;
        // As a fraction of the oversampled rate.
        let cutoff = CUTOFF / count_to_f64(factor);
        let [a0, a1, a2, a3] = BLACKMAN_HARRIS;
        let mut total = 0.0;
        for (index, coefficient) in self.kernel[..taps].iter_mut().enumerate() {
            let offset = count_to_f64(index) - count_to_f64(half);
            let sinc = if offset == 0.0 {
                2.0 * cutoff
            } else {
                (std::f64::consts::TAU * cutoff * offset).sin() / (std::f64::consts::PI * offset)
            };
            let position = count_to_f64(index) / count_to_f64(taps - 1);
            let angle = std::f64::consts::TAU * position;
            let window =
                a0 - a1 * angle.cos() + a2 * (2.0 * angle).cos() - a3 * (3.0 * angle).cos();
            *coefficient = sinc * window;
            total += *coefficient;
        }
        for coefficient in &mut self.kernel[..taps] {
            *coefficient /= total;
        }
    }

    /// Decimate `values` to `out` at `quality`'s factor.
    ///
    /// The window for output sample `j` is centred on the value at index `j × factor + half`, the
    /// value at that sample's own moment, so the filter's delay is zero rather than only constant,
    /// and a factor of one and a factor of sixteen line up in time.
    ///
    /// At a factor of one the values pass through untouched, bit for bit: the cheapest setting is
    /// the raw signal, not a filtered approximation of it.
    pub(super) fn reduce(&self, quality: Quality, values: &[f64], out: &mut [f64]) {
        let factor = quality.factor();
        if factor == 1 {
            let count = out.len().min(values.len());
            out[..count].copy_from_slice(&values[..count]);
            out[count..].fill(0.0);
            return;
        }
        let taps = FILTER_SPAN * factor + 1;
        let kernel = &self.kernel[..taps];
        for (j, sample) in out.iter_mut().enumerate() {
            // Fewer values than the window needs give silence rather than a read past the end.
            *sample = values
                .get(j * factor..j * factor + taps)
                .map_or(0.0, |window| {
                    kernel
                        .iter()
                        .zip(window)
                        .map(|(coefficient, value)| coefficient * value)
                        .sum()
                });
        }
    }
}
