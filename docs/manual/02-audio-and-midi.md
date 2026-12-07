# 2. Audio, MIDI and the Settings menu

The **Settings** menu holds the audio output and MIDI input, oversampling, polyphony, concert
tuning, the computer keyboard, the window size and note cutoff. Press the **Settings** button at the
top of the Instrument panel to open it. Press anywhere outside the menu to close it; that press does
nothing else.

<img src="images/settings-menu.png" alt="The Settings menu, open over the main screen" width="800">

This picture was taken on a computer with no audio interface in use, so **Out** shows ALSA's null
device; yours shows your interface.

The menu has three groups: **Connections**, **User interface** and **Note cutoff**. **Defaults** is at
the right of its heading. When an action fails, such as opening an output, the line under the
heading gives the error.

## Connections

### In and Out

- **In** is the MIDI input the instrument receives from.
- **Out** is the audio output it sends its signal to. Each output is listed with the sample rate and
  channel count it runs at, for example "HD-Audio Generic, ALC1220 Analog — 48000 Hz, 2 ch".

Both lists are refreshed each time you open them, so a keyboard or interface connected after the
program started appears there.

The **In** list opens on the input last used. Where that is not connected, it opens on the first
input that is not "Midi Through", the system's loopback port, which carries only what other
programs send to it. The **Out** list opens on the output last used. On a first start, or where
that is not connected, it opens on the system's default output, and where the list does not hold
that, on the first output that is not ALSA's null device, "Discard all samples (playback) or
generate zero samples (capture)", which discards everything sent to it. Choose your interface.

Choosing an output or an input does not open it. Press **Play** to open the devices the two lists
show. Choosing either while the instrument is running stops it; press **Play** again to start on the
new device.

If Play cannot open a device, the instrument does not start, the line under the menu's heading
says why, for example "Could not start: Audio output … could not be opened: … It may be in use by
another program", and the status bar's **Out:** reading shows "not started". See
[A device will not open](10-troubleshooting.md#a-device-will-not-open). With **Computer keys** on,
Play starts without a MIDI input when none can be opened.

The instrument stores the output and input it last ran with. An output is recognised again at
another sample rate, and a MIDI input at other port numbers.

### What MIDI the instrument responds to

Notes and their velocity, pitch bend, the mod wheel (controller 1) and the sustain pedal (controller
64), on any MIDI channel. It ignores everything else, including aftertouch, program changes, and the
breath and foot controllers.

### Oversampling

**Oversampling** sets the factor by which the engine's sample rate exceeds the output's: **×1**,
**×2**, **×4**, **×8** or **×16**. The default is **×4**. Hover over a button to see its full
name: "Oversampling off" for ×1, "2× oversampling" and so on for the others.

Higher settings reduce aliasing, which is greatest on high notes of patches with strong upper
harmonics, and cost more processor time. If the output drops out when you play many notes at
once, lower this setting or **Polyphony**.

### Polyphony

**Polyphony** is the maximum number of voices: 1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 32, 64 or 128,
read as "1 voice", "16 voices" and so on. The default is 16 voices. Polyphony counts notes
whose key is down or that the sustain pedal holds; notes in their release do not count. When every
voice holds a note, a new note replaces the oldest, which goes into its release. A number typed into
the reading is a number of voices, and the nearest choice at or below it is taken.

Higher settings use more processor time. If the computer cannot compute that many voices in time,
the output drops out.

### Concert tuning

**Concert tuning** is the frequency of A4, the A above middle C, from 421.3 Hz to 459.5 Hz in
one-cent steps, ±75 cents either side of the default, 440.0 Hz. It changes the
frequency of every operator of every patch, fixed-frequency operators included.

A number typed into it is a frequency in hertz, as it reads, and sets the nearest cent: `442` sets
442.0 Hz. A frequency outside the range stops at its end.

### Computer keys

**Computer keys** turns on playing from the computer keyboard. The text beside it shows which note
the A key sends, the velocity, and the keys that change them, for example "A is C4, velocity 100. Z
X octave, C V velocity." See [The computer keyboard](07-playing.md#the-computer-keyboard).

## User interface

**Window size** draws the whole window at ×¾, ×1, ×1½ or ×2. See
[Window size](01-installing-and-starting.md#window-size).

## Note cutoff

Note cutoff stops computing a released note once its level has fallen below the **Threshold** or,
with **Masking** on, the **Masking level**, which saves processor time when many long notes overlap.
A note whose key is down, or that the sustain pedal holds, is never cut off. Note cutoff is on by
default.

- **Note cutoff** turns it on or off. With it off, a released note is computed until every
  carrier's envelope has reached silence, and without end where a carrier's **Level 4** is not
  off; every other control in the group is greyed out.
- **Threshold**, from −10 dB to −90 dB, is how far below its own peak a released note falls before
  it is cut off. The default is −25 dB.
- **Hold**, from 0 to 2,000 ms, keeps a brief dip in a released note's level, such as a trough of
  LFO amplitude modulation, from cutting it off. Note cutoff's level detector rises with the note
  at once but falls by no more than 60 dB per Hold time, so a note decaying more slowly than that
  is followed exactly, and one decaying faster is cut off later than its level alone would give.
  At 0 the detector follows the level exactly. The default is 500 ms.
- **Release**, from 2 to 50 ms, is how long the cut-off note takes to fade out. The default is
  10 ms.
- **Release curve** is the shape of that fade: **Linear**, **Logarithmic** or **S-curve**, shown as
  icons. Hover over one to see its name. The default is Linear.
- **Masking** also cuts off a released note that has fallen **Masking level** below the
  instrument's whole output, even if it has not reached its own threshold. It is on by default.
- **Masking level**, from −10 dB to −90 dB, defaults to −20 dB.

A number typed into **Threshold** or **Masking level** sets the fall, with or without the minus
sign: `-30` and `30` both set −30 dB.

## Defaults

**Defaults** resets the settings in this menu to their defaults: Oversampling, Polyphony, Concert
tuning, Computer keys and every Note cutoff setting. **In**, **Out** and **Window size** stay as they
are, and so does everything outside the menu, the patch included.

It asks first: "Put the settings in this menu back to their defaults? The MIDI input, the audio
output and the window size stay as they are." **Cancel** changes nothing. **Defaults** resets them,
which cannot be undone. The menu stays open.

## The status bar

The status bar along the bottom of the window shows three readings and nothing else:

- **In:** the MIDI input the **In** list shows, or "none" where there is none.
- **Out:** the audio output the **Out** list shows, "none" where there is none, or "not started"
  after Play could not open it.
- **Sample rate:** the output's sample rate, or "no output open" while the instrument is stopped.
