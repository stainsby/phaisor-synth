# ST.PLAY.20 — Readouts of the actual sample rate and the oversampling factor

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R4

## The story

As a player, I want to see the sample rate the audio actually runs at and how much oversampling
keeps it clean, so that I know what I have.

The two readings are the sample rate and the oversampling factor, where `×1` is no oversampling and
`×2` is twice the samples.

The sample rate shown must be the one granted. An audio device may refuse the rate it is asked for
and grant a different one. A readout showing the rate the instrument asked for would be worse than
none: a confident wrong answer, and a player chasing a tuning or a timing problem would rule out the
one thing that was wrong.

The story is in the playing area beside `ST.PLAY.04`, which is about choosing the audio and MIDI
devices. Both are about a person knowing the state of the instrument in front of them. The Player
role describes someone not looking at the screen; that is true while they play, and this is what
they look at when something is wrong.

## How the person interacts

They glance at the status bar at the bottom of the window, which shows the sample rate the audio is
running at, in hertz. When no audio output is open it says so instead of showing a number.

The oversampling factor is in the Settings menu behind the cog, written as a multiplier — `×1` for
none, `×2` for double, and so on — beside the oversampling setting that decides it, so that changing
the setting and reading what it costs happen in one place.

## Acceptance criteria

1. **Given** an audio output is open, **when** the player reads the sample rate on screen, **then**
   it is the rate the device actually granted, which is not always the rate that was asked for.
2. **Given** an oversampling setting is in force, **when** the player opens the Settings menu,
   **then** the multiplier shown there matches that setting: `×1` where there is no oversampling.
   - The multiplier is in the Settings menu and not on the status bar.
3. **Given** the player changes the oversampling setting, **when** they look at the multiplier beside
   it, **then** it has changed to match, without their having to close and reopen anything.
4. **Given** no audio output is open at all, **when** the player looks, **then** the instrument says
   that no output is open rather than showing a rate. This criterion carries the story: a plausible
   number where there is no device is the failure this story exists to prevent.

## How this could be checked by machine

All four can be, and the first two are, by asking the instrument what it would draw and comparing it
with the rate the device granted and the setting in force, neither read from the place the screen
reads, or the check would be comparing a value with itself.

Nothing here needs a person. The story asks nothing about how anything sounds or feels, so every
part of it can be checked by machine.
