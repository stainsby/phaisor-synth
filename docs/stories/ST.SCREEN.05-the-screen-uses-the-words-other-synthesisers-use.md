# ST.SCREEN.05 — Standard synthesiser terms on the screen

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R22

## The story

As a sound designer, I want the screen to use the words other synthesisers use, so that I can find
and set a control without learning new names.

## How the person interacts

The designer reads the screen as they would read any synthesiser or audio program: the panel
headings, the labels on dials and buttons, the readings under the dials, the hover text that appears
when the pointer rests on a control, and the questions and messages that appear where an action was
taken. Each uses the term such software uses for the same thing. A saved set of settings is a patch.
An operator that is heard is a carrier. An operator's pitch is set by Ratio or Fixed, and a fixed
frequency is in hertz. The LFO waveforms are Triangle, Saw down, Saw up, Square, Sine and S&H. The
keyboard scaling curves are the DX7's −Lin, −Exp, +Exp and +Lin. Polyphony is counted in voices, and
oversampling is shown as ×1 to ×16. HOME, the bank that comes with the instrument, is read-only.

Hover text names the control and, where it helps, its range. It does not explain how the instrument
works inside, and it does not tell the history of how the instrument was made. A control that
currently does nothing is dimmed, and its hover text ends with "Inactive:" and the one reason. A
question asked before something is lost is put the way other programs put it, with Cancel beside the
button that goes ahead. A message about a device calls it an audio output or a MIDI input, says what
failed, and says what to check.

The four waveform shape dials, α, β, γ and δ, are this instrument's own. No other synthesiser has
them, so there is no common name to borrow, and they keep their Greek letters and their longer hover
text.

## Acceptance criteria

1. **Given** the instrument is open, **when** the designer reads its panel headings, lists, dialogs
   and messages, **then** a saved set of settings is called a patch throughout: the Patch panel, the
   Patches lists, "Patch name" when saving, "No patches" for an empty bank, "Delete patches" in the
   bank manager, and "Imported 24 patches into …" when an import finishes.
2. **Given** an operator is being edited, **when** the designer reads its controls, **then** its
   pitch is set with Ratio or Fixed, a fixed operator's dial is labelled Frequency and its hover text
   gives hertz, and its keyboard scaling curves read −Lin, −Exp, +Exp and +Lin. Resting the pointer
   on a carrier's box in the Algorithm area reads, for example, "Op 1, carrier".
3. **Given** the LFO, **when** the designer chooses its waveform, **then** the six waveforms are
   named Triangle, Saw down, Saw up, Square, Sine and S&H.
4. **Given** the Settings menu is open, **when** the designer reads it, **then** Polyphony reads in
   voices, such as "1 voice" and "16 voices", and Oversampling offers ×1 to ×16, whose hover text
   reads "Oversampling off" for ×1 and "2× oversampling" and so on for the others.
5. **Given** a control that currently does nothing, **when** the pointer rests on it, **then** its
   hover text ends with "Inactive:" and one reason in a few words. With the reverb off, Room size
   reads "Room size (decay time). Inactive: Reverb level is off."
6. **Given** a patch with unsaved changes, **when** the designer does something that would lose them,
   **then** the instrument asks in the usual form, such as "This patch has unsaved changes. Discard
   them?", with the buttons Cancel and Discard. **Given** a bank or patches about to be deleted in
   the bank manager, **then** the question says what will go and "This cannot be undone.", with
   Cancel and Delete. **Given** a patch about to be replaced by saving, **then** the question names it
   and its bank, such as "A patch called Distorted Piano is already in MY SOUNDS. Replace it?", with
   Cancel and Replace.
   - Replacing a patch and deleting a bank always ask, an empty bank included.
7. **Given** a patch from HOME, or a new patch while HOME is shown, **when** the designer saves,
   **then** the save dialog reads "HOME is read-only. Save to:" and its Bank drop-down opens on MY
   SOUNDS.
   - Every save dialog has the Bank drop-down, set to the bank the patch came from; HOME is never
     offered.
8. **Given** the audio output or MIDI keyboard chosen in Settings cannot be found or opened, **when**
   the designer reads why under Connections, **then** the message names it as an audio output or a
   MIDI input, says what failed and what to check, such as "No MIDI input found. Check the keyboard
   is connected and switched on."
9. **Given** Volume is at the bottom of its travel, **when** the designer reads it, **then** it reads
   −∞ dB, as a DAW fader does, and typing −∞ dB or -inf into the reading sets it there.
10. **Given** the desktop's application menu, **when** the designer searches it for synth, FM or DX7,
    **then** phaisor-synth is found, described as a six-operator FM synthesiser.

## How this could be checked by machine

Criteria 1 to 7 and 9 can be checked by the existing route that drives and reads the running screen:
it reads each label, reading and hover text and compares it with the words above. Criterion 8 can be
checked by producing each fault with no such device present and reading the message. Criterion 10 is
a reading of the installed menu entry, and a search in one desktop's menu. Whether a word is the one
other synthesisers use cannot be checked by machine. That needs a person who knows them, reading the
screen.

## What this story does not ask for

- New names for the four waveform shape dials, or for controls that have no common name elsewhere,
  such as Note cutoff and Masking. They keep the names they have.
- A new name for the bank MY SOUNDS. It is the name of a bank, not the word for a patch.
- Where a message appears. The status bar shows In, Out and Sample rate and nothing else; a problem
  is shown where the action was taken.
- The words in the user manual. `ST.LEARN.01` covers the manual, which uses the screen's words.
