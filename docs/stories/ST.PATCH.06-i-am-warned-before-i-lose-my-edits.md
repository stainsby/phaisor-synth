# ST.PATCH.06 — A warning before unsaved edits are discarded

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R17

## The story

As a sound designer, I want to be asked before unsaved edits are discarded, so that an hour of work
is not lost.

The control that discards them sits next to the one the designer meant to press. Once the
instrument shows that the patch being edited is not saved (`ST.PATCH.05`), it must not discard that
patch without asking.

## How the person interacts

The sound designer has changed a patch and not saved it. They press New, or choose a saved patch from
the list, and the instrument stops and asks: it says what will be lost and offers to go ahead or to
leave things as they are. If they go ahead, the new patch is loaded. If they leave things as they
are, nothing changes at all: the patch they were editing is still there, still edited, and still
selected in the list.

They are not asked when there is nothing to lose. With nothing changed since the patch was loaded or
saved, pressing New or choosing a patch takes effect at once.

The same question is asked wherever unsaved edits would be lost: moving the split point to either
end, which turns off a part holding edits, and closing the window.

## Acceptance criteria

1. **Given** the patch being edited has been changed and not saved, **when** the sound designer
   presses New, **then** they are asked before anything is changed, and told what would be lost.
2. **Given** the same, **when** the sound designer chooses a saved patch from the list, **then**
   they are asked in the same way.
3. **Given** they have been asked and they decline, **when** they look at the instrument, **then**
   the patch they were editing is exactly as it was, down to the last parameter, and it is still what
   the list shows as chosen.
   - A warning that loads part of the new patch anyway is worse than no warning.
4. **Given** they have been asked and they agree, **when** they look, **then** the new patch is
   loaded and what they were editing is gone.
5. **Given** the patch being edited has not been changed since it was loaded or saved, **when** the
   sound designer presses New or chooses a saved patch, **then** they are not asked and it happens at
   once. This is the unwanted case: a warning that appears when nothing is at stake is soon ignored,
   and then fails when it matters.
6. **Given** the instrument is playing, **when** the question is on the screen, **then** the audio
   goes on playing and keys go on sounding.

## How this could be checked by machine

Criteria 1 to 5 can be checked without a person, by driving the interface's own command path: each
is a stated starting state, one action, and a reading of what the instrument then holds. Criterion 3
is a comparison of the whole patch before and after, which this project already makes parameter by
parameter.

Driving the interface's own command path shows that the behaviour happened: the command the control
sends was handled, the instrument's state changed as this story asks, and the reply to the screen
says so. This project drives the command rather than an extracted helper, because a test of a helper
can pass while the running program no longer calls it.

It does not show that the control is where a person can reach it. A control moved off the panel,
clipped, hidden or drawn in the wrong place still answers its command. That needs an image of the
screen, which is this project's testing rule, and `ST.SCREEN.01`'s screen checks meet it.
This story relies on those checks for that part.

Criterion 6 can be checked in part. That the audio path is undisturbed while the question is on the
screen can be measured, by comparing a block rendered while it is showing with an undisturbed one,
which is the measurement this project already takes of what the screen costs the audio. Whether the
question looks right and reads clearly is a person's judgement, checked by a person at the
instrument.
