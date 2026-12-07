# ST.PLAY.26 — Stereo spread and stereo reverb without the chorus

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R22

## The story

As a player, I want the instrument to sound wide with the chorus off, so that it is lively but a
solo is never in one ear.

## How the person interacts

The instrument opens with Spread at its subtle setting: low notes slightly to the left and high notes
slightly to the right, so a bass line or a treble solo is still heard from near the centre. The
player can turn Spread down to zero, which puts every note in the centre, or up until the ends of the
keyboard are hard left and hard right. With the reverb turned up, it is heard around them rather than
from between the loudspeakers, whether or not the chorus is on. The reverb's Width control runs from
mono, the reverb as it always was, to fully decorrelated left and right tails; it opens at a moderate
width. With Spread at zero and the reverb and the chorus off, the instrument sounds exactly as it
always did.

## Acceptance criteria

1. **Given** Spread is at zero and the reverb and the chorus are off, **when** the player plays
   anything, **then** both loudspeakers carry exactly the same signal, and it is what the instrument
   produced before Spread existed.
2. **Given** Spread is turned up, **when** the player plays the lowest key and then the highest,
   **then** the first is heard to the left and the second to the right.
3. **Given** Spread is where the instrument opens, **when** the player plays a solo at either end of
   the keyboard, **then** it is still heard from near the centre: measured on the output, no further
   from the centre than the figure set by listening. **Given** Spread is at the top,
   **then** the keyboard's ends are each heard from one loudspeaker alone.
4. **Given** Spread is turned up, **when** the two channels are summed to mono, **then** the result
   is the output with Spread at zero.
5. **Given** notes are sounding, **when** the player moves Spread or the reverb's Width quickly from
   one end to the other, **then** there is no click, thump or gap.
6. **Given** the reverb is turned up and the chorus is off, **when** its Width is at zero, **then**
   both loudspeakers carry the same reverb, the one the instrument always had; **and as** Width is
   turned up, the reverb's left and right channels become measurably more different, most of all at
   the top.
7. **Given** the reverb is turned up at any Width, **when** the two channels are summed to mono,
   **then** the reverb is no louder than it was before it was made stereo.
8. **Given** Spread and the chorus are both turned up, **when** the player plays the lowest key,
   **then** it is both chorused and still to the left.
9. **Given** the player sets Spread and Width and closes the instrument, **when** they open it again,
   **then** both are where they left them, and loading a different patch moves neither.

## How this could be checked by machine

Criteria 1, 2, 4, 5, 6, 7, 8 and 9 can be checked without a person, as comparisons and measurements
on the rendered samples and on the settings file. Criterion 3 has a machine half and a listening
half: the measured position against a stated figure is a machine check, and whether the default is
subtle enough is checked by listening.
