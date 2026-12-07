//! A delay line: a ring buffer of samples, allocated once and never grown.

/// A ring buffer of samples, sized when it is built, so that running it allocates nothing.
///
/// Each [`push`](Self::push) writes over the oldest sample and advances. The reverb reads the
/// oldest sample before pushing, an integer delay of the line's whole length; the chorus pushes and
/// then reads at a fractional position behind the newest sample. The position wraps by comparison,
/// not by a remainder, since both run once per sample per line.
#[derive(Debug)]
pub(crate) struct DelayLine {
    samples: Vec<f64>,
    /// Where the next sample is written, which is where the oldest is held.
    next: usize,
}

impl DelayLine {
    /// A silent line holding `length` samples, at least one.
    pub(crate) fn new(length: usize) -> Self {
        Self {
            samples: vec![0.0; length.max(1)],
            next: 0,
        }
    }

    /// How many samples the line holds.
    pub(crate) fn len(&self) -> usize {
        self.samples.len()
    }

    /// The oldest sample, pushed [`len`](Self::len) pushes ago.
    pub(crate) fn oldest(&self) -> f64 {
        self.samples[self.next]
    }

    /// The sample pushed `delay` pushes before the newest, where 0 is the newest and `delay` is
    /// less than [`len`](Self::len).
    pub(crate) fn back(&self, delay: usize) -> f64 {
        let length = self.samples.len();
        let newest = if self.next == 0 {
            length - 1
        } else {
            self.next - 1
        };
        let at = if delay <= newest {
            newest - delay
        } else {
            newest + length - delay
        };
        self.samples[at]
    }

    /// Write a sample over the oldest, and advance.
    pub(crate) fn push(&mut self, value: f64) {
        self.samples[self.next] = value;
        self.next += 1;
        if self.next == self.samples.len() {
            self.next = 0;
        }
    }

    /// Fill the line with silence.
    pub(crate) fn silence(&mut self) {
        self.samples.fill(0.0);
        self.next = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::DelayLine;
    use crate::test_support::count_to_f64;

    /// Across several trips round the ring, the oldest sample is the one pushed a whole length
    /// ago, and `back` finds every sample still held by its distance from the newest.
    #[test]
    fn every_sample_is_found_where_it_was_pushed() {
        let length = 5;
        let mut line = DelayLine::new(length);
        for pushed in 0..4 * length {
            let oldest = line.oldest();
            let expected = pushed.checked_sub(length).map_or(0.0, count_to_f64);
            assert_eq!(oldest.to_bits(), expected.to_bits());
            line.push(count_to_f64(pushed));
            for delay in 0..length {
                let expected = pushed.checked_sub(delay).map_or(0.0, count_to_f64);
                assert_eq!(line.back(delay).to_bits(), expected.to_bits());
            }
        }
        line.silence();
        assert!((0..length).all(|delay| line.back(delay).to_bits() == 0.0_f64.to_bits()));
    }
}
