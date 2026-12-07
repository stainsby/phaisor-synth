# ST.PLAY.24 — Playing notes from the computer keyboard

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want to play notes from the computer keyboard, so that I can test a patch
when no MIDI controller is attached or in reach.

## How the person interacts

They open the Settings menu behind the cog and switch on Computer keys. The row of letter keys from
A then plays the white notes from C, and the row above it the black notes, as on most software
instruments. Two keys move the octave down and up, and two more move the velocity down and up.
Beside the switch, the menu shows which note A plays and at what velocity, and which keys change
them.

It works whether or not a controller is attached; with one attached, both play. Typing into a text
box, such as naming a patch, types and does not play. Switching Computer keys off stops the keys
playing. The switch is remembered like every other global setting.

## Acceptance criteria

1. **Given** no MIDI controller is attached and Computer keys is on, **when** the player presses
   Play and then holds A, **then** the current patch plays middle C until A is released.
2. **Given** Computer keys is on, **when** the player moves the octave or the velocity, **then** the
   reading beside the switch changes with it, and the next key pressed plays at the new octave and
   velocity.
3. **Given** a key is held, **when** the octave is moved before it is released, **then** the note it
   started still ends when it is released.
4. **Given** Computer keys is off, **when** the player presses any of its keys, **then** nothing
   sounds.
5. **Given** Computer keys is on, **when** the player types into a text box, **then** nothing
   sounds.
6. **Given** the window loses focus while a key is held, **when** the player comes back, **then** no
   note is left sounding.
7. **Given** Computer keys was on when the instrument was closed, **when** it is opened again,
   **then** it is still on.

## How this could be checked by machine

Criteria 1, 2 and 4 are checked on the built instrument on a virtual display, with real key presses
and no controller, and the notes reaching the audio engine are read back. Criterion 7 is a
save-and-load comparison. Whether a note is heard needs a person at an audio output; the machine can
only show that the audio path carried it.
