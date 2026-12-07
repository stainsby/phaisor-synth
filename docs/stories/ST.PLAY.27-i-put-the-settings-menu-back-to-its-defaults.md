# ST.PLAY.27 — Resetting the Settings menu to its defaults

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R22

## The story

As a player, I want one step that puts the Settings menu back as a new instrument has it, so that
I need not undo each change myself.

## How the person interacts

They open the Settings menu behind the cog. Beside the menu's heading is Defaults. Pressing it asks
one question: whether to put the settings in this menu back to their defaults, saying that the MIDI
input, the audio output and the window size stay as they are. The question has two answers, Cancel
and Defaults.

Cancel closes the question and leaves every setting as it was. Defaults puts the oversampling, the
polyphony, the concert tuning, Computer keys and every Note cutoff setting back to what a new
instrument opens with. The menu stays open behind the question and after it, so the player sees what
changed.

The MIDI input and the audio output are left because they name the player's own equipment, and the
window size because it suits their screen. Settings outside the menu, such as the volume, the reverb
and the wheels' settings, are not part of it, and nor is the patch being edited.

## Acceptance criteria

1. **Given** every setting in the Settings menu has been moved from where a new instrument has it,
   **when** the player presses Defaults and answers Defaults, **then** the oversampling, the
   polyphony, the concert tuning, Computer keys, Note cutoff, Threshold, Hold, Release, the release
   curve, Masking and Masking level each read as a new instrument's do.
2. **Given** the player has chosen a MIDI input, an audio output and a window size, **when** they
   press Defaults and answer Defaults, **then** all three are as they were.
3. **Given** the Settings menu is open, **when** the player presses Defaults, **then** a question is
   put before anything changes, saying that the MIDI input, the audio output and the window size
   stay.
4. **Given** the question is showing, **when** the player answers Cancel, **then** the question
   closes, the menu stays open and every setting reads exactly as it did before Defaults was pressed.
   This is the unwanted case: a carefully set value cannot be brought back once it is reset.
5. **Given** the player answered Defaults, **when** the instrument is closed and opened again,
   **then** the settings are still a new instrument's.
6. **Given** the player answered Defaults, **when** they look at the rest of the screen, **then** the
   volume, the reverb, the wheels' settings and the patch being edited are as they were.

## How this could be checked by machine

All six can be. The route that drives and reads the running instrument can move every setting in the
menu, press Defaults, read the question and its answers, answer either way, and read back what every
setting in the menu shows. The instrument's own side can be driven the same way and asked what it
holds, what it would write when it closes, and what it reads back when it opens. Nothing here needs a
person. Whether the button sits where a player expects it is appearance, judged by eye.

## What this story does not ask for

- **Settings outside the menu.** The volume, the reverb, the chorus, the wheels and the split are on
  the main screen and are not reset; criterion 6 says so.
- **Undo.** Once the player answers Defaults, what they had set is gone. The question guards against
  that.
- **What a new instrument's settings are.** Those are set elsewhere; `ST.PLAY.21` states them for
  note cutoff. This story asks only that Defaults restores them.
