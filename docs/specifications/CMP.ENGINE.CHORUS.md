> Source template: docs/templates/specification.template.md

# CMP.ENGINE.CHORUS — chorus on the instrument's output

- **Identifier:** CMP.ENGINE.CHORUS
- **Parent:** CMP.ENGINE
- **Sub-components:** none
- **User-facing:** no. It is audible only through `CMP.IO`; the control that sets it belongs to
  `CMP.UI`.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-12-07, past the end of a shorter first buffer the second is silenced; edition 2, 2026-11-06, a block arriving with two channels |
| Implemented | complete, in `crates/engine/src/chorus.rs` |
| Tested | complete — eight unit tests, six integration tests in `CMP.IO`, and one cost measurement |

**Current edition:** 3

## What it is

A chorus on the instrument's summed output, bypassed by default. It is modelled on the Juno-106's
chorus, must cost little CPU, and runs before the reverb.

Two modulated delay lines, one per channel, are swept in opposite directions and summed with the dry
signal. A swept delay shifts pitch in proportion to its rate of change, so each copy drifts
alternately sharp and flat around the dry signal, and the sum is heard as an ensemble rather than a
single voice.

The two channels make the effect wide rather than only thick. Summed to mono, the two copies
partially cancel, which is why a Juno-106 sounds thin through a mono desk and wide through two
loudspeakers.

The chorus is one of three stages that can produce a second channel: keyboard spread before it, and
the stereo reverb after it. With all three off the instrument produces a single channel.

## What drives it

`CMP.IO` calls it once per block, after the master gain and before the reverb. That order is
deliberate.

## What the person will see

This section is kept although the component is not user-facing, which departs from the template, so
that the controls' location is stated. `CMP.ENGINE.REVERB` and `CMP.ENGINE.LFO` depart in the same
way.

A three-position control on the global settings pane, beside the reverb: off, I and II. There is no
rate or depth control, because the Juno-106 has none; it has two buttons. Off is the default.

A saved patch naming a setting that no longer exists falls back to off, as every other unusable value
on this path does.

## Constraints it must hold under

- Off is bypass, bit for bit. The block is not touched, no second channel is produced, and the
  signal path is exactly what it is without this component. This is `ST.PLAY.18`'s first criterion,
  and it protects every saved patch.
- It runs on the audio thread and is allocation-free. Both delay lines are allocated once, sized
  for the longest delay any setting uses at the granted sample rate.
  `producing_samples_asks_for_no_memory`, in `CMP.ENGINE.RENDER`, counts allocations through both
  ways of applying it and requires none.
- Nothing steps. A change of setting moves the delay, and switching off removes the copy. Both
  are ramped over about 20 ms, because both click otherwise: without the ramp a change measured a
  step of 1.13, against at most about 0.06 for the signal itself.
- It must not raise the peak above the dry signal. The copy is summed and the pair scaled by
  `1 / (1 + copy gain)`, so the worst case, the two in phase, cannot exceed the dry peak. The cost:
  the chorused signal peaks about 3 dB below the dry one, because a partially cancelling copy lowers
  the mean as well as capping the peak. The scale ramps with the copy, so engaging the chorus does not
  step the level.
- No setting may shift pitch further than a chorus should. Pitch shift is sweep depth times
  modulation rate, so the faster setting has the smaller sweep. The sweep is a triangle, so I shifts
  about 3 cents and II about 10, against a bound of a quarter of a semitone. The test bounds the
  shift with the steeper slope of a sine sweep, about 5 and 16 cents, which is conservative.
- It must be cheap. Measured at most 1.02 times the cost of an
  unchorused block at the cheapest oversampling setting with sixteen notes sounding, and within
  measurement noise at every other setting.
- Switching off flushes the delay lines, so engaging the chorus again does not play back what was
  in them. The reverb holds the same constraint for the same reason.

## Capabilities it owns

### CAP.ENGINE.CHORUS.APPLY — produce two chorused channels

- **What it does:** takes a block of the summed signal and a second buffer, and fills both with the
  dry signal and its two modulated copies; or takes two channels already formed and choruses each from
  its own input. Bypassed, it writes to neither.
- **Serves:** `ST.PLAY.18`, and `ST.PLAY.26` by keeping the spread under the chorus.
- **Takes in:** the block, a buffer for the right channel, and the setting.
- **Gives back:** whether a right channel was produced. False means there is none, not that it is
  silent, so whatever writes to the audio device behaves exactly as it does without the chorus.
- **True before it is used:** nothing.
- **Guaranteed afterwards**, each postcondition naming the test that asserts it:
  - Bypassed and settled, neither buffer is written —
    `off_the_chorus_changes_nothing_at_all`.
  - Engaged, a steady note gains amplitude modulation —
    `turned_on_a_steady_note_gains_movement`, at every setting.
  - The two channels differ — `the_two_sides_are_not_the_same`, at every setting. This is what
    distinguishes the effect from amplitude modulation.
  - No change of setting steps the signal —
    `switching_between_settings_makes_no_click`, measured as the largest sample-to-sample step
    across a run that changes setting every block.
  - Switching off flushes the delay lines — `switching_off_empties_the_delays`: once the copy has
    faded out it no longer touches the block, and silence in gives silence out.
  - A block arriving with two channels is chorused channel by channel: each channel's delay is fed
    that channel's own input, two equal channels give bit for bit what one channel gives, and off and
    faded out neither channel is touched — `two_sides_are_each_chorused_from_their_own`. This is the
    second entry point, `apply_to_both`; the first takes one channel and copies it to both before the
    same work.
  - Every setting has a number, 0 for off, 1 for I and 2 for II, converted both ways by `TryFrom<u8>`
    and `From<ChorusMode> for u8`, and a number past the end is refused rather than taken as another
    setting — `every_setting_is_reachable_by_its_place`. A caller reading a stored or handed-over
    number takes a refused one as off.
  - No setting shifts pitch by more than a quarter of a semitone —
    `no_setting_moves_the_pitch_further_than_a_chorus_should`. The test checks the arithmetic on
    sweep and rate rather than measuring the output, because that arithmetic is what nothing else
    checks.
- **How it fails:** it does not. Where the two buffers differ in length, the chorus is applied as
  far as the shorter goes. Past that point `apply`'s right-channel buffer is filled with silence, so
  a caller never hears stale samples; any other remainder holds the signal as it stood. Nothing in
  the instrument passes buffers of unequal length, and no test asserts this.

## What it depends on

Nothing outside this crate. There is no reference implementation to measure against and there
cannot be one: the reference instrument has no chorus, and the Juno-106 is not a program. Every
parameter here is chosen rather than measured, and judged by listening.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.CHORUS"
provides = [
    "CAP.ENGINE.CHORUS.APPLY",
]

[consumes]

[stories]
"CAP.ENGINE.CHORUS.APPLY" = ["ST.PLAY.18", "ST.PLAY.26"]
```

## How it will be tested

Every postcondition above names a unit test in `crates/engine/src/chorus/tests.rs`.

Six further tests live in `CMP.IO`, because they cover both components: that the chorus does not
raise the peak, that the bypassed signal path is unchanged, that engaging it produces two channels,
that engaging it after startup still choruses, that it survives the handover to the audio thread,
and what it costs. A seventh, `spread_and_the_chorus_together_keep_both`, checks that keyboard
spread is kept under the chorus.

## What is deliberately not here

- **No rate or depth control.** The Juno-106 has none, and this chorus is modelled on it. Adding them
  would make a different effect under the same name.
- **No feedback.** A chorus with its output fed back is a flanger, which no story asks for.
- **No measurement against a reference.** There is nothing to measure against. This is stated so
  that the absence of the comparison every other part of the engine has is not read as an oversight.
- **No mono fold-down.** A single-channel device is given the left channel alone rather than the sum,
  because summing cancels the effect. With keyboard spread on, that left channel leans towards the low
  keys by as much as the spread places them; this is `CMP.IO`'s rule and is stated there.
