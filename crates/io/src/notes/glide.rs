//! Glide: portamento and glissando, and when a note glides.

/// Whether a note glides from the previous one, and when.
///
/// Whether a glide happens depends on how the player plays, which `ST.PLAY.13` calls the one thing
/// about glide a player notices at once if it is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GlideMode {
    /// Never: every note begins at its own pitch. The opening value; the screen labels it Off.
    #[default]
    Never,
    /// On every note, from the last note played whether or not its key is still down, as a lead
    /// patch wants. The screen labels it Portamento, or Glissando when stepped.
    Always,
    /// Legato only: where the next key goes down before the last one comes up. This lets a player
    /// glide some notes and not others without touching a control. The screen labels it Legato
    /// portamento, or Legato glissando when stepped.
    WhenOverlapping,
}

impl GlideMode {
    /// Every mode, in the order they are declared.
    pub const ALL: [Self; 3] = [Self::Never, Self::Always, Self::WhenOverlapping];
}

/// The glide time: how long a glide takes to cover one octave.
///
/// A list of times, not a continuous range, as polyphony is: a control that offers a list cannot be
/// set to a value no control can show. The DX7 numbers its own portamento time 0 to 99, but that
/// parameter is not part of any voice, so no patch depends on the numbering.
///
/// A rate, as on the DX7 (`msfa/porta.cpp` in the reference renderer). A glide moves at a fixed
/// rate, so a fifth takes seven twelfths of the time an octave does. The DX7's range runs from
/// 6 ms per octave to 0.4 s; this list covers that and extends slower.
///
/// Instant is the first choice, so the shortest setting is identical to glide off:
/// `ST.PLAY.13`'s eighth criterion.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct GlideTime(f64);

impl GlideTime {
    /// The glide times offered, in seconds per octave, from instant to 3 s.
    ///
    /// Spaced logarithmically rather than linearly, so that the short end, where a player is
    /// choosing between 0.1 s and 0.25 s, has as many choices as the long end. The spacing is
    /// reasoned, not measured: spaced linearly, half the list would be inaudibly different from
    /// its neighbour. Thirty choices, so that the span from 0.1 s to 0.2 s, the one a player uses
    /// most, has more than one setting between its ends.
    ///
    /// Every step is a round number, on the 1, 1.2, 1.5, 2, 2.5, 3, 4, 5, 6, 7.5 series repeated
    /// each decade (7.5 rather than 8 so that 0.75 s stays a choice), so the readout beside the
    /// dial always shows a figure a player would say, rather than the 0.00571 a plain ratio would
    /// give. The ratio between neighbours is between 1.2 and 4/3, about the smallest difference in
    /// glide time that can be heard.
    ///
    /// It runs from 5 ms to 3 s. Below 5 ms a glide is not heard as a glide, and instant is
    /// already the first choice.
    pub const CHOICES: [f64; 30] = [
        0.0, 0.005, 0.006, 0.0075, 0.01, 0.012, 0.015, 0.02, 0.025, 0.03, 0.04, 0.05, 0.06, 0.075,
        0.1, 0.12, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.75, 1.0, 1.2, 1.5, 2.0, 2.5, 3.0,
    ];

    /// Instant: the note starts at its own pitch with no glide.
    pub const INSTANT: Self = Self(0.0);

    /// Wraps a choice, or returns `None` for a time that is not one of them.
    #[must_use]
    pub fn new(seconds: f64) -> Option<Self> {
        Self::CHOICES.contains(&seconds).then_some(Self(seconds))
    }

    /// The choice at an index in the list, or instant for an index outside it.
    #[must_use]
    pub fn at(place: usize) -> Self {
        Self(Self::CHOICES.get(place).copied().unwrap_or(0.0))
    }

    /// The nearest choice at or below the value given, never less than instant.
    ///
    /// For a value from a source that cannot be trusted to hold one of the choices, such as a
    /// settings file edited by hand. A value that is not finite is instant.
    #[must_use]
    pub fn nearest_below(seconds: f64) -> Self {
        if !seconds.is_finite() {
            return Self::INSTANT;
        }
        Self(
            Self::CHOICES
                .into_iter()
                .take_while(|choice| *choice <= seconds)
                .last()
                .unwrap_or(0.0),
        )
    }

    /// The glide time per octave, in seconds.
    #[must_use]
    pub const fn seconds(self) -> f64 {
        self.0
    }

    /// This choice's index in the list, for a control that shows the list.
    #[must_use]
    pub fn place(self) -> usize {
        Self::CHOICES
            .iter()
            .position(|choice| choice.to_bits() == self.0.to_bits())
            .unwrap_or(0)
    }
}

/// The glide settings: portamento or glissando, and when.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Glide {
    /// Whether a glide happens, and when.
    pub mode: GlideMode,
    /// The glide time per octave.
    pub time: GlideTime,
    /// Whether the glide steps through the semitones between (glissando) rather than gliding
    /// continuously (portamento).
    ///
    /// The same mechanism with the pitch rounded to a semitone along the way, as on the DX7:
    /// `logfreq_round2semi` in the reference renderer's `msfa/dx7note.cc`. A player hears the two
    /// as different effects and asks for them by different names, `ST.PLAY.13` and `ST.PLAY.14`,
    /// which is why they are two stories and one setting.
    pub glissando: bool,
}

impl Glide {
    /// Glide off: the opening value.
    pub const OFF: Self = Self {
        mode: GlideMode::Never,
        time: GlideTime::INSTANT,
        glissando: false,
    };

    /// Whether these settings change nothing.
    ///
    /// A glide time of 0 is the same as glide off, which `ST.PLAY.13`'s eighth criterion requires:
    /// at the shortest setting the second note sounds at its own pitch immediately.
    #[must_use]
    pub fn changes_nothing(self) -> bool {
        self.mode == GlideMode::Never || self.time == GlideTime::INSTANT
    }
}
