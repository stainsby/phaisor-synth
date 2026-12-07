//! The rule every bounded number in the engine follows, written once: a newtype whose constructor
//! rejects a value outside its bounds, and whose accessor reads it back.
//!
//! The specifications say a precondition is enforced by the type of the input where it can be, so
//! that a bad value is rejected once, at the boundary, and nothing on the audio path has a failure
//! to handle. The settings a patch carries, the velocity, the key, and the moments, durations and
//! frequencies the engine computes with are all such types. `CMP.IO` declares its performance
//! settings the same way.

/// Declares a newtype that holds only values within bounds, with its constructor and accessor.
///
/// Two forms. An integer setting in a closed range:
///
/// ```
/// phaisor_engine::bounded! {
///     /// Rate scaling, 0 to 7.
///     #[derive(Default)]
///     pub struct Scaling(u8) in 0..=7;
/// }
///
/// assert_eq!(Scaling::new(7).map(Scaling::get), Some(7));
/// assert_eq!(Scaling::new(8), None);
/// assert_eq!(Scaling::default().get(), 0);
/// ```
///
/// derives `Debug`, `Clone`, `Copy`, `PartialEq`, `Eq`, `PartialOrd` and `Ord`. A finite `f64`
/// that meets a condition:
///
/// ```
/// phaisor_engine::bounded! {
///     /// A duration in seconds: finite and not negative.
///     pub struct Span(f64) where |seconds| seconds >= 0.0;
/// }
///
/// assert_eq!(Span::new(0.5).map(Span::get), Some(0.5));
/// assert_eq!(Span::new(-0.5), None);
/// assert_eq!(Span::new(f64::INFINITY), None);
/// ```
///
/// derives `Debug`, `Clone`, `Copy`, `PartialEq` and `PartialOrd`. Not-a-number and both
/// infinities are rejected before the condition is asked.
///
/// The attributes written before `struct`, the documentation included, are the type's own, and
/// further derives such as `Default` go there. The constructor and accessor have the type's
/// visibility. The field is private to the module that declares the type, so only that module can
/// build a value without the check: its named constants, and arithmetic that cannot leave the
/// bounds. Methods of the type's own go in an `impl` block of their own beside the declaration.
#[macro_export]
macro_rules! bounded {
    (
        $(#[$attribute:meta])*
        $visibility:vis struct $name:ident($integer:ty) in $lowest:literal..=$highest:literal;
    ) => {
        $(#[$attribute])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        $visibility struct $name($integer);

        impl $name {
            #[doc = concat!(
                "Wraps a value, or returns `None` outside ",
                stringify!($lowest),
                " to ",
                stringify!($highest),
                "."
            )]
            #[must_use]
            $visibility const fn new(value: $integer) -> Option<Self> {
                match value {
                    $lowest..=$highest => Some(Self(value)),
                    _ => None,
                }
            }

            /// The value.
            #[must_use]
            $visibility const fn get(self) -> $integer {
                self.0
            }
        }
    };
    (
        $(#[$attribute:meta])*
        $visibility:vis struct $name:ident(f64) where |$value:ident| $condition:expr;
    ) => {
        $(#[$attribute])*
        #[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
        $visibility struct $name(f64);

        impl $name {
            #[doc = concat!(
                "Wraps a value, or returns `None` unless it is finite and `",
                stringify!($condition),
                "`."
            )]
            #[must_use]
            $visibility fn new($value: f64) -> Option<Self> {
                if $value.is_finite() && $condition {
                    Some(Self($value))
                } else {
                    None
                }
            }

            /// The value.
            #[must_use]
            $visibility const fn get(self) -> f64 {
                self.0
            }
        }
    };
}

/// A setting number outside the range of the setting it was offered to: the error of every
/// `TryFrom<u8>` conversion from a setting's number to the setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfRange {
    /// The number refused.
    pub value: u8,
}

impl core::fmt::Display for OutOfRange {
    fn fmt(&self, out: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(out, "{} is outside the setting's range", self.value)
    }
}

impl std::error::Error for OutOfRange {}

#[cfg(test)]
mod tests {
    crate::bounded! {
        /// A range that starts above zero, as a velocity's does.
        struct Above(u8) in 1..=127;
    }

    crate::bounded! {
        /// A range either side of zero, in a signed type.
        struct Either(i16) in -75..=75;
    }

    crate::bounded! {
        /// Greater than zero, as a frequency is.
        struct Positive(f64) where |value| value > 0.0;
    }

    crate::bounded! {
        /// A half-open range, as a phase is.
        struct Cycle(f64) where |value| (0.0..1.0).contains(&value);
    }

    /// An integer setting accepts exactly its range, both ends included, and reads back as the
    /// value it was given; every value outside the range is refused.
    #[test]
    fn an_integer_setting_accepts_exactly_its_range() {
        for value in u8::MIN..=u8::MAX {
            let inside = (1..=127).contains(&value);
            assert_eq!(
                Above::new(value).map(Above::get),
                inside.then_some(value),
                "{value} is {} the range 1 to 127",
                if inside { "inside" } else { "outside" }
            );
        }
        for value in i16::MIN..=i16::MAX {
            let inside = (-75..=75).contains(&value);
            assert_eq!(Either::new(value).map(Either::get), inside.then_some(value));
        }
    }

    /// A finite number is accepted exactly where its condition holds, and not-a-number and both
    /// infinities never are, even where the condition would hold of them.
    #[test]
    fn a_finite_number_is_accepted_exactly_where_its_condition_holds() {
        let below_one = 1.0 - f64::EPSILON / 2.0;
        for (value, positive, cycle) in [
            (f64::NAN, false, false),
            (f64::INFINITY, false, false),
            (f64::NEG_INFINITY, false, false),
            (-1.0, false, false),
            (-0.0, false, true),
            (0.0, false, true),
            (f64::MIN_POSITIVE, true, true),
            (0.5, true, true),
            (below_one, true, true),
            (1.0, true, false),
            (f64::MAX, true, false),
        ] {
            assert_eq!(
                Positive::new(value).map(|held| held.get().to_bits()),
                positive.then_some(value.to_bits()),
                "{value} above zero"
            );
            assert_eq!(
                Cycle::new(value).map(|held| held.get().to_bits()),
                cycle.then_some(value.to_bits()),
                "{value} within the cycle"
            );
        }
    }

    /// The comparisons are the number's own, so two values order as the numbers they hold, and a
    /// value prints as its type's name around its number.
    #[test]
    fn values_order_and_print_as_the_numbers_they_hold() {
        let (low, high) = (Above::new(3), Above::new(90));
        assert!(low < high);
        assert_eq!(Above::new(3), low);
        assert_eq!(format!("{low:?}"), "Some(Above(3))");
        assert!(Positive::new(0.25) < Positive::new(0.5));
        assert_eq!(format!("{:?}", Either::new(-75)), "Some(Either(-75))");
    }
}
