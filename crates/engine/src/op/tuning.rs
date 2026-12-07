//! An operator's frequency: a ratio to the note's frequency or a fixed frequency, each with the
//! DX7's detune.

use super::Frequency;

crate::bounded! {
    /// A frequency ratio to the note: finite and greater than zero. 1 is the note itself, 2 an
    /// octave above.
    pub struct FrequencyRatio(f64) where |ratio| ratio > 0.0;
}

impl FrequencyRatio {
    /// The note's own frequency.
    pub const ONE: Self = Self(1.0);
}

/// How an operator's frequency is set: as a ratio to the note's frequency, or fixed.
///
/// Two variants rather than a ratio with a switch beside it, so that an operator cannot be in a
/// state that means nothing: its frequency is either a multiple of the note's or a fixed
/// frequency, never both.
///
/// Sixteen of the DX7's 256 factory patches cannot be read without fixed frequency, and across the
/// collection of 1,312 DX7 patches described in `docs/reference/dx7-parameter-coverage.md` a third
/// need it: `TUB BELLS`, `STEEL DRUM`, `TRAIN`, `COW BELL` and similar, where part of the spectrum
/// does not follow the key.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tuning {
    /// A ratio to the note's frequency, with a detune that depends on the key.
    ///
    /// A product of note, ratio and detune that is not a valid frequency, which needs a ratio
    /// near the ends of `f64`'s range, leaves the operator silent rather than stopping the audio.
    Ratio {
        /// The ratio.
        ratio: FrequencyRatio,
        /// The detune. At [`Detune::NONE`] the frequency is exactly the ratio times the note's,
        /// to the bit.
        detune: Detune,
    },
    /// A fixed frequency, whatever note is played.
    Fixed {
        /// The frequency, before detune.
        at: Frequency,
        /// The detune above the fixed frequency.
        ///
        /// Not the same rule as a key-tracking operator's detune, and that is the DX7's
        /// arrangement rather than a simplification here. That one depends on the key and shrinks
        /// as the note rises; this one is a plain ratio, the same at every frequency, and does
        /// nothing at or below the centre setting. See [`Detune::factor_when_fixed`].
        detune: Detune,
    },
}

impl Tuning {
    /// A ratio with no detune.
    ///
    /// The common case, so that callers with no use for detune need not pass [`Detune::NONE`].
    #[must_use]
    pub const fn from_ratio(ratio: FrequencyRatio) -> Self {
        Self::Ratio {
            ratio,
            detune: Detune::NONE,
        }
    }

    /// A fixed frequency with no detune, for the same reason as [`Tuning::from_ratio`].
    #[must_use]
    pub const fn fixed(at: Frequency) -> Self {
        Self::Fixed {
            at,
            detune: Detune::NONE,
        }
    }

    /// The frequency this operator sounds at, for a note at a given frequency.
    ///
    /// Returns `None` where the ratio times the note is not a valid frequency, which a caller
    /// treats as silence rather than as a failure.
    #[must_use]
    pub fn sounding_at(self, note: Frequency) -> Option<Frequency> {
        match self {
            Self::Ratio { ratio, detune } => {
                Frequency::new(note.get() * ratio.get() * detune.factor_at(note))
            }
            Self::Fixed { at, detune } => Frequency::new(at.get() * detune.factor_when_fixed()),
        }
    }

    /// The ratio, or `None` for a fixed-frequency operator.
    ///
    /// For what applies only to a key-tracking operator: the frequency control's three rings, and
    /// the patch file's single number. The detune is not in this figure: it is a separate setting
    /// that depends on the note, so no single number can carry it.
    #[must_use]
    pub const fn ratio(self) -> Option<FrequencyRatio> {
        match self {
            Self::Ratio { ratio, .. } => Some(ratio),
            Self::Fixed { .. } => None,
        }
    }

    /// The detune of a key-tracking operator, or `None` for a fixed-frequency operator.
    ///
    /// A fixed-frequency operator has a detune too, deliberately not returned here. This answers
    /// what the frequency control and the patch file's single number ask, how far either side of a
    /// ratio an operator sits, and a fixed-frequency operator has no ratio. Its detune follows a
    /// different rule with a different range; [`Tuning::fixed_detune`] returns it.
    #[must_use]
    pub const fn detune(self) -> Option<Detune> {
        match self {
            Self::Ratio { detune, .. } => Some(detune),
            Self::Fixed { .. } => None,
        }
    }

    /// The detune of a fixed-frequency operator, or `None` for a key-tracking operator.
    #[must_use]
    pub const fn fixed_detune(self) -> Option<Detune> {
        match self {
            Self::Fixed { detune, .. } => Some(detune),
            Self::Ratio { .. } => None,
        }
    }
}

crate::bounded! {
    /// Operator detune, −7 to 7: a few cents either side of the ratio.
    ///
    /// Two operators at the same ratio detuned opposite ways beat against each other. On a
    /// vibraphone or electric piano patch that beating is much of the character, and without it
    /// the two operators are one louder operator.
    ///
    /// The detune in cents depends on the key and shrinks as the note rises. That is the DX7's
    /// behaviour, read from `osc_freq` in msfa's `dx7note.cc` at the commit
    /// `docs/reference/dx7-reference-renderer.md` names:
    ///
    /// ```text
    /// detuneRatio = 0.0209 * exp(-0.396 * L) / 7
    /// logfreq    += detuneRatio * logfreq * (setting - 7)
    /// ```
    ///
    /// where `L` is log2 of the note's frequency, so the detune is a proportion of that logarithm,
    /// and the proportion shrinks. It is about 2.6 cents a step at the bottom of a piano keyboard
    /// and 0.37 at the top, a range of seven to one. A constant figure per step matches the DX7 at
    /// only one key, and four fifths of the collection of 1,312 DX7 patches described in
    /// `docs/reference/dx7-parameter-coverage.md` detune at least one operator: 1,053 of them.
    ///
    /// msfa is under the Apache License 2.0; its copyright notices are in `THIRD-PARTY-NOTICES`.
    pub struct Detune(i8) in -7..=7;
}

impl Detune {
    /// No detune: the operator sounds at exactly its ratio, to the bit.
    pub const NONE: Self = Self(0);

    /// The furthest setting either way, the DX7's range.
    pub const FURTHEST: i8 = 7;

    /// The fraction of log2 of the note's frequency that one step is worth, before the reduction
    /// below.
    ///
    /// The DX7's two figures, read from the line quoted above rather than fitted: `0.0209` divided
    /// by the seven steps to the end of the range.
    const PER_STEP: f64 = 0.0209 / 7.0;

    /// How fast the detune shrinks as the note rises, per octave.
    ///
    /// The DX7's `0.396`, from the same line.
    const SHRINKS_BY: f64 = 0.396;

    /// The DX7's step for a fixed-frequency operator, in its log-frequency units: see
    /// [`Self::factor_when_fixed`].
    const FIXED_PER_STEP: f64 = 13457.0;

    /// The number of the DX7's log-frequency units in one octave, 2^24.
    const UNITS_PER_OCTAVE: f64 = 16_777_216.0;

    /// Whether this is no detune.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    /// The factor a fixed-frequency operator's frequency is multiplied by.
    ///
    /// A plain ratio, the same at every frequency, and 1 at or below the centre setting. That is
    /// the fixed-frequency branch of `osc_freq` in msfa's `dx7note.cc`, which adds a constant to
    /// its log frequency only above centre:
    ///
    /// ```text
    /// logfreq += detune > 7 ? 13457 * (detune - 7) : 0;
    /// ```
    ///
    /// Its octave is 2^24 of those units, so one step is `13457 / 2^24` of an octave, 0.9625 cents,
    /// and the top setting is 6.738 cents above centre.
    ///
    /// Read from msfa's source and confirmed by measurement on 2026-08-20: a single carrier at a
    /// fixed frequency, rendered by the reference renderer at all fifteen settings at two
    /// frequencies a decade apart and measured to a hundredth of a cent, showed nothing at or
    /// below centre and 6.7365 cents at the top setting against the 6.7376 the arithmetic
    /// predicts. Measuring at two frequencies shows it is a ratio rather than a fixed offset in
    /// hertz, which the source alone does not establish: the detune was the same in cents at both
    /// and ten times larger in hertz at the higher.
    ///
    /// The steps accumulate: 6.7 cents is a clear beat against an undetuned operator. 126 of the
    /// collection of 1,312 DX7 patches described in `docs/reference/dx7-parameter-coverage.md`
    /// have a fixed-frequency operator detuned upward.
    #[must_use]
    pub fn factor_when_fixed(self) -> f64 {
        if self.0 <= 0 {
            return 1.0;
        }
        (Self::FIXED_PER_STEP * f64::from(self.0) / Self::UNITS_PER_OCTAVE).exp2()
    }

    /// The factor the operator's frequency is multiplied by, for a note at a given frequency.
    ///
    /// At [`Detune::NONE`] this is exactly 1, returned without arithmetic, so that a patch with no
    /// detune renders bit for bit as one without the setting;
    /// `an_operator_with_no_shift_sounds_at_exactly_its_multiple` asserts it.
    #[must_use]
    pub fn factor_at(self, note: Frequency) -> f64 {
        if self.is_none() {
            return 1.0;
        }
        let octaves_of_the_note = note.get().log2();
        let octaves = Self::PER_STEP
            * f64::from(self.0)
            * octaves_of_the_note
            * (-Self::SHRINKS_BY * octaves_of_the_note).exp();
        octaves.exp2()
    }

    /// The detune in cents, at a given note.
    ///
    /// For display and for tests. Derived from [`Self::factor_at`] rather than computed
    /// separately, so the two cannot diverge.
    #[must_use]
    pub fn cents_at(self, note: Frequency) -> f64 {
        1200.0 * self.factor_at(note).log2()
    }

    /// The detune of a fixed-frequency operator, in cents, which is the same at every frequency.
    ///
    /// A single figure, where [`Self::cents_at`] needs a note. Derived from
    /// [`Self::factor_when_fixed`] rather than computed separately, for the same reason. It is
    /// zero at or below the centre setting.
    #[must_use]
    pub fn cents_when_fixed(self) -> f64 {
        1200.0 * self.factor_when_fixed().log2()
    }
}

// `FURTHEST` and the range `Detune` is declared with are one figure, checked when the crate is
// compiled.
const _: () = assert!(
    Detune::new(Detune::FURTHEST).is_some()
        && Detune::new(Detune::FURTHEST + 1).is_none()
        && Detune::new(-Detune::FURTHEST).is_some()
        && Detune::new(-Detune::FURTHEST - 1).is_none()
);
