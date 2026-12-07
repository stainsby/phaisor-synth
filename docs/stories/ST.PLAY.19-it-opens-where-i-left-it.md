# ST.PLAY.19 — Restoring the last session on start-up

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R17

## The story

As a player, I want the instrument to open the way I left it, so that sitting down to play does not
begin with setting everything up again.

Without it, every session begins from nothing: the audio output and the MIDI input have to be
chosen, the master volume and the reverb have to be set, and whatever patch was being edited is
gone.

## How the person interacts

The player closes the instrument and opens it again. It reopens the same audio output and the same
MIDI input, by name. The global settings are back: master volume, reverb, tuning, polyphony, the
wheels' settings, oversampling. The patch being edited is back too, exactly as it was, saved or not.

Controller positions are not restored. Where the mod wheel and the pitch wheel were left is a hand's
position, not a setting, and an instrument that opened with the mod wheel half up would be
modulating when nobody had asked it to.

Restoring is best effort, and the instrument says what it could not restore. If the audio output or
the MIDI input is no longer attached, it says so and carries on with what it can reach, rather than
refusing to open.

## Acceptance criteria

1. **Given** the player has set the instrument up and closed it, **when** they open it again,
   **then** the master volume, the reverb, the tuning, the polyphony and the oversampling setting are
   all as they were.
2. **Given** the same, **when** they open it again, **then** the patch that was being edited is
   back, parameter for parameter, whether or not it had been saved; if it was unsaved it is still
   unsaved, and still reads as unnamed.
3. **Given** the audio output and the MIDI input that were in use are both still attached, **when**
   the player opens the instrument, **then** it opens the same two by name.
4. **Given** the MIDI input that was in use is no longer attached, **when** the player opens the
   instrument, **then** it says which one it could not find and opens anyway with what it can reach.
   This is the unwanted case, and it decides whether the feature is usable: an instrument that will
   not start because a cable was moved is worse than one that forgets.
5. **Given** the player had left the mod wheel part way up, **when** they open the instrument again,
   **then** the mod wheel reads as down and the instrument applies no LFO modulation from the mod wheel. The
   settings that say what the wheels do are restored; where the wheels were left is not.
6. **Given** the instrument has never been run on this machine before, **when** the player opens it,
   **then** it opens at its default state, with nothing missing and no complaint.
7. **Given** whatever the instrument remembers has been damaged or is from an older version of the
   instrument, **when** the player opens it, **then** it opens at its default state and says that it
   could not use what it found, rather than refusing to open or opening in a state nobody chose.
8. **Given** the player has used the instrument, **when** they look for what it keeps, **then** its
   settings and patches are in the standard Linux folders for settings and data, and an older
   version's files were moved there, unchanged, the first time a newer version started.

## How this could be checked by machine

Every criterion here can be checked without a person, and criteria 3 and 4 without any hardware:
what the instrument reaches for is a name it asks the machine for, and a name that is not there is a
case that can be arranged. The rest are a stated set-up, a close, an open, and a reading of what the
instrument then holds, driven through the interface's own command path.

Criterion 7 needs damaged input arranged deliberately, which this project already does for the
patches it loads: a file that is not what it should be, a file from an older version, and a file
that is not readable at all.
