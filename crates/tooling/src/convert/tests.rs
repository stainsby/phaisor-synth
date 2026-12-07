//! Tests of the conversions at the ends of their ranges.

use phaisor_engine::render::SampleRate;

use super::{count_to_f64, length_of, samples_in, stream_position, to_count};

/// A count converts exactly up to 2^53.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "the conversion is exact, so equality is the assertion"
)]
fn a_count_converts_exactly() {
    assert_eq!(count_to_f64(0), 0.0);
    assert_eq!(count_to_f64(44_100), 44_100.0);
    let largest_exact = 1_usize << 53;
    assert_eq!(count_to_f64(largest_exact), 9_007_199_254_740_992.0);
}

/// A span of time holds the whole samples within it, truncated, and saturates at both ends.
#[test]
fn a_span_holds_its_whole_samples() {
    assert_eq!(samples_in(1.0, 44_100.0), 44_100);
    assert_eq!(samples_in(0.5, 44_100.0), 22_050);
    assert_eq!(
        samples_in(0.000_01, 44_100.0),
        0,
        "less than one sample is none"
    );
    assert_eq!(samples_in(-1.0, 44_100.0), 0, "a negative span is none");
    assert_eq!(samples_in(f64::NAN, 44_100.0), 0, "not a number is none");
    assert_eq!(samples_in(f64::INFINITY, 44_100.0), usize::MAX);
}

/// A count of samples lasts as long as the samples in that length are: the conversion back from
/// [`samples_in`], exact where the length holds a whole number of samples. The largest count is
/// still a length of time.
#[test]
#[expect(
    clippy::float_cmp,
    reason = "each length is a whole number of samples at the rate, so equality is the assertion"
)]
fn a_count_of_samples_lasts_its_length() {
    let rate = SampleRate::new(44_100.0).expect("44.1 kHz is a rate");
    assert_eq!(length_of(44_100, rate).get(), 1.0);
    assert_eq!(length_of(22_050, rate).get(), 0.5);
    assert_eq!(length_of(0, rate).get(), 0.0, "no samples last no time");
    assert_eq!(
        samples_in(length_of(88_200, rate).get(), rate.get()),
        88_200
    );
    assert!(length_of(usize::MAX, rate).get().is_finite());
}

/// A value truncates towards zero and saturates at both ends.
#[test]
fn a_value_truncates_to_a_count() {
    assert_eq!(to_count(2.999), 2);
    assert_eq!(to_count(3.0), 3);
    assert_eq!(to_count(-0.5), 0);
    assert_eq!(to_count(f64::NAN), 0);
    assert_eq!(to_count(1.0e30), usize::MAX);
}

/// Every count of samples is the same stream position, the largest included. Compared as decimal
/// digits, so that the check does not lean on the cast it checks.
#[test]
fn a_count_of_samples_is_its_own_stream_position() {
    for count in [0, 1, 44_100, usize::MAX] {
        assert_eq!(stream_position(count).to_string(), count.to_string());
    }
}
