//! The two splits of the keyboard, and one value held for each.
//!
//! The keyboard is split into a lower and an upper split, each playing a patch of its own. What is
//! held for one split is held for the other in the same shape, a [`BySide`], indexed by a [`Side`],
//! so that nothing about a split is written twice, once for each.

use serde::{Deserialize, Serialize};

/// One of the two splits.
///
/// The page names one as `"lower"` or `"upper"`, both ways.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Side {
    /// Every key below the split point, and the whole keyboard while there is none.
    Lower,
    /// Every key at or above the split point.
    Upper,
}

impl Side {
    /// Both splits, the lower first.
    pub(crate) const BOTH: [Self; 2] = [Self::Lower, Self::Upper];

    /// The upper split where `upper` is true, and otherwise the lower.
    pub(crate) const fn upper_if(upper: bool) -> Self {
        if upper { Self::Upper } else { Self::Lower }
    }

    /// The other split.
    pub(crate) const fn across(self) -> Self {
        match self {
            Self::Lower => Self::Upper,
            Self::Upper => Self::Lower,
        }
    }
}

/// One value for each split, indexed by [`Side`].
///
/// Sent to the page as an object holding `lower` and `upper`, so the page indexes it by the same
/// names it gives a [`Side`].
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct BySide<T> {
    pub(crate) lower: T,
    pub(crate) upper: T,
}

impl<T> BySide<T> {
    /// One value for each split, made by `make`.
    pub(crate) fn from_fn(mut make: impl FnMut(Side) -> T) -> Self {
        Self {
            lower: make(Side::Lower),
            upper: make(Side::Upper),
        }
    }
}

impl<T> std::ops::Index<Side> for BySide<T> {
    type Output = T;

    fn index(&self, side: Side) -> &T {
        match side {
            Side::Lower => &self.lower,
            Side::Upper => &self.upper,
        }
    }
}

impl<T> std::ops::IndexMut<Side> for BySide<T> {
    fn index_mut(&mut self, side: Side) -> &mut T {
        match side {
            Side::Lower => &mut self.lower,
            Side::Upper => &mut self.upper,
        }
    }
}
