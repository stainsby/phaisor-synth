//! Tests for `CMP.ENGINE.WAVE`: the eleven tests numbered in its specification's table, the further
//! numbered tests of the controls' layout and of the four copies of each shape, and the tests the
//! switches and the narrowed dials name.
//!
//! Written against the contracts in `docs/specifications/CMP.ENGINE.WAVE.md`. Every tolerance
//! here comes from a measurement, not from the design document the layer started from,
//! `docs/reference/neo-dx7-design-v0.2.md`. Every sweep starts from a fixed seed, so a failure
//! reproduces exactly.

mod copies;
mod curve;
mod guarantees;
mod sine;
mod switches;
mod travel;

use crate::op::{modulate, value};
use crate::test_support::{amount, count_to_f64, moment, pitch, unit, zero_phase};
use crate::wave::{Controls, MOST_LIKE_A_SINE, Orientation, Phase, Unit, Waveform, prepare};

// The tolerances.

/// The largest mean over one cycle. Measured 2.220e-15 over 2000 shapes.
const MEAN_BOUND: f64 = 1e-14;
/// How far the mean square may be from one. Measured 7.105e-14.
const MEAN_SQUARE_BOUND: f64 = 1e-12;
/// Distance against control movement, as a relative error. Measured 3.062e-14.
const DISTANCE_RELATIVE_BOUND: f64 = 1e-10;
/// How many ulps a control may need to move before the waveform responds.
///
/// Measured on 2026-08-09: worst case 4, at the first shape control at 0.1; eleven of the twelve
/// cases measured respond to a single ulp.
///
/// For scale, `ST.WAVEFORM.03` asks for a resolution of one part in a thousand of a control's
/// travel. Four ulps is a relative move of about 9e-16, twelve orders of magnitude finer.
const STEPS_A_CONTROL_NEEDS: u64 = 4;

/// The largest crest factor: peak over RMS level.
///
/// Measured worst case 5.554 over 60,000 settings across the whole control range. The peak is
/// highest where the interior point is close to an end of the cycle, which is why the test that
/// asserts it includes those settings rather than sampling only the middle.
pub(crate) const CREST_BOUND: f64 = 6.0;

/// How uneven the Knot's own layout may read, as the largest step's change over the smallest's.
///
/// Measured on 2026-08-23 across five directions at three step sizes, along the path a player
/// dragging the Knot travels: 1.10 to 1.54 with the layout, 2.27 to 13.40 without. The bound is
/// set from what the guarantee is for, not from where the numbers landed. The specification
/// promises that a small movement changes the sound "by about the same amount" wherever the handle
/// stands; how uneven that reads depends on the step size chosen, because the path is curved and
/// equalising chords of one length cannot equalise chords of another. The worst of the fifteen
/// readings was 1.537, and 1.60 is a small stated margin above it. The assertion that carries the
/// weight has no chosen number in it: the layout must be more even than no layout, in every case.
const KNOT_EVEN_BOUND: f64 = 1.60;

// One copy of each shape, and the two switches: measured on 2026-11-04 by the tests that use them,
// each figure copied from that test's output.

/// How far the Reverse switch may be from the cycle read backwards, sample by sample. Measured
/// 3.461e-13 over 500 settings at 1,024 phases, and 9.248e-14 for reversing twice.
const REVERSE_BOUND: f64 = 1e-11;
/// How far a folded setting, played with its switches, may be from the setting it came from,
/// sample by sample, heard alone; and how far distance and the morph's path may move. Measured
/// 5.684e-13 over 2000 settings; distance 7.194e-14; the morph's path 3.921e-13.
const FOLD_CARRIER_BOUND: f64 = 1e-11;
/// The same, in the samples of a modulated note. Measured 1.567e-11 as the modulator and 4.270e-13
/// as the carrier over 60 settings, three arrangements and two partners; 1.603e-11 for the switch
/// settings against the copies over the whole travel. A modulated note's samples are a few times
/// full scale at most, so this is far below anything a 24-bit recording can hold.
const FOLD_MODULATOR_BOUND: f64 = 1e-9;
/// How far a morph a millionth of the way from either end may be from that end, as an RMS distance.
/// Measured on 2026-12-05 at 3.104e-5 over 200 pairs, with and without the switches: about thirty
/// times the blend, the speed of the longest paths. The bound is about three times that, and far
/// below the distance of 2 between a waveform and its inversion.
const MORPH_END_BOUND: f64 = 1e-4;

// The helpers.

/// A small, fixed random source, so every sweep repeats exactly.
///
/// The PCG-XSH-RR generator, written here because only these tests need it and it is a dozen
/// lines.
struct Seeded(u64);

impl Seeded {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1))
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "PCG-XSH-RR keeps the low 32 bits of the shifted state by design"
    )]
    fn next_u32(&mut self) -> u32 {
        let state = self.0;
        self.0 = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let xorshifted = (((state >> 18) ^ state) >> 27) as u32;
        let rot = (state >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// A number in [0, 1).
    fn unit(&mut self) -> f64 {
        f64::from(self.next_u32()) / 4_294_967_296.0
    }

    fn controls(&mut self) -> Controls {
        make(self.unit(), self.unit(), self.unit(), self.unit())
    }
}

/// Builds controls from four raw numbers, failing the test if any is out of range.
fn make(interior: f64, a: f64, b: f64, c: f64) -> Controls {
    Controls {
        interior: unit(interior),
        shape: [unit(a), unit(b), unit(c)],
    }
}

/// The controls the instrument opens with.
fn default_controls() -> Controls {
    let [interior, first, second, third] = MOST_LIKE_A_SINE;
    make(interior, first, second, third)
}

/// A phase within the cycle.
fn phase(at: f64) -> Phase {
    Phase::new(at).expect("phases in these tests are within the cycle")
}

/// Samples the waveform at a fixed number of evenly spaced phases.
fn sweep(shape: &Waveform, points: usize) -> Vec<f64> {
    (0..points)
        .map(|i| shape.evaluate(phase(count_to_f64(i) / count_to_f64(points))))
        .collect()
}

/// The magnitude of each of the first 24 harmonics of one cycle, at 8,192 points.
///
/// The measure of "sounds the same" for a steady tone heard on its own: a listener hears its
/// harmonic magnitudes and nothing else.
fn harmonic_energy(shape: &Waveform) -> Vec<f64> {
    let points = 1 << 13;
    (1..=24)
        .map(|harmonic| {
            let (mut sine, mut cosine) = (0.0, 0.0);
            for index in 0..points {
                let at = (f64::from(index) + 0.5) / f64::from(points);
                let value = shape.evaluate(phase(at));
                let turn = std::f64::consts::TAU * f64::from(harmonic) * at;
                sine += value * turn.sin();
                cosine += value * turn.cos();
            }
            (sine * sine + cosine * cosine).sqrt() * 2.0 / f64::from(points)
        })
        .collect()
}

/// One second of a carrier phase-modulated at a given ratio and depth, at 8,192 points.
fn modulated(carrier: &Waveform, modulator: &Waveform, ratio: f64, depth: f64) -> Vec<f64> {
    let points = 1 << 13;
    let (carrier_pitch, modulator_pitch) = (pitch(2.0), pitch(2.0 * ratio));
    let index = amount(depth);
    (0..points)
        .map(|step| {
            let at = moment(f64::from(step) / f64::from(points));
            let modulation = modulate(
                value(modulator, modulator_pitch, zero_phase(), at, 0.0),
                index,
            );
            value(carrier, carrier_pitch, zero_phase(), at, modulation)
        })
        .collect()
}

/// The magnitude of each of the first 96 harmonics of a one-second stretch.
fn harmonics(samples: &[f64]) -> Vec<f64> {
    let points = count_to_f64(samples.len());
    (1..=96)
        .map(|harmonic| {
            let (mut sine, mut cosine) = (0.0, 0.0);
            for (index, sample) in samples.iter().enumerate() {
                let turn =
                    std::f64::consts::TAU * f64::from(harmonic) * count_to_f64(index) / points;
                sine += sample * turn.sin();
                cosine += sample * turn.cos();
            }
            (sine * sine + cosine * cosine).sqrt() * 2.0 / points
        })
        .collect()
}

/// The operations on the four controls that leave a tone heard alone unchanged.
///
/// Each takes a setting and returns the setting that produces the redundant copy. Each is its own
/// inverse, and applying both in either order gives the same third setting, so the four together
/// (identity, each alone, and both) are all there are.
///
/// Inversion turns the waveform upside down: half a turn of both the second and third shape
/// controls, which are angles.
///
/// Time reversal plays the cycle backwards: the Knot moves to its mirror and both angles run the
/// other way. See test 15 for why it is exactly this and not an approximation.
mod redundancy {
    use super::{Controls, Unit, make};

    /// A turn, wrapped back into 0 to 1. A whole turn is folded to 0, which is the same angle.
    fn turn(value: f64) -> f64 {
        let wrapped = value.rem_euclid(1.0);
        if wrapped >= 1.0 { 0.0 } else { wrapped }
    }

    /// The setting whose waveform is this one inverted.
    pub(super) fn inverted(c: Controls) -> Controls {
        make(
            c.interior.get(),
            c.shape[0].get(),
            turn(c.shape[1].get() + 0.5),
            turn(c.shape[2].get() + 0.5),
        )
    }

    /// The setting whose waveform is this one played backwards.
    pub(super) fn reversed(c: Controls) -> Controls {
        make(
            1.0 - c.interior.get(),
            c.shape[0].get(),
            turn(-c.shape[1].get()),
            turn(-c.shape[2].get()),
        )
    }

    /// All four settings that produce the same timbre heard alone, this one first.
    pub(super) fn orbit(c: Controls) -> [Controls; 4] {
        [c, inverted(c), reversed(c), inverted(reversed(c))]
    }

    /// The largest gap between two settings, control by control.
    pub(super) fn apart(a: Controls, b: Controls) -> f64 {
        let gap = |x: Unit, y: Unit| (x.get() - y.get()).abs();
        gap(a.interior, b.interior)
            .max(gap(a.shape[0], b.shape[0]))
            .max(gap(a.shape[1], b.shape[1]))
            .max(gap(a.shape[2], b.shape[2]))
    }
}

/// The four settings of the two switches, in the order of test 17's table: as it is, inverted,
/// reversed, and both.
const SWITCHES: [Orientation; 4] = [
    Orientation::AS_IS,
    Orientation {
        inverted: true,
        reversed: false,
    },
    Orientation {
        inverted: false,
        reversed: true,
    },
    Orientation {
        inverted: true,
        reversed: true,
    },
];

/// The two carriers and three arrangements the modulation tests use: the opening tone and an
/// ordinary one, and a modulator at ratio 1, 2 and 3, each at an audible but moderate depth.
fn carriers() -> [(&'static str, Waveform); 2] {
    [
        ("the opening tone", prepare(default_controls())),
        ("an ordinary tone", prepare(make(0.31, 0.62, 0.11, 0.47))),
    ]
}

/// Ratio and depth of the three modulator arrangements the modulation tests use.
const ARRANGEMENTS: [(f64, f64); 3] = [(1.0, 0.5), (2.0, 1.0), (3.0, 0.75)];

/// The largest difference between two waveforms at 1,024 phases across the cycle.
fn worst_sample_gap(one: &Waveform, other: &Waveform) -> f64 {
    (0..1024)
        .map(|step| {
            let at = phase((f64::from(step) + 0.5) / 1024.0);
            (one.evaluate(at) - other.evaluate(at)).abs()
        })
        .fold(0.0, f64::max)
}

/// The largest difference between two runs of samples.
fn worst_gap(one: &[f64], other: &[f64]) -> f64 {
    one.iter()
        .zip(other.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}
