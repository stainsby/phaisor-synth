# ST.WAVEFORM.01 — Constant level while the waveform is reshaped

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R4

## The story

As a sound designer, I want a tone's level to hold steady while I reshape its waveform, so that I
judge the change by its character, not its level.

## How the person interacts

They have a tone sounding. They take hold of one of the waveform controls and move it, slowly and
then quickly, from one end of its travel to the other and back. They hear the result as they move.

They can also set the control to one position, listen, set it to another, and listen again,
comparing the two ends without passing through the middle.

The same movement can also be made from a test that drives the engine directly, with the level
measured rather than heard.

## Acceptance criteria

1. **Given** a tone is sounding, **when** the waveform control is moved from any position to any
   other, **then** the level does not audibly rise or fall at any point during the move, including
   part-way through, where the waveform is a blend of the two ends.
2. **Given** the control is moved between two positions, **when** the level is measured at every
   point along the way, **then** every measurement is the same as at the two ends, within a
   tolerance small enough that no listener could hear it.
3. **Given** the control is moved to the very end of its travel, **when** it reaches the limit,
   **then** the level there is the same as everywhere else: the ends are not a special case that
   behaves differently.
4. **Given** the control is moved very quickly, **when** the movement completes, **then** no click,
   thump or gap is heard. A change of waveform is not an interruption of the sound.

## How this could be checked by machine

Criteria 1, 2 and 3 can be checked by machine, and they are the strongest kind of criteria this
project has: level is RMS amplitude, which is a number, so "does not change" is a numerical
comparison against a stated tolerance rather than an opinion. A test sets the control to a series of
positions along a path, measures the level at each, and asserts that every one falls within
tolerance of the others. No interface and no listener are needed.

Criterion 4 is checked by machine against a bound set by listening. A machine confirms that the
output is continuous — no sample missing, no sudden step in the waveform — and "sudden" is
defined: the click bound is 0.01 of the tone's level. In a listening test the threshold lay between
0.1, inaudible, and 0.3, audible, and the bound is set ten times below the inaudible step. It is
enforced by `strength_moves_smoothly` and `the_easing_ramp_steps_within_the_click_bound` under the
verification command. Nothing here waits on a further listening check.

How the bounds feel at the keyboard and the screen has not been measured, and is not judged on an
impression.
