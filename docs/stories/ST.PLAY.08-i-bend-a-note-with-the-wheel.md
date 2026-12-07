# ST.PLAY.08 — Pitch bend

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R14

## The story

As a player, I want the pitch wheel to bend the notes I am holding, so that I can lean into a
phrase without letting go of the keys.

The pitch wheel is a standard performance control, in the same place on every keyboard. This is not
`ST.PLAY.05`, which is withdrawn and asked for arbitrary knobs to edit patch parameters.

## How the person interacts

The player is holding one or more keys and the instrument is sounding. They push the pitch wheel up
and every sounding note rises smoothly in pitch; they pull it down and every sounding note falls.
Released, the wheel springs back to centre and the notes return to the pitch of the keys played.
The bend follows the hand continuously rather than stepping from one pitch to another, and it applies
to notes already sounding, not only to notes played afterwards.

The pitch bend range is a global setting. The DX7 offers 0 to 12 semitones each way, a full octave
in each direction at its widest, and this instrument should offer at least as much. Where that
setting is shown is the interface's concern and not this story's.

The DX7 also offers a stepped bend, in which the wheel moves the pitch in steps of a chosen size
instead of gliding. That is a second behaviour of the same control, and it is asked for here rather
than in a story of its own, because it is one setting on one wheel and a player would not describe
it as a separate thing. It is closely related to `ST.PLAY.14`, which asks for a glissando through the
notes between two keys; they are different gestures — one is the wheel under the left hand, the
other is what happens between two keys — and neither implies the other.

The pitch wheel is not the mod wheel, which sits beside it and is the subject of `ST.PLAY.09`.

## Acceptance criteria

1. **Given** a note is sounding, **when** the player moves the pitch wheel away from centre,
   **then** the pitch of that note changes in the same direction, continuously, while the wheel is
   moving, and the note does not retrigger, click or drop out.
2. **Given** the wheel is held at its full extent, **when** the player checks the pitch against a
   reference, **then** it is exactly the set number of semitones from the key pressed, in equal
   temperament, for every range from 0 to 12 semitones.
3. **Given** the bend is set to move in steps rather than smoothly, **when** the player pushes the
   wheel slowly from centre to its extent, **then** the pitch holds at each step and jumps between
   them, and the steps are the set size.
4. **Given** the wheel is returned to centre, **when** the player listens, **then** every sounding
   note is back at exactly the pitch of the key pressed, bit for bit the same as if the wheel had
   never moved.
5. **Given** several keys are held at once, **when** the wheel moves, **then** every sounding note
   bends by the same musical interval, so a chord keeps its voicing rather than spreading.
6. **Given** pitch bend is switched off, **when** the player moves the wheel anywhere at all,
   **then** nothing bends, whatever the range and the step are set to; and **when** it is switched
   on again, **then** the range and the step are still what the player set, so the bend they had
   comes back.
   - The switch is this instrument's own; the DX7 has none. It is not the same as a range of zero:
     a range of zero does not stop a stepped bend, because a stepped bend ignores the range, and it
     loses the range the player had. Asserted by
     `a_switched_off_wheel_bends_nothing_and_forgets_nothing`.
7. **Given** an operator is in fixed-frequency mode rather than following the key, **when** the
   wheel moves, **then** that operator does not move. This is the unwanted case: bending a
   fixed-frequency operator would change the timbre rather than the pitch.
   - The DX7 does bend a fixed-frequency operator; this instrument departs from it deliberately. The
     behaviour follows from where the bend is applied — to the note's pitch, before any operator
     derives its own — the same place transpose is applied.
8. **Given** the wheel is moved as fast as a hand can move it, **when** the messages arrive faster
   than blocks are rendered, **then** the audio stays continuous and the largest step between one
   sample and the next is no larger than the step the signal takes while nothing is moving.
9. **Given** a note is played while the wheel is already held away from centre, **when** it sounds,
   **then** it sounds at the bent pitch from its first sample, not at the key's pitch followed by a
   jump.
10. **Given** the instrument receives a pitch bend message with no note sounding, **when** it
    arrives, **then** nothing is heard and the bend is remembered for the next note.

## How this could be checked by machine

Every criterion here can be checked without a person and without the keyboard connected. The
project holds MIDI to the same bar as everything else that does not need a physical cable: messages
are fed in from software and the resulting behaviour is checked automatically. A pitch bend is a
standard MIDI message.

Criteria 2, 3, 4, 5, 6 and 9 are comparisons of rendered samples: render with the bend applied and
compare with the same notes rendered transposed by the same interval, or with the unbent render bit
for bit where the criterion says the two must be identical. Criterion 1 is the same comparison taken
at several points through a movement. Criterion 7 compares a fixed-frequency operator's output at
several wheel positions with its output with the wheel at centre, bit for bit. Criterion 8 is
measured as every other click in this project is: the largest step from one sample to the next,
against the step the signal takes while nothing is moving. Criterion 10 sends a bend with nothing
sounding, confirms that no sample changes, and compares the next note, bit for bit, with the same
note played with the bend sent at its start.

Nothing here needs a listening test: the bend has a correct answer in cents, so it can be measured
rather than judged.

## Where the numbers come from

`docs/reference/dx7-performance-controls.md`, written from the DX7's own documentation and from the
code this project measures against. Its parameters 65 and 66 are the pitch bend range and step.

## What this story does not ask for

It does not ask for the pitch bend range to be saved with a patch. It does not ask for the wheel to
bend by anything other than a musical interval; a bend measured in hertz rather than in semitones is
not claimed here. It does not ask for aftertouch, the mod wheel, or any other control on the
keyboard.
