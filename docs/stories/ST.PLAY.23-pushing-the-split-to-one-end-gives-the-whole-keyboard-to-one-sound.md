# ST.PLAY.23 — A split point at either end gives the whole keyboard to one patch

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a player, I want pushing the split point to an end to give the whole keyboard one patch, so that
I can drop back to a single patch mid-performance.

## How the person interacts

A split plays one patch below the split point and another above it. The player drags the split point
to the bottom of the keyboard, and every key plays the upper patch. They drag it to the top, and
every key plays the lower patch. Bringing it back to the middle gives each split its own patch again,
with nothing left over from the end position.

## Acceptance criteria

1. **Given** the split point is at the bottom of the keyboard, **when** any key is played, **then**
   the upper patch is what sounds.
2. **Given** the split point is at the top of the keyboard, **when** any key is played, **then** the
   lower patch is what sounds.
3. **Given** the split point is moved from an end back into the middle, **when** keys above and
   below it are played, **then** each plays the patch for its split.

## How this could be checked by machine

All three can be, and they need the audio rather than the screen: the same passage is rendered at
each split point and compared bit for bit with the patch that split holds. None of it needs a
person.

## What this story does not ask for

- Which of the two patches the instrument reopens editing. `ST.PATCH.09`.
- Choosing which patch plays on each split, or editing one without losing edits to the other.
  `ST.PATCH.07` and `ST.PATCH.08`.
- How the split point is drawn on screen, or dragged. `ST.SCREEN.01`.
