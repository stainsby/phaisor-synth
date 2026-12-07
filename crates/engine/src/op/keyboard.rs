//! Keyboard level scaling: how an operator's level depends on the key played.
//!
//! Each operator carries five settings, as on the DX7: the break point, the depth on each side of
//! it, and the curve on each side (linear or exponential, falling or rising).
//!
//! It matters more than its size suggests. It is used by 27.9% of the operators in the DX7's 256
//! factory patches, and by 932 of the collection of 1,312 DX7 patches described in
//! `docs/reference/dx7-parameter-coverage.md`. Rendered without it, those 932 patches' distance
//! from the reference renderer differed between their best and worst of three notes by a median of
//! 1.60 dB, against 0.70 dB for the 380 that do not use it. It is the first place to look when a
//! piano or electric piano patch does not match the DX7.
//!
//! This is the DX7's rule, read from its source and then measured, as [`super::RateScaling`] and
//! [`super::VelocitySensitivity`] are; not an approximation of it chosen here.
//!
//! implements: CAP.ENGINE.OP.KEYBOARD

use super::{Key, STEPS_PER_DOUBLING};
use crate::OutOfRange;

/// The DX7 level steps one unit of this setting is worth.
///
/// The DX7's arithmetic: it adds this setting to an operator's output level and shifts the sum
/// left by five, so one unit is 32 of its envelope steps. At 256 steps to a doubling of amplitude,
/// one unit is an eighth of a doubling, about 0.75 dB, the familiar figure for one step of DX7
/// output level, here derived from the arithmetic rather than assumed.
const STEPS_PER_UNIT: f64 = 32.0;

/// The curve on one side of the break point, and whether it lowers or raises the level.
///
/// Four settings, and the pairing is not obvious, so they are named rather than left as numbers:
/// two lower the level moving away from the break point and two raise it, and each pair offers a
/// linear or an exponential curve. The exponential curve makes most of its change far from the
/// break point; the linear one spreads it evenly.
///
/// Each curve's number, its discriminant and its place in [`Curve::ALL`], is the DX7's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Curve {
    /// Lower moving away from the break point, linearly. The DX7's `-LIN`.
    #[default]
    NegativeLinear = 0,
    /// Lower moving away, slowly at first and then steeply. The DX7's `-EXP`.
    NegativeExponential = 1,
    /// Higher moving away, slowly at first and then steeply. The DX7's `+EXP`.
    PositiveExponential = 2,
    /// Higher moving away, linearly. The DX7's `+LIN`.
    PositiveLinear = 3,
}

impl Curve {
    /// The four, in the DX7's order.
    pub const ALL: [Self; 4] = [
        Self::NegativeLinear,
        Self::NegativeExponential,
        Self::PositiveExponential,
        Self::PositiveLinear,
    ];

    /// Whether this side lowers the level rather than raising it.
    const fn takes_away(self) -> bool {
        matches!(self, Self::NegativeLinear | Self::NegativeExponential)
    }

    /// Whether the change is linear rather than concentrated far from the break point.
    const fn is_even(self) -> bool {
        matches!(self, Self::NegativeLinear | Self::PositiveLinear)
    }
}

impl TryFrom<u8> for Curve {
    type Error = OutOfRange;

    /// The curve with this number, in the DX7's order: 0 to 3.
    fn try_from(number: u8) -> Result<Self, OutOfRange> {
        Self::ALL
            .get(usize::from(number))
            .copied()
            .ok_or(OutOfRange { value: number })
    }
}

impl From<Curve> for u8 {
    /// The curve's number, in the DX7's order: its discriminant.
    fn from(curve: Curve) -> Self {
        curve as Self
    }
}

crate::bounded! {
    /// The keyboard level scaling depth on one side of the break point, 0 to 99, as the DX7
    /// numbers it.
    #[derive(Default)]
    pub struct ScalingDepth(u8) in 0..=99;
}

impl ScalingDepth {
    /// No change on this side.
    pub const NONE: Self = Self(0);

    /// The greatest depth.
    pub const STEEPEST: Self = Self(99);
}

/// An operator's keyboard level scaling.
///
/// The break point is a key, not a number, which makes it readable: the key either side of which
/// the operator's level starts changing. Below it the left settings apply, above it the right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelScaling {
    /// The key either side of which the operator's level starts changing.
    pub break_point: Key,
    /// The depth below the break point.
    pub left: ScalingDepth,
    /// The depth above it.
    pub right: ScalingDepth,
    /// The curve below the break point.
    pub left_curve: Curve,
    /// The curve above it.
    pub right_curve: Curve,
    /// How far this operator's level can be raised before it reaches full, in the DX7's level
    /// units.
    ///
    /// It exists because the DX7 clips rather than wrapping, and the clipping is audible: an
    /// operator already at full output level gets nothing from a setting that would raise it,
    /// while the same setting on a quiet operator has its full effect. Without it, a patch whose
    /// operators are near full would be reproduced louder than it is.
    ///
    /// It is computed when the patch is read, because it depends on the operator's output level,
    /// which this engine does not otherwise keep.
    pub headroom: u8,
}

impl LevelScaling {
    /// No keyboard level scaling: the operator's level is the same at every key.
    ///
    /// Every operator has this unless the patch sets otherwise.
    pub const NONE: Self = Self {
        break_point: Key::MIDDLE_C,
        left: ScalingDepth::NONE,
        right: ScalingDepth::NONE,
        left_curve: Curve::NegativeLinear,
        right_curve: Curve::NegativeLinear,
        headroom: 0,
    };

    /// Whether this has no effect: both depths at zero, whatever else is set.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.left.0 == 0 && self.right.0 == 0
    }

    /// The factor this operator's level is multiplied by for a note at the given key.
    ///
    /// 1 is no change. Below 1 is quieter and above 1 louder, and above 1 is bounded by
    /// [`LevelScaling::headroom`], because the DX7 cannot take an operator past full.
    #[must_use]
    pub fn gain_at(self, key: Key) -> f64 {
        if self.is_none() {
            return 1.0;
        }
        let steps = self.units_at(key).min(i32::from(self.headroom));
        (f64::from(steps) * STEPS_PER_UNIT / STEPS_PER_DOUBLING).exp2()
    }

    /// The DX7 level units this adds at a key, before the headroom ceiling.
    ///
    /// The DX7's arithmetic, read from `ScaleLevel` and `ScaleCurve` in msfa's `dx7note.cc`. Kept
    /// in integers throughout, including the shifts, because the DX7 works in integers, and
    /// fractional arithmetic here would put this engine somewhere between the two.
    fn units_at(self, key: Key) -> i32 {
        // The break point is already a key, so this is a plain distance from it. The DX7 holds it
        // as 0 to 99 and computes `midinote - break_pt - 17`; whatever reads a patch does that
        // conversion once, so it is not repeated here. Subtracting the further 17 here would put
        // every break point seventeen keys out, a fourth over an octave from where the patch sets
        // it, and only a comparison against the reference renderer's output catches that.
        let offset = i32::from(key.get()) - i32::from(self.break_point.get());
        let (group, depth, curve) = if offset >= 0 {
            ((offset + 1) / 3, self.right, self.right_curve)
        } else {
            (-(offset - 1) / 3, self.left, self.left_curve)
        };
        let size = curve_units(group, depth.0, curve);
        if curve.takes_away() { -size } else { size }
    }
}

/// The DX7's table for an exponential curve, one entry per group of three keys.
///
/// Reproduced rather than fitted, from the exponential scaling table in msfa's `dx7note.cc`. It is
/// close to an exponential and is not one; a fitted curve would be a rule the DX7 does not have.
/// msfa is under the Apache License 2.0; its copyright notices are in `THIRD-PARTY-NOTICES`.
const CURVED: [u8; 33] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 14, 16, 19, 23, 27, 33, 39, 47, 56, 66, 80, 94, 110, 126,
    142, 158, 174, 190, 206, 222, 238, 250,
];

/// The level units one side contributes, given its distance from the break point and its depth.
///
/// The distance is counted in groups of three keys, the DX7's resolution: three adjacent keys get
/// the same amount.
fn curve_units(group: i32, depth: u8, curve: Curve) -> i32 {
    let group = group.max(0);
    if curve.is_even() {
        (group * i32::from(depth) * 329) >> 12
    } else {
        let at = usize::try_from(group).unwrap_or(0).min(CURVED.len() - 1);
        (i32::from(CURVED[at]) * i32::from(depth) * 329) >> 15
    }
}

#[cfg(test)]
mod tests {
    use super::{Curve, LevelScaling, ScalingDepth};
    use crate::OutOfRange;
    use crate::op::Key;

    /// A setting, built from the DX7's numbering as a patch reader builds one.
    fn scaling(
        raw_break: u8,
        left: u8,
        right: u8,
        left_curve: u8,
        right_curve: u8,
        headroom: u8,
    ) -> LevelScaling {
        LevelScaling {
            break_point: Key::new(raw_break + 17).expect("within the keys there are"),
            left: ScalingDepth::new(left).expect("at or below 99"),
            right: ScalingDepth::new(right).expect("at or below 99"),
            left_curve: Curve::try_from(left_curve).expect("one of four"),
            right_curve: Curve::try_from(right_curve).expect("one of four"),
            headroom,
        }
    }

    /// The gain this instrument applies matches what the reference renderer produces.
    ///
    /// Every figure below was measured from the reference renderer's output on 2026-08-15, not
    /// derived from its source: banks were built with one carrier differing only in these five
    /// settings, rendered at each note, and the level compared against the same patch with the
    /// settings at zero.
    ///
    /// Only a test against the reference's output catches an error in the break point's offset:
    /// the rule can be transcribed correctly and still be four keys out if the offset is taken
    /// from the setting's documented range, which starts at key 21, rather than from the
    /// reference's arithmetic, which adds 17.
    #[test]
    fn the_gain_matches_the_reference_instruments_own_output() {
        // Each row: the settings, then the note and the units the reference moved by. Units are
        // eighths of a doubling of amplitude, one step of DX7 output level.
        let cases: [(LevelScaling, &[(u8, i32)]); 5] = [
            // The right side, falling linearly, at its deepest.
            (
                scaling(39, 0, 99, 0, 0, 127),
                &[
                    (36, 0),
                    (48, 0),
                    (55, 0),
                    (60, -7),
                    (63, -15),
                    (72, -39),
                    (84, -71),
                ],
            ),
            // The right side, falling exponentially, at its deepest: far gentler near the break
            // point and far steeper away from it than the linear curve.
            (
                scaling(39, 0, 99, 0, 1, 127),
                &[(55, 0), (60, 0), (63, -1), (72, -4), (84, -8), (96, -18)],
            ),
            // The right side, falling linearly, at half depth.
            (
                scaling(39, 0, 50, 0, 0, 127),
                &[(55, 0), (60, -4), (63, -8), (72, -20), (84, -36), (96, -52)],
            ),
            // The left side, which acts below the break point and leaves everything above it.
            (
                scaling(39, 99, 0, 0, 0, 127),
                &[(36, -55), (48, -23), (55, 0), (60, 0), (72, 0), (96, 0)],
            ),
            // Both sides rising, with the ceiling reached. At an output level of 40 the DX7 has 59
            // units of headroom and stops there; without that bound this row would read +71 at
            // note 84 and the patch would be far louder than it is.
            (
                scaling(39, 99, 99, 3, 3, 59),
                &[
                    (36, 55),
                    (48, 23),
                    (55, 0),
                    (60, 7),
                    (63, 15),
                    (72, 39),
                    (84, 59),
                    (96, 59),
                ],
            ),
        ];

        for (setting, readings) in cases {
            for (note, expected) in readings {
                let key = Key::new(*note).expect("a real key");
                let wanted = (f64::from(*expected) * 32.0 / 256.0).exp2();
                let got = setting.gain_at(key);
                assert!(
                    (got - wanted).abs() < 1e-12,
                    "at key {note} the reference moved by {expected} units, which is a gain of \
                     {wanted}, and this gave {got}"
                );
            }
        }
    }

    /// An operator with both depths at zero has the same level at every key.
    #[test]
    #[expect(clippy::float_cmp, reason = "no change is a gain of exactly 1")]
    fn no_depth_is_no_change_at_any_key() {
        for note in 0..=127u8 {
            let key = Key::new(note).expect("a real key");
            assert_eq!(
                LevelScaling::NONE.gain_at(key),
                1.0,
                "key {note} should be untouched when nothing is set"
            );
        }
    }

    /// The ceiling limits a rising setting and never touches a falling one.
    ///
    /// The two directions are not symmetrical, and that is the DX7's behaviour, not a
    /// simplification: it holds the sum at full and has no floor at this point in its arithmetic.
    #[test]
    fn the_ceiling_holds_a_rising_setting_and_leaves_a_falling_one_alone() {
        let rising = scaling(39, 0, 99, 3, 3, 4);
        let falling = scaling(39, 0, 99, 0, 0, 4);
        let far = Key::new(96).expect("a real key");
        let capped = (4.0_f64 * 32.0 / 256.0).exp2();
        assert!(
            (rising.gain_at(far) - capped).abs() < 1e-12,
            "a rising setting must stop at the headroom it was given"
        );
        assert!(
            falling.gain_at(far) < 0.01,
            "a falling setting must not be held by the ceiling at all, and gave {}",
            falling.gain_at(far)
        );
    }

    /// A setting reads back as the number it was made from, so a patch survives being saved.
    #[test]
    fn every_setting_reads_back_as_itself() {
        for raw in 0..=3u8 {
            assert_eq!(Curve::try_from(raw).map(u8::from), Ok(raw));
        }
        assert_eq!(Curve::try_from(4), Err(OutOfRange { value: 4 }));
        for raw in 0..=99u8 {
            assert_eq!(ScalingDepth::new(raw).expect("at or below 99").get(), raw);
        }
        assert!(ScalingDepth::new(100).is_none());
    }
}
