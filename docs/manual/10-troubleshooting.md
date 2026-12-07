# 10. Troubleshooting

## No sound

1. **Press Play.** The instrument makes no sound until Play has been pressed and has become a
   **Stop** button.
2. **Check Out.** Open **Settings** and check the output under **Out**. "Discard all samples
   (playback) or generate zero samples (capture)" is ALSA's null device, which discards everything
   sent to it. If the status bar's **Out:** reading says "not started", see
   [A device will not open](#a-device-will-not-open).
3. **Check the mod wheel.** With the **Volume** destination on under **Mod wheel**, the instrument is
   silent while the wheel is at the bottom. Push the wheel up, or switch Volume off.
4. **Check Volume** in the Instrument panel. At `−∞ dB` nothing is heard.
5. **Check that an operator is a carrier.** In the Algorithm group, at least one operator's speaker
   must be lit, and its **Level** must not be off. Its envelope's **Level 1** to **Level 3** must not
   all be off.
6. **Check the split.** Keys below the **Split** point are assigned to the Lower patch, and keys at
   or above it to the Upper patch. A split in the wrong place can assign the keys you play to the
   other patch.

## The MIDI keyboard does nothing

1. Open **Settings** and check **In**. Open the list again to see a keyboard connected after the
   program started. "Midi Through" is the system's loopback port and carries only what other
   programs send to it.
2. Choosing an input while the instrument is running stops it; press **Play** again.
3. The status bar's **In:** reading names the input in use.
4. To play without a MIDI keyboard, press **Computer keys** in Settings.

## A device will not open

When Play cannot open a device, the instrument does not start, the line under the Settings menu's
heading says why, and the status bar's **Out:** reading says "not started".

- "Could not start: Audio output … could not be opened: … It may be in use by another program":
  close the program holding the device, or choose another output.
- "Could not start: Audio output … not found. Check it is connected and switched on": the output
  chosen is not there; choose another.
- "Could not start: No MIDI input found. Check the keyboard is connected and switched on": no MIDI
  input is visible to the instrument at all. Connect one, or switch **Computer keys** on, and Play
  then starts without a MIDI input.
- "Could not start: MIDI input … could not be opened: … Check it is still connected": reconnect the
  keyboard, or choose another input.
- "Could not start: MIDI input … not found. Available: …": the input chosen is not there; choose one
  of those listed.
- "… is no longer connected; using the devices available.": the instrument started on what the lists
  show, because the device it used last time is not there.

## The sound breaks up

The computer cannot compute the audio in time. In **Settings**, lower **Oversampling** or
**Polyphony**, or switch **Note cutoff** on if it is off. Patches that give each operator its own
pitch envelope that changes the pitch take more processor time than patches that share one, and the
chorus and reverb take some too.

## Harsh, inharmonic tones on high notes

This is aliasing. Raise **Oversampling** in Settings.

## The mod wheel does nothing

1. Check that at least one **Mod wheel** destination is lit and that **Mod depth** is above 0.
2. A greyed destination is one that has no effect on the loaded patch: **LFO Pitch** needs the
   patch's **Pitch sens** above 0, and **LFO Level** needs an operator with **LFO depth** above 0.
   Hover over it to see which.
3. Check the patch's LFO **Rate**. At 0 the LFO runs at about 0.06 Hz, a cycle every 16 seconds or
   so, which a new patch has.

## A control is dimmed

A dimmed control has no effect with the current settings. Hover over it to see why: its tooltip
ends with "Inactive:" and the reason. Some common ones:

| Control | Why it is dimmed |
|---|---|
| **Level** | The operator is not a carrier. Click the speaker in its box. |
| **Modulation** | The operator modulates nothing. Drag its box onto another operator. |
| **Feedback** | The operator is neither a carrier nor a modulator. |
| **LFO depth** | The LFO's **Level** is 0. |
| LFO **Pitch** / **Pitch sens** | The other of the two is 0. |
| LFO **Level** | No operator has **LFO depth** above 0. |
| **Detune** | A fixed-frequency operator at 0 or below, where only positive detune has an effect. |
| **Room size**, **Width** | **Reverb level** is off. |
| **Glide time** | **Glide** is off. |
| **Range**, **Step** | **Pitch bend** is off. |
| Note cutoff settings | **Note cutoff** is off. |

A dimmed dial can still be set, and its setting takes effect once the setting that disables it
changes.

## I lost my changes

The instrument asks before it discards unsaved changes: on **New**, on choosing another patch on
the same side, on moving the **Split** slider to an end that turns the patch off, and on closing
the window. **Discard** discards them permanently, and so does closing with Discard: the next start
opens with the patch as it was last saved. Answer **Cancel** and press **Save** to keep them.

Saving under the name of another patch in the same bank replaces it, after asking. **Delete** cannot
be undone: it removes the patch's file, with any unsaved changes, and loads the first patch in the
bank in its place. To keep a copy, save it under another name first.

## The program will not start

- "Illegal instruction": the processor lacks the AVX2 and FMA instructions the program needs. See
  [What you need](01-installing-and-starting.md#what-you-need).
- A missing library: install the program with `sudo apt install ./phaisor-synth_<version>_amd64.deb`,
  which installs the libraries it needs.
- `apt` refuses the package because `libc6` is too old: the system is older than the program
  supports. See [What you need](01-installing-and-starting.md#what-you-need).
- Run `phaisor-synth` in a terminal to see any message it prints. If the saved settings cannot be
  read, it starts with defaults and says so there.
