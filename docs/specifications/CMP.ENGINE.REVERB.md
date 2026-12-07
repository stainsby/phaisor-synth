> Source template: docs/templates/specification.template.md

# CMP.ENGINE.REVERB — reverb on the instrument's output

- **Identifier:** CMP.ENGINE.REVERB
- **Parent:** CMP.ENGINE
- **Sub-components:** none
- **User-facing:** no. It is audible only through `CMP.IO`; the controls that set it belong to
  `CMP.UI`.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-12-01, an output peak limiter in `CMP.IO` keeps the output inside full scale |
| Implemented | complete, in `crates/engine/` |
| Tested | complete — fourteen unit tests, and two integration tests in `CMP.IO` that render a note through the audio path with the reverb bypassed and engaged and compare the output |

**Current edition:** 3

## What it is

A Schroeder–Moorer reverb on the instrument's summed output, bypassed by default. It does not belong
to a patch. The dry signal is preserved and the reverb is summed with it.

Eight parallel comb filters, each with a feedback gain and a one-pole lowpass in its feedback path,
feed four allpass stages in series. The lowpass is the damping; the allpass stages diffuse the
reflections. They are Freeverb's, which are not true allpass filters: each colours the magnitude
response, between 1 and 5/3 at the feedback used. The delay lengths, the allpass feedback gain of
0.5 and the damping coefficient are fixed; the comb feedback gain is set by Room size, from 0.70 to
0.98.

Each reverberator has Freeverb's eight comb filters, of 1116, 1188, 1277, 1356, 1422, 1491, 1557
and 1617 samples, and four allpass filters, of 556, 441, 341 and 225 samples. Stereo uses four
reverberators. The left channel goes through the left reverberator. The right
channel goes through three: one with the left reverberator's own delays; one whose delays are each
23 samples longer, about 0.52 ms (Freeverb's stereo spread), which decorrelates its tail while
keeping the decay and colour; and one whose comb delays are moved, in that order, by −61, +79, −23,
+113, −97, +41, −71 and +53 samples and whose allpass delays by −37, +59, −27 and +43 samples,
which changes the echo pattern itself rather than delaying it. Every delay and offset here is in
samples at 44.1 kHz, scaled to the sample rate in use. Width crossfades from the first to the second
over its lower half and from the second to the third over its upper half. The third reverberator's
delays were chosen by measurement among five candidate sets: with a full-scale note held at the
largest room size, at eight pitches from A2 to C5, the most it adds to the peak is 0.45 of full
scale, against 0.84 through the left reverberator.
With the chorus and keyboard spread off, `CMP.IO` feeds both channels the same signal.

It is implemented here rather than taken from a dependency. The project takes numerical and
linear-algebra code from existing Rust crates, and a reverb is neither: it is a synthesis feature,
which is what this project builds.

## What drives it

`CMP.IO` calls it once per block, after the voices are summed and the master gain is applied. It
holds no clock and is never self-driven.

## What the person will see

This section is kept although the component is not user-facing, which departs from the template, so
that it says nothing here is drawn and where the controls are. `CMP.ENGINE.LFO` departs in the same
way.

Nothing of this component directly. Three dials on the global settings pane — wet mix, room size and
width — belong to `CMP.UI`.

## Constraints it must hold under

- It runs on the audio thread: allocation-free, lock-free, and with no operation that can fail.
  `producing_samples_asks_for_no_memory`, in `CMP.ENGINE.RENDER`, counts allocations through
  the stereo reverb and requires none.
- A wet mix of zero is bypass, not attenuation. At the default setting the block is returned
  untouched, bit for bit, with no arithmetic performed on it. This makes the default free, and keeps
  every patch's output, while the reverb is off, bit for bit what it is without a reverb.
- Three parameters and no more: the reverb is deliberately basic. Width is self-contained, so that
  it can be removed without touching the rest. Damping, diffusion, the input gain into the comb
  bank, and the comb and allpass tunings are fixed in the component. Width opens at a half,
  the moderate width, and a saved reverb setting without a width is given it.

## Capabilities it owns

### CAP.ENGINE.REVERB.APPLY — apply the reverb to a block

- **What it does:** sums the reverb's output into a block of the instrument's two channels, in
  place, through the stereo reverb.
- **Serves:** `ST.PLAY.07`, and `ST.PLAY.26` through the stereo reverb.
- **Takes in:** the two channels; the parameters as at the end of the previous block, and as at the
  end of this one.
- **Gives back:** nothing. The two channels are modified in place.
- **True before it is used:** nothing that the parameters' type does not already hold: the wet mix,
  room size and width are each held within 0 to 1 by their type. The conversions from a plain
  number accept any number, NaN and infinity included: each is clamped, a wet mix that is not a real
  number is bypass, a room size that is not one is the middle of the range, and a width that is not
  one is the opening width.
- **Guaranteed afterwards**, each postcondition naming the test that asserts it:
  - At a wet mix of zero both channels are returned unmodified, bit for bit —
    `nothing_is_changed_while_it_is_off`. The default setting rests on this postcondition, so it is
    the strongest here.
  - Above zero the reverb is audible and the dry signal is preserved —
    `turned_on_it_is_heard_and_the_instrument_is_still_under_it`. Samples earlier than the shortest
    comb delay are unchanged, because the reverb is summed with the dry signal rather than replacing
    it.
  - The delay lines retain no state across a bypass —
    `a_room_that_is_switched_off_does_not_come_back_ringing`. While the wet mix is zero the lines are
    not advanced, so raising it does not release a stale buffer as a burst.
  - The wet mix is ramped across the block rather than stepped at its boundary —
    `the_amount_is_eased_across_the_block`, within the click bound.
  - The peak gain the reverb adds is bounded —
    `the_room_adds_no_more_than_its_stated_share`, at the figure in the component's tolerance table,
    measured on a full-scale 220 Hz sine; and at every key of an 88-key keyboard, at a larger figure
    in the same table, by `the_room_adds_no_more_than_its_stated_share_at_any_key`. A held note near
    a comb filter's resonance builds far higher than one between them.
  - At a width of zero the two channels are identical and each is the mono reverb, bit for bit —
    `at_no_width_the_two_sides_are_the_one_room`.
  - The two channels' tails differ more as the width grows: fed the same signal, their interaural
    cross-correlation (the largest correlation over a millisecond of lag either way) falls at every
    step from zero to one and is lowest at one, where it is within the bound in the tolerance table,
    measured on a noise burst at three room sizes — `the_two_sides_of_the_room_differ`.
  - At every width the two tails summed and halved are never louder than one reverberator's
    tail, in RMS and in peak, and at full width the peak is within the tolerance table's tighter
    bound — `the_two_sides_together_are_no_louder_than_one`. A mono fold-down of the stereo reverb is
    therefore never louder than the mono reverb.
  - The width is ramped across the block, so moving it makes no click —
    `moving_the_width_makes_no_click`.
  - The left reverberator has the mono reverberator's delays, delay for delay —
    `the_left_room_is_the_room_it_always_was` — and the peak bound on what a reverberator adds is
    asserted for each of the four.
  - The impulse response is independent of sample rate —
    `the_room_is_the_same_size_whatever_the_device_runs_at`.
  - A non-finite parameter is treated as bypass —
    `a_setting_that_is_not_a_number_becomes_off`.
- **How it fails:** it cannot. There is no input it rejects and no state that yields an error.

**Headroom.** The reverb's output can exceed full scale: at its largest wet mix and room size it
adds several times full scale to a held note at a resonant pitch, at the figure in the tolerance
table. What the device receives is held inside full scale by `CMP.IO`'s output peak limiter. At the
default settings the reverb is bypassed and adds nothing.

## What it depends on

`CMP.ENGINE.RENDER`, for the granted sample rate, which the delay lines are sized from. It consumes
no capability: a sample rate is a value, not a behaviour.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.REVERB"
provides = [
    "CAP.ENGINE.REVERB.APPLY",
]

[consumes]

[stories]
"CAP.ENGINE.REVERB.APPLY" = ["ST.PLAY.07", "ST.PLAY.26"]
```

## How it will be tested

Every postcondition above names a test in `crates/engine/src/reverb/tests.rs`, and each compares
output samples rather than reading a parameter back, because a parameter can reach the audio path and
change nothing audible while every test passes.

Two integration tests live in `CMP.IO`, because they cover both components: a note is rendered
through the audio path with the reverb bypassed and engaged, and the output compared; and
`the_room_through_the_sound_path_is_stereo_and_no_louder_in_mono` checks that the reverb produces two
channels, identical at zero width, whose tails differ more as the width grows and whose mono sum is
never louder than one reverberator. A reverb that worked in isolation and was never called would pass
every test in this component.

## What is deliberately not here

- **Damping, diffusion and pre-delay as controls.** The reverb is basic by design, and three
  controls are that constraint (see *Constraints it must hold under*). One would be added if a story
  asked for it.
- **A reverb per patch.** The reverb belongs to the instrument, not to a patch, so it is not saved
  with a patch. A story asking for a patch to carry its own reverb would change that.
