> Written from `docs/templates/specification.template.md`.

# CMP.ENGINE.WAVE — the waveform layer

- **Identifier:** `CMP.ENGINE.WAVE`
- **Parent:** `CMP.ENGINE`
- **Sub-components:** none
- **User-facing:** no. It presents nothing directly to a person. The interface drives the controls it
  defines, but that interface is a different component and cites this one, not the other way round.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-11-04 |
| Implemented | complete, in `crates/engine/src/wave.rs` and the modules under `crates/engine/src/wave/` |
| Tested | complete — every postcondition names its test, all under the project's one verification command |

**Current edition:** 3

## What it is

The waveform layer defines the shape of one cycle of an operator's waveform.

Instead of a fixed menu of shapes, this instrument treats the waveform as something steered
continuously with four controls, and guarantees four things about every shape those controls can
reach:

1. **No DC offset.** The waveform's mean over one cycle is zero. DC is inaudible and only costs
   headroom.
2. **Unit RMS.** Every reachable shape has the same RMS amplitude, so changing the shape changes the
   timbre and nothing else.
3. **Constant power while morphing.** Moving the controls from one shape to another keeps both of
   the above true at every point on the way. There is no dip in level partway through a change.
4. **Distance matches movement.** Moving a control twice as far changes the waveform twice as much,
   measured as the RMS difference between the two waveforms.

These are not four separate features to maintain. They follow from how the shape is described: the
description is built so that a shape violating them cannot be expressed at all. That is the reason
for the mathematics below, and why it is worth its cost.

**How the shape is described.** The cycle is divided into two pieces by a single movable point.
Across each piece the waveform is a quintic Hermite segment, fixed by the value, slope and curvature
at each end. The pieces are joined so that value, slope and curvature all match at the join, which
makes the waveform C² continuous.

Where the four controls come from. Six numbers describe the two pieces: value, slope and
curvature at the start of the cycle, and the same three at the movable point. One of the six is
pinned to zero — the value at the start — so a prepared shape carries five amplitudes, not six.
Two of the five are used by the guarantees, one to make the mean zero and one to fix the RMS
level, leaving three. Those three are the shape controls. The fourth control is the movable
point itself, which is not one of the six: it says where the cycle divides. Three shape numbers and
a split point.

## What drives it

Called on demand by `CMP.ENGINE.OP`, once per sample, for the value of a waveform at a point in
its cycle. A waveform is prepared once, when the shape's settings change, not on every sample.
Nothing here holds a clock or decides when to run. Every value is a function of the point asked
about and of the prepared shape, so points may be asked for in any order and skipping one costs
nothing.

`CMP.TOOLING` calls it directly too, to draw one cycle of a waveform and to measure what a shape
produces, with no operator and no sound device involved.

## Constraints it must hold under

- **Language and platform:** Rust, on Linux. Fixed for the whole project; not this
  specification's to change.
- **Arithmetic:** 64-bit floating point as the IEEE 754 standard defines it. Measured, not
  assumed: the five tests in `crates/engine/src/lib.rs` confirm that the machine running them
  rounds to nearest, computes square roots exactly where the answer is representable, scales by
  powers of two without error, and does not let the compiler regroup arithmetic.
- **Repeatability:** the same control values must give bit-for-bit identical output, every run, on
  the same machine. This is what story `ST.WAVEFORM.03` asks for, and it rules out anything that
  depends on the order in which operations happen or on state left over from a previous call.
- **No allocation and no locking once a shape is prepared.** Producing samples from a prepared shape
  must be safe to call from the audio thread, which may not wait for anything. Assumed, not
  measured: nothing here has been profiled, and no performance target is proposed before profiling
  gives real numbers. This constraint shapes the interface now so that it does not have to be
  retrofitted.
- **Room for SIMD and GPUs later.** The design must not rule out wide processor instructions or
  graphics processors later. This is met by keeping the evaluation of a waveform a
  pure function of a prepared shape and a position, with no hidden state, so that many positions can
  be evaluated at once. Nothing is vectorised now; measurement comes first.

## Capabilities it owns

### CAP.ENGINE.WAVE.PREPARE — turn four control values into a usable shape

- **What it does:** takes the four control values a person or a preset supplies and computes the
  internal description of the waveform they select. This is the expensive step, done once when the
  controls move, never while samples are being produced.
- **Serves:** story `ST.WAVEFORM.03` — deterministic output: the same settings give the same samples.
  Otherwise internal: consumed by `CAP.ENGINE.WAVE.EVALUATE` and by whatever prepares an operator's
  waveform for the renderer.
- **Takes in:** four numbers, each between 0 and 1 inclusive. The first sets where the movable point
  sits in the cycle; the other three set the shape.
- **Gives back:** a prepared shape — an opaque value carrying everything needed to produce samples,
  and nothing else.
- **True before it is used:** every one of the four numbers is between 0 and 1 inclusive and is a
  real number, not NaN or infinity.
- **Guaranteed afterwards:**
  - The shape produced obeys guarantees 1 and 2 above, to the tolerances stated under
    `CAP.ENGINE.WAVE.MEASURE`.
  - The same four inputs always give the same prepared shape, bit for bit.
  - Preparation is defined and stable across the entire range, including at the exact limits 0
    and 1. The inherited design document, `docs/reference/neo-dx7-design-v0.2.md`, restricts the
    first control to the range 0.02 to 0.98. Measured on 2026-08-08, the factorisation the method
    depends on varies by only about a third across the whole range and never approaches breaking
    down, at 0.001 and 0.999 as much as at 0.5. The restriction is therefore a musical judgement
    about what is useful to hear, not a numerical limit. It belongs to the interface, not here: the
    layer accepts the full range, and the interface decides how much of it a control's travel
    covers.
- **How it fails:** it does not fail. Preconditions are enforced by the type of the input, which
  cannot hold a number outside 0 to 1, so there is no runtime failure to handle. Where a value arrives
  from outside the engine, converting it to that type is where a bad value is rejected, and that
  conversion belongs to whoever does the converting.

### CAP.ENGINE.WAVE.EVALUATE — the waveform's value at a point in the cycle

- **What it does:** given a prepared shape and a phase within the cycle, gives the value of the
  waveform there. This is the hot path: it runs for every sample of every voice.
- **Serves:** story `ST.WAVEFORM.03`. Otherwise internal: consumed by `CMP.ENGINE.OP`.
- **Takes in:** a prepared shape, and a phase expressed as a number from 0 up to but not including 1.
- **Gives back:** the waveform's value at that phase, as a 64-bit floating-point number.
- **True before it is used:** the phase is a real number in [0, 1). Phases outside that are the
  caller's to wrap, because the caller — a phase-modulated oscillator — has a cheaper way to wrap than
  this capability could offer.
- **Guaranteed afterwards:**
  - The value is finite: never NaN, never infinite.
  - Its magnitude never exceeds the RMS level by more than the bound asserted by
    `the_output_stays_within_headroom`, measured across the whole control range. This is what the rest
    of the engine may assume when allocating headroom.

    The number lives in that test and not here, with the measurement it came from: a measured
    number in the contract would turn every re-measurement into a change to the specification.

    **For illustration, not as the promise:** the largest peak over 60,000 random settings across the
    whole range is 5.554, and the bound the test carries is 6.0. The figure depends on where it is
    sampled: at the extremes of the first control the largest is 5.75, against 2.50 at its centre,
    so a bound extrapolated from a few settings is unreliable.
  - The waveform, its slope and its curvature are continuous across the whole cycle, including at the
    movable join and at the wrap from the end of the cycle back to the start: C² continuity.
  - Evaluation neither allocates memory nor waits for anything.
- **How it fails:** it does not fail.

### CAP.ENGINE.WAVE.MEASURE — the two quantities the guarantees are stated in

- **What it does:** computes, exactly rather than by sampling, the mean of a prepared shape over one
  cycle and its mean square. Guarantees 1 and 2 are stated in these, and computing them exactly lets
  the tests assert a tolerance near the limit of the arithmetic rather than one dominated by how
  finely something was sampled.
- **Serves:** story `ST.WAVEFORM.03`. Otherwise internal. Its main consumer is the test suite, which
  is a legitimate consumer: this project prefers the verifiable to the plausible, so a capability
  that exists to make a property checkable is part of the product.
- **Takes in:** a prepared shape.
- **Gives back:** two numbers — the mean over one cycle, and the mean square.
- **True before it is used:** nothing beyond holding a prepared shape.
- **Guaranteed afterwards:** for any shape produced by `CAP.ENGINE.WAVE.PREPARE`:
  - the mean over a cycle is zero to within the bound asserted by
    `the_average_over_a_cycle_is_zero`;
  - the mean square is one to within the bound asserted by `the_loudness_is_one`.

  Both numbers live in those tests and not here, for the reason given under
  `CAP.ENGINE.WAVE.EVALUATE` above. What follows is background, marked as such.

  **Where the figures come from.** Measured on 2026-08-08 at 2.220e-15 and 7.105e-14 over 2000
  random shapes, and reproduced independently by direct numerical integration of the waveform
  itself. The bounds are those measurements with roughly an order of magnitude of margin, so that a
  test which begins to drift is caught before it fails. They are deliberately tighter than the 1e-12
  and 1e-9 the inherited design document gives, because this project has measured better ones.
- **How it fails:** it does not fail.

### CAP.ENGINE.WAVE.MORPH — morph between two shapes at constant power

- **What it does:** given two sets of control values and a position between them, gives the control
  values partway along the path from one to the other, following the path on which the guarantees
  continue to hold.
- **Serves:** stories `ST.WAVEFORM.01` — constant level while the waveform is reshaped — and
  `ST.WAVEFORM.03`.
- **Takes in:** two sets of four control values, and a blend position from 0 to 1 inclusive.
- **Gives back:** one set of four control values.
- **True before it is used:** both sets are valid control values; the blend position is in [0, 1].
- **Guaranteed afterwards:**
  - At blend position 0 the result equals the first set exactly; at 1, the second set exactly.
  - Every intermediate result, once prepared, satisfies the guarantees of
    `CAP.ENGINE.WAVE.MEASURE` to the same tolerances. Measured on 2026-08-08: 200 paths sampled
    at 21 points each gave largest deviations of 3.553e-15 and 5.151e-14, the same order as at the
    endpoints, so the path is not a weaker case than its ends.
  - The result varies continuously with the blend position, so a change of shape does not interrupt
    the sound. At the two ends, where a path could jump to the exact setting, this is asserted by
    `a_move_arrives_where_it_was_heading`, with and without the switches.
  - With the two switches (`morph_oriented`): the morph is the one above between the two
    waveforms actually played, and every point of it lands on the narrowed dials of
    `CAP.ENGINE.WAVE.FOLD` with the switches that play it; the ends are the two settings given,
    exactly, and the RMS level holds all along it. Asserted by
    `the_switches_keep_morph_and_distance_correct`.
- **What it does not guarantee.** Story `ST.WAVEFORM.01`'s fourth criterion asks that a very fast
  move produce no click, thump or gap. This capability does not deliver that, and no test here
  checks it. The guarantee above is about control values varying continuously with the blend
  position; a click is a discontinuity in the stream of samples produced over time, which is a
  different thing and belongs to whatever drives this layer sample by sample. It is delivered by
  `CAP.IO.PLAY`, and asserted by `moving_a_control_quickly_makes_no_click`; the audible half of it
  is checked by listening.
- **How it fails:** it does not fail.

### CAP.ENGINE.WAVE.TRAVEL — laying a control out so its travel is even

- **What it does:** walks a control's raw travel, measures how far the sound actually moves at each
  step, and gives back the mapping that makes those steps equal.
- **Serves:** stories `ST.WAVEFORM.02` — an even response across each control's travel — and
  `ST.WAVEFORM.03`.
- **Takes in:** which control is being laid out, and where the other three currently sit, because
  the even layout of one depends on them.
- **Gives back:** a mapping from where a person puts a handle to the raw control value it means.
- **True before it is used:** the other three controls hold valid values.
- **Guaranteed afterwards:**
  - A small movement of the handle changes the sound by about the same amount wherever the handle
    is, which is what even travel means, and what makes the ends of a control worth as much as its
    middle.
  - It is never asked for while sound is being produced. It costs a few hundred distance measurements
    and runs when a person moves something.
  - Only the controls that need it use it. Departure, Bearing and Tilt are even by arithmetic —
    each is a walk along a circle on which every point has the same RMS level — so laying them out
    would be 512 measurements each for no change. The Knot is the one that needs it.
  - The Knot's narrowed travel (`Travel::along_the_narrowed_knot`) is the same walk over the
    first half of the cycle, the Knot's part of the narrowed dials: the handle's whole sweep runs from
    the start of the cycle to its middle, the far end giving the middle exactly, and a handle position
    turned into a Knot and back returns where it was. Asserted by
    `the_narrowed_knot_ends_at_the_middle_of_the_cycle`.
- **How it fails:** it returns no error. Asked with the other three controls outside their valid
  values, it is outside its precondition, and the fault is the caller's.

### CAP.ENGINE.WAVE.DISTANCE — how far apart two shapes are

- **What it does:** gives the distance between two shapes, as the RMS difference between the two
  waveforms. This is what makes "the controls do not waste travel" a falsifiable statement rather
  than an impression.
- **Serves:** stories `ST.WAVEFORM.02` — an even response across each control's travel — and
  `ST.WAVEFORM.03`.
- **Takes in:** two sets of four control values.
- **Gives back:** one number, never negative.
- **True before it is used:** both sets are valid control values.
- **Guaranteed afterwards:**
  - It is a metric: zero exactly when the two are identical, the same in either order, and never more
    than the sum of the two legs of a path through a third shape.
  - Where the first control is the same in both, the distance equals the Euclidean distance
    between the two sets of shape controls, to within one part in 1e10. Measured on 2026-08-08: the
    largest relative error over 2000 random pairs is 3.062e-14. The bound carries four orders of
    magnitude of margin deliberately, because this guarantee is the one most likely to be weakened by
    an implementation choice, and a loose bound would hide that.
  - Where the first control differs, no such equality is claimed. The correspondence between
    control distance and waveform distance is exact only at a fixed setting of the first control, not
    across it. The inherited design document's claim is easily read as applying to all four controls;
    it does not.
  - With the two switches (`distance_oriented`, and `distance_between` for two prepared shapes):
    the distance is between the waveforms actually played, so a shape and its inversion are twice its
    RMS level apart, and a setting with switches is the same distance from another as the two settings
    over the whole travel that play them. Asserted by `the_switches_keep_morph_and_distance_correct`.
- **How it fails:** it does not fail.

### CAP.ENGINE.WAVE.SINE — the shape controls, measured from a sine

- **What it does:** gives the three shape controls a second set of coordinates, measured from the
  most sine-like waveform the layer can make, and converts between the two in both directions.
- **Why it exists.** It makes the first shape control a departure from a sine, so that the waveform
  the instrument opens with sits at one end of its travel rather than in the middle.
- **The three controls.** `Departure` is how far the waveform is from a sine. `Bearing` and `Tilt`
  are the direction it departed in: a direction in this space needs two angles, as a direction on the
  earth needs a bearing and an elevation. `Bearing` runs a whole turn and wraps; `Tilt` runs a half
  turn and does not.
- **Takes in:** either the three shape controls as the file holds them, with the Knot, or Departure,
  Bearing and Tilt, with the Knot and the direction the person already had.
- **Gives back:** the same point in the other set of coordinates.
- **True before it is used:** every value is within its control's range.
- **Guaranteed afterwards:**
  1. It is a change of coordinates and nothing else. Every point on the sphere the file's three
     shape controls reach is reachable in these, and a round trip in either direction returns what
     it was given — measured to
     within 5e-15 for points and 1.3e-11 for controls. Asserted by
     `the_controls_measured_from_a_sine_are_a_change_of_coordinates_and_nothing_more`. Settings
     that sound alike alone are 104% to 167% apart as modulators (measured on 2026-08-12), so the
     range may be narrowed only together with the two switches of `CAP.ENGINE.WAVE.ORIENT`, which
     `CAP.ENGINE.WAVE.FOLD` describes.
  2. Departure means what it is named, at both ends and in the middle: at 0 the most sine-like
     waveform the layer can make, with all its energy but rounding at the fundamental; at a half,
     no energy at the fundamental at all; at 1, the waveform at 0 exactly inverted. The bounds
     are those asserted by `departure_runs_from_the_sine_through_nothing_to_the_sine_upside_down` and
     live in that test's tolerance table; the figures 99.998% and 4.4e-16 belong there, not here.
  3. Departure is even across its whole travel, at every Knot, by the margin
     `departure_is_even_at_every_knot` asserts. It is even by arithmetic rather than by measurement:
     the waveform is linear in the point and every point has unit RMS, so a departure is a walk along
     a great circle. `CAP.ENGINE.WAVE.TRAVEL` is therefore not needed for it, which saves 512
     distance measurements every time a person moves it; the Knot, which is not even on its own, is
     still laid out by that capability.
  4. The sine it is measured from follows the Knot, swinging symmetrically about the middle by
     the angle that test records. This was chosen over a fixed point because a control named for
     something it does not measure at the ends of its range is worse than one that is harder to
     explain.
  5. A reading taken at either end of the departure gives back the direction it was given. There
     is no direction to choose at a pole, so the caller passes what the person already had. Without
     this the two direction rings would jump whenever the departure passed through an end.
- **How it fails:** it does not. Every point in range has coordinates in the other set.
- **What it deliberately does not do.** It does not change what a saved patch holds. The file keeps
  the same four numbers, and these controls are a way of reaching them, by the same method the three
  pitch bands use.
- **Serves:** stories `ST.WAVEFORM.02` and `ST.WAVEFORM.03`.

### CAP.ENGINE.WAVE.ORIENT — a shape inverted, or reversed

- **What it does:** inverts a prepared shape (Invert), reverses it in time (Reverse), or both, and
  prepares four control values with those two switches in one step.
- **Why it exists.** Every shape the four controls reach over their whole travel occurs four times:
  as itself, inverted, reversed, and both. Heard alone the four are one tone; as a modulator they are
  four sounds. The two switches are how the narrowed dials of `CAP.ENGINE.WAVE.FOLD` reach the other
  three.
- **Takes in:** a prepared shape, or four control values; and the two switches.
- **Gives back:** a prepared shape, which costs exactly what any prepared shape costs per sample: the
  switches are applied when the shape is prepared, never per sample.
- **True before it is used:** nothing beyond holding a prepared shape or valid controls.
- **Guaranteed afterwards:**
  1. Invert is exact: every sample is the original's negated, value for value; the mean is the
     original's negated and the RMS level is unchanged. Asserted by
     `the_invert_switch_turns_the_waveform_upside_down_exactly`.
  2. Reverse is the cycle read backwards: the value at a phase is the original's at one minus that
     phase, to within the bound `the_reverse_switch_reads_the_cycle_backwards` asserts. It is exact in
     its mathematics — the reversed waveform is the two-piece quintic with the join mirrored, every
     slope's sign flipped and every value and curvature kept — and equal to rounding in its
     arithmetic, because the mirrored join is rounded once. The layer's own guarantees of mean and RMS
     level hold for it to the bounds of `CAP.ENGINE.WAVE.MEASURE`.
  3. Each switch undoes itself, and the two together are one operation whichever is applied first.
- **How it fails:** it does not.
- **Serves:** stories `ST.WAVEFORM.02` and `ST.WAVEFORM.03`.

### CAP.ENGINE.WAVE.FOLD — one copy of each shape on the dials

- **What it does:** says which part of the four controls' travel holds each shape exactly once — the
  narrowed dials — and moves any setting there, with the switches that make it play what it played.
- **Where the four copies lie**, measured from the sine. Inverting a shape mirrors the Departure (it
  becomes one minus itself), turns Bearing half a turn and mirrors Tilt; the Knot stays. Reversing it
  mirrors the Knot about the middle of the cycle, runs Bearing the other way, and also mirrors the
  Departure, because a sine reversed is that sine inverted; Tilt stays. Both together leave the
  Departure where it was and mirror the Knot. Asserted, away from the two ends of the Departure where
  Bearing and Tilt mean nothing, by `each_shape_is_on_the_narrowed_dials_exactly_once`.
- **The narrowed dials**, a structural choice: the Knot over the first half of the cycle, from its
  start to its middle (`KNOT_REACH`), and the Departure over its first quarter turn, from the sine
  to the waveform with no energy at the fundamental (`DEPARTURE_REACH`); Bearing and Tilt keep their
  whole travel. The Departure's near half removes the two copies that mirror it, and the Knot's first
  half removes the third. Chosen over a half of Tilt or of Bearing, which would remove the same
  copy, because a player can see what each half means: the join early in the cycle, and a waveform no
  further from a sine than having lost its fundamental. Reverse then reaches a join in the second
  half, and Invert a waveform past that, towards the inverted sine.
- **Takes in:** four control values, and, for the form that carries them, the switches they already
  have.
- **Gives back:** four control values on the narrowed dials and the two switches; or, the other way,
  the four control values over the whole travel that play a setting with switches.
- **True before it is used:** the control values are valid.
- **Guaranteed afterwards:**
  1. Each copy of a shape is on the narrowed dials exactly once: of the four settings that sound
     alike alone, one is on them and three are not, and folding any of the four finds that one.
     Asserted by `each_shape_is_on_the_narrowed_dials_exactly_once`. On the edges of the region — the
     Knot exactly in the middle, or the Departure exactly a quarter turn — two copies meet, as on the
     edge of any region that holds one of each.
  2. What is folded plays what it played, sample for sample, heard alone, as a modulator and as
     the carrier a modulator modulates, to the bounds asserted by
     `every_setting_folds_onto_the_narrowed_dials_and_plays_the_same`; folding a setting that carries
     switches adds the switches folding needs to the ones it had, to the same bound.
  3. A setting already on the narrowed dials folds to itself, to the bit, with both switches off,
     so folding never moves a setting the dials made. Same test.
  4. The switches reach the sounds the whole travel did: each of the four switch settings plays,
     as a modulator, the copy over the whole travel it stands for, to the bound asserted by
     `the_switches_reach_the_modulator_sounds_the_whole_travel_did`, which prints the table the
     figures under `CAP.ENGINE.WAVE.SINE` come from.
- **How it fails:** it does not.
- **What it deliberately does not do.** It does not decide what a saved patch holds or when a patch
  is folded: that is `CMP.PATCH`'s and `CMP.UI.OPERATOR`'s.
- **Serves:** stories `ST.WAVEFORM.02` — an even response across each control's travel, and here no
  shape occurs twice — and `ST.WAVEFORM.03`.

## What it depends on

Nothing inside this project. The waveform layer is the bottom of the engine; every other part
depends on it and it depends on none of them.

Outside this project: `nalgebra` 0.35.0. The mathematics needs a Cholesky factorisation of
a four-by-four matrix and one back-substitution, and nothing else: about twenty lines of arithmetic on
a matrix of known constants. `nalgebra` is used for exactly that, inside `CAP.ENGINE.WAVE.PREPARE`,
with default features off. Nothing else in the layer uses it, and no numerical library of this
project's own was written. Versions checked at the public package registry by querying it rather than
recalling: nalgebra 0.35.0, ndarray 0.17.2, glam 0.33.3, approx 0.5.1.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.WAVE"
provides = [
    "CAP.ENGINE.WAVE.PREPARE",
    "CAP.ENGINE.WAVE.EVALUATE",
    "CAP.ENGINE.WAVE.MEASURE",
    "CAP.ENGINE.WAVE.MORPH",
    "CAP.ENGINE.WAVE.DISTANCE",
    "CAP.ENGINE.WAVE.SINE",
    "CAP.ENGINE.WAVE.ORIENT",
    "CAP.ENGINE.WAVE.FOLD",
    # Implemented in `wave/travel.rs` and used by the interface's dials to lay out the Knot, which is not
    # even on its own.
    "CAP.ENGINE.WAVE.TRAVEL",
]

# This component consumes no capability from any other component. Entries here would name
# another component's capabilities; a capability using one of its own component's
# capabilities is internal structure and is deliberately not modelled as a dependency.
[consumes]

[stories]
"CAP.ENGINE.WAVE.PREPARE" = ["ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.EVALUATE" = ["ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.MEASURE" = ["ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.MORPH" = ["ST.WAVEFORM.01", "ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.TRAVEL" = ["ST.WAVEFORM.02", "ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.DISTANCE" = ["ST.WAVEFORM.02", "ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.SINE" = ["ST.WAVEFORM.02", "ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.ORIENT" = ["ST.WAVEFORM.02", "ST.WAVEFORM.03"]
"CAP.ENGINE.WAVE.FOLD" = ["ST.WAVEFORM.02", "ST.WAVEFORM.03"]
```

Story `ST.WAVEFORM.03` — deterministic output — is cited by every capability, because it is a
property of all of them together, and each has to hold it for the whole to.

## How it will be tested

Every capability gets a test of itself and a test of it working with what it consumes. This component
consumes nothing, so the second kind is a test of the capabilities working with one another. All run
under the project's one verification command. Every test uses a fixed random seed so that a failure
can be reproduced exactly.

| # | What it checks | Against | Asserts |
|---|---|---|---|
| 1 | Mean over a cycle is zero | `PREPARE` + `MEASURE`, 2000 seeded shapes | at most 1e-14 |
| 2 | RMS level is one | `PREPARE` + `MEASURE`, the same 2000 shapes | within 1e-12 of 1 |
| 3 | The two above, computed a second way | direct numerical integration of the evaluated waveform, 40 shapes | agrees with tests 1 and 2 to the accuracy of the integration |
| 4 | RMS level holds all along a path | `MORPH` + `MEASURE`, 200 paths at 21 points | every point within 1e-12 |
| 5 | Distance matches control movement | `DISTANCE`, 2000 seeded pairs at fixed first control | within one part in 1e10 |
| 6 | Distance behaves as a metric | `DISTANCE`, seeded triples | zero only when identical; same in either order; the triangle inequality holds |
| 7 | The same inputs give the same result | `PREPARE`, `EVALUATE`, `MEASURE`, `DISTANCE` and `MORPH`, repeated calls | bit-for-bit identical |
| 8 | The limits of the range work | `PREPARE` at all sixteen corners of the control range, and at the exact limits of the first control | the guarantees hold there as everywhere else |
| 9 | Output stays within headroom | `EVALUATE` over a fine sweep of 1000 seeded shapes, including the ends of the first control's range where the peak is highest | always finite; magnitude at most 6.0 times the RMS level |
| 10 | The waveform is smooth | `EVALUATE` across the join and across the wrap | value, slope and curvature agree from both sides to a stated tolerance |
| 11 | A shape and its opposite are exact mirrors | `PREPARE` | difference exactly zero — an exact assertion, not a tolerance, because the map is linear |

The switches and the narrowed dials are asserted by the seven tests their capabilities name:
`the_invert_switch_turns_the_waveform_upside_down_exactly`,
`the_reverse_switch_reads_the_cycle_backwards`,
`every_setting_folds_onto_the_narrowed_dials_and_plays_the_same`,
`each_shape_is_on_the_narrowed_dials_exactly_once`,
`the_switches_reach_the_modulator_sounds_the_whole_travel_did`,
`the_switches_keep_morph_and_distance_correct` and
`the_narrowed_knot_ends_at_the_middle_of_the_cycle`, with their bounds in the module's tolerance
table. Two of them depend on the operator's own modulation as well as on the waveform.

Test 3 exists because tests 1, 2 and 4 all compute the same quantities through the same matrices. If
those matrices were wrong, all three would agree with each other and all three would be wrong. Test 3
computes the same numbers a completely different way, and is the only thing standing between a
transcription error and a suite that passes while measuring the wrong thing. It is slower than the
others, which is an acceptable price.

Two things stories ask for are not guaranteed by the tests in the table above, and this section
records where each is answered:

- No click on a fast movement (`ST.WAVEFORM.01`, criterion 4). Not addressed here, correctly; see
  the note under `CAP.ENGINE.WAVE.MORPH`. It is delivered by `CAP.IO.PLAY`, which crosses the
  change of waveform from one block to the next, and asserted by
  `moving_a_control_quickly_makes_no_click`.
- Even travel across the first control (`ST.WAVEFORM.02`, criteria 1, 3 and 4). All four
  controls are even. The three measured from the sine are even by arithmetic — each is a walk along a
  circle on which every point has the same RMS level — and the first, the Knot, is laid out by
  `CAP.ENGINE.WAVE.TRAVEL`. Measured on 2026-08-23 across five directions at three step sizes, the
  Knot changes the sound between 1.10 and 1.54 times as much in one place as another, where the
  travel without the layout gives 2.27 to 13.40;
  `the_knots_own_layout_is_even_along_the_path_a_person_travels` owns the numbers and re-measures
  them on every run.

Whether the result *sounds* good is judged by listening, and is a known blind spot of the tests
wherever the listening checks do not yet cover it.

## What is deliberately not here

- **A numerical library of this project's own.** The one factorisation the layer needs comes from
  `nalgebra`; see *What it depends on*.
- **How the four controls map to a person's four sliders.** The layer takes four numbers from 0 to 1
  and says nothing about how a slider's travel maps onto them. That mapping — including whether to
  restrict the first control's range, which is a musical choice and not a numerical one (see
  `CAP.ENGINE.WAVE.PREPARE`) — belongs to the interface, where it can be tuned by ear.
- **More than one interior point.** The design allows the cycle to be divided into more pieces, giving
  more controls and more elaborate shapes. This layer is the smallest size. More pieces bring a real
  difficulty the smallest size does not have — the description has to vary smoothly as the points
  move, and the obvious construction does not — described in section 2.7 of the inherited design
  document.
- **Anything about oversampling or aliasing.** That is `CMP.ENGINE.RENDER`.
- **The parameter-learning network** of the inherited design document (its section 6). Not this
  project's work.
