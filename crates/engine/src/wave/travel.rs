//! Laying a control out so that its travel is even: equal movement of the handle, equal change in
//! the waveform.

use crate::convert::count_to_f64;

use super::{
    Controls, FromSine, KNOT_REACH, Unit, Waveform, controls_from_sine, distance_between, prepare,
};

/// One of the four raw controls of [`Controls`].
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Control {
    /// The interior point: [`Controls::interior`].
    Interior,
    /// The first shape control: `Controls::shape[0]`.
    FirstShape,
    /// The second shape control: `Controls::shape[1]`.
    SecondShape,
    /// The third shape control: `Controls::shape[2]`.
    ThirdShape,
}

/// A mapping that makes a control's range even: the Knot's, built by
/// [`Self::along_the_narrowed_knot`].
///
/// Moving a control by a small amount should change the waveform by about the same amount
/// wherever the control is in its range, and the ends should not be wasted. The raw Knot does not
/// behave that way along the path a player dragging it travels: measured on 2026-12-05 at a
/// fortieth of its travel, at four departures from the sine, its largest step changes the waveform
/// 2.1 to 3.9 times as much as its smallest, as `the_narrowed_knot_ends_at_the_middle_of_the_cycle`
/// prints.
///
/// The cause is not a fault in the arithmetic. The waveform is held at one RMS level, so moving a
/// raw control moves the shape along a curve rather than a straight line, and equal steps along a
/// straight line are not equal steps along a curve.
///
/// This walks the raw range, measures how far the waveform actually moves at each step, and builds
/// the mapping that makes those steps equal. Laid out through it, the same measurement gives 1.1
/// to 1.5, within the bound `the_knots_own_layout_is_even_along_the_path_a_person_travels` sets.
///
/// implements: CAP.ENGINE.WAVE.TRAVEL
#[derive(Debug, Clone)]
pub struct Travel {
    /// The raw value at each sampled point, from 0 to 1.
    raw: Vec<f64>,
    /// How far the waveform has moved by each of those points, scaled to end at 1.
    reached: Vec<f64>,
}

/// How finely the range is walked when the mapping is built.
///
/// Chosen by measurement, and finer is not better. Walking the range more finely measures the
/// distance more exactly, but the mapping is then read back at points where it bends sharply, and
/// the two effects pull opposite ways for different controls. Measured on the walks the tests
/// build of one raw control with the other three at their default values, at a fortieth of its
/// range, as the ratio of the largest step's change to the smallest's:
///
/// | Steps | Interior point | First shape control |
/// |---|---|---|
/// | 256 | 1.35 | 1.65 |
/// | 512 | 1.40 | 1.13 |
/// | 1024 | 1.42 | 1.02 |
/// | 2048 | 1.43 | 1.00 |
///
/// 512 is the smallest that brings every control inside the bar
/// `an_even_travel_changes_the_sound_by_the_same_amount_everywhere` asserts. The Knot's walk is
/// held inside its own bar at the same count by
/// `the_knots_own_layout_is_even_along_the_path_a_person_travels`. It costs about five hundred
/// distance measurements per walk, paid when the player moves a control, never on the audio path.
const TRAVEL_STEPS: usize = 512;

impl Travel {
    /// Build the even mapping for one control, with the others where they are.
    ///
    /// The mapping depends on where the other controls sit, so it is built for the current tone
    /// rather than once for all tones.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn through(control: Control, base: Controls) -> Self {
        let raw: Vec<f64> = (0..=TRAVEL_STEPS)
            .map(|step| count_to_f64(step) / count_to_f64(TRAVEL_STEPS))
            .collect();
        Self::walked(raw, |value| with(base, control, value))
    }

    /// The even mapping for the Knot over the whole cycle, with the three controls measured from
    /// the sine held where they are: the walk [`Self::along_the_narrowed_knot`] takes over the
    /// first half, taken over all of it, against which the tests check that this walk is even.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn along_the_knot(from: FromSine) -> Self {
        Self::along_the_knot_up_to(from, 1.0)
    }

    /// The even mapping for the Knot's narrowed range, the first half of the cycle
    /// (`KNOT_REACH`), with the three controls measured from the sine held where they are.
    ///
    /// This is the path the player actually travels. Sweeping the Knot with the three raw shape
    /// values held fixed is not: the controls on the screen are measured from the sine, and which
    /// sine that is depends on the Knot, so dragging the Knot dial moves the raw shape values
    /// underneath it at every step.
    ///
    /// A mapping built with the raw values held depends on where the Knot already sits, so the
    /// interface would lay the handle out through a map built for one tone and read it back through
    /// a map built for another. The two are not inverses, and a saved patch would come back with
    /// that dial moved, from 0.596 to 0.5570. This mapping depends only on the three controls, so
    /// both directions build the same one and the round trip is exact.
    ///
    /// The handle's whole sweep is spent on the narrowed range, and the far end of the dial is
    /// exactly the middle of the cycle.
    ///
    /// implements: CAP.ENGINE.WAVE.TRAVEL
    /// uses: CAP.ENGINE.WAVE.SINE
    /// uses: CAP.ENGINE.WAVE.DISTANCE
    #[must_use]
    pub fn along_the_narrowed_knot(from: FromSine) -> Self {
        Self::along_the_knot_up_to(from, KNOT_REACH)
    }

    /// The walk along the Knot from 0 to `top`, the raw value the far end of the handle gives
    /// exactly.
    fn along_the_knot_up_to(from: FromSine, top: f64) -> Self {
        let raw: Vec<f64> = (0..=TRAVEL_STEPS)
            .map(|step| {
                if step == TRAVEL_STEPS {
                    top
                } else {
                    top * count_to_f64(step) / count_to_f64(TRAVEL_STEPS)
                }
            })
            .collect();
        Self::walked(raw, |value| {
            let interior = Unit::new(value.clamp(0.0, 1.0)).expect("a clamped value is in range");
            controls_from_sine(interior, from)
        })
    }

    /// The mapping along a walk through settings: `raw` is the raw value at each sampled point, in
    /// increasing order, and `controls_at` the setting each raw value gives.
    ///
    /// How far the waveform has moved by each point is the sum of the distances between
    /// consecutive settings, scaled to end at 1. Each setting is prepared once.
    fn walked(raw: Vec<f64>, controls_at: impl Fn(f64) -> Controls) -> Self {
        let shapes: Vec<Waveform> = raw
            .iter()
            .map(|&value| prepare(controls_at(value)))
            .collect();
        let reached: Vec<f64> = std::iter::once(0.0)
            .chain(shapes.windows(2).scan(0.0, |so_far, pair| {
                *so_far += distance_between(&pair[0], &pair[1]);
                Some(*so_far)
            }))
            .collect();
        let length = reached[reached.len() - 1];

        // A walk of no length would leave every point at zero. That cannot happen with the
        // waveforms this layer makes (no control has a dead spot), but dividing by it would be a
        // fault waiting for one that could, so the mapping falls back to the raw range unchanged.
        if length <= 0.0 {
            return Self {
                raw: raw.clone(),
                reached: raw,
            };
        }
        let reached = reached.into_iter().map(|place| place / length).collect();
        Self { raw, reached }
    }

    /// The raw value a control should take when its handle is this far along.
    ///
    /// `along` is where the player has put the handle, from 0 to 1. Outside that it is held at the
    /// nearer end, as a control is.
    #[must_use]
    pub fn value_at(&self, along: f64) -> f64 {
        interpolated(&self.reached, &self.raw, along)
    }

    /// Where a handle must sit for the control to take a given raw value: the inverse of
    /// [`Self::value_at`].
    ///
    /// The player moves handles, and the waveform is computed from raw values, so the interface
    /// converts one way constantly. It must go the other way in one place: when a patch arrives
    /// already described by its raw values (the default tone, or a saved patch being loaded) and
    /// the handles must be placed where they would have had to be to produce it. Treating the raw
    /// values as handle positions instead is wrong wherever the mapping bends, and draws the
    /// handles in the wrong places for the shape being played.
    ///
    /// Outside the range the nearer end is returned, as [`Self::value_at`] does.
    #[must_use]
    pub fn along_for(&self, value: f64) -> f64 {
        // The raw points are increasing, so this is the same search the other way round.
        interpolated(&self.raw, &self.reached, value)
    }
}

/// The value in `to` at the place `at` falls in `from`, interpolated linearly between the two
/// points either side.
///
/// `from` is increasing and the same length as `to`. `at` is held to 0 to 1, as a control is, and
/// not-a-number reads as the middle; outside the points the nearer end is returned.
fn interpolated(from: &[f64], to: &[f64], at: f64) -> f64 {
    let at = if at.is_nan() { 0.5 } else { at.clamp(0.0, 1.0) };
    let upper = from.partition_point(|point| *point < at);
    if upper == 0 {
        return to[0];
    }
    if upper >= from.len() {
        return to[to.len() - 1];
    }
    let (below, above) = (from[upper - 1], from[upper]);
    let span = above - below;
    if span <= 0.0 {
        return to[upper];
    }
    let part = (at - below) / span;
    to[upper - 1] + part * (to[upper] - to[upper - 1])
}

/// The same controls with one of them at a raw value, held to 0 to 1.
#[cfg(test)]
pub(super) fn with(base: Controls, control: Control, value: f64) -> Controls {
    let held = Unit::new(value.clamp(0.0, 1.0)).expect("a clamped value is within 0 to 1");
    let mut next = base;
    match control {
        Control::Interior => next.interior = held,
        Control::FirstShape => next.shape[0] = held,
        Control::SecondShape => next.shape[1] = held,
        Control::ThirdShape => next.shape[2] = held,
    }
    next
}
