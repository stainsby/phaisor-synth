# phaisor-synth user guide

phaisor-synth is a six-operator FM synthesiser for Linux. It has the DX7's architecture of six
operators connected by an algorithm, imports DX7 voice banks, and gives each operator a waveform
shaped by four controls, from a near-sine to other smooth waveforms.

This guide is for musicians and sound designers who know synthesisers, including FM, and are new to
this instrument. Every control is named as the screen names it.

## Contents

1. [Installing and starting](01-installing-and-starting.md): what the instrument needs, the package,
   the first start, closing, and the window size.
2. [Audio, MIDI and the Settings menu](02-audio-and-midi.md): the audio output and MIDI input, what
   MIDI the instrument responds to, oversampling, polyphony, concert tuning, the computer keyboard,
   note cutoff, and the status bar.
3. [The screen and its controls](03-the-screen.md): the three panels, and how dials, buttons, lists
   and text boxes work.
4. [Operators and the algorithm](04-algorithm-and-operators.md): carriers, modulators and feedback,
   the Algorithm group's buttons, connecting operators, editing several operators at once, the DX7
   algorithm presets, and Retrigger.
5. [Operator controls](05-operator-controls.md): the waveform, pitch, Detune, Level, Modulation,
   Feedback, the envelope, keyboard level scaling, LFO depth and Vel sens.
6. [The pitch envelope and the LFO](06-pitch-envelope-and-lfo.md): the pitch envelope, Transpose,
   and the LFO.
7. [Playing](07-playing.md): Play, Volume, the effects, pitch bend, the mod wheel, the sustain pedal,
   glide, velocity, the split keyboard and the computer keyboard.
8. [Patches and banks](08-sounds-and-banks.md): the patch lists, HOME and MY SOUNDS, creating,
   saving, renaming and deleting patches, the bank manager, and importing DX7 banks.
9. [Where your files are kept](09-files.md): the folders the instrument uses, and backing up.
10. [Troubleshooting](10-troubleshooting.md).
11. [Differences from the DX7](11-differences-from-the-dx7.md): everything that differs, how an
    imported DX7 patch sounds here, and what the DX7 has that this instrument lacks.

## Quick start

1. Start **phaisor-synth** from the application menu.
2. Press the **Settings** button in the Instrument panel. Under **Out**, choose your audio
   interface: on a first start the list shows the system's default output, or, where the list does
   not hold that, the first output that is not ALSA's null device. Under **In**, choose your MIDI
   keyboard. Press anywhere outside the menu to close it.
3. Press **Play**, beside the Settings button. It becomes a **Stop** button, and the status bar's
   **Sample rate:** reading shows the output's sample rate.
4. The **Upper** list on the right shows the **HOME** bank. Choose a patch in it, such as
   **Electric Piano**, and play. Until you set a split, the whole keyboard is assigned to the Upper
   patch.
5. Press **New** in the Algorithm group. The new patch has one operator, a carrier with the
   near-sine waveform.
6. Press **Add op**. Operator 2 is added as a second carrier and becomes the operator being edited.
   Drag from its box onto operator 1's box: operator 2 now modulates operator 1. Click the speaker
   in operator 2's box so that it is no longer a carrier.
7. With operator 2 still outlined, turn **Modulation** to set its phase deviation of operator 1,
   set the coarse ring of its **Pitch** dial to `x2`, and turn **α** to move its waveform away from
   the near-sine. Its envelope, set with **Rate 1** to **Rate 4** and **Level 1** to **Level 4** in
   the Envelope group, now varies its modulation of operator 1, and so the timbre, during the note.
8. Press **Save**. The save dialog says "HOME is read-only. Save to:" and offers **MY SOUNDS**. Type a
   name and press **Save**. The Upper list then shows MY SOUNDS, with your patch in it.

The rest of this guide explains each step and every other control.
