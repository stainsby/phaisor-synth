# ST.WAVEFORM.02 — An even response across each control's travel

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R4

## The story

As a sound designer, I want equal movements of a control to change the sound equally across its
travel, so that I can find a sound by feel.

## How the person interacts

They set all the waveform controls to some starting position and listen. They then move one control
by a small amount, listen, move it by the same amount again, listen, and repeat across its whole
travel. They are judging whether each step changes the sound by a comparable amount, or whether some
regions crawl while others leap.

The same series of steps can also be taken from a test that drives the engine directly, with the
difference between one step and the next measured rather than heard.

## Acceptance criteria

1. **Given** a control set anywhere in its travel, **when** it is moved by a small fixed amount,
   **then** the resulting change in the sound is about the same size as the change produced by
   moving it by that same amount from anywhere else in its travel.
2. **Given** the whole travel of a control is stepped through in equal steps, **when** the change
   produced by each step is measured, **then** no step produces no change at all: there is no dead
   region.
3. **Given** two different positions of a control, **when** they produce sounds that are the same
   distance apart as another two positions, **then** the two pairs of positions are also the same
   distance apart on the control. Distance on the control and distance in the sound correspond.
4. **Given** a control is at either extreme of its travel, **when** it is moved inward by a small
   amount, **then** that move changes the sound by a comparable amount to a move in the middle. The
   ends are not wasted travel.

## How this could be checked by machine

Criteria 1 to 4 can all be checked by machine, once "the change in the sound" is fixed as a number.
This project measures it as the RMS difference between two waveforms, which is a defensible and
repeatable proxy for how different two tones are.

Its limit, labelled as this project labels every unmeasured claim: that measure is not the same as
how different two tones sound. Two tones can be far apart by this measure and similar to the ear, or
the reverse. A machine can confirm that the controls are evenly spaced by the measure, which is what
makes these criteria falsifiable and worth writing, but whether they feel evenly spaced to a person
is a listening judgement, checked by listening. The design document
`docs/reference/neo-dx7-design-v0.2.md` states that its own evidence for the control spacing is
weak: one setting, one measure, no listening test. This story is meant to close that gap, not to
hide it.
