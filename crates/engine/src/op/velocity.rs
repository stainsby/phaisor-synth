//! Velocity and velocity sensitivity: how hard a key was struck, and how far an operator's output
//! follows it.

use super::STEPS_PER_DOUBLING;

crate::bounded! {
    /// Note-on velocity, 1 to 127, as MIDI counts it.
    ///
    /// Zero is not a velocity: MIDI uses a note-on with velocity zero as a note-off, which
    /// `CMP.IO` converts before anything here sees it.
    pub struct Velocity(u8) in 1..=127;
}

impl Velocity {
    /// The highest velocity, at which an operator plays at exactly its written Level, Modulation
    /// and Feedback.
    ///
    /// A patch is voiced at the highest velocity, deliberately: Vel sens only reduces level. The
    /// DX7 voices a patch at about four fifths of the way up, where its velocity table passes
    /// through zero, and adds level above that; [`VelocitySensitivity::dx7_gain_at`] keeps that
    /// rule so that an imported patch can be raised by what the DX7 added.
    pub const MAX: Self = Self(127);
}

crate::bounded! {
    /// An operator's velocity sensitivity, 0 to 7: Vel sens.
    ///
    /// At 0 the operator's level is the same at every velocity. Just over half the operators in
    /// the DX7's factory patches use a non-zero setting.
    ///
    /// It only reduces level: at the highest velocity the operator plays at its written level
    /// whatever the setting, and lower velocities make it quieter, the more so the higher the
    /// setting.
    #[derive(Default)]
    pub struct VelocitySensitivity(u8) in 0..=7;
}

impl VelocitySensitivity {
    /// Velocity has no effect.
    pub const NONE: Self = Self(0);

    /// The highest sensitivity.
    pub const STRONGEST: Self = Self(7);

    /// The factor this setting applies to an operator's whole output at a velocity: never above
    /// 1.0, and exactly 1.0 at [`Velocity::MAX`].
    ///
    /// The whole output, not only its level as a carrier. On the DX7 velocity enters the envelope
    /// level, and everything downstream of the envelope is scaled by it, so a modulator modulates
    /// harder and the timbre brightens rather than the level only rising. A modulator that only
    /// got louder would be inaudible.
    ///
    /// The DX7's gain at this velocity divided by its gain at the highest: the DX7's table, shifted
    /// so that it only reduces level. Computed as one exponential of the difference in the DX7's
    /// level steps, so at the highest velocity it is exactly 1.0. At [`VelocitySensitivity::NONE`]
    /// it is exactly 1.0 at every velocity, so a patch without velocity sensitivity is unchanged by
    /// a bit. `velocity_only_takes_level_away` asserts it.
    #[must_use]
    pub fn gain_at(self, velocity: Velocity) -> f64 {
        if self.0 == 0 || velocity == Velocity::MAX {
            return 1.0;
        }
        let below_max = velocity_steps(velocity, self) - velocity_steps(Velocity::MAX, self);
        (f64::from(below_max) / STEPS_PER_DOUBLING).exp2()
    }

    /// The DX7's gain at a velocity: 1.0 at about four fifths of the way up, and above 1.0 above
    /// that, up to 224 of its level steps, about 5.3 dB, at setting 7.
    ///
    /// Not how this instrument plays; [`Self::gain_at`] is. It is what a DX7 patch was voiced
    /// against; a reader of such a patch raises its Level, Modulation and Feedback by its value at
    /// [`Velocity::MAX`], so that it plays as it did at every velocity (`CAP.PATCH.IMPORT`).
    #[must_use]
    pub fn dx7_gain_at(self, velocity: Velocity) -> f64 {
        if self.0 == 0 {
            return 1.0;
        }
        (f64::from(velocity_steps(velocity, self)) / STEPS_PER_DOUBLING).exp2()
    }
}

/// The DX7 level steps a velocity adds at a given sensitivity.
///
/// The DX7's rule, read from `ScaleVelocity` in msfa's `dx7note.cc`, including its table, which is
/// not linear: most of the change is in the lower half of the range. The DX7 reads one table entry
/// per two velocity values, and that is reproduced rather than smoothed, because smoothing would be
/// invention. msfa is under the Apache License 2.0; its copyright notices are in
/// `THIRD-PARTY-NOTICES`.
fn velocity_steps(velocity: Velocity, sensitivity: VelocitySensitivity) -> i32 {
    /// The DX7's velocity table, one entry per two velocity values.
    const VELOCITY: [u8; 64] = [
        0, 70, 86, 97, 106, 114, 121, 126, 132, 138, 142, 148, 152, 156, 160, 163, //
        166, 170, 173, 174, 178, 181, 184, 186, 189, 190, 194, 196, 198, 200, 202, //
        205, 206, 209, 211, 214, 216, 218, 220, 222, 224, 225, 227, 229, 230, 232, //
        233, 235, 237, 238, 240, 241, 242, 243, 244, 246, 246, 248, 249, 250, 251, //
        252, 253, 254,
    ];
    // A table value of 239 is the zero point: a velocity there neither adds nor removes level.
    let value = i32::from(VELOCITY[usize::from(velocity.0 >> 1)]) - 239;
    ((i32::from(sensitivity.0) * value + 7) >> 3) << 4
}
