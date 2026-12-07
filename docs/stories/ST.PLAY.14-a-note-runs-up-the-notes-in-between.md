# ST.PLAY.14 — Glissando

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R15

## The story

As a player, I want a note to run through the notes between it and the next, so that I get a
harpist's sweep without playing every note.

It is the sweep a pianist gets by dragging a thumb across the keys.

This is a separate story from `ST.PLAY.13`. Portamento glides continuously, so nothing between the
two notes is a note. Glissando steps, so every semitone on the way is heard as a note. A player asks
for them by different names and uses them for different things, and an instrument that offers one
is not offering the other.

## How the person interacts

The player turns glissando on and plays one note, then another some distance away. They hear the
notes in between, in order, evenly spaced, arriving at the note they pressed. The player sets how
fast the glissando runs: either how long the whole run takes, or how long each step lasts, which
differ when the two notes are far apart.

A glissando between adjacent notes has nothing in between and sounds like an ordinary note.

## Acceptance criteria

1. **Given** glissando is off, **when** the player plays anything, **then** the instrument produces
   exactly what it produced before glissando existed, bit for bit, for every patch anybody has
   saved. This is the regression case.
2. **Given** glissando is on, **when** the player plays one note and then another an octave above,
   **then** every semitone between the two sounds in order, and the last of them is the note
   pressed.
3. **Given** a glissando is in progress, **when** the player listens, **then** the pitch holds
   steady at each step rather than drifting between them; a step that glides is portamento, not
   glissando.
4. **Given** a glissando is in progress, **when** the player presses a third key, **then** the run
   changes course towards the new note from the step it had reached, rather than finishing the old
   run first.
5. **Given** the two notes are adjacent, **when** the player plays them, **then** there is nothing
   in between and the second note simply sounds. This is the boundary case, where an implementation
   that divides by the interval between the notes fails.
6. **Given** the two notes are the same note, **when** the player plays it twice, **then** it sounds
   twice and no glissando happens. This is the unwanted case, and the other half of the same
   division.
7. **Given** an operator is in fixed-frequency mode rather than following the key, **when** a
   glissando happens, **then** that operator does not move: the same rule transpose, pitch bend and
   portamento all obey.
8. **Given** a glissando covers a great many notes, **when** the player listens, **then** the steps
   are evenly spaced in time and the run does not speed up, slow down or stutter along the way.

## How this could be checked by machine

Every criterion here can be checked without a person. The pitch of the rendered output over time is
measured by the frequency analysis this project already has, so a glissando is a sequence of
measured pitches with measured durations: that every step is a semitone, that they are in order,
that they are evenly spaced, and that the last is the note pressed are all comparisons against
numbers rather than judgements. Criteria 1, 5 and 6 are bit-for-bit comparisons.

Whether a glissando sounds musical at a given speed is for the ear. It is not written as a
criterion, because no test could settle it; it is checked by listening.

## What this story does not ask for

It does not ask for runs through anything but semitones; a run up a scale, or through the notes of
a chord, is a much larger idea and is not claimed here. It does not ask for portamento, which is
`ST.PLAY.13`. It does not ask for the setting to be saved with a patch.
