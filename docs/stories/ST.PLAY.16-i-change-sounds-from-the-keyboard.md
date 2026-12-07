# ST.PLAY.16 — Showing and changing the patch on the keyboard's display

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R16

## The story

As a player, I want to see and change the loaded patch on my keyboard's own display, so that I can
choose a patch without turning to the computer.

An Arturia KeyLab mkII 61 offers two MIDI ports, named `MIDI` and `DAW`. The instrument reads the
first; this story is about the second.

This is the one feature that depends on which keyboard is connected, which is why criterion 5 below
decides whether it can ship at all. A Native Instruments Komplete Kontrol M32 is the other keyboard
in use here.

## How the person interacts

The player stands at the keyboard with the computer's screen out of reach or out of sight. The name
of the loaded patch is on the keyboard's display. They press a button or turn a knob on the
keyboard, and the display shows the next patch in their library; pressing again loads it, and what
they play changes to that patch.

The instrument's own screen stays in step. However a patch is chosen, both displays show the same
thing, and neither has to be refreshed by hand.

## Acceptance criteria

1. **Given** the keyboard is connected and a patch is loaded, **when** the player looks at the
   keyboard's display, **then** it shows that patch's name.
2. **Given** the player changes the patch at the computer, **when** they look at the keyboard's
   display, **then** it shows the new name without anything else being done.
3. **Given** the player moves the keyboard's control, **when** they look at the keyboard's display,
   **then** it shows a different patch from their library, and the patch being played does not
   change until they choose it.
4. **Given** the player chooses a patch at the keyboard, **when** they play, **then** that patch is
   heard, and the instrument's own screen shows it as loaded.
5. **Given** no keyboard is connected, or the keyboard has no second port, **when** the instrument
   starts, **then** everything else about it works exactly as it does without this feature, and
   nothing is said about it beyond what a person would need to know. This is the unwanted case, and
   it decides whether this feature can ship at all: the instrument must not depend on one make of
   keyboard being connected.
6. **Given** the keyboard is unplugged while the instrument is running, **when** the player carries
   on, **then** the audio does not stop and nothing fails.
7. **Given** the player's library is large, **when** they step through it at the keyboard, **then**
   stepping stays responsive and the patch being played is not interrupted.
8. **Given** a patch is loaded while a note is sounding, **when** the change takes effect, **then**
   it behaves exactly as loading a patch at the computer does, with no click.
9. **Given** the player wants this at all, **when** they set the instrument up, **then** they can
   turn it off. — **blocked on:** a decision on whether it should be something to turn on and off.
   - It is written because the instrument would otherwise send messages to a device for reasons the
     player never asked for.

## How this could be checked by machine

This story's criteria cannot all be checked without hardware.

- **Without the keyboard:** that the instrument sends the right messages. The messages it would send
  can be captured on a software port and compared with what is expected, exactly as incoming
  messages are fed in from software. Criteria 3, 4, 5, 6, 7 and 8 reduce to that plus the
  instrument's own behaviour.
- **Not without it:** that the keyboard's display actually shows the name. Criteria 1 and 2 are
  about a device this project does not control and cannot photograph. A machine can confirm that the
  instrument sent the right message; only a person can confirm that the keyboard acted on it. That
  is checked by a person with the keyboard connected.

This project holds MIDI to the same bar as everything else for anything that does not need a
physical cable, and exempts what does. This story falls on the exempt side for a reason other than
the cable itself.

## What has to be found out before this can be specified

The KeyLab mkII offers Mackie Control Universal (MCU) as one of several DAW compatibility modes. MCU
is a published control-surface standard rather than a manufacturer's private protocol, so this is a
reading task rather than an unknown: the messages that drive the display and the messages a control
sends are both documented, and other programs speak the same standard to the same keyboards.

That MCU is one mode among several matters. The keyboard has to be put into it, and the instrument
has to behave sensibly when it has not been. Which mode to speak is therefore a decision rather than
a discovery, and choosing the published standard over a manufacturer's own keeps this from being
tied to one keyboard, as criterion 5 requires.

Two things still have to be established rather than assumed:

- **What this keyboard actually sends and expects in that mode.** Implementations of such standards
  differ, and the way to know is to record what comes out of the port when its controls are moved,
  with the keyboard connected.
- **How the mode is selected on the keyboard, and what the instrument does when it has not been.**
  The keyboard has several such modes, so the instrument cannot assume the keyboard is in the one it
  speaks. That decides criterion 5.

## What this story does not ask for

It does not ask for the keyboard's display to show anything but the patch name: not parameters, not
the algorithm, not a meter. It does not ask for the keyboard's knobs and faders to edit the patch,
which is `ST.PLAY.05` and is withdrawn. It does not ask for this to work on any keyboard other than
the one the player has, though speaking a published standard would make that likely; a general
solution across keyboard makes is much larger and is not claimed here. It does not ask the instrument
to present itself to other software as recording software would expect, which the charter puts out
of scope.
