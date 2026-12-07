//! How numbers are written in the words the screen shows.

use std::fmt::Display;

/// A count [`grouped`] writes: an unsigned integer, so that its decimal text is digits and nothing
/// else. The two the screen counts in: a `u32` sample rate and a `usize` number of things.
///
/// Sealed: its supertrait is out of reach of the rest of the crate, so no other type can be made a
/// count, and a signed one cannot put a minus sign among the digits.
pub(crate) trait Count: Display + Copy + sealed::Unsigned {}

impl<T: Display + Copy + sealed::Unsigned> Count for T {}

mod sealed {
    /// The unsigned integers [`super::Count`] accepts.
    pub trait Unsigned {}

    impl Unsigned for u32 {}
    impl Unsigned for usize {}
}

/// A count with its digits grouped in threes from the right and `separator` between the groups:
/// 24,717 with a comma.
#[must_use]
pub(crate) fn grouped(count: impl Count, separator: char) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * separator.len_utf8());
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            out.push(separator);
        }
        out.push(digit);
    }
    out
}
