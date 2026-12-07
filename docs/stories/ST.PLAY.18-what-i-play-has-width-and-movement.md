# ST.PLAY.18 — Chorus

- **Role:** Player
- **Status:** ready
  - Checked by ear; the model is the Juno-106 chorus.
- **Earliest release that could fulfil it:** R17

## The story

As a player, I want stereo width and gentle movement in what I play, so that it sits in the music
rather than sounding like one thin line.

The chorus is the second global effect, after the reverb. In the signal chain the chorus comes first
and the reverb after it. That is the usual arrangement: the chorus is part of the instrument's own
sound, and the reverb is the space the instrument is in.

Low cost and simplicity, compared with the reverb, are part of what is asked for. A chorus that
costs a lot to run, or that has many parameters, is not this story.

## How the person interacts

The chorus has three settings: Off, I and II. The player switches from Off to I and hears the sound
widen and move gently; II is faster and deeper. At its default, Off, it does nothing at all, as the
reverb at its default does, so an untouched instrument sounds as it always did.

They do not have to think about the order. Turning on both the chorus and the reverb gives a
chorused sound in a room, not a room that has been chorused.

## Acceptance criteria

1. **Given** the chorus is at its default setting, **when** the player plays anything at all,
   **then** the instrument produces exactly what it produced before the chorus existed, bit for bit,
   for every patch anybody has saved. This is the regression case, the same one the reverb had to
   meet.
2. **Given** the chorus is on, **when** the player plays a single steady note, **then** what they
   hear has movement that a dry note does not, and the movement can be measured as a changing pitch
   or a changing level rather than only described.
3. **Given** the chorus is on, **when** the player plays a single steady note, **then** the output is
   wider than mono: the two channels carry different signals, which is what stereo width means and
   what distinguishes this effect from LFO modulation.
4. **Given** both the chorus and the reverb are on, **when** the player listens, **then** the reverb
   is heard around the chorused sound and not the other way round.
5. **Given** the player changes the setting quickly from one end to the other, **when** they listen,
   **then** there is no click, thump or gap, within the same bound every other control on this
   instrument meets.
6. **Given** the chorus is on, **when** the extra time to render a block is measured against the
   duration of that block, **then** it is small enough that it does not change what the instrument
   can play. Measured at most 0.56% of a block's duration, across all five oversampling settings,
   with sixteen notes sounding. The bound is 2%, a wide guard against a later change rather than a
   description of the present cost.
   - It is measured against a block's duration and not as a ratio against the same block with the
     chorus off. The chorus costs about the same per block whatever else is happening, so as a ratio
     it looks worst exactly where rendering is cheapest and the instrument has the most time to
     spare; at the lowest oversampling setting a block without chorus takes about fifty
     microseconds, so a fixed cost is a large ratio, and ordinary timing noise on fifty microseconds
     is large too. As a ratio it read anywhere from 1.02 to 1.83 on unchanged code.
   - The measurement takes the fastest single block on each side rather than the average of thirty,
     because averaging both sides of a ratio pulls it towards one when the same noise sits above and
     below. The bound has a margin of three and a half times the measured cost.

## How this could be checked by machine

Criteria 1, 2, 3, 5 and 6 can be checked without a person. The first is a bit-for-bit comparison,
which this project already makes across the whole library of saved patches. The second and third are
measurements over the rendered samples: a changing pitch or level against a steady one, and the two
channels compared with each other. The fifth is measured as every other click in this project is.
The sixth is the measurement this project already takes of what a setting costs a block.

Criterion 4 cannot be checked by machine as written, because hearing the reverb around the chorused
sound is a listener's judgement. What can be checked is the arrangement that produces it — that the
chorus is applied before the reverb — and that is a fair stand-in only because this story states
the order. The listening half is checked by a person listening.
