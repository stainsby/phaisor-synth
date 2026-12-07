> Source template: docs/templates/specification.template.md

# CMP.UI.CHOOSER — the drop-down

- **Identifier:** `CMP.UI.CHOOSER`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 1, 2026-09-11 |
| Implemented | complete |
| Tested | in part — three named tests assert four of the postconditions, wholly or in part; every postcondition says what asserts it, and those asserted by nothing are listed under *How it will be tested* |

**Current edition:** 1

## What it is

A drop-down: a button showing the current selection, a chevron, and the list it opens. The instances
built are the audio output and MIDI input device selectors, the bank selector of each patch list,
the Bank drop-down in the save box and in the Import box, and the algorithm picker, whose list is a
grid of diagrams rather than a column of labels.

It is a component of its own for two reasons. The list is rendered by this page rather than by a
native `<select>`, because a native one draws its own popup outside the page, cannot be styled from
it, and cannot be inspected by the screen tests. And it holds screen-wide state: opening one closes
every other, on a screen carrying several of them and a settings popup over the same layout.

**Where it lives.** In the page's JavaScript and style rules in `crates/ui/`, not in a Rust module.
This departs from the project's rule that a child component is a module inside its parent crate, and
the departure is recorded rather than worked around: that rule is written for Rust and this is not
Rust.

## What drives it

Called on demand, and also by the page itself, which watches while a list is open: a press
elsewhere on the screen closes the list and reaches nothing else, as *Guaranteed afterwards*
states; Escape closes it and returns the keyboard focus to its button; and a turn of the mouse
wheel elsewhere is held, so that it moves nothing behind the list, and leaves the list open.

## What the person will see

No drawing, for the reason `CMP.UI.DIAL` gives under the same heading. The algorithm picker is
one of the two overlays the screen measurement opens before measuring.

## Constraints it must hold under

- The list is rendered by this page. A native `<select>` popup cannot be styled or inspected
  from the page, so a native one cannot be used.
- A tile containing a drop-down does not clip. Every other tile clips deliberately, because a
  control overflowing its tile is a defect; an open list overflows by design.
- It lays out on the grid and computes no size of its own.
- The button width is fixed and does not track the selection. A button sized to its selection
  would reflow everything beside it on every change. The label is truncated with an ellipsis
  instead, so a long device name loses only its end.

## Capabilities it owns

### CAP.UI.CHOOSER.CHOOSE — render a drop-down and report its selection

- **What it does:** constructs a drop-down, displays the current selection, opens its list on a
  click, and reports the selection.
- **Serves:** `internal`. What each drop-down selects belongs to the capability owning that setting;
  no story asks for a drop-down as such.
- **Takes in:** the element to build into, the options in order, the current selection, a callback
  for a new selection, and the placeholder label for no selection.
- **Gives back:** the constructed drop-down, and the selection through the callback.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - The list is rendered by this page and never by a native `<select>`, so it is styled with the
    rest of the screen. Asserted by nothing.
  - Opening one closes every other, and a click elsewhere closes all of them and reaches
    nothing else. A press elsewhere closing the settings popup and opening nothing is asserted by
    `a_press_behind_the_settings_popup_reaches_nothing`; the same for an open drop-down list, and
    one list closing another, are asserted by nothing.
  - An open list is wholly visible — `what_a_press_opens_can_actually_be_seen`. Its own bounding
    box is not what is visible: every clipping ancestor contributes. The measurement computes the
    visible region after every clip and after the viewport edges, which is what makes this
    assertable.
  - A drop-down with no options is disabled and labelled "None found" rather than opening an
    empty list. Asserted by nothing.
  - The chevron has one style rule, shared — `no_rule_of_the_screen_is_written_twice`, in
    `crates/ui/tests/the_pages_markup_and_styles.rs`.
  - A drop-down whose button opens an overlay carries the active colour while that overlay is
    open, and only then. The page reads the overlay's own state rather than caching a flag,
    because there are four ways each overlay closes and a cached flag would have to be cleared in
    all four. `CAP.UI.BUTTON.LIT` applies the colour; what is guaranteed here is that the state read
    is the overlay's own. Asserted by nothing.
- **How it fails:** it does not. A click that opens nothing leaves the screen unchanged, and the
  screen measurement then reports no overlay, which is itself the finding.

## What it depends on

- **`CAP.UI.BUTTON.PRESS` and `CAP.UI.BUTTON.LIT`, from `CMP.UI.BUTTON`**: a drop-down is a button,
  a chevron and a list; the button is consumed, not reimplemented here.
- **`CAP.UI.LAYOUT`, from `CMP.UI`**: the tile, the padding and the scaling factor. That an open
  list is wholly visible is this capability's own guarantee, above.

**No external dependency.** The list, the chevron and the algorithm picker are built from the page's
own elements.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.CHOOSER"
provides = [
    "CAP.UI.CHOOSER.CHOOSE",
]

[consumes]
"CAP.UI.CHOOSER.CHOOSE" = [
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
    "CAP.UI.LAYOUT",
]

[stories]
# No story asks for a drop-down as such; what each one selects belongs to the capability owning
# that setting. `internal` is an assertion rather than a silence.
"CAP.UI.CHOOSER.CHOOSE" = ["internal"]
```

## How it will be tested

Three named tests are built and pass in the verification command. The two in
`crates/tooling/tests/what_the_running_screen_shows/` need the release build of the instrument and a
virtual display, so they are marked ignored and the verification command runs them with
`--ignored`; without either, each fails. The verification command builds the release binary
first, with `cargo build --release -p phaisor-ui`.

| Postcondition | Test |
|---|---|
| A press outside the open settings popup closes it and reaches nothing | `a_press_behind_the_settings_popup_reaches_nothing`, in `crates/tooling/tests/what_the_running_screen_shows/settings_menu.rs` |
| An open list is wholly visible | `what_a_press_opens_can_actually_be_seen`, in `crates/tooling/tests/what_the_running_screen_shows/layout.rs` |
| The chevron has one style rule | `no_rule_of_the_screen_is_written_twice`, in `crates/ui/tests/the_pages_markup_and_styles.rs` |

**What is asserted by nothing**: that the list is this page's rather than a native `<select>`'s;
that opening one list closes every other, and that a press outside an open list closes it and
reaches nothing; that an empty drop-down is disabled and labelled; and that a drop-down carries the
active colour only while its overlay is open. The second and third are reachable now: the screen
measurement accepts a click target and reports open overlays, so a run that opens one list and
counts open lists would assert the second directly.

## What is deliberately not here

- **The grid.** `CAP.UI.LAYOUT`'s.
- **The button.** `CMP.UI.BUTTON`, consumed rather than repeated.
- **The two modal dialogs**: the unsaved-changes confirmation, and the save-as name prompt. They
  are overlays as a list is, but they are not selection controls: they block interaction and wait.
  They belong to the capabilities that raise them, `CAP.UI.LIBRARY.PATCHES` above all.
- **The patch lists in the sidebars.** They are list boxes, not drop-downs: always open, filling
  their container, and scrolling. `CAP.UI.LIBRARY.PATCHES` owns them.
