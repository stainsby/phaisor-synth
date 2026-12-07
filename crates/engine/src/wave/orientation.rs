//! The two switches, Invert and Reverse, and the narrowed dials that hold one copy of each shape.

use super::sine::sine_pole;
use super::sphere::{dot, sphere_point};
use super::{Controls, Unit, Waveform, prepare};

/// Whether a waveform is played inverted, reversed, both, or as it is: the two switches.
///
/// Every waveform the four controls reach over their whole range appears there four times: as
/// itself, inverted, reversed, and both. Heard alone the four are one tone; as a modulator they
/// are four different timbres. The dials are narrowed to one copy of each shape ([`fold`]), and
/// these two switches reach the other three exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Orientation {
    /// Inverted: every value negated.
    pub inverted: bool,
    /// Reversed: the cycle read from its end to its start.
    pub reversed: bool,
}

impl Orientation {
    /// Both switches off: the waveform as the controls describe it.
    pub const AS_IS: Self = Self {
        inverted: false,
        reversed: false,
    };

    /// These switches applied after another set. Each switch is its own inverse, so this has each
    /// switch on where exactly one of the two sets has it on.
    #[must_use]
    pub const fn then(self, after: Self) -> Self {
        Self {
            inverted: self.inverted != after.inverted,
            reversed: self.reversed != after.reversed,
        }
    }
}

/// Turns four control values and the two switches into a usable shape.
///
/// [`prepare`] followed by `Waveform::oriented`: the switches are applied once, here, and the
/// shape that comes back costs exactly what any other shape costs per sample.
///
/// implements: CAP.ENGINE.WAVE.ORIENT
/// uses: CAP.ENGINE.WAVE.PREPARE
#[must_use]
pub fn prepare_oriented(controls: Controls, orientation: Orientation) -> Waveform {
    prepare(controls).oriented(orientation)
}

/// The top of the Knot's narrowed range, as a raw control value: the middle of the cycle.
///
/// Structural. The narrowed dials hold one copy of each shape (`CAP.ENGINE.WAVE.FOLD`): the join
/// in the first half of the cycle, and a departure from the sine of at most a quarter turn. The
/// other half of the Knot is what the Reverse switch reaches. No measurement would move this.
pub(crate) const KNOT_REACH: f64 = 0.5;

/// The top of Departure's narrowed range, as a fraction of its whole half turn: a quarter turn,
/// where the tone has no energy at the fundamental.
///
/// Structural, for the reason `KNOT_REACH` gives. The other half is what Invert reaches.
pub const DEPARTURE_REACH: f64 = 0.5;

/// How far past the edge of the narrowed region a setting may sit and still count as inside it.
///
/// Reasoned, not measured. A setting the dials make at the very top of Departure is a quarter turn
/// from the sine to within rounding, and its overlap with the sine comes out a rounding step either
/// side of zero. Treating a rounding step past the edge as outside would flip the switches and
/// swing two dials half a turn for a setting the player put exactly at the edge. A billionth is
/// many orders of magnitude above the rounding and many below anything audible.
const FOLD_SLACK: f64 = 1e-9;

/// How much the waveform at these controls overlaps the sine its Departure is measured from: the
/// cosine of the Departure's angle. At or above zero is the near half of Departure's range.
fn overlap_with_its_sine(controls: Controls) -> f64 {
    dot(&sphere_point(controls), &sine_pole(controls.interior))
}

/// A turn wrapped back into 0 to 1, with a whole turn given as zero, which is the same angle.
///
/// Negative zero is given as zero too, by the `== 0.0` test below. Negating a control at zero, as
/// reversal does, gives −0.0, which `rem_euclid` keeps. It equals 0.0 as a number but not in its
/// bits, and a control at zero should read as zero wherever it is written out.
fn wrapped_turn(value: f64) -> Unit {
    let wrapped = value.rem_euclid(1.0);
    let wrapped = if wrapped >= 1.0 || wrapped == 0.0 {
        0.0
    } else {
        wrapped
    };
    Unit(wrapped)
}

/// The four controls whose waveform is this one inverted: half a turn on both angles of the raw
/// controls, which negates the point on the sphere. Equal to within the rounding of the sines.
fn inverted_controls(controls: Controls) -> Controls {
    Controls {
        interior: controls.interior,
        shape: [
            controls.shape[0],
            wrapped_turn(controls.shape[1].get() + 0.5),
            wrapped_turn(controls.shape[2].get() + 0.5),
        ],
    }
}

/// The four controls whose waveform is this one reversed: the Knot mirrored and both angles of the
/// raw controls run the other way.
fn reversed_controls(controls: Controls) -> Controls {
    Controls {
        interior: Unit(1.0 - controls.interior.get()),
        shape: [
            controls.shape[0],
            wrapped_turn(-controls.shape[1].get()),
            wrapped_turn(-controls.shape[2].get()),
        ],
    }
}

/// Whether these controls lie on the narrowed dials: the Knot in the first half of the cycle, and
/// the Departure no more than a quarter turn from the sine.
///
/// implements: CAP.ENGINE.WAVE.FOLD
/// uses: CAP.ENGINE.WAVE.SINE
#[cfg(test)]
#[must_use]
pub(crate) fn is_on_the_narrowed_dials(controls: Controls) -> bool {
    controls.interior.get() <= KNOT_REACH && overlap_with_its_sine(controls) >= -FOLD_SLACK
}

/// Any four control values, as the one copy of their shape the narrowed dials hold and the switches
/// that turn it back into the waveform these controls make.
///
/// What comes back plays what went in: `prepare_oriented` of the result equals `prepare` of the
/// input to within the bound `every_setting_folds_onto_the_narrowed_dials_and_plays_the_same`
/// asserts, as a carrier and as a modulator. Controls already on the narrowed dials come back
/// untouched, to the bit, with both switches off, so folding never moves a setting the dials made.
///
/// implements: CAP.ENGINE.WAVE.FOLD
/// uses: CAP.ENGINE.WAVE.SINE
#[must_use]
pub fn fold(controls: Controls) -> (Controls, Orientation) {
    let mut folded = controls;
    let mut orientation = Orientation::AS_IS;
    if folded.interior.get() > KNOT_REACH {
        folded = reversed_controls(folded);
        orientation.reversed = true;
    }
    if overlap_with_its_sine(folded) < -FOLD_SLACK {
        folded = inverted_controls(folded);
        orientation.inverted = true;
    }
    (folded, orientation)
}

/// The same, for controls that already carry switches: the switches folding needs are added to
/// the ones they had.
///
/// implements: CAP.ENGINE.WAVE.FOLD
#[must_use]
pub fn fold_oriented(controls: Controls, orientation: Orientation) -> (Controls, Orientation) {
    let (folded, needed) = fold(controls);
    (folded, needed.then(orientation))
}

/// The four controls over their whole range whose waveform is what these controls and switches
/// play: the inverse of [`fold`], to within rounding.
///
/// implements: CAP.ENGINE.WAVE.FOLD
#[cfg(test)]
#[must_use]
pub(crate) fn unfold(controls: Controls, orientation: Orientation) -> Controls {
    let turned = if orientation.inverted {
        inverted_controls(controls)
    } else {
        controls
    };
    if orientation.reversed {
        reversed_controls(turned)
    } else {
        turned
    }
}

impl Waveform {
    /// The same waveform inverted.
    ///
    /// Exact, sample for sample. Every stored coefficient is a sum of products of the amplitudes
    /// with constants, so negating the amplitudes negates every coefficient exactly, and the fused
    /// multiply-adds in [`Self::evaluate`] then give exactly the negated value at every phase. It
    /// costs nothing per sample: the result is an ordinary prepared shape.
    ///
    /// implements: CAP.ENGINE.WAVE.ORIENT
    #[must_use]
    pub(crate) fn inverted(&self) -> Self {
        Self::of(self.interior, self.amplitudes.map(|amplitude| -amplitude))
    }

    /// The same waveform reversed: the value at a phase is the original's value at one minus that
    /// phase.
    ///
    /// Exact mathematically, and equal to within rounding arithmetically. Reading a cycle
    /// backwards moves the join to its mirror image, flips the sign of every slope and leaves every
    /// value and curvature alone, so the reversed waveform is itself a two-piece quintic with the
    /// join at one minus the original's and three of the five amplitudes unchanged. Building it
    /// here rather than reflecting the phase on every sample is what makes it cost nothing per
    /// sample; the price is that the join's position is rounded once, so the result agrees with
    /// the cycle read backwards to within the bound `the_reverse_switch_reads_the_cycle_backwards`
    /// asserts.
    ///
    /// implements: CAP.ENGINE.WAVE.ORIENT
    #[must_use]
    pub(crate) fn reversed(&self) -> Self {
        let [slope, curvature, value, join_slope, join_curvature] = self.amplitudes;
        Self::of(
            1.0 - self.interior,
            [-slope, curvature, value, -join_slope, join_curvature],
        )
    }

    /// The same waveform with the two switches applied.
    ///
    /// implements: CAP.ENGINE.WAVE.ORIENT
    #[must_use]
    pub(crate) fn oriented(&self, orientation: Orientation) -> Self {
        let turned = if orientation.inverted {
            self.inverted()
        } else {
            *self
        };
        if orientation.reversed {
            turned.reversed()
        } else {
            turned
        }
    }
}
