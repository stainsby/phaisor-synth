# ST.SCREEN.04 — Every parameter shows a value that can be written down

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want every parameter to show a value I can write down, so that I can rebuild
a patch by hand or describe it to somebody.

## How the person interacts

The designer turns a dial and reads what it is set to: a number, in the parameter's own units, not
the position of a pointer. They write it on paper. Tomorrow, on a different machine, they type the
same number in and get the same setting.

The same is true of every control a saved patch carries, not only the ones where a number is easy to
show.

## Acceptance criteria

1. **Given** the instrument is running, **when** the screen is read, **then** every control a saved
   patch carries shows its current value as a number or a named choice, with two exceptions: the
   LFO waveform and the keyboard scaling curves show which is chosen by the lit button alone, and
   each of their buttons names its choice when the pointer rests on it.
2. **Given** a value read off the screen, **when** it is set again from nothing, **then** the
   setting is exactly the one it was read from.
3. **Given** any parameter, **when** its value is read, **then** it reads in a physical unit where
   one exists — cents, decibels, milliseconds, degrees — and otherwise as a plain number that types
   back exactly. It need not be the DX7's own number: this instrument plays DX7 patches, and does
   not copy the DX7's panel.

## How this could be checked by machine

Criteria 1 and 2 can be, by the existing route that drives and reads the running screen: read every
control's value, set each one from that value in a fresh instrument, and compare the two renders.
Criterion 3 needs a person to say which unit each parameter is really in.

## What this story does not ask for

- Saving a patch and loading it back unchanged. `ST.PATCH.01` covers that, and it covers every
  parameter rather than the ones on screen.
- Where any control sits or how large it is. `ST.SCREEN.01`.
