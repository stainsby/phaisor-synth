# ST.PLAY.12 — Polyphony

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R15

## The story

As a player, I want to choose how many notes the instrument sounds at once, so that I can hold a
dense chord or restrict it to one note.

The settings are 1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 32, 64 and 128, chosen from a list as the
oversampling setting is.

The one control serves two purposes. At the top of its range it is about capacity: more than sixteen
voices. At the bottom it is about character: one voice is not a limitation but what a monophonic
instrument sounds like, and it is the setting a player chooses for glide between notes and for a
lead patch that plays one note at a time.

## How the person interacts

The player finds the polyphony control, in the same place and the same form as the oversampling
control. They pick a number and the instrument plays that many voices. Holding more keys than that
steals a voice: the oldest note gives way.

Changing the setting while playing does not interrupt the audio. Notes already sounding go on
sounding; if the new number is smaller than the number of notes already down, the instrument reduces
to the new number the same way it steals a voice for a new key, without a click.

At one voice the instrument behaves as a monophonic instrument. A new key takes over from the one
before it rather than sounding beside it.

## Acceptance criteria

1. **Given** the control is set to a number, **when** the player holds that many keys, **then** every
   one of them sounds at its own pitch.
2. **Given** that many keys are already held, **when** the player presses one more, **then** the
   oldest sounding note gives way, and it stops through the same fade an ordinary release uses, so
   that running out of voices never clicks.
3. **Given** the control is set to sixteen, **when** the player plays anything at all, **then** the
   instrument produces exactly what it produced before the control existed, bit for bit. This is the
   regression case: sixteen was the instrument's fixed polyphony.
4. **Given** the control is set to one, **when** the player presses a second key while holding the
   first, **then** the first stops and the second sounds, with no click at the join.
5. **Given** notes are sounding, **when** the player changes the setting to a smaller number, **then**
   the audio continues without a gap, the instrument reduces to the new number, and nothing clicks.
   This is the unwanted case; it decides whether the control is usable while playing rather than only
   between pieces.
6. **Given** the control is set to its largest choice, **when** the player holds that many notes on
   the machine the instrument is being played on, **then** the audio does not stutter, break up or
   fall behind. — **blocked on:** whether the largest choices can be sounded at all on the intended
   machine, which has not been measured.
   - The charter sets a polyphony target only after profiling has produced real figures, and no
     profiling has been done on the machine the instrument will be played on. The choices above 16
     are offered nonetheless, and this criterion records what has not been established.
7. **Given** the player asks for more voices than the machine can render in time, **when** the audio
   begins to fall behind, **then** the instrument tells them, rather than degrading silently.
8. **Given** the instrument is rendering audio, **when** the setting changes, **then** the audio path
   asks the operating system for nothing while a block is being rendered.
   - This is a constraint the instrument already holds and this story must not break; it is what
     stops a change of setting causing a dropout.

## How this could be checked by machine

Criteria 1 to 5, 7 and 8 can be checked without a person. Each is a comparison of rendered samples
or of which notes the instrument reports as sounding, driven by MIDI messages fed in from software.
Criterion 3 is a bit-for-bit comparison with the instrument as it rendered before the control
existed, across the whole collection of 41 DX7 banks (1,312 patches). Criterion 8 is asserted as
the audio path's other structural guarantees are, by a test that fails if a block allocates memory.

Criterion 6 cannot be checked here at all. This project has one environment, the development
container, and the charter says real-time performance is neither required nor expected in it. A
figure measured here is a guard against regression, never a claim about the finished instrument.
What can be measured here is how long a block takes at each setting, which says whether a setting is
plausible and not whether it is playable.

## What this story does not ask for

It does not ask for the instrument to choose the number itself from what the machine can manage. It
does not ask for a different voice-stealing rule; that rule is settled and not reopened here. It does
not ask for the setting to be saved with a patch; it is a global setting, like the master volume. It
does not ask for anything about how notes join when the setting is one, which is `ST.PLAY.13` and
`ST.PLAY.14`.
