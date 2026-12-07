# ST.PATCH.17 — Renaming or deleting the current patch beside Save

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R22

## The story

As a sound designer, I want to rename or delete the patch I am editing from beside Save, so that I
can tidy my banks without leaving the patch.

## How the person interacts

Below Save, beside the operator routing, are Rename and Delete. New, Save, Rename and Delete are
coloured so that they stand apart from the buttons that act on operators: New green, Save and Rename
blue, Delete red.

The designer presses Rename. The save dialog opens with the patch's name in it and no bank to
choose; they change the name and press Rename. The patch's list and heading show the new name.

The designer presses Delete. The instrument asks first, naming the patch and its bank. On Cancel
nothing changes. On Delete the patch is gone from its bank, and the first patch in the bank loads in
its place; if the bank is now empty, HOME's Piano loads.

## Acceptance criteria

1. **Given** a patch saved in one of the designer's own banks, **when** they look below Save,
   **then** Rename and Delete are there, with New, Save and Rename, Delete and the four operator
   buttons all one size, New green, Save and Rename blue, Delete red, and the operator buttons as
   they were.
2. **Given** a patch from HOME, or one never saved, **when** the designer looks at Rename and
   Delete, **then** both are greyed out and pressing them does nothing.
3. **Given** a saved patch, **when** the designer presses Rename, **then** the save dialog opens on
   the patch's own name; **when** they type a new name and confirm, **then** the patch's file is
   renamed in its bank, and its list and heading show the new name.
4. **Given** a saved patch, **when** the designer renames it to a name another patch in the bank
   has, **then** the dialog says so in words, and both patches are exactly as they were.
5. **Given** a saved patch, **when** the designer presses Delete, **then** the instrument asks
   first, naming the patch and its bank; **when** they choose Cancel, **then** nothing changes.
6. **Given** the question before Delete, **when** the designer confirms, **then** the patch is gone
   from its bank and from its folder, no other patch is touched, and the first patch in the bank is
   selected and loaded; **given** the bank is then empty, **then** HOME's Piano is selected and
   loaded instead.

## How this could be checked by machine

Every criterion can be: the buttons, their colours, whether each is greyed out, the question, the
dialog and what each list and heading shows are read off the running instrument on a virtual
display, and the bank's folder is read on disk before and after. Whether the colours sit well
together is judged by eye.

## What this story does not ask for

- **Renaming or deleting a bank, or several patches at once.** The bank manager does those
  (`ST.PATCH.13`).
- **Moving the patch to another bank while renaming it.** Saving into another bank does that.
- **Undo.** A Delete is asked about first and cannot be undone.
