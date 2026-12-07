# ST.PLAY.11 — Master tuning

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R14

## The story

As a player, I want to tune the whole instrument up or down by a small amount, so that it plays in
tune with whatever else is in the room.

That might be a piano that has drifted, a recording made at a different pitch, or another player who
is not going to retune.

Transpose does not do this. Transpose moves a patch by whole semitones, to a different note. Tuning
is finer: it moves everything by a fraction of a semitone so that the instrument sits where another
instrument sits. They are different controls with different units, and the instrument needs both.

## How the person interacts

The player finds one control for the whole instrument, Concert tuning, in the Settings menu. They
move it a little and every note they play sits slightly higher or lower, including notes already
sounding. The control moves in cents, the unit every tuner and every other instrument uses, and reads
as the resulting frequency of the A above middle C in hertz; the centre of its travel is concert
pitch.

It is a global setting, not a patch parameter. Loading somebody else's patch does not retune the
player's instrument, just as it does not change the master volume.

## Acceptance criteria

1. **Given** the control is at the centre of its travel, **when** the player plays a note, **then**
   it sounds at exactly the pitch it did before master tuning existed, bit for bit, for every patch
   anybody has saved. This is the regression case.
2. **Given** the control is moved by a stated number of cents, **when** the player plays any note,
   **then** its pitch is that many cents from where it was, measured against equal temperament, at
   every key across the whole keyboard.
3. **Given** notes are already sounding, **when** the control is moved, **then** those notes move
   too, smoothly, without retriggering or clicking.
4. **Given** an operator is in fixed-frequency mode rather than following the key, **when** the
   control is moved, **then** that operator moves as well.
   - This is the unwanted case, and the opposite of the rule transpose obeys. Transpose leaves a
     fixed-frequency operator alone, because such an operator ignores the key; tuning the instrument
     to the room must move everything, or the fixed-frequency operators would be out of tune with
     the rest of the patch. The two controls differ deliberately, and this criterion is where that
     is decided.
5. **Given** the player loads somebody else's patch, **when** it opens, **then** the tuning is where
   the player left it, not where the patch's author left theirs.
6. **Given** the control is at one end of its travel, **when** the player keeps moving it, **then**
   the value stops at the end of its range rather than wrapping or going past it.
7. **Given** the player wants the instrument to sit where another instrument sits, **when** they set
   the control by ear against it, **then** the range on offer is wide enough to reach it. —
   **blocked on:** how wide the range should be.
   - The DX7's range is 150 cents in total, three quarters of a semitone either way, taken from its
     specifications and recorded in `docs/reference/dx7-performance-controls.md`. That is enough to
     tune to a drifted piano and not enough to reach the next note. The recommendation is to match
     it; the alternative is a semitone either way, which covers more and begins to overlap
     transpose.

## How this could be checked by machine

Criteria 1 to 6 can be checked without a person. Each is a comparison of rendered samples: the pitch
of a rendered note is measured against equal temperament by the frequency analysis this project
already has, and criteria 1 and 5 are bit-for-bit comparisons rather than measurements, because they
say two things must be identical rather than close.

Criterion 4 needs a test in each direction — that tuning moves a fixed-frequency operator and that
transpose does not — because the two rules are opposite and a single test would let one be mistaken
for the other.

Criterion 7 cannot be checked until the range is set, and is marked blocked so that it cannot be
counted as met.

## Where the numbers come from

`docs/reference/dx7-performance-controls.md`, its section on the front-panel settings that have no
parameter number of their own. On the DX7, master tune is part of the audio path rather than a
front-panel convenience: it is added into the note's pitch, in the same place transpose is. That is
what makes criterion 4 the right way round.

## What this story does not ask for

It does not ask for tuning systems other than equal temperament; stretched tuning, historical
temperaments and per-note scales are each much larger and none is claimed here. It does not ask for
the tuning to be saved with a patch; it is a global setting. It does not ask for it to be reachable
from the keyboard.
