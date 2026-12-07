//! A patch's transpose, held within its range by type.
//!
//! The engine does not apply it: the player shifts the note before any operator reads it, which is
//! why a fixed-frequency operator ignores it. It is declared here, beside [`super::Key`], because
//! the patch format and the player both hold it and the engine is the crate both depend on, so
//! the range is written once.

#[cfg(test)]
mod tests;

crate::bounded! {
    /// A patch's transpose, in semitones, −24 to 24: 0 means a note sounds at the pitch of its key,
    /// and negative is lower.
    ///
    /// The range is the DX7's, whose 0 to 48 is −24 to 24 here: a structural constant, not a
    /// tolerance.
    pub struct Transpose(i8) in -24..=24;
}

impl Transpose {
    /// No transpose: every note sounds at the pitch of its key.
    pub const NONE: Self = Self(0);

    /// The furthest transpose either way, in semitones.
    pub const FURTHEST: i8 = 24;

    /// The transpose nearest to a number of semitones from an untrusted source: rounded to a whole
    /// semitone and held inside the range, with not-a-number taken as no transpose.
    ///
    /// For a value arriving from outside, such as a dial's position, where refusing it would be
    /// worse than playing the nearest transpose there is.
    #[must_use]
    pub fn nearest(semitones: f64) -> Self {
        if semitones.is_nan() {
            return Self::NONE;
        }
        let furthest = f64::from(Self::FURTHEST);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a whole number held within -24 to 24 is an `i8` exactly"
        )]
        let whole = semitones.round().clamp(-furthest, furthest) as i8;
        Self(whole)
    }
}
