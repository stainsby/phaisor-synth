# ST.PATCH.08 — Editing either split without losing the other's edits

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want to edit the upper and lower splits' patches in turn, so that I can shape
a bass and a lead against each other.

The designer can change one split's patch, change the other's, and go back to the first with its
change still there, without saving and reloading in between. Otherwise the edits to whichever split
they left are lost.

## How the person interacts

The patch controls show one split's patch at a time, and that split's list is marked so the designer
can see which of the two the controls are editing.

Pressing the name shown in the other split's list moves the controls to that split. Nothing is
loaded and nothing is chosen afresh — both patches are already held — so only the target of the
controls changes.

A split whose patch has been changed since it was loaded or saved shows `(edited)` after the patch's
name. That is what the designer presses to come back to it.

A split that plays no keys cannot be selected for editing, because nothing edited there could be
heard. That happens with the split point at one of its ends, and in no other case.

## Acceptance criteria

1. **Given** both splits have a patch and the controls are editing one of them, **when** the name
   shown in the other split's list is pressed, **then** the controls show the other split's patch and
   edit it.
2. **Given** a change is made to one split's patch and the controls are then moved to the other split
   and back, **then** the first split's change is still there, and so is anything done to the second
   split's patch.
3. **Given** a split's patch has been changed since it was loaded or saved, **when** the screen is
   photographed, **then** that split's list shows the patch's name followed by `(edited)`.
4. **Given** the split point is at one end, so that one split plays no key, **when** the name in that
   split's list is pressed, **then** nothing happens and the controls stay where they were. This is
   the unwanted case: editing a split nobody can play would show a patch that is not being heard.
5. **Given** one split's patch has unsaved edits, **when** a different patch is chosen for that
   split, **then** the designer is asked before the edits are lost.
   - This is `ST.PATCH.06` applied to each split separately. A warning that watches only one split
     is worse than none, because it teaches the designer that the question always comes.

## How this could be checked by machine

All five can be checked without a person, by driving the running interface on a virtual display and
reading back what it holds. `either_side_can_be_edited_and_neither_loses_the_other_s_work` and
`choosing_on_one_list_after_editing_the_other_puts_nothing_at_stake` already do this for criteria 1,
2 and 5.

Criteria 3 and 4 are read off the running page: what each list shows, and what happens to the marked
split when an unavailable name is pressed.

Whether pressing a name is a natural way to move between the two splits cannot be settled by
machine. A person at the instrument judges that.
