# ST.PATCH.07 — A patch list for each split, both in view

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a player, I want each split of the keyboard to have its own patch list, so that I can see at a
glance what each hand will play.

Both lists and the split point are in front of the player at the same time, so a split can be set
up without searching through a menu. With both in view, a player asked what their left hand will
play answers by reading; otherwise they have to open something, or play a key and listen.

## How the person interacts

They look at the panel down the right-hand side of the screen. It holds three things, in this order
from the top: the upper patch's list, the split point, and the lower patch's list.

Both lists are always visible, whatever the split point is set to. With the split point at one end,
so that one split plays no keys at all, that split's list is still there and is shown as
unavailable rather than hidden.

The split point is a slider across the range of an 88-note keyboard, with a mark at each octave and
a lighter mark at each fifth. Sliding it fully to one end leaves one split playing every key;
sliding it to the other end leaves the other split playing every key. In between, it shows which key
it is set to.

Each list shows which patch is chosen in it, in the same amber the status bar uses, set clear of the
list's own name so that it does not read as part of the heading.

## Acceptance criteria

1. **Given** the instrument is running, **when** the screen is photographed, **then** the upper
   patch's list, the split point and the lower patch's list are all visible in the right-hand panel,
   in that order from the top.
2. **Given** the split point is anywhere except its two ends, **when** a key below it is played and
   then a key at or above it, **then** the two keys sound the two different chosen patches.
3. **Given** the split point is at one end, so that one split plays no keys, **when** the screen is
   photographed, **then** that split's list is still visible and is shown as unavailable. This is the
   boundary case: the list is not hidden.
4. **Given** a patch is chosen in either list, **when** the screen is photographed, **then** that
   list shows the chosen patch's name, clear of the list's own name.
5. **Given** the instrument is closed with a split point set and a patch chosen for each split,
   **when** it is opened again, **then** the split point and both patches are as they were left,
   for every position of the split point, including both ends.
   - The two ends are easily written as the same number and read back as each other; that is the
     fault this criterion guards against.

## How this could be checked by machine

All five can be checked without a person. The interface runs on a virtual display, unattended.

- **Criteria 1, 3 and 4** are read off the running page: which elements exist, where they sit, and
  what they say.
- **Criterion 2** is checked by playing two notes through the audio path and comparing the output
  with the two chosen patches rendered separately.
- **Criterion 5** is checked by writing the settings file, reading it back, and comparing, which is
  what `every_split_point_survives_a_save_and_a_load` does for the split point.

Whether the layout reads naturally — the slider between the two lists, the choice of marks — cannot
be settled by machine. It is judged by eye, by a person at the instrument.
