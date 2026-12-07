# ST.PLAY.13 — Portamento

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R15

## The story

As a player, I want a note to glide continuously into the next one instead of jumping, so that a
line sounds like a voice rather than keys.

A fretless instrument does the same.

This story and `ST.PLAY.14` are two behaviours, not one. Portamento glides through every pitch in
between, so nothing in the middle is a note. Glissando steps through the notes in between, so every
semitone on the way is heard. A player hears them as different effects and asks for them by
different names, which is why they are written separately.

## How the person interacts

The player turns portamento on and sets the portamento time. They play a note, then another, and the
pitch travels from the first to the second rather than arriving at once. The rate is what they set,
so a wider interval takes longer, as on the DX7. At the shortest setting the glide is imperceptible
and the instrument behaves as it does with portamento off.

Whether a note glides at all depends on how the player plays. Full-time portamento glides on every
note, which is what a lead patch wants; fingered portamento glides only when notes overlap — when the
next key goes down before the last one comes up — which lets a player glide some notes and not
others without touching a control. The player chooses which, and it is the one thing in this story
a player notices immediately if it is wrong.

## Acceptance criteria

1. **Given** portamento is off, **when** the player plays anything, **then** the instrument produces
   exactly what it produced before portamento existed, bit for bit, for every patch anybody has
   saved. This is the regression case.
2. **Given** portamento is on at a stated rate, **when** the player plays one note and then another,
   **then** the pitch moves continuously from the first to the second, taking a time proportional to
   the interval between them, measured from when the second key went down.
   - This is the DX7's behaviour: a constant rate, not a fixed time whatever the interval.
3. **Given** a glide is in progress, **when** the player listens, **then** the pitch passes through
   the values between the two notes rather than through the notes between them, and the note does
   not retrigger, click or drop out at any point of the glide.
4. **Given** a glide is in progress, **when** the player presses a third key, **then** the glide
   changes course towards the new note from wherever it had reached, rather than jumping back to the
   start or finishing the old glide first.
5. **Given** fingered portamento, **when** the player releases each key before pressing the next,
   **then** every note begins at its own pitch with no glide. This is the unwanted case, and it is
   what makes the effect controllable from the keyboard rather than from a control.
6. **Given** an operator is in fixed-frequency mode rather than following the key, **when** a glide
   happens, **then** that operator does not glide: the same rule transpose and pitch bend obey.
7. **Given** the polyphony is more than one and portamento is on, **when** the player holds two or
   more keys and presses another, **then** the new note glides from the most recently pressed note
   still held.
8. **Given** the portamento time is set to its shortest, **when** the player plays two notes,
   **then** the second sounds at its own pitch immediately, and the result is identical to
   portamento being off.

## How this could be checked by machine

Criteria 1 to 6 and 8 can be checked without a person. The pitch of the rendered output over time
is measured by the frequency analysis this project already has, so the shape of a glide — where it
starts, where it ends, how long it takes and what it passes through — is a measurement rather than a
judgement. Criterion 3's click is measured as every other click in this project is. Criteria 1 and 8
are bit-for-bit comparisons, because they say two things must be identical rather than close.

Criterion 7 is checked by holding two keys, pressing a third an octave from each, and reading which
pitch the new note starts from: `a_new_note_glides_from_the_newest_of_several_held`.

Whether a glide sounds musical rather than mechanical is for the ear alone. It is not written as a
criterion, because no test could settle it; it is checked by listening.

## What this story does not ask for

It does not ask for glissando, which is `ST.PLAY.14`. It does not ask for the setting to be saved
with a patch.
