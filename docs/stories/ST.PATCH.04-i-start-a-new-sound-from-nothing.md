# ST.PATCH.04 — Starting a new patch from an init patch

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R17

## The story

As a sound designer, I want one press that resets the patch to an init patch, so that I can begin
something new without hunting.

Without it, the designer loads whichever saved patch is least like what they are about to build.

## How the person interacts

The sound designer presses New. The patch being edited becomes the init patch, the same one the
instrument opens with, and the whole screen shows it. What is being edited is no longer any saved
patch, and the screen says so rather than going on naming the patch that was there before.

Nothing saved is touched. New changes what is being edited and nothing on disk.

Global settings are left alone: master volume, reverb, tuning and polyphony. They are the player's
set-up of their own instrument, not part of the patch being built, and loading a patch leaves them
alone for the same reason.

## Acceptance criteria

1. **Given** any patch at all is being edited, **when** the sound designer presses New, **then**
   every parameter on the screen reads as the init patch, and the instrument plays that patch.
2. **Given** a saved patch was loaded and then New is pressed, **when** the sound designer looks at
   what is selected, **then** it no longer names that saved patch.
3. **Given** a saved patch was loaded and then New is pressed, **when** the sound designer looks at
   their saved patches, **then** every one of them is exactly as it was. This is the unwanted case: a
   button that starts something new must not be able to lose something saved.
4. **Given** the instrument is playing and a key is held, **when** New is pressed, **then** the
   sound changes without a click, thump or gap, within the same bound every other patch change
   meets.
5. **Given** New is pressed, **when** the sound designer looks at the master volume, the reverb, the
   tuning and the polyphony, **then** all of them are where they were left.
6. **Given** New is pressed, or an operator is added or reset, **when** the sound designer looks at
   that operator's Level, **then** it is at the top of its dial.

## How this could be checked by machine

Every criterion here can be checked without a person. The first, second, fifth and sixth are
readings of what the interface shows, driven through the command path the button uses. The third is
a comparison of the saved patches before and after, file by file. The fourth is measured as every
other click in this project is, over the samples produced across the change.

Driving the interface's own command path shows that the behaviour happened: the command the button
sends was handled, the instrument's state changed as this story asks, and the reply to the screen
says so. This project drives the command rather than an extracted helper, because a test of a helper
can pass while the running program no longer calls it.

It does not show that the control is where a person can reach it. A button moved off the panel,
clipped, hidden or drawn in the wrong place still answers its command. That needs an image of the
screen, which is this project's testing rule, and `ST.SCREEN.01`'s screen checks meet it.
This story relies on those checks for that part.
