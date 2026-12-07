# ST.PATCH.03 — Editing every DX7 parameter an imported patch uses

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R12

## The story

As a sound designer, I want to edit every parameter the patches I import use, so that an imported
patch is a starting point rather than a fixed thing.

Four DX7 parameters, forty-three controls in all, are the subject of this story: key velocity
sensitivity, transpose, detune and keyboard level scaling. The table under *The four parameters*
below shows how much of the DX7 factory library uses each. The full catalogue is
`docs/reference/dx7-parameter-coverage.md`.

## How the person interacts

They sit at the screen with the instrument running, having imported a patch or built one from
nothing. Each of the four parameters is reached where its subject already is, so nothing new has to
be found.

**Velocity sensitivity.** They select an operator and set its velocity sensitivity, an integer from
0 to 7, in the operator's keyboard scaling group. At 0 the operator sounds the same at every
velocity. They play a key softly and then hard and hear the difference in timbre, not only in the
level the instrument already varies with velocity. Velocity sensitivity only attenuates: at the
highest velocity the operator plays at its Level, whatever the setting.

**Transpose.** They set the patch's transpose in semitones, two octaves either way. It reads as a
musical interval, such as an octave down, rather than as minus twelve. They play the same key before
and after and hear the patch move. Fixed-frequency operators do not move, because they ignore the
key played.

**Detune.** Detune has a control of its own, separate from the frequency ratio control. The
frequency ratio control keeps its three bands unchanged: coarse ratio, fine ratio, and an offset of
up to 25 cents either way that is the same at every key. Detune is the DX7's own: fifteen positions
from fully flat to fully sharp. Unlike the cents band, its offset in cents shrinks as the key rises,
which is why the two cannot share a control. Two operators detuned by equal amounts either side of
centre beat against each other, which is what the parameter exists for, and the designer hears the
beating as soon as they move the control.

A fixed-frequency operator also has detune, and it behaves differently there: it raises the
frequency only, by the same amount at every pitch, so the lower half of the range does nothing. All
fifteen positions are still shown, because an imported patch may carry one of the lower ones and the
designer should be able to see what it carries; the control dims and says in words that it has no
effect on that operator.

**Keyboard level scaling.** They select an operator. Its keyboard scaling group shows a graph with
the keyboard along the horizontal axis, the operator's output level on the vertical axis, and a line
across it. One point on the line is the break point, which they can move. On each side of it a depth
from none to full sets how far the level changes, and one of four curves sets how it gets there:
linear up, linear down, exponential up, exponential down. The graph redraws as any of the five
parameters changes, so the whole setting reads as one picture rather than five numbers. They play a
low key and a high key and hear the operator's level change across the keyboard as the graph shows.

For all four, they play a key immediately after changing the parameter and hear the change, without
saving, reloading, or stopping and starting.

## Acceptance criteria

1. **Given** an operator whose velocity sensitivity is 0, **when** the sound designer raises it and
   plays the same key softly and then hard, **then** the two notes differ measurably in timbre and
   not only in level.
2. **Given** velocity sensitivity above 0, **when** the sound designer plays the key at the highest
   velocity, **then** the operator's output is its Level, the same at every setting, and a softer
   note is quieter than a harder one.
   - Velocity sensitivity only attenuates, and Level is the operator's highest output. On the DX7 a
     velocity above about 100 adds level, up to 5.3 dB at the highest sensitivity; an imported
     patch's Level is raised by that amount, so it plays as it did on the DX7 at every velocity.
3. **Given** a patch with no transpose, **when** the sound designer transposes it down an octave and
   plays the same key, **then** the patch sounds an octave lower, and any fixed-frequency operator is
   unmoved.
4. **Given** a patch with a transpose set, **when** the sound designer looks at the transpose
   control, **then** the transpose is shown in terms a musician uses, not as a raw number.
5. **Given** two operators of a patch at the same frequency ratio, **when** the sound designer
   detunes one up and the other down by the same amount, **then** the two beat against each other
   at a rate that matches the DX7's for that setting, at every key.
6. **Given** a fixed-frequency operator, **when** the sound designer looks at it, **then** the detune
   control is shown for it as well, because detune shifts a fixed-frequency operator too — upward
   only, by the same amount at every pitch; the control says plainly that its lower half does nothing
   on such an operator while still offering it, so a patch imported with the lower half set still
   shows what it carries; and the frequency ratio control's three bands are unchanged, in both what
   they do and what they read.
7. **Given** an operator with no keyboard level scaling, **when** the sound designer sets a break
   point, a depth on one side and a curve, **then** the graph shows the line they describe, and two
   keys either side of the break point produce measurably different output levels in the direction
   the graph shows.
8. **Given** each of the four curves in turn, **when** the sound designer chooses it, **then** the
   output level measured at three keys either side of the break point follows that curve and not
   another.
9. **Given** a DX7 patch that uses any of these parameters, **when** the sound designer imports it
   and looks at the operator that uses it, **then** every control shows the value the patch actually
   carries, not a default.
10. **Given** a note is sounding, **when** the sound designer changes any of these parameters while
    it sounds, **then** the note does not click, jump in level, or stop.
11. **Given** any of these parameters has been changed, **when** the sound designer saves the patch
    and loads it back, **then** the value they left is the value they get.
12. **Given** the whole DX7 parameter list, **when** anyone asks which parameters can be seen and
    edited on screen, **then** a test answers it from the interface itself rather than from a
    document maintained by hand.

## How this could be checked by machine

All twelve criteria can be checked by machine, and none of them needs a person.

Criteria 1, 2, 3, 5, 7 and 8 are checked by rendering the same patch twice and comparing the
samples: for timbre, by measuring the level of the partials present; for pitch, by measuring the
frequency; for beating, by measuring the rate at which the combined level rises and falls. These
criteria matter most, because they are the only ones written in terms of what is heard rather than
what is displayed. A test that a value reaches the engine is not accepted as a test that it is
heard.

Criteria 4, 6 and 9 are checked by driving the running interface unattended and reading the controls
back. Criterion 6 needs the count of bands shown, not their appearance, so it does not depend on
comparing images.

Criterion 10 is a render with the parameter changed part-way through, examined for a step. Criterion
11 is a save and a reload with the parameters compared.

Criterion 12 is checked against the catalogue's two screen columns. A machine check compares the
catalogue's Editable column with the parameters the interface's setting commands change, as the
check lists them, and checks that the Shown and Editable totals are the sums of their rows. It
does not check what is drawn on screen, so no row's Shown entry is checked; only the Shown totals
are, as sums.

## What this story does not ask for

It does not cover oscillator sync, which is the subject of `ST.TONE.09`.

It does not change what any of these parameters does. It asks only that each can be seen and edited.

## The four parameters

| Parameter | Controls | Share of the DX7 factory library that uses it |
|---|---|---|
| Key velocity sensitivity | one per operator, six | 51.9% of factory operators |
| Transpose | one per patch | 36.7% of factory patches |
| Detune | one per operator, six | 35.7% of factory operators |
| Keyboard level scaling: break point, two depths, two curves | five per operator, thirty | 27.9% of factory operators |

Detune on a fixed-frequency operator is covered by criterion 6. The DX7 shifts such an operator by
under a cent a step, which sounds negligible; the steps accumulate to 6.74 cents, which beats
audibly.
