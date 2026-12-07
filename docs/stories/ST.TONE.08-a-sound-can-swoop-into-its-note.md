# ST.TONE.08 — Pitch envelope

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R10

## The story

As a sound designer, I want a patch's pitch to move over the course of a note, so that I can make
patches that arrive rather than simply start.

The movement can be a fall into pitch, a rise away from it, or a bend and settle. It is what makes a
struck bell, a plucked string, a drum or a siren.

A note whose pitch is fixed for its whole duration sounds switched on. Almost everything that is
struck or plucked moves in pitch as it settles, and the ear reads that movement as the sound being
hit rather than merely sounded. Without it, a bell is a chime and a drum is a thud at a pitch.

Roughly one DX7 patch in seven uses a pitch envelope, and those are disproportionately the bells,
the percussion and the sound effects: the patches a listener notices are wrong.

## How the person interacts

They have a patch. Alongside each operator's parameters, and alongside the LFO, there is one pitch
envelope that belongs to the whole patch. They set its four levels and its four rates.

The pitch begins at Level 4, travels to Level 1, then Level 2, then Level 3, and holds there for as
long as the key is held. When the key is released it travels from wherever it has reached back to
Level 4. Each segment is at a constant rate and stops on arrival rather than overshooting.

The middle setting of a level means no pitch shift, so a patch whose four levels are all at the
middle has a pitch that does not move, which is what almost every patch is. Above the middle is
higher and below is lower, and the range reaches several octaves either way, far enough to be an
effect rather than an expression.

Fixed-frequency operators do not move with it. An operator set to a fixed frequency stays there,
because the point of fixing it is to hold it still.

These controls appear in the Patch panel, in its Pitch envelope group, in the same panel as the LFO.
They are dials, like every other control in the instrument.

## Acceptance criteria

1. **Given** a patch whose four pitch envelope levels are all at the middle setting, **when** the
   player plays any note, **then** the output is exactly what the same patch gives with no pitch
   envelope: not similar to it, but the same.
2. **Given** a patch whose Level 4 is set well above the middle and whose Levels 1 to 3 are at the
   middle, **when** the player plays a note and holds it, **then** the note begins above the key
   played and falls to the pitch of the key, arriving and staying there.
3. **Given** a patch whose pitch envelope is set to move slowly, **when** the player releases the key
   before the envelope has finished, **then** the pitch turns and travels back from wherever it had
   reached, rather than first jumping to where it was heading.
4. **Given** a patch with one fixed-frequency operator and a pitch envelope set on the whole patch,
   **when** the player plays a note, **then** the fixed-frequency operator sounds at exactly its
   fixed frequency throughout, while the rest of the patch moves.
5. **Given** a DX7 patch whose pitch moves, **when** the player plays it, **then** it moves as it
   does on the DX7, within the distance the whole-library comparison reports — **blocked on: whether
   that comparison matches what a listener hears, settled by a listening test.**
6. **Given** the pitch envelope controls on screen, **when** the sound designer changes any of the
   eight, **then** what they hear changes accordingly, and the setting survives saving the patch and
   loading it back.
7. **Given** a note already sounding, **when** the sound designer moves any of the eight controls,
   **then** the sound changes without a click or a jump.
8. **Given** the Pitch envelope group's All Ops switch, on by default, **when** the sound designer
   turns it off, **then** each operator has its own pitch envelope, set with the same eight controls
   for the selected operator, and nothing sounds different until one is changed; **when** they turn
   it back on, **then** every operator takes the selected operator's envelope. An operator's own
   envelope moves it even at a fixed frequency.

## How this could be checked by machine

Criteria 1 to 4 can be checked by machine entirely, and are: rendering a note is a pure calculation
here, so a test can render with and without the pitch envelope and compare, measure the pitch at
chosen moments, and release a key part-way and check where the pitch goes.

Criterion 5 is measured by machine — the whole-library comparison renders every patch in the
collection of 41 DX7 banks (1,312 patches) against the reference renderer and reports the distance
— but what that distance means has never been checked against a listener. That half is blocked,
and it is a question for a listening test rather than a gap in the tooling.

Criteria 6 and 7 need the interface driven unattended, which this project can do: the interface is
started on a virtual display, the controls are moved, and what it produces is captured and checked.
Criterion 7's click is measurable — a click is a step in the samples — and is checked as the volume
control's own smoothing is.
