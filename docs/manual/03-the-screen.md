# 3. The screen and its controls

<img src="images/the-screen.png" alt="The main screen: the Instrument panel at the top left, the Patch panel below it, the Patches panel on the right, and the status bar" width="800">

This picture was taken on a computer with no audio interface in use, so the status bar's **Out:**
reading shows ALSA's null device; yours shows your interface.

## The three panels

The window has three panels and a status bar.

- **Instrument**, at the top left, holds what belongs to the whole instrument rather than to a
  patch: **Output** (**Volume**), **Effects** (**Reverb level**, **Room size**, **Width**,
  **Chorus** and **Spread**) and **Performance** (**Pitch bend**, **Range** and **Step**, Play,
  Settings, **Mod wheel** and **Mod depth**, **Glide** and **Glide time**). None of these is
  saved with a patch, so loading a patch never changes them. See [Playing](07-playing.md).
- **Patch**, below it, holds every setting saved with a patch and nothing else, in six groups:
  **Algorithm**, **Pitch envelope**, **Waveform**, **LFO**, **Envelope** and **Keyboard scaling**.
  The Waveform, Envelope and Keyboard scaling groups show the operator being edited. Everything in
  this panel is saved with the patch.
- **Patches**, on the right, holds the two patch lists, **Upper** and **Lower**, with the **Split**
  slider between them and the **Banks** button beside the upper bank chooser. See
  [Patches and banks](08-sounds-and-banks.md).
- **The status bar** along the bottom shows **In:**, **Out:** and **Sample rate:**. See
  [The status bar](02-audio-and-midi.md#the-status-bar).

The Patch panel edits one side's patch at a time. The heading of the side it edits, **Upper** or
**Lower**, is drawn in amber. A side assigned no keys, because the split is at an end, is greyed.

## Dials

Most settings are dials. A dial has its label above it and its reading below it.

Most dials have two rings. The outer ring sets the value. The inner ring is a fine adjustment: one
full turn of it moves the value by a tenth of its range, and it has no end stops. A dial with thirty
settings or fewer has only the outer ring. The operator's **Pitch** dial has three rings, coarse
ratio, fine ratio and detune, each with its own reading.

- **Drag** up or down on a ring to change it. The value follows how far the mouse moves, not where
  the pointer is, so you can start anywhere on the ring. A drag of 250 pixels covers the whole
  travel.
- **Hold Shift** while dragging for ten times finer control.
- **Press a ring** to select it. The selected ring is highlighted, and so is a disk behind its dial.
  One ring on the whole screen is selected at a time; pressing it again without dragging deselects
  it.
- **The mouse wheel** over a dial moves its selected ring by one step, or by a hundredth of its
  travel on a ring that does not step. A dial with no selected ring ignores the wheel, so scrolling
  over the screen changes nothing by accident.
- **Double-click** a selected ring to return it to its default value. A mark on the ring shows that
  position. A double-click on a ring that is not selected leaves it as it was.
- **Type a value**: click a reading, type, and press Enter. A value outside the dial's range is
  set to the nearer end of the range. Units are optional: `-12` and `-12 dB` both work on a dial
  that reads in decibels. A reading typed back gives the setting it was read from.

A dial that has no effect with the current settings is dimmed. Hover over it to see why: its
tooltip ends with "Inactive:" and the reason, for example "Inactive: Reverb level is off."
on **Room size**. A dimmed dial can still be set, and its setting takes effect once the setting
that disables it changes.

Hover over any control to see its name and, where it helps, its range.

## Buttons

A button that stays lit is a switch: lit is on. In a row of buttons where one is lit at a time, such
as **Oversampling** or the LFO waveforms, pressing one chooses it. The three **Mod wheel** buttons
are separate switches, and any of them can be on. Icon buttons, such as the LFO waveforms and the
keyboard scaling curves, show their names when you hover over them.

## Lists

A drop-down list, such as the bank chooser at the top of each patch list, opens when pressed and
closes when you choose an entry or press anywhere outside it. While a list or the Settings menu is
open, a press elsewhere only closes it.

## Text boxes

Typing into a text box, such as a search box, a patch's name or a dial's reading, never sends notes
from the computer keyboard. Right-clicking a text box gives the usual Cut, Copy and Paste menu;
right-clicking anywhere else does nothing.
