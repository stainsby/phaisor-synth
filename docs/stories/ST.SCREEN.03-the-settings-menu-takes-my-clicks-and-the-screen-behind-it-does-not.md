# ST.SCREEN.03 — The open Settings menu blocks clicks to the screen behind it

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want an open Settings menu to take every click, so that a missed click cannot
move a control behind it and change my patch.

## How the person interacts

The menu opens from a single control at the top right of the window and covers part of the screen.
While it is open the designer reads it, changes something in it, and closes it, by pressing that
control again, by pressing away from the menu, or with the keyboard.

They expect the screen behind it to be inert: not hidden, and not greyed out to the point of being
unreadable — they can still see what the instrument holds — but not reachable by a click aimed at the
menu and missed.

## Acceptance criteria

1. **Given** the Settings menu is open, **when** a press lands on a control behind it, **then** that
   control does not change and the menu closes. This is the criterion the story exists for.
2. **Given** the Settings menu is open, **when** the whole of it is measured against the window,
   **then** all of it is visible: nothing is cut off by an edge or by anything drawn over it.
3. **Given** the Settings menu is closed, **when** a press lands anywhere on the screen, **then** the
   control under it behaves exactly as it does when the menu has never been opened. This is the
   unwanted case: a menu that leaves the screen inert after it closes is worse than one that never
   blocked it.
4. **Given** the Settings menu is open, **when** the control that opened it is pressed again,
   **then** it closes and nothing else on the screen changes.
5. **Given** a setting inside the menu is changed and the menu is then closed, **when** the
   instrument is closed and opened again, **then** that setting is as it was left. This is the
   general rule for global settings, applied here rather than restated as a second rule.

## How this could be checked by machine

All five can be. The route that drives and reads the running instrument can open the menu, be told
where to press, and read back both what is lit and what every control holds; criterion 2 is what
`what_a_press_opens_can_actually_be_seen` already measures, after every clip and after the window's
own edges. Nothing here needs a person.

## What this story does not ask for

- **What is in the menu.** Which settings live behind the cog rather than on the main screen is a
  matter for the screen's design, and is settled elsewhere.
- **How the menu looks** — its colours, the shape of the control that opens it, whether that
  control's marking is the right colour. Appearance is judged by eye; a story cannot usefully
  assert it.
