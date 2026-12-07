# ST.SCREEN.01 — Every control on one tile grid, in named groups

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want every control to sit on one regular grid in a named group, so that I
can find a control by where it is.

The alternative is reading every label on the screen. A control sitting off the grid, or crowded
against its neighbour, is visible in a screenshot without anybody's opinion being needed.

## How the person interacts

They look at the screen. They do not do anything: this story is about what is in front of them
before they touch it.

The screen is divided into panels, and each panel holds one kind of thing. Every patch parameter is
in one panel, and nothing else is; the global settings are in another; the two patch lists run down
the right-hand edge. A person who wants to know whether a control is saved with the patch can tell
by which panel it is in.

Inside a panel, the layout is built from tiles: identical square cells, the unit of the layout grid.
Every control occupies a whole number of tiles. A dial takes one tile. A graph — the waveform, the
two envelopes, the keyboard scaling graph — takes three tiles across. Nothing takes a fraction of a
tile, so the left edges of the controls in one row line up with those in the row above.

Tiles fill a row from left to right and then start the next row down, as words fill a line of text.
A panel is a fixed number of tiles wide, so the person can see where each row ends.

Related controls sit together inside a named group. A rule runs across the top of the group carrying
its name, set in from the left corner, and a rule runs down its right; each stops short of the
corners. The last group across a panel has the top rule only. There is no box around a group.

Only one control on the whole screen is in the selected state at a time. Selecting a dial in one
group clears the selection anywhere else. Which operator is being edited is a different thing and is
not affected: it is what the panels show rather than a control in hand, and there is always exactly
one.

Nothing is crowded against anything else. Every tile carries the same padding inside it, so any two
neighbouring controls are the same distance apart wherever they are on the screen.

Buttons are a whole number of half-tiles in each direction, sized from the button rather than from
the tile it sits in, so that a row of four half-tile buttons is exactly two tiles wide and lines up
with the two dials above it. A button's text stays inside the button.

## Acceptance criteria

1. **Given** the instrument is running, **when** the screen is photographed, **then** every
   control's left edge and top edge sit on the tile grid, and a run of n tiles measures exactly n
   times the tile size. The two patch lists down the right-hand edge, and the split slider between
   them, are not in tiles: they run the full length of their space.
2. **Given** the instrument is running, **when** the screen is photographed, **then** no two
   neighbouring controls are closer to each other than twice the standard tile padding, anywhere on
   the screen, except the Algorithm group's column of eight action buttons, which stand one tile
   padding apart.
3. **Given** the instrument is running, **when** the screen is photographed, **then** every control
   that a saved patch carries is inside one panel, and no *control* that a saved patch does not carry
   is inside that panel. This criterion decides which panel a control belongs in, and it is
   checkable against what a saved patch actually holds rather than against anybody's memory of it.
   - The buttons that act on the patch are not controls and are not counted here. Add, Remove,
     Reset, Clone, the Algorithm chooser, New, Save, Rename and Delete sit in the Patch panel. A
     button acts on the panel's patch and belongs beside it; this criterion is for stopping a
     *setting* landing in the wrong panel.
4. **Given** a group holds more controls than fit across its panel, **when** the screen is
   photographed, **then** the controls that do not fit appear on the next row down, complete, rather
   than being clipped, shrunk, or pushed outside the panel. This is the boundary case: a layout that
   only works when everything happens to fit is not a layout.
5. **Given** any button on the screen, **when** the screen is photographed, **then** its text lies
   wholly inside it. A word that runs out of its button and across its neighbour is easy to miss in a
   screenshot, which is why a machine checks this.
6. **Given** every group on the screen, **when** the screen is photographed, **then** each group's
   name sits on the rule across its top, set in from the left corner, and each group is separated
   from the next by two rules — one across the top carrying that name and one down the right, each
   stopping short of the corners — with the last group across a panel carrying the top rule only.
7. **Given** a control is in the selected state and the person selects a control in a different
   panel, **then** the first control is no longer in the selected state, so that exactly one control
   on the whole screen is selected at any moment. Selecting nothing is allowed — pressing a selected
   control clears it — so the criterion is "at most one", never "always one".
8. **Given** one part of the screen fails to draw, **when** the screen is photographed, **then**
   every other part is still drawn, and the part that failed is outlined and says why when the
   pointer rests on it.

## How this could be checked by machine

All eight can be checked by machine, and none of them needs a person. The interface already runs on
a virtual display, unattended, and every check below reads what the running page reports about its
own elements — positions, sizes, and which of them is lit — rather than reading pixels out of a
screenshot.

Two different things are checked by machine here.

- **What the page reports about itself**, which is what the criteria are checked against. It is
  exact, it names the control that is wrong, and it cannot see anything the page is unaware of.
- **What the screen actually looks like**, which this project's testing rules ask for: an automated
  test starts the instrument unattended, drives it, captures what it displays as an image, and
  checks that image.
  - Nothing does this yet. In its place are finer written descriptions of the controls the screen
    is assembled from.
  - What is still checked from an image: a screenshot is taken before and after any change to the
    page's own style rules and compared pixel by pixel. That guards against a change; it does not
    check the screen against a design.

The two methods never stand in for each other. Reading the page's own numbers cannot see a control
drawn in the wrong colour or hidden behind something; comparing images cannot say which control is
half a tile out. With the image check unmet, only the first of those two blind spots is covered.

Criterion 7 is settled by driving the screen rather than by measuring it: the measuring run reports
which controls are lit as well as where they are, so a machine selects every ring of every dial in
turn and reads back that exactly one is lit at the end. `only_one_control_is_selected_at_a_time`
asserts it.

- **Criteria 1 and 2** are read straight off the page: each element's position, size and the gaps
  between them, compared with the tile size and the padding.
- Criterion 6 is not checked by anything. No test asserts where a group's name sits or that the
  two rules are drawn; `CAP.UI.LAYOUT` states the rule and says nothing asserts it. The two rules are
  what the eye reads first, so this is a real gap.
- **Criterion 3** compares the list of controls inside the patch panel with the parameters a saved
  patch actually holds, taken from the code that reads and writes a patch file rather than from a
  hand-typed list.
- **Criterion 4** is checked by shrinking a group's width until its contents cannot fit and reading
  where they land. `a_group_too_wide_for_its_panel_wraps_whole` does this.
- **Criterion 5** compares each button's text width with the button's own width.
- **Criterion 8** plants a fault in one part and checks that the parts either side are still drawn
  and the failing part is named: `one_part_failing_leaves_the_others_drawn`.

Whether the arrangement is a good one — whether these controls belong in this group, whether this
group belongs in this panel, whether the screen reads well — cannot be settled by machine. It is
judged by eye, against the built instrument.
