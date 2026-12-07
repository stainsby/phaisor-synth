//! A setting ramped linearly across a block.

use crate::convert::count_to_f64;

/// A setting's value at each sample of a block of `samples` samples, ramped linearly from `from`
/// at the first sample towards `to`, which falls on the first sample of the next block.
///
/// A gain that steps between two samples clicks, and a control being turned sends a new value
/// every few milliseconds, so the reverb's wet mix and width and the keyboard spread are each
/// ramped from their value at the end of the previous block to their value at the end of this one.
/// The value at sample `n` is `from + ((to - from) / samples) × n`, in that order.
///
/// Every value lies between `from` and `to`: the step times an index below `samples` falls short of
/// the whole difference by more than rounding can add. A setting bounded at both ends therefore
/// needs no clamp after the ramp, which `every_value_lies_between_the_ends` checks.
pub(crate) fn ramp(from: f64, to: f64, samples: usize) -> impl Iterator<Item = f64> {
    let step = (to - from) / count_to_f64(samples);
    (0..samples).map(move |index| from + step * count_to_f64(index))
}

#[cfg(test)]
mod tests {
    use super::ramp;

    /// The first value is `from` exactly, the ramp has one value per sample, and no value lies
    /// outside the two ends, whichever way it runs, for the ends of the unit range, values near
    /// them, and block lengths from one sample to a large block.
    #[test]
    fn every_value_lies_between_the_ends() {
        let below_one = 1.0 - f64::EPSILON / 2.0;
        let ends = [0.0, 1.0, below_one, f64::MIN_POSITIVE, 1.0 / 3.0, 0.5, 0.7];
        for from in ends {
            for to in ends {
                for samples in [1, 2, 3, 7, 64, 512, 4_096, 65_536] {
                    let values: Vec<f64> = ramp(from, to, samples).collect();
                    assert_eq!(values.len(), samples);
                    assert_eq!(values[0].to_bits(), from.to_bits());
                    let (low, high) = (from.min(to), from.max(to));
                    assert!(
                        values.iter().all(|value| (low..=high).contains(value)),
                        "from {from} to {to} over {samples} samples left the range"
                    );
                }
            }
        }
    }
}
