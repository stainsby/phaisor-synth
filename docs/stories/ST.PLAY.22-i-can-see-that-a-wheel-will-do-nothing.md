# ST.PLAY.22 — Wheel destinations the loaded patch ignores are greyed out

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a player, I want the screen to show which wheel destinations the loaded patch responds to, so
that I never move a wheel that does nothing while playing.

## How the person interacts

The player is at the keyboard and glances at the screen, which is the case the Player role records
as real. Near where the wheels' settings are shown, each destination a wheel can act on is marked.

A destination the loaded patch does not respond to is greyed out: visible, so the player can see it
exists, and plainly not in use. The marking follows the patch: loading a different patch changes
which destinations are live, without anything being pressed.

## Acceptance criteria

1. **Given** a patch that responds to a wheel destination is loaded, **when** the screen is
   photographed, **then** that destination is shown as live.
2. **Given** a patch that does not respond to a destination is loaded, **when** the screen is
   photographed, **then** that destination is greyed out.
3. **Given** a destination is greyed out, **when** the wheel is moved, **then** the sound does not
   change. The marking must be accurate, not decorative: a greyed-out control that still does
   something is worse than no marking.
4. **Given** a destination is greyed out, **when** a patch that does respond to it is loaded,
   **then** it is shown as live without anything else being pressed. This is the boundary case: a
   marking worked out once when the instrument opens is wrong the moment the patch changes.

## How this could be checked by machine

All four can be, and criteria 1, 2 and 4 by the route already in use: the running instrument is given
a patch, draws itself once, and records what every control is and whether it is available. Criterion
3 needs the audio, and is the same as every other test that renders a passage twice and compares bit
for bit. Nothing here needs a person.

## What this story does not ask for

- **What each wheel does** when it is live, or how far. That is settled elsewhere.
- **Which grey.** The exact colour of an unavailable control is appearance and is judged by eye;
  this story asks that the marking exists and is accurate.
