//! Polyphony: how many notes sound at once.

/// Polyphony: the number of notes that sound at once.
///
/// An instrument setting chosen from a list, like the oversampling setting.
///
/// The two ends of the list serve different purposes. At the top it is capacity. At the bottom it
/// is character: one note at a time is what a monophonic instrument sounds like, not a limitation.
///
/// Whether the largest choices can be rendered in real time depends on the machine and is not
/// promised; `ST.PLAY.12`'s sixth criterion records what has not been established. Measured on
/// 2026-12-05 through the player's own render threads, eight as it builds them there, on a 16-core
/// machine with two hardware threads a core, at normal priority where the running instrument asks
/// for real-time priority: a chain of six operators with every envelope held, in blocks of 512
/// samples at 48 kHz, the fastest of 90 blocks. With the machine otherwise idle, in two runs, 128
/// notes took 26% of the time a block lasts at the default oversampling setting and 105% at the
/// highest, so at the highest they did not keep up. In nine runs with other work on the machine
/// they took 26 to 85% and 105 to 298%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Polyphony(usize);

impl Polyphony {
    /// The choices offered, in the order the control lists them.
    pub const CHOICES: [usize; 13] = [1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 32, 64, 128];

    /// The opening value, 16. Measured as above, with the machine otherwise idle, 16 notes took
    /// 3.3% of the time a block lasts at the default oversampling setting and 13% at the highest.
    pub const OPENS_AT: Self = Self(16);

    /// Monophonic: one note at a time.
    pub const ONE: Self = Self(1);

    /// Wraps a choice, or returns `None` for a count that is not one of them.
    ///
    /// Only the listed choices, because the control is a list and not a dial: a count between two
    /// of them would be a setting no control can reach and no test can name.
    #[must_use]
    pub fn new(count: usize) -> Option<Self> {
        Self::CHOICES.contains(&count).then_some(Self(count))
    }

    /// The polyphony, in notes.
    #[must_use]
    pub const fn get(self) -> usize {
        self.0
    }

    /// This choice's index in the list, for a control that shows the list.
    #[must_use]
    pub fn place(self) -> usize {
        Self::CHOICES
            .iter()
            .position(|choice| *choice == self.0)
            .unwrap_or(0)
    }
}

impl Default for Polyphony {
    fn default() -> Self {
        Self::OPENS_AT
    }
}
