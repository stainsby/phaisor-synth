# ST.SCREEN.02 — Scaling the whole interface with one factor

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want one setting that makes the whole instrument bigger or smaller, so that
I can work on a laptop or on a large monitor.

The layout must not change with the size: the screen at one size is the same arrangement as the
screen at another, with every part scaled together. If anything keeps its size — a label, a gap, a
border — the layout comes apart at some sizes.

## How the person interacts

The window cannot be resized by dragging its edge. It is a fixed size, because a resizable window
whose content does not scale only gains empty space.

Instead the person sets one number, the scaling factor, and everything changes size together: the
window, the tiles the layout is built from, the controls in them, the gaps between them and the
lettering. At a factor of 1 they get the size the instrument was designed at. At 2 everything is
twice as large; at 0.6, smaller. Nothing moves relative to anything else: the same controls sit in
the same groups in the same panels, so a person who has learned where a control is does not have to
learn again.

They set it in either of two places: on the command line when they start the instrument, or in the
Settings menu behind the cog at the top right of the window. Setting it from the Settings menu means
they can try a size, see it, and try another without restarting.

It opens at 1 if they have never set it.

## Acceptance criteria

1. **Given** the instrument is running, **when** the person drags the window's edge or corner,
   **then** the window does not change size; and **when** the person makes it full screen, **then**
   every control stays reachable and nothing is cut off.
   - Both halves are confirmed by hand on a desktop, because the test display runs no window
     manager: there is no edge to drag and no full screen to grant. In full screen the controls
     occupy one region of the screen, which is acceptable.
2. **Given** the instrument is started with a scaling factor of 1 and then with a factor of 2,
   **when** both screens are photographed, **then** the second is the first at twice the size in
   every dimension — window, tiles, control sizes, gaps and lettering alike — within a stated
   tolerance, and no element has kept its original size.
   - This catches the usual fault: a border that does not scale while the padding beside it does,
     which leaves a layout correct only at a factor of 1.
3. **Given** the instrument is running at some factor, **when** the person changes the factor in the
   Settings menu, **then** the whole screen redraws at the new size without the instrument being
   restarted and without any sounding note being interrupted.
4. **Given** the instrument has never been started before, **when** it is started with nothing said
   about the scaling factor, **then** it opens at a factor of 1.
5. **Given** a scaling factor is given that is absurd — zero, negative, enormous, or not a number at
   all — **when** the instrument starts, **then** it opens at a size a person can actually use and
   says what it did, rather than opening a window with no content or one larger than the screen.
   This is the boundary case. The factor arrives from a command line and from a text field, and both
   can carry anything at all.
6. **Given** the person has set a scaling factor they like, **when** they close the instrument and
   open it again, **then** it opens at that factor, as every other global setting does.

## How this could be checked by machine

Criteria 2 to 6 can be checked by machine here, because the interface runs on a virtual display,
unattended. Criterion 1 cannot, for the reason below.

- Criterion 1 is confirmed by hand on a desktop. What the machine can do here is ask the running
  window whether it can be resized — `the_window_refuses_to_be_resized` — which is weaker than a
  drag, but checks the window on the screen rather than the setting in `crates/ui/tauri.conf.json`.
- **Criterion 2** starts the instrument at each factor, reads the position and size of every element
  from the running page, and checks that the second set is the first multiplied by two. The tolerance
  exists because a browser lays text out in whole pixels and a doubled layout will not agree to the
  last unit everywhere; the tolerance is the test's own number and not this story's.
- **Criteria 3 and 4** are read off the running instrument directly.
- **Criterion 5** is a table of bad values, each started and each checked for a usable window.
- **Criterion 6** is a close and a reopen, the same check the other remembered settings already
  have.

Which factor a person wants to work at, and whether the lettering is comfortable at it, cannot be
settled by machine. That is checked by eye, with one look at the screen.
