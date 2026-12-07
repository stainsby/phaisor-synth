# ST.PLAY.06 — Master volume, and a level that matches other instruments

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R10

## The story

As a player, I want this instrument to be as loud as the others I play, with one control to set
that, so that I stop adjusting everything else.

If the same patch played the same way is audibly quieter here than on a DX7, the player compensates
somewhere else every time. And without a master volume, the only way to make the instrument louder
is to edit the patch, which changes the patch rather than its level.

This story asks for the outcome and does not assume a cause. What is responsible is to be measured.

## How the person interacts

They play. One master volume control applies to everything the instrument produces, whatever patch
is loaded and however many notes are sounding. Moving it while playing changes the level and nothing
else: the same notes and the same timbre, at a different level.

At its default position the instrument is loud enough to sit alongside other instruments without
being turned up. The player can go quieter than that, and louder. Going louder has a limit, because
past some point the instrument cannot get louder without distorting, and the control stops there
rather than distorting without warning.

The control is in the left-hand panel that holds the global settings.

## Acceptance criteria

1. **Given** a patch imported from a DX7 bank, **when** the player plays the same note at the same
   velocity on both instruments at their default settings, **then** the two are within a stated
   number of decibels of each other in loudness.
   - Some patches depart from it by design: see *Known level difference from the DX7* below.
2. **Given** any patch and any setting of the volume control, **when** the player changes only that
   control, **then** the output changes in level by the amount the control names and in no other
   way: the same notes, at the same pitches, with the same timbre.
   - Up to full scale. Past it the output peak limiter holds the peaks at full scale, so there the
     level rises by less than the control names.
3. **Given** the volume control at its default position, the mark on its dial, **when** the player
   holds six keys together at the highest velocity a keyboard can send on any of HOME's patches,
   **then** nothing clips.
   - The mark is a safe line: the instrument opens at it, and the player turns up past it for more
     level. `six_keys_at_the_opening_volume_stay_inside_the_range` asserts this on HOME's patches,
     and `the_opening_volume_keeps_a_note_and_a_full_chord_inside_the_range` on the signal path's
     own worst case, both without the output peak limiter acting.
4. **Given** the volume control at its lowest setting, **when** the player plays anything, **then**
   there is silence.
5. **Given** a note already sounding, **when** the player moves the volume control as fast as it can
   be moved, **then** the level follows it with no click, crackle or step.
6. **Given** the instrument set up as the player left it, **when** they close it and open it again,
   **then** the volume control is where they left it.
   - Met through `ST.PLAY.19`: the settings file saves the volume on close and restores it on
     opening.
7. **Withdrawn.** It asked for a comparison of loudness by ear with a DX7. Criterion 1 measures the
   same thing against the reference renderer.

## How this could be checked by machine

Criteria 1 to 6 can be checked by machine in full.

Criterion 1 is measured with the reference renderer this project already uses: render the same
patch and note through both, and compare their loudness. This story states no number for it; the
measured difference is given under *Known level difference from the DX7* below.

Criterion 2 is checked by rendering the same note at two volume settings and confirming that one
render is exactly the other multiplied by a constant. That is a stronger check than comparing how
they sound: it catches a volume control that also changes the timbre.

Criterion 3 is checked by playing nine six-key chords across the keyboard, at the highest velocity a
keyboard can send, on each of HOME's patches at the default volume, and confirming that no sample
leaves the range.

Criterion 5 is checked as the waveform controls already are: move the control as fast as it can be
moved and confirm that the largest step between one sample and the next stays inside the click bound
set by listening.

Criterion 7 is withdrawn, so nothing checks it.

## Known level difference from the DX7

For criterion 1, patches whose carriers' Levels total more than the top of the Level dial depart in
level by design. This instrument divides the carriers' sum by their total Level, counted in
carriers at the dial's top and never less than one, as `CMP.ENGINE.GRAPH` records; the DX7 adds its
carriers. Such a patch plays quieter here than on the DX7 by that total over the dial's top. Across
the collection of 41 DX7 banks that is 836 of 1,312 patches, by a median of 3.1 dB, nine tenths
within 6.8 dB, and at most 10.3 dB.

The default Volume is 0 dB, a gain of one, which is 9.5 dB below a gain of three; it sits there so
that criterion 3 holds. At default settings every patch here is therefore 9.5 dB further below the
DX7 than it would be at a gain of three. That is by design as well.
