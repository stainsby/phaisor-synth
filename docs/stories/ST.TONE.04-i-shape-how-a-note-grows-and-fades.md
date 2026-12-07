# ST.TONE.04 — Editing each operator's envelope

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R5

## The story

As a sound designer, I want to shape how each operator's level rises, holds and dies away, so that I
can build plucked, struck and swelling patches.

## How the person interacts

They sit at the screen with the instrument running. Each operator has an envelope of four rates and
four levels, as on the DX7: Rate 1 is the attack towards Level 1, Rates 2 and 3 lead on to Level 3,
the sustain level, and Rate 4 is the release towards Level 4 once the key is released. They change
one of these and play a note, from the keyboard or from the screen, and hear the difference
immediately, without restarting anything.

They see the envelope drawn as a graph, as the waveform is, so that they are not working blind.

## Acceptance criteria

1. **Given** a patch whose operators all have a slow attack, **when** the sound designer sets one
   operator's attack as fast as the controls allow and plays a note, **then** that operator reaches
   its full level measurably sooner than before.
2. **Given** any envelope settings, **when** the sound designer plays the same note twice with
   nothing changed in between, **then** the two notes are identical.
3. **Given** an envelope has been set, **when** the sound designer looks at its graph, **then** the
   graph matches what is heard: the point at which the drawn line peaks is the point at which the
   note is loudest, and the point at which it reaches zero is the point at which the note falls
   silent. The graph does not move while the sound designer plays: it shows the envelope as set, and
   changes only when a control does. With rate scaling set, higher keys run the envelope faster than
   drawn.
4. **Given** the sound designer moves any one of the envelope controls slowly across its whole
   travel, **when** they listen at each point, **then** every part of the travel changes something:
   no stretch of the control does nothing at all.
5. **Given** a note is sounding, **when** the sound designer changes an envelope control while it
   sounds, **then** the note does not click, jump in level, or stop. This is the unwanted case: a
   control that can only be changed safely between notes is not usable while designing a patch.
6. **Given** the shortest and longest settings the controls allow, **when** the sound designer uses
   them, **then** they span at least the range the DX7 offers: fast enough for a percussive patch at
   one end, slow enough for a patch that swells in at the other.
   - The range is the DX7's, not one settled by ear. It is a measurement recorded in the tolerance
     table of the component that asserts it, not here.
7. **Given** the Envelope group's All Ops switch, off by default, **when** the sound designer turns
   it on, **then** every operator takes the selected operator's envelope, and from then on a change
   to one operator's envelope is made to all of them, until it is turned off.

## How this could be checked by machine

Criteria 1 to 5 can be checked by machine in full. Times to reach a level and times to fall silent
are read directly from the rendered samples. Criterion 2 is a byte-for-byte comparison of two
renders, which this project already makes for the waveform. Criterion 3 is a comparison of two
sequences of numbers — the drawn line and the level of the rendered samples — which needs the graph
to be readable as data as well as as a picture. It is the criterion most likely to find a real
fault: a graph that draws something other than what is played. Criterion 4 is a sweep across each
control comparing neighbouring settings. Criterion 5 is a render with a control change part-way
through, examined for a step.

Criterion 6 cannot be settled by machine, because "fast enough for a percussive patch" is about music
rather than about numbers. The times themselves are measured and reported, so that the answer is
given in figures rather than impressions.
