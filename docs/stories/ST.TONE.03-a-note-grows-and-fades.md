# ST.TONE.03 — An amplitude envelope instead of an on-off gate

- **Role:** Player
- **Status:** ready, not verified
  - Checked against release R6: criteria 1 to 5 by named passing tests. Criterion 6 is blocked on
    the click threshold, so it is measured and not passed or failed.
- **Earliest release that could fulfil it:** R5

## The story

As a player, I want each note to have an attack and a release, so that it sounds like an instrument
rather than a switch.

## How the person interacts

They play the keyboard and listen. Nothing new is touched: the difference is entirely in what they
hear. A short note played and released quickly still has a beginning and an end that sound
deliberate; a long note held down settles at a steady sustain level rather than changing
indefinitely.

They do not set anything up to get this. Whatever envelope the instrument is set to is the envelope
they hear, and at least one is present when the instrument starts.

## Acceptance criteria

1. **Given** the instrument is running and nothing is sounding, **when** the player presses one key,
   **then** the note's level rises from silence to its full level over a period rather than in a
   single step.
2. **Given** a note has been sounding long enough to have settled, **when** the player keeps holding
   the key, **then** the level stays where it has settled and does not drift, pulse or fade away on
   its own.
3. **Given** a note is sounding, **when** the player releases the key, **then** the level falls to
   silence over a period, and the note is fully silent afterwards rather than leaving an audible
   remainder.
4. **Given** a note is still releasing after its key was let go, **when** the player presses the same
   key again, **then** one note sounds, starting cleanly, and the remainder of the previous one
   neither adds itself to it nor cuts off abruptly enough to click.
5. **Given** the player presses and releases a key faster than the patch's attack takes, **when**
   that happens, **then** a note still sounds and still ends in silence: a note too short to reach
   full level is quieter, not absent, and not stuck on. This is the unwanted case: a note whose
   release depends on its attack having finished is an instrument that stops working when played
   quickly.
6. **Given** any of the above, **when** the resulting output is examined, **then** no step in the
   level is large enough to be heard as a click or a jump.
   — **blocked on:** how large a step in level a person can hear as a click, settled by listening.
   The measurement is exact once the level is fixed; the level itself is a fact about hearing.

## How this could be checked by machine

Criteria 1 to 5 can be checked in full by machine: everything they ask about is the level of the
rendered samples over time, which a test reads directly. An attack is a sequence of measurements
that increases and then levels off; a settled note is a sequence that stays within a small band; a
release to silence is a sequence that reaches zero and stays there. Criterion 4 is checked by
sending the two key messages with a gap shorter than the release and confirming that exactly one note
is present and no sample jumps. Criterion 5 is checked by making the gap between press and release
shorter than the measured attack.

Criterion 6 is arithmetic — the largest difference in level between one sample and the next — but
the bound it is measured against is not, which is why it is marked blocked. Until that level is
fixed, the measurement is taken and reported rather than passed or failed.

No machine here can confirm that the result sounds like an instrument rather than merely satisfying
the arithmetic. That is checked by listening.
