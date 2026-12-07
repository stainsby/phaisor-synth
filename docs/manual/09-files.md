# 9. Where your files are kept

The instrument keeps its files in the standard Linux folders. If you have set `XDG_CONFIG_HOME`,
`XDG_DATA_HOME` or `XDG_STATE_HOME`, it uses those folders instead of the defaults below.

| What | Where, by default |
|---|---|
| Your patches, one folder per bank | `~/.local/share/phaisor-synth/patches/` |
| The settings: the Settings menu, the Instrument panel, the split, the bank each list shows, the window size, and the audio output and MIDI input last used | `~/.config/phaisor-synth/settings.yaml` |
| The patch on each side when the window closed | `~/.local/state/phaisor-synth/current-lower.phaisor` and `current-upper.phaisor` |

## Patches and banks on disk

Each bank is a folder under `patches/`, and each patch is a file ending in `.phaisor` inside it. A
folder copied in by hand, or restored from a backup, is a bank like any other. A patch file is
readable text. To back up your patches, copy the `patches` folder. To share a patch, send its
`.phaisor` file; whoever receives it puts it in one of their bank folders.

A patch file in a patch format this version of phaisor-synth does not read is not loaded, and the
list's heading says so, naming both formats: "… is in patch format 2; this version of phaisor-synth
reads format 1."

The **HOME** folder is written by the instrument and restored each time the program starts. Do not
keep your own files in it: anything you put there is moved into the **MY SOUNDS** folder, and a HOME
patch you change is copied there before HOME's own is put back. See
[HOME and MY SOUNDS](08-sounds-and-banks.md#home-and-my-sounds).

## Removing the program

`sudo apt remove phaisor-synth` removes the program but not these folders. Delete them yourself if
you want your patches and settings gone too.
