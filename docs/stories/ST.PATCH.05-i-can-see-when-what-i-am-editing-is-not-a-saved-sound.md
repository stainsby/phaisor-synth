# ST.PATCH.05 — An edited patch is marked as edited

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R17

## The story

As a sound designer, I want a saved patch's name marked as edited once what I am editing differs
from it, so that I know what I own.

Without the mark, the designer cannot tell whether what they hear is saved or would be lost. A
loaded patch's name would go on being shown however much the patch is changed, so the screen would
say something no longer true.

Nothing is saved automatically. An edited patch stays edited and unsaved until the sound designer
saves it, under a name they choose.

## How the person interacts

The sound designer loads a saved patch and its name is shown as the one selected. They change any
parameter at all — a dial, an envelope, the routing, the algorithm — and the name shown becomes the
patch's name followed by "(edited)". They save it under a name, and that name is shown alone. They
load it again and edit it again, and "(edited)" comes back.

Before anything has been loaded, the name reads "(unnamed)", because the patch the instrument opens
with is not a saved patch either.

Two places on the screen show the name, and they read alike. This story is about the Patch panel's
own heading, over the controls being edited. The Upper and Lower patch lists in the right-hand panel
carry the same mark: a list whose patch holds unsaved edits shows the patch's name followed by
"(edited)", and selecting that entry returns to the edited patch. A patch with no name gets no mark,
because "(unnamed)" already says nothing is saved.

## Acceptance criteria

1. **Given** the instrument has just been opened, **when** the sound designer looks at which patch
   is selected, **then** it reads "(unnamed)".
2. **Given** a saved patch has been loaded and nothing changed, **when** the sound designer looks,
   **then** it reads that patch's name.
3. **Given** a saved patch has been loaded, **when** the sound designer changes any parameter of the
   patch, **then** it reads that patch's name followed by "(edited)" from that moment on.
4. **Given** what is being edited is marked "(edited)" or reads "(unnamed)", **when** the sound
   designer saves it under a name, **then** it reads that name alone.
5. **Given** what is being edited has been changed and is marked "(edited)", **when** the sound
   designer does nothing further and closes the instrument, **then** nothing has been written to the
   patch it came from. This is the unwanted case: the instrument never saves on the sound designer's
   behalf.
6. **Given** the sound designer changes a global setting rather than a patch parameter — the master
   volume, the reverb, the tuning — **when** they look, **then** the patch's name stands unmarked,
   because they have not changed the patch. This is the story's boundary: adjusting the volume does
   not mark the patch edited.

## How this could be checked by machine

Every criterion can be checked without a person. Each is a reading of what the interface shows
after a stated action, driven through the interface's own command path, and the fifth is a
comparison of the saved file before and after, which this project already makes for the patches it
saves.

Driving the interface's own command path shows that the behaviour happened: the command the control
sends was handled, the instrument's state changed as this story asks, and the reply to the screen
says so. This project drives the command rather than an extracted helper, because a test of a helper
can pass while the running program no longer calls it.

It does not show that the control is where a person can reach it. A control moved off the panel,
clipped, hidden or drawn in the wrong place still answers its command. That needs an image of the
screen, which is this project's testing rule, and `ST.SCREEN.01`'s screen checks meet it.
This story relies on those checks for that part.

Criterion 3 needs a list of what counts as a change to the patch, and that list exists: it is what
this instrument writes into a saved patch. Anything in it is a change; anything not in it is not.
