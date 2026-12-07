//! The performance controls other than the keys. `CMP.IO`'s `CAP.IO.PERFORM`.
//!
//! This module knows nothing about audio devices, keyboards or threads. It holds the instrument's
//! settings for what each control reaches and how far, the current control positions, and the
//! arithmetic that turns the two into values the audio thread applies, so every rule here can be
//! tested without hardware.
//!
//! The governing guarantee: with every control at rest, every value this module hands the audio
//! thread is the identity, a multiplier of exactly 1, the patch's own LFO unchanged bit for bit,
//! and a phase correction of exactly 0. Multiplying by 1 changes no bit of a float, so "nothing
//! changes while every control is at rest" is a property of the arithmetic.
//!
//! Sources: `docs/reference/dx7-performance-controls.md` names the DX7's own parameters; the
//! arithmetic below was read from the reference renderer's source, `msfa/controllers.h` and
//! `msfa/dx7note.cc` in Dexed at the commit `docs/reference/dx7-reference-renderer.md` names, not
//! from any description of it. Each place that matters says which. msfa is under the Apache License
//! 2.0; its copyright notices are in `THIRD-PARTY-NOTICES`.
//!
//! implements: CAP.IO.PERFORM

use phaisor_engine::lfo::{ControlDepth, LfoDepth};

/// The pitch bend value at rest.
///
/// A pitch bend message carries 14 bits, so the centre is halfway up that range. A pitch bend
/// wheel that has never been moved sends nothing, and this component's resting value is this one,
/// so an untouched wheel and a released wheel are the same state.
pub const BEND_CENTRE: u16 = 8192;

/// The largest pitch bend value.
pub const BEND_LARGEST: u16 = 16383;

/// The largest value of the mod wheel or any other continuous controller.
pub const CONTROL_LARGEST: u8 = 127;

phaisor_engine::bounded! {
    /// The pitch bend range, in semitones each way.
    ///
    /// 0 to 12, the DX7's own range (its parameter 65, read from `Documentation/sysex-format.txt`
    /// in Dexed). Twelve each way is a two-octave span, the least `ST.PLAY.08` asks
    /// this instrument to offer.
    pub struct BendRange(u8) in 0..=12;
}

impl BendRange {
    /// No pitch bend.
    pub const NONE: Self = Self(0);

    /// The widest range: an octave each way.
    pub const WIDEST: Self = Self(12);

    /// The opening value.
    ///
    /// Two semitones is this project's choice, not the DX7's, whose power-on value is not recorded
    /// in any source this project has read and is therefore not claimed. Two each way is the
    /// default on nearly every keyboard instrument, and what a player expects before setting
    /// anything.
    pub const OPENS_AT: Self = Self(2);
}

impl Default for BendRange {
    fn default() -> Self {
        Self::OPENS_AT
    }
}

phaisor_engine::bounded! {
    /// Whether pitch bend is continuous or stepped, and the step size.
    ///
    /// 0 is continuous, the DX7's parameter 66 at 0, and the opening value.
    #[derive(Default)]
    pub struct BendStep(u8) in 0..=12;
}

impl BendStep {
    /// Continuous pitch bend.
    pub const SMOOTH: Self = Self(0);

    /// The largest step: the bend jumps straight to an octave and back.
    pub const LARGEST: Self = Self(12);
}

phaisor_engine::bounded! {
    /// The mod wheel range: how much of the wheel's travel reaches its destinations.
    ///
    /// 0 to 99, the DX7's parameter 70. At 0 the wheel reaches nothing however far it is pushed;
    /// at 99 its whole travel is used.
    pub struct ModRange(u8) in 0..=99;
}

impl ModRange {
    /// The wheel reaches nothing.
    pub const NONE: Self = Self(0);

    /// The whole travel is used. The opening value, so that the wheel does something on an
    /// instrument nobody has set up.
    pub const WHOLE: Self = Self(99);
}

impl Default for ModRange {
    fn default() -> Self {
        Self::WHOLE
    }
}

/// The mod wheel's destinations.
///
/// The DX7's three assign bits of its parameter 71, read from `msfa/controllers.h`: LFO pitch
/// modulation depth, LFO amplitude modulation depth, and overall level. The screen labels them
/// LFO Pitch, LFO Level and Volume. Any, all or none may be assigned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModAssign {
    /// LFO Pitch: the wheel controls the patch's LFO pitch modulation depth. It opens the patch's
    /// LFO rather than adding modulation of its own, so a patch with pitch modulation sensitivity
    /// 0 gets no vibrato from the wheel.
    pub pitch: bool,
    /// LFO Level: the wheel controls the patch's LFO amplitude modulation depth, on the same terms
    /// as above.
    pub amp: bool,
    /// Volume: the wheel sets the overall level directly, not through the LFO.
    pub volume: bool,
}

impl ModAssign {
    /// No destination assigned.
    pub const NOTHING: Self = Self {
        pitch: false,
        amp: false,
        volume: false,
    };

    /// The opening value: LFO Pitch only.
    ///
    /// This project's choice, and it differs from the reference renderer, whose default assigns
    /// nothing (`FmMod()` in `msfa/controllers.h` sets all three to false). A wheel that does
    /// nothing until the player finds a setting is a feature nobody reaches, and vibrato on the
    /// wheel is what `ST.PLAY.09` says most players expect first.
    ///
    /// Volume is deliberately not assigned, because with it assigned the instrument is silent
    /// while the wheel is at the bottom of its travel. That is the DX7's behaviour, and not a
    /// state to open an instrument in.
    pub const OPENS_AT: Self = Self {
        pitch: true,
        amp: false,
        volume: false,
    };

    /// Whether no destination is assigned.
    #[must_use]
    pub const fn points_at_nothing(self) -> bool {
        !self.pitch && !self.amp && !self.volume
    }
}

impl Default for ModAssign {
    fn default() -> Self {
        Self::OPENS_AT
    }
}

phaisor_engine::bounded! {
    /// Master tuning: the instrument's offset from concert pitch, in cents.
    ///
    /// The DX7's range is 150 cents in total, three quarters of a semitone either way, as its
    /// specifications state and `docs/reference/dx7-performance-controls.md` records, and this
    /// range matches it (`ST.PLAY.11`'s seventh criterion).
    #[derive(Default)]
    pub struct Tune(i16) in -75..=75;
}

impl Tune {
    /// Concert pitch: the centre of the range, where no bit is changed.
    pub const CONCERT: Self = Self(0);

    /// The largest offset either way, in cents.
    pub const FURTHEST: i16 = 75;

    /// The nearest setting to the value given, so that a control at the end of its travel stops
    /// there rather than wrapping. `ST.PLAY.11`'s sixth criterion.
    #[must_use]
    pub const fn nearest(cents: i16) -> Self {
        if cents < -Self::FURTHEST {
            Self(-Self::FURTHEST)
        } else if cents > Self::FURTHEST {
            Self(Self::FURTHEST)
        } else {
            Self(cents)
        }
    }
}

// The range written into `Tune` and the constant beside it are one figure.
const _: () = assert!(
    Tune::new(Tune::FURTHEST).is_some()
        && Tune::new(-Tune::FURTHEST).is_some()
        && Tune::new(Tune::FURTHEST + 1).is_none()
        && Tune::new(-Tune::FURTHEST - 1).is_none()
);

/// The instrument's settings for the performance controls.
///
/// Settings of the instrument, not of a patch. They sit beside the master volume and the reverb,
/// for the reason `ST.PLAY.11` gives: loading another player's patch must not retune the player's
/// instrument, any more than it should change its volume. The DX7 numbers them alongside its voice
/// parameters and loses them at power-off; this instrument keeps them, a departure `CMP.IO`
/// states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Performance {
    /// Whether pitch bend is enabled.
    ///
    /// A switch of this instrument's own, not the DX7's; the screen labels it Pitch bend.
    ///
    /// It is not the same as a bend range of 0, which is why it is a separate setting. Disabling
    /// pitch bend leaves the range and step as the player set them, so enabling it again restores
    /// the same bend; setting the range to 0 loses it. It also disables a stepped bend, which a
    /// range of 0 does not, because a stepped bend ignores the range.
    pub bend_on: bool,
    /// The pitch bend range, each way.
    pub bend_range: BendRange,
    /// Whether pitch bend is continuous or stepped.
    pub bend_step: BendStep,
    /// The mod wheel range: how much of its travel reaches its destinations.
    pub mod_range: ModRange,
    /// The mod wheel's destinations.
    pub mod_assign: ModAssign,
    /// Master tuning.
    pub tune: Tune,
}

impl Performance {
    /// Every setting at its opening value, which is also every control at rest.
    pub const OPENS_AT: Self = Self {
        bend_on: true,
        bend_range: BendRange::OPENS_AT,
        bend_step: BendStep::SMOOTH,
        mod_range: ModRange::WHOLE,
        mod_assign: ModAssign::OPENS_AT,
        tune: Tune::CONCERT,
    };
}

/// The default is [`Performance::OPENS_AT`], not each field's own default.
///
/// Written out rather than derived: a derived default for a `bool` is `false`, which would open the
/// instrument with pitch bend disabled. Written out, the default and the opening value cannot
/// drift apart.
impl Default for Performance {
    fn default() -> Self {
        Self::OPENS_AT
    }
}

/// The current positions of pitch bend and the mod wheel.
///
/// The sustain pedal is deliberately not here. The pedal changes when a note ends, which belongs to
/// the note keeper and must be acted on when the message arrives rather than read once a block;
/// pitch bend and the mod wheel change nothing about which notes exist and are read once a block by
/// the block filler. Holding the pedal in both places would duplicate one fact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Wheels {
    /// The pitch bend position, as the 14-bit value of a pitch bend message.
    bend: u16,
    /// The mod wheel position, from 0 to 127.
    modulation: u8,
}

impl Wheels {
    /// Every control at rest: pitch bend centred and the mod wheel at 0.
    pub const AT_REST: Self = Self {
        bend: BEND_CENTRE,
        modulation: 0,
    };

    /// Sets the pitch bend position. A value above [`BEND_LARGEST`] is clamped to it rather than
    /// dropped.
    pub const fn bend_to(&mut self, position: u16) {
        self.bend = if position > BEND_LARGEST {
            BEND_LARGEST
        } else {
            position
        };
    }

    /// Sets the mod wheel position, clamped to [`CONTROL_LARGEST`].
    pub const fn modulate_to(&mut self, position: u8) {
        self.modulation = if position > CONTROL_LARGEST {
            CONTROL_LARGEST
        } else {
            position
        };
    }

    /// The pitch bend position.
    #[must_use]
    pub const fn bend(self) -> u16 {
        self.bend
    }

    /// The mod wheel position.
    #[must_use]
    pub const fn modulation(self) -> u8 {
        self.modulation
    }

    /// Whether both controls are at rest.
    #[must_use]
    pub const fn at_rest(self) -> bool {
        self.bend == BEND_CENTRE && self.modulation == 0
    }
}

impl Default for Wheels {
    fn default() -> Self {
        Self::AT_REST
    }
}

/// The effect of the controls on one block, computed once per block.
///
/// Nothing here is per note. Every sounding note is bent by the same interval, tuned by the same
/// amount and given the same LFO depth, so a chord keeps its voicing: `ST.PLAY.08`'s fifth
/// criterion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Applied {
    /// The note pitch multiplier: pitch bend and master tuning together. Exactly 1 while both are
    /// at rest.
    pub note_factor: f64,
    /// The multiplier for a fixed-frequency operator: master tuning alone.
    ///
    /// Tuning reaches a fixed-frequency operator and pitch bend does not. Tuning the instrument
    /// must move all of it, or a patch's fixed-frequency operators would be out of tune with the
    /// rest; bending a fixed-frequency operator would change the timbre rather than the pitch.
    pub fixed_factor: f64,
    /// The LFO depth the mod wheel reaches. The engine applies it at once, whatever the patch's LFO
    /// delay, and uses it where it is larger than the patch's own depth.
    ///
    /// [`ControlDepth::NONE`] while the wheel is at 0 or assigned to neither LFO destination, and
    /// then the LFO is the patch's own, bit for bit.
    pub lfo_control: ControlDepth,
    /// The overall gain from the Volume destination.
    ///
    /// Exactly 1 where Volume is not assigned, which stops an instrument with nothing assigned from
    /// playing silently.
    pub gain: f64,
}

impl Applied {
    /// Whether these values change nothing about a block.
    ///
    /// This is the check behind `nothing_changes_while_every_control_is_at_rest`. The signal path
    /// multiplies by [`Self::note_factor`], [`Self::fixed_factor`] and [`Self::gain`] and hands the
    /// engine [`Self::lfo_control`]; where the three are exactly 1 and the fourth is
    /// [`ControlDepth::NONE`], no bit of any sample can differ.
    #[must_use]
    #[expect(
        clippy::float_cmp,
        reason = "exactly 1 is the multiplier that changes no bit; anything else, however close, \
                  does"
    )]
    pub fn changes_nothing(&self) -> bool {
        self.note_factor == 1.0
            && self.fixed_factor == 1.0
            && self.gain == 1.0
            && self.lfo_control == ControlDepth::NONE
    }
}

/// Cents per octave.
const CENTS_PER_OCTAVE: f64 = 1200.0;

/// Semitones per octave.
const SEMITONES_PER_OCTAVE: f64 = 12.0;

/// The pitch bend divisor: pitch bend offset from centre per semitone of bend range.
///
/// Read from the reference renderer's `msfa/dx7note.cc`, not recalled. There a bend of `pb` at a
/// range of `r` semitones becomes `(pb << 11) * r / 12` in units where a semitone is
/// `(1 << 24)/12`, which reduces exactly to `pb * r / 8192` semitones. That is the whole of
/// continuous pitch bend, and it is why full bend down is exactly the range and full bend up is
/// one part in 8192 less: a 14-bit value has one more position below centre than above it.
const BEND_STEPS_PER_SEMITONE: f64 = 8192.0;

impl Performance {
    /// The effect of these settings and these control positions on a block.
    #[must_use]
    pub fn applied(&self, controls: Wheels) -> Applied {
        let reach = self.reach(controls.modulation);
        Applied {
            note_factor: self.bend_factor(controls.bend) * self.tune_factor(),
            fixed_factor: self.tune_factor(),
            lfo_control: self.opened(reach),
            gain: self.overall_gain(reach),
        }
    }

    /// The note pitch multiplier at this pitch bend position, from pitch bend alone.
    #[must_use]
    pub fn bend_factor(&self, bend: u16) -> f64 {
        let semitones = self.bend_semitones(bend);
        if semitones == 0.0 {
            // Exactly 1, rather than `exp2(0.0)`. They are the same value; returning it directly
            // makes the resting case evident without relying on the exponential.
            return 1.0;
        }
        (semitones / SEMITONES_PER_OCTAVE).exp2()
    }

    /// The pitch bend at this position, in semitones.
    ///
    /// Both branches are the reference renderer's arithmetic, integer division included, read from
    /// `msfa/dx7note.cc`. The stepped branch ignores the bend range and always spans an octave each
    /// way, in steps of `12 / (12 / step)` semitones. That is what the source does, and this
    /// instrument follows it.
    #[must_use]
    pub fn bend_semitones(&self, bend: u16) -> f64 {
        // Pitch bend disabled bends nothing, at any position. This is not a range of 0: the range
        // and step keep the player's settings, and a stepped bend is disabled too, which a range of
        // 0 would not do, since a stepped bend ignores the range.
        if !self.bend_on {
            return 0.0;
        }
        let position = i32::from(bend.min(BEND_LARGEST)) - i32::from(BEND_CENTRE);
        if position == 0 {
            return 0.0;
        }
        if self.bend_step == BendStep::SMOOTH {
            return f64::from(position) * f64::from(self.bend_range.get())
                / BEND_STEPS_PER_SEMITONE;
        }
        // A step of 0 is the continuous case above, so the divisor here is at least 1.
        let steps = 12 / i32::from(self.bend_step.get().max(1));
        let landed = position * steps / 8191;
        let out = landed * (8191 / steps.max(1));
        f64::from(out) * SEMITONES_PER_OCTAVE / BEND_STEPS_PER_SEMITONE
    }

    /// The pitch multiplier for every operator from master tuning alone.
    #[must_use]
    pub fn tune_factor(&self) -> f64 {
        if self.tune == Tune::CONCERT {
            return 1.0;
        }
        (f64::from(self.tune.get()) / CENTS_PER_OCTAVE).exp2()
    }

    /// The mod wheel's reach at this position, before destinations are applied.
    ///
    /// The reference renderer's arithmetic, from `Controllers::applyMod` in `msfa/controllers.h`:
    /// the position multiplied by a hundredth of the range, truncated to an integer. At full travel
    /// and full range that is 125 of a possible 127, the DX7's own slight shortfall, kept rather
    /// than rounded away.
    #[must_use]
    pub fn reach(&self, modulation: u8) -> u32 {
        let range = 0.01 * f64::from(self.mod_range.get());
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the truncation is the reference's integer arithmetic; the product is 0 to \
                      125.73"
        )]
        let reach = (f64::from(modulation.min(CONTROL_LARGEST)) * range) as u32;
        reach
    }

    /// The LFO depth the wheel reaches at each LFO destination it is assigned to.
    ///
    /// The wheel opens the patch's LFO rather than adding modulation of its own, as on the DX7,
    /// which is why the wheel means the same thing on every patch: the engine takes the larger of
    /// the patch's own depth and the wheel's, and both then pass through the patch's modulation
    /// sensitivity. A patch with pitch modulation sensitivity 0 gets no vibrato from the wheel
    /// however far it is pushed. The wheel's depth applies at once, whatever the patch's LFO delay,
    /// as on the DX7; see [`ControlDepth`].
    #[must_use]
    pub fn opened(&self, reach: u32) -> ControlDepth {
        if self.mod_assign.points_at_nothing() || reach == 0 {
            return ControlDepth::NONE;
        }
        let wheel = depth_reaching(reach);
        ControlDepth {
            pitch: if self.mod_assign.pitch {
                wheel
            } else {
                LfoDepth::NONE
            },
            amp: if self.mod_assign.amp {
                wheel
            } else {
                LfoDepth::NONE
            },
        }
    }

    /// The overall gain from the Volume destination.
    ///
    /// Fully open where Volume is not assigned. The reference renderer holds this destination at
    /// its maximum when no controller is assigned to it (`Controllers::refresh` sets it to 127),
    /// and an instrument that held it closed instead would play silently. `ST.PLAY.09`'s sixth
    /// criterion.
    #[must_use]
    pub fn overall_gain(&self, reach: u32) -> f64 {
        if !self.mod_assign.volume {
            return 1.0;
        }
        (f64::from(reach) / f64::from(CONTROL_LARGEST)).min(1.0)
    }
}

/// The LFO depth setting, on the patch's 0 to 99 scale, equivalent to a mod wheel reach.
///
/// Derived from the reference renderer's arithmetic, not chosen. There a patch's own depth becomes
/// `(setting * 165) >> 6` and contributes `depth * delay * position >> 8`, while a controller
/// contributes `reach * position >> 7`, so after the full delay the two are equal when the scaled
/// depth is twice the reach. This engine scales a depth setting by the same `(setting * 165) >> 6`,
/// in [`LfoDepth::scaled`], so the setting is `2 * reach * 64 / 165`, rounded to the nearest. At
/// full travel and full range that is 97, within one step of the largest depth a patch can set
/// itself.
///
/// A controller's contribution bypasses the patch's LFO delay, in the reference and here, so wheel
/// vibrato arrives at once on a patch with an LFO delay; the engine keeps the two apart in
/// [`ControlDepth`].
fn depth_reaching(reach: u32) -> LfoDepth {
    let setting = ((reach * 2 * 64 + 82) / 165).min(99);
    // Every value up to 99 is a depth, so the fallback is never taken.
    u8::try_from(setting)
        .ok()
        .and_then(LfoDepth::new)
        .unwrap_or(LfoDepth::LARGEST)
}

#[cfg(test)]
mod tests;
