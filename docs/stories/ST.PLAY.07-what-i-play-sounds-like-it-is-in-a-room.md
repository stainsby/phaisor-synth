# ST.PLAY.07 — Reverb

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R10

## The story

As a player, I want what I play to sound as though it is in a room rather than completely dry, so
that playing it is enjoyable.

A released note should decay into a reverb tail instead of stopping dead; if it ends as abruptly
with the reverb on as with it off, there is no reverb. And a player who wants no reverb must be able
to get exactly the output the instrument produced before the reverb existed, or the effect has been
imposed rather than offered.

The reverb is basic by design. A player who has to set six parameters before a note sounds good has
been given work rather than a reverb.

## How the person interacts

They play. Two controls sit with the other global settings: reverb level and room size. Both start
where the reverb is absent altogether.

Turning the reverb level up puts reflections behind what they play: the dry note is still there,
unchanged, with the reverb behind it. Turning it back down to zero removes the reverb completely
rather than leaving a trace of it. Room size lengthens the decay; it does nothing while the reverb
level is at zero, because there is no reverb for it to act on.

The reverb belongs to the instrument and not to any patch: loading another patch leaves it exactly
where the player set it.

## Acceptance criteria

1. **Given** the instrument as it opens, **when** the player plays anything, **then** the output is
   exactly what the instrument produced before the reverb existed: the same samples, not merely a
   similar sound.
2. **Given** any patch, **when** the player turns the reverb level up and plays a note, **then** the
   dry note is unchanged and reflections are heard behind it.
3. **Given** the reverb level turned up, **when** the player turns it back down to zero, **then**
   the reverb is gone completely, and turning it up again starts from silence rather than continuing
   the tail they left.
4. **Given** a note already sounding, **when** the player moves either control as fast as it can be
   moved, **then** the output follows with no click, crackle or step.
5. **Given** the reverb level at zero, **when** the player moves room size through its whole range,
   **then** nothing they hear changes at all.
6. **Given** the room size at its largest and the volume at its default setting, **when** the player
   holds a chord, **then** the instrument does not distort.
   - At any volume, what the device receives stays inside full scale: the output peak limiter
     holds it there. The reverb's own contribution is measured and stated rather than left to be
     discovered.
7. **Given** a patch loaded from somebody else's bank, **when** the player loads it, **then** the
   reverb stays exactly where they had set it.
8. **Given** the reverb turned up, **when** the player plays for a while, **then** it sounds like a
   room and not like an echo, a metallic ring or a pipe. — **blocked on: a listening test, because
   only a person can say whether it sounds right.**

## How this could be checked by machine

Criteria 1 to 7 can be checked by machine in full, and all seven are checked by comparing samples
rather than by reading settings back. A control can reach the audio path and change nothing anybody
can hear.

Criterion 1 is the strongest and the cheapest: render a block with the reverb as the instrument opens
and compare it bit for bit with the same block rendered with no reverb at all. Anything short of
exact equality means the reverb is not really off.

Criterion 2 is checked by comparing the first samples of a note with the same note rendered dry —
they must be identical, because no reflection can have returned yet — and then confirming that later
samples differ.

Criterion 3 is checked by putting a loud signal through the reverb, turning it off, and confirming
that turning it on again into silence produces silence.

Criterion 4 is checked as the waveform controls already are: move the control as fast as it can be
moved and confirm that the largest step between one sample and the next stays inside the click bound
set by listening.

Criterion 6 is checked by holding the loudest patch this instrument can produce through the largest
room size and measuring how much the reverb adds, against a bound recorded with the measurement
that produced it.

Criterion 8 cannot be checked by machine and is checked by listening. No measurement
distinguishes a room that sounds pleasant from one that sounds like a corridor.
