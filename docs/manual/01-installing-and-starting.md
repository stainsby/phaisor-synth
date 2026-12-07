# 1. Installing and starting

## What you need

- A 64-bit PC whose processor has the AVX2 and FMA instructions. Most Intel and AMD processors made
  since about 2015 have them; some low-cost Intel Pentium, Celeron and Atom models do not. Without
  them the program stops at once with an "illegal instruction" error.
- Debian 13, Ubuntu 24.04, or a later release of either.
- An audio output that ALSA can open.
- A MIDI keyboard, or the computer keyboard (see [Playing](07-playing.md#the-computer-keyboard)).

## Installing the package

The program is a Debian package, `phaisor-synth_<version>_amd64.deb`. Install it with:

```
sudo apt install ./phaisor-synth_<version>_amd64.deb
```

`apt` also installs any library the program needs that is missing: WebKitGTK, GTK and the ALSA
library among them. The package puts the program at `/usr/bin/phaisor-synth` and adds
**phaisor-synth** to the desktop's application menu. A newer package installs over an older one with
the same command.

To remove the program:

```
sudo apt remove phaisor-synth
```

Removing the program leaves your patches and settings in place. See
[Where your files are kept](09-files.md).

## Running without installing

Building from source, as the `README.md` at the top of the source describes, writes the program,
a script `run.sh` and the package to `dist/`. `dist/run.sh` starts the same program the package
installs.

## The first start

Start **phaisor-synth** from the application menu, or run `phaisor-synth` in a terminal.

The window opens with a new patch: one operator, a carrier with the near-sine waveform. The keyboard
is not split, and the controls edit the Upper patch. **The instrument makes no sound until you press
Play**, at the top of the Instrument panel.

1. Press the **Settings** button beside Play. Under **Out**, choose your audio interface. On a
   first start the list shows the system's default output, or, where the list does not hold that,
   the first output that is not ALSA's null device. Under **In**, choose your MIDI keyboard.
   See [Audio, MIDI and the Settings menu](02-audio-and-midi.md).
2. Press **Play**. It becomes a **Stop** button, and the status bar's **Sample rate:** reading
   shows the output's sample rate.
3. Play your MIDI keyboard. Without one, press **Computer keys** in Settings and play from the
   computer keyboard.

The **Upper** list on the right shows the **HOME** bank, which holds fourteen patches supplied with
the instrument and restored if they are changed or removed. Choose one to load it.

**Stop** stops the instrument and releases the audio output and the MIDI input for other programs.

Once Play has started the instrument, it starts automatically each time the program opens, on the
audio output and MIDI input it last used. If one of them is no longer connected, it starts on the
devices the lists show, and the Settings menu names the missing device: "… is no longer connected;
using the devices available."

## Closing

The two buttons at the right of the title bar minimise the window (**–**) and close it (**✕**).
There is no maximise button: the window has a fixed size for each window size setting.

If a patch has unsaved changes, pressing **✕** first asks: "This patch has unsaved changes. Discard
them and quit?", or "Both patches have unsaved changes. Discard them and quit?" when the patches on
both sides of the split have them. **Cancel** keeps the window open, so that you can save.
**Discard** discards the changes and closes the window; at the next start the patch loads as it was
last saved.

The instrument keeps all of the following from one session to the next: the patch on each side of
the split, the bank each list shows, the split point, which side the controls edit, every setting in
the Settings menu, every control in the Instrument panel, the window size, and the audio output and
MIDI input it last used.

## Window size

The whole window is drawn at one of four sizes: **×¾**, **×1**, **×1½** and **×2**. Choose one in
**Settings**, under **User interface**, **Window size**. The window cannot be resized by dragging
its edges.

From a terminal, `--scale` sets any factor from 0.5 to 4:

```
phaisor-synth --scale 1.5
```

A factor given this way overrides the one chosen in Settings, and is saved when the window closes,
so the next start opens at that size too. A factor outside the range, or one that is not a
number, is refused: the window opens at ×1, and the Settings menu says why, for example "--scale
must be 0.5 to 4; using 1."

`phaisor-synth --help`, or `-h`, prints the options and exits without opening the window.
