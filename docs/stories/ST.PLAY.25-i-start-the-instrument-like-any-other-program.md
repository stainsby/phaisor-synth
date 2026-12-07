# ST.PLAY.25 — Installing and starting the instrument as a desktop application

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R20

## The story

As a player, I want to install and start the instrument like any other program, so that playing it
does not mean building it or filling the disk.

## How the person interacts

One command builds a finished, speed-optimised copy of the instrument into `dist/`, and a script
starts it from there. The same command also builds a .deb package. Installing the package puts the
instrument in the desktop's application menu, and it starts from there like any other program. A
started instrument behaves exactly as one started during development, except after a fault: a crash
in the audio, MIDI or rendering closes the whole program.

## Acceptance criteria

1. **Given** the source code, **when** the build command is run, **then** `dist/` holds the finished
   program and the .deb package, and nothing else is needed to run it.
2. **Given** the finished program, **when** it is started from the script, **then** it opens and
   plays as the development build does.
3. **Given** the .deb package, **when** it is installed on a clean Debian or Ubuntu system, **then**
   the instrument appears in the application menu and starts from it.
4. **Given** the finished program, **when** its size is measured, **then** it is optimised for speed
   and has no debugging information, and the size is recorded.
5. **Given** the build has been run, **when** the files it left behind are measured, **then** the
   figure is recorded alongside the development build's, so the saving is known rather than
   assumed.
6. **Given** the finished program, **when** it is started with `--help` or `-h`, **then** it prints
   `Usage: phaisor-synth [--scale <factor>]` and one line saying that `--scale` sets the window size,
   from 0.5 to 4, and that the factor is saved when the window closes and kept for later starts, and
   exits without opening a window or touching audio or MIDI.
7. **Given** two builds of the program, **when** the newer one's package is installed over the
   older, **then** the package manager installs it as an upgrade, because each build's package
   carries its own version.

## How this could be checked by machine

Criteria 1, 2, 4, 5 and 6 can be run here: build, start on a virtual display, take a screenshot, and
measure the files; and start the program with `--help` with no display at all. Criterion 3 needs a
clean system. A fresh container image can stand in for one; installing on an ordinary desktop
system is checked by hand.

## What this story does not ask for

- **An AppImage.** Building one downloads external tools, which this project has not adopted. It is
  left for after this release.
