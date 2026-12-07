//! Helpers the engine's tests share: values built from plain numbers that a test knows are in
//! range, the waveforms most tests sweep, and the level measurements they compare.

use crate::op::{Frequency, ModulationIndex, Moment};
use crate::render::SampleRate;
use crate::wave::{Controls, Phase, Unit, Waveform, prepare};

pub(crate) use crate::convert::count_to_f64;
pub(crate) use phaisor_test_support::{larger_or_nan, largest_step};

/// A waveform from four control values, each from 0 to 1.
pub(crate) fn shape_of(interior: f64, a: f64, b: f64, c: f64) -> Waveform {
    prepare(Controls {
        interior: unit(interior),
        shape: [unit(a), unit(b), unit(c)],
    })
}

/// The three waveforms most tests sweep: one near each end of the interior control's travel, and
/// one in the middle. The ends are where the waveform is most extreme, so a guarantee that holds
/// there holds between.
pub(crate) fn shapes() -> [Waveform; 3] {
    [
        shape_of(0.5, 0.3, 0.7, 0.2),
        shape_of(0.05, 0.9, 0.1, 0.6),
        shape_of(0.95, 0.2, 0.8, 0.45),
    ]
}

/// A control value from 0 to 1.
pub(crate) fn unit(value: f64) -> Unit {
    Unit::new(value).expect("control values in these tests are within 0 to 1")
}

/// A frequency in hertz.
pub(crate) fn pitch(hz: f64) -> Frequency {
    Frequency::new(hz).expect("frequencies in these tests are positive and finite")
}

/// A moment in seconds.
pub(crate) fn moment(seconds: f64) -> Moment {
    Moment::new(seconds).expect("moments in these tests are finite and not negative")
}

/// A sample rate in hertz.
pub(crate) fn sample_rate(hz: f64) -> SampleRate {
    SampleRate::new(hz).expect("sample rates in these tests are positive and finite")
}

/// A modulation index, in cycles RMS.
pub(crate) fn amount(cycles: f64) -> ModulationIndex {
    ModulationIndex::new(cycles).expect("modulation indices in these tests are not negative")
}

/// Phase zero.
pub(crate) fn zero_phase() -> Phase {
    Phase::new(0.0).expect("zero is a phase")
}

/// The RMS level of a run of samples.
pub(crate) fn root_mean_square(samples: &[f64]) -> f64 {
    (samples.iter().map(|value| value * value).sum::<f64>() / count_to_f64(samples.len())).sqrt()
}

/// The largest magnitude in a run of samples.
pub(crate) fn peak_of(samples: &[f64]) -> f64 {
    samples
        .iter()
        .fold(0.0_f64, |peak, value| peak.max(value.abs()))
}
