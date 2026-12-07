# ST.PLAY.04 — Choosing the MIDI input and the audio output

- **Role:** Player
- **Status:** ready, not verified
- **Earliest release that could fulfil it:** R3

## The story

As a player, I want to choose my MIDI input and audio output, so that the instrument works with my
equipment rather than the computer's default.

Choosing means seeing the real list first: an instrument that offers a list not matching what is
connected is as bad as one that plays through the wrong output with no way to change it.

A player usually has several outputs — a monitor's speakers, the graphics card's audio, an audio
interface — and listens on only one of them. An instrument that always takes the system default is
not usable by that player.

## How the person interacts

They ask the instrument what is available. They read a list of audio outputs and a list of MIDI
inputs, each named as the devices name themselves, and choose one of each. If they choose nothing,
the instrument picks something sensible and tells them what it picked.

This is possible both at the command line and in the Settings menu, and the same guarantees hold in
both.

## Acceptance criteria

1. **Given** the instrument is asked what this machine has, **when** the player looks at the
   answer, **then** it names every audio output and every MIDI input the machine offers, and the
   names are the ones the devices report rather than numbers or positions in a list.
2. **Given** the player names an audio output that exists, **when** they start the instrument,
   **then** the audio comes out of that output and not another.
3. **Given** the player names a MIDI input that exists, **when** they start the instrument, **then**
   notes from that keyboard sound and notes from any other keyboard are ignored.
4. **Given** the player names a device that does not exist, **when** they start the instrument,
   **then** it says which name it could not find and does not silently fall back to a different
   device.
5. **Given** the player names nothing at all, **when** they start the instrument, **then** it
   chooses an audio output and a MIDI input on their behalf and says which two it chose, so that a
   player who hears nothing knows where to look.
6. **Given** a machine with no audio output or no MIDI keyboard attached, **when** the player asks
   what is available, **then** they are told the list is empty rather than shown an error, because
   having no device attached is an ordinary situation and not a fault.

## How this could be checked by machine

Five of the six criteria are checked by machine, and the tests are named in
`docs/specifications/CMP.IO.md` and `docs/specifications/CMP.UI.SETUP.md` beside the capabilities
that serve this story. Asking what a machine has, and being answered with names rather than numbers,
is criterion 1 at both the command line and the screen. Refusing a name that does not exist, rather
than substituting another device, is criterion 4 at both. Criterion 6, an empty list where there is
no device rather than an error, is checked by asking the question on a machine with nothing attached
and requiring an answer.

Whether the names shown are the names a person would recognise on their own desk cannot be checked
by machine. A test can confirm that a name is a name and not a number; only a person can confirm it
is the right one. That part is checked by a person at the instrument.

On a machine with audio and MIDI hardware these tests run against real devices. On a machine without
them the hardware-dependent tests skip, and they print that they skipped rather than passing
silently, which is why the project's verification command shows the output of passing tests.

## What this story does not ask for

It does not ask the instrument to follow a device that is unplugged and plugged back in while it is
running, and it does not ask for a remembered choice that survives restarting. Both are reasonable
to want and neither is claimed here; if they are wanted they get their own story rather than being
read into this one.
