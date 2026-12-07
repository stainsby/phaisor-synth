//! A number from the page held on a stepped control's whole steps.
//!
//! The page works in fractions of a control's travel and sends what it gets after multiplying by
//! a range, so a value arriving here may be anything, NaN included. A stepped setting is rounded to
//! the nearest whole step and held inside its range here, once, rather than refused. The few other
//! places that make a whole number from an `f64` round it through the same function, so the cast
//! from `f64` is written once, here.

use std::num::TryFromIntError;
use std::ops::RangeInclusive;

/// `value` rounded to the nearest whole number and held inside `range`; NaN gives `nan_gives`.
///
/// `T` is any integer type of 32 bits or fewer, signed or not: those are the types the bounds
/// admit, and an `f64` and an `i64` each hold every value of them exactly.
pub(crate) fn whole_step<T>(value: f64, range: RangeInclusive<T>, nan_gives: T) -> T
where
    T: Into<f64> + TryFrom<i64, Error = TryFromIntError>,
{
    if value.is_nan() {
        return nan_gives;
    }
    let (lowest, highest) = range.into_inner();
    let held = value.round().clamp(lowest.into(), highest.into());
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number held inside a range of `T`, every value of which an `i64` holds, \
                  so the cast is exact"
    )]
    let whole = held as i64;
    T::try_from(whole).expect("a whole number held inside a range of `T` is a `T`")
}
