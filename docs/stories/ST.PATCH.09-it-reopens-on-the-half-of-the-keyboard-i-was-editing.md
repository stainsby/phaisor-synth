# ST.PATCH.09 — Reopening on the split being edited

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want the instrument to reopen editing the same split I was editing, so that
closing it overnight does not lose my place.

## How the person interacts

A split plays one patch below the split point and another above it. The designer edits one of those
two patches at a time, and closes the instrument. When they open it again the controls are editing
that same patch, and its name is highlighted in the list it came from.

An instrument whose keyboard has never been split opens editing the upper patch.

## Acceptance criteria

1. **Given** the instrument is editing the patch of one split, **when** it is closed and opened
   again, **then** the controls are editing that same patch, and its name is highlighted in the list
   it came from.
2. **Given** the instrument has never been opened before, **when** it opens, **then** it is editing
   the upper patch.
3. **Given** the instrument was last editing the lower patch, **when** it opens, **then** it is
   editing the lower patch.

## How this could be checked by machine

All three can be checked by the existing route that drives and reads the running instrument: open
it, read back which patch is highlighted, close it, open it again.

## What this story does not ask for

- Choosing which patch plays on each split. `ST.PATCH.07`.
- Editing one of the two patches without losing edits to the other. `ST.PATCH.08`.
- What plays when the split point is pushed to the top or bottom of the keyboard. `ST.PLAY.23`.
- How the split point is drawn on screen, or dragged. `ST.SCREEN.01`.
