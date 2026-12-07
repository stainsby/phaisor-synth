# ST.TONE.06 — Exponential envelope decay

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R9

## The story

As a sound designer, I want a note's decay to fall fast at first and then slower and slower, so that
I can build a piano, guitar or bell.

A decay that is linear in amplitude, falling by the same amount every second, cannot do this. Real
struck notes lose the same fraction of their level every second — half, then half of what is left,
then half again — which is a straight line in decibels and sounds like a fast drop followed by a long
tail, the shape the ear recognises as a struck note. The difference is not subtle, and no setting of
a linear decay imitates it. The DX7's decays are of the second kind: figures in
`docs/reference/dx7-envelope-rates.md`.

## How the person interacts

They sit at the screen with the instrument running. For each operator they set four levels the
envelope passes through and four rates at which it travels to each, which is how DX7 patches
describe their envelopes, and therefore how every patch written for the DX7 already describes
itself.

They change one and play a note, and hear the difference immediately. They see the envelope drawn as
a graph, and the graph shows the curve rather than straightening it.

## Acceptance criteria

1. **Given** an operator envelope set to decay, **when** the sound designer plays a note and listens
   to the decay, **then** the level falls by the same fraction in each equal stretch of time —
   halving, then halving again — rather than by the same amount.
2. **Given** the four levels and four rates of a DX7 patch, **when** the sound designer loads that
   patch and plays a note, **then** the shape of the envelope matches what the DX7 produces from the
   same numbers, to a stated tolerance.
   - The bar is measurement against the reference renderer, not judgement by ear.
3. **Given** any of the four rates, **when** the sound designer moves it from one end of its travel
   to the other, **then** every part of the travel changes something audible: no stretch does
   nothing.
4. **Given** a sound designer building a piano-like patch, **when** they set a fast attack and a long
   decay, **then** the result is recognisable as a struck instrument rather than as a fading ramp. —
   **blocked on: a listening test.**
   - This is the criterion the story exists for, and no measurement stands in for it; criterion 2
     makes the numbers right, and only a person can say whether the result is what was asked for.
5. **Given** a note is sounding, **when** the sound designer changes any of the eight parameters
   while it sounds, **then** the note does not click, jump in level, or stop.
6. **Given** the fastest rates the DX7 offers, **when** the sound designer uses them, **then** the
   instrument plays them at its own 3 ms floor and states that it is doing so, rather than moving
   faster than the floor.
   - DX7 rate settings above about 76 ask for movement faster than that floor, which is the point,
     set by listening, at which a change starts to click. The floor takes precedence. The cost is
     confined to the extreme end of one control: imported patches with very fast attacks are
     slightly softer than the original, and nothing clicks. The floor may be revisited by listening.
7. **Given** a patch file that describes its envelopes in a form this version does not read,
   **when** the sound designer loads it, **then** the instrument says plainly that it cannot read it
   and why. It must never load it silently wrong: this is the unwanted case.

## How this could be checked by machine

Criteria 1, 2, 3, 5 and 7 can be checked by machine in full.

Criterion 1 is checked by rendering a decay and confirming that the level, in decibels, falls in a
straight line, the same test that established the DX7 behaves this way. It is a strong test: a
linear decay fails it by a wide margin rather than marginally.

Criterion 2 is checked against the reference renderer directly, patch by patch, over the whole range
of rates and levels. The measurement it compares against already exists.

Criterion 3 is a sweep across each of the eight parameters comparing neighbours. Criterion 5 is a
render with a parameter changed part-way through, examined for a step. Criterion 7 is a load of a
patch file in such a form, confirming a plain refusal rather than a silent misreading.

Criteria 4 and 6 cannot be checked by machine and are judged by a person: criterion 4 because it
is about whether a patch is convincing, and criterion 6 because it is a matter of judgement rather
than a measurement.

## What this story does not ask for

It does not change what the sound designer is trying to achieve; that is `ST.TONE.04`.
