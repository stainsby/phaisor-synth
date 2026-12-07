> Source template: docs/templates/specification.template.md

# CMP.UI.BUTTON — the button

- **Identifier:** `CMP.UI.BUTTON`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted, with the additions of 2026-11-21 |
| Implemented | complete |
| Tested | in part — four named tests assert five of the postconditions, wholly or in part; every postcondition says what asserts it, and those asserted by nothing are listed under *How it will be tested* |

**Current edition:** 2

## What it is

A button carrying a label or an icon. It occupies a tile alone, or sits in a run of half-tile
buttons that behave together as one control: the six waveform shapes, the eight keyboard level
scaling curves, the five portamento modes, the three modulation destinations.

A lit button means the setting it stands for is on. That is what distinguishes it from a label: the
transport button is red while the instrument is sounding, the cog is red while its menu is open, and
a selected waveform is filled in its family's colour with a glow behind it.

It is a component, not a set of appearance rules, for two reasons. It is the only control on the
screen with an on state, and that state is shared: one rule fills a lit button with its family's
colour, and the transport button, the cog, the algorithm button and every switch depend on it. And a
run of buttons behaves as one control, deciding for itself whether to occupy one row or two. Neither
is layout, and neither belongs to any panel.

**Where it lives.** `crates/ui/ui/js/buttons.js`: `buttonRun()` and the lighting of a button;
`crates/ui/ui/styles/controls.css` for the `.btn` rules; and the modules that build a run of
buttons with it. This departs from the project's rule that a child component is a module
inside its parent crate, and the departure is recorded rather than worked around: that rule is
written for Rust and this is not Rust.

## What drives it

Called on demand. A button is constructed by whichever `CMP.UI` capability owns the setting it
stands for, and told whether it is on when that capability is told the instrument has changed.

## What the person will see

No drawing, for the reason `CMP.UI.DIAL` gives under the same heading: every button is built.

## Constraints it must hold under

- It lays out on the grid and computes no size of its own. A button is a whole number of
  half-tiles in each direction, which is `CAP.UI.LAYOUT`'s.
- The content security policy silently drops a `style` attribute, so nothing here is sized by
  writing a value onto an element.
- An icon uses three stroke kinds and no more: a line, a filled shape, and a heavier line. An
  icon needing a fourth is a diagram and belongs elsewhere.
- An icon or a caret on a lit button is drawn dark by rules of its own, beside the lit rule.

## Capabilities it owns

### CAP.UI.BUTTON.PRESS — a button, and a run of them behaving as one control

- **What it does:** constructs a button carrying a label or an icon, or a run of half-tile buttons
  with one selected at a time, and reports a press.
- **Serves:** `ST.SCREEN.01`, criteria 1, 2 and 5; `ST.SCREEN.04`, criterion 1.
- **Takes in:** each button's label or icon; which of a run is selected; the press callback; and how
  many the tile holds per row.
- **Gives back:** the constructed button, or run.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - A button centres its contents, horizontally and vertically. Asserted by nothing.
  - A label never leaves its button, and where it will not fit the button clips it. That is
    `CAP.UI.LAYOUT`'s guarantee, stated there with the test that asserts it, and is not repeated
    here.
    - **What to do about a label that will not fit, in order**: wrap it, replace it with an icon,
      rotate the button, and only then make it wider than one tile. This is guidance to whoever adds
      a button, not a postcondition; the clipping is what happens when the guidance is not followed.
  - A button alone in a tile nearly fills it, inset four pixels beyond the tile's own padding,
    which leaves ten pixels to a group border. A button in a table cell is styled identically, so a
    switch does not change size according to the kind of row it stands in. Asserted by nothing.
  - A button in a run is half a tile wide, so a run of four occupies exactly two tiles, and an
    icon-only button is half a tile square. The gap between two buttons comes out of the button
    and never sits beside it. Asserted indirectly: `every_tile_sits_on_the_grid` fails if a run stops
    measuring whole tiles; the half-tile size of each button is asserted by nothing.
  - Two neighbouring buttons in one tile are at least twice the tile padding apart, which the
    seven-tenths inset gives every run. The eight actions beside the routing picture are the one
    exception to half a tile: text buttons of one size in a single column, New, Save, Rename,
    Delete, Add op, Clone op, Reset op and Remove op, as `CMP.UI.ALGORITHM` states. They are also
    the one exception to the gap: they stand one tile padding apart.
    Asserted by
    `nothing_is_crowded_against_its_neighbour`, which measures every pair of neighbouring controls in
    one group.
  - A run of picture buttons names the current choice in words, so the setting reads as a named
    choice: the five glide modes and the mod wheel's destinations. The words are the lit button's
    own name, or the lit names joined with " + " where several can be lit, and "off" where the mod
    wheel has no destination. They are set in a dial's reading style — its size, weight and family
    colour — under the run. Three runs of pictures have no words: the release curve in the settings
    popup, a setting of the instrument and not of a patch; and the LFO's six waveforms and the
    keyboard level scaling's two rows of curves, which show no words (`ST.SCREEN.04` criterion 1
    records the two exceptions). Each of their buttons' hover text names
    its choice. Asserted
    by `every_icon_choice_shows_its_name`, which compares the words with the lit buttons on the
    opening screen and again after two of the named runs are changed, and checks the words lie
    inside their own box; and by `the_lfo_shapes_and_the_keyboard_curves_show_no_words`, which checks
    the two runs show no words, on the opening screen and after the LFO waveform is changed, and that
    each of their buttons' hover text names its choice.
  - A button in a run is inset proportionally rather than by the lone button's four pixels,
    drawn at seven tenths of its cell, and the tile holding a run gives up its horizontal padding.
    This is why a run of four measures exactly two tiles: the tile's own six pixels each side would
    leave 180 of 192 and wrap the fourth button to a second row. Asserted indirectly:
    `every_tile_sits_on_the_grid` fails if a run stops measuring two tiles.
  - The pixel figures and the seven tenths above are structural constants, which a specification
    may state: a person chose them, and no measurement would change them. The six and the
    192 are the tile's, and are `CAP.UI.LAYOUT`'s.
  - A run longer than the tiles it is given wraps to two rows rather than shrinking, because a
    half-tile button is half a tile regardless. Asserted by nothing.
  - A disabled button cannot be pressed and takes the disabled colour and border, the Algorithm
    group's actions included, which carry a border like any other button. Asserted by nothing,
    except those actions' colours, which `the_patch_actions_are_green_blue_and_red` reads greyed out
    and not.
- **How it fails:** it does not.

### CAP.UI.BUTTON.LIT — the on state

- **What it does:** fills a button with its family's colour and applies a glow while the setting it
  stands for is on.
- **Serves:** `internal`. It is how every switch on the screen shows its state; no story asks for
  the mechanism, and the settings themselves belong to other capabilities.
- **Takes in:** whether the setting is on, and which family the button belongs to.
- **Gives back:** the button, lit or not.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - A lit button is filled with its family's colour and carries a three-layer glow, taking amber
    where the control belongs to no family. Asserted by nothing.
  - One rule defines the lit appearance and every lit control references it, so a change reaches
    all of them at once — `no_rule_of_the_screen_is_written_twice`, in
    `crates/ui/tests/the_pages_markup_and_styles.rs`, which normalises every rule body of three or
    more declarations and fails where one appears under two selectors.
    - That test guards the single definition and not the appearance. It reads no colour and
      counts no layer: it would pass unchanged if a lit button were filled black. The two are stated
      separately so that neither is read as guarded by the other.
  - A control joins a family by carrying one class, and that class sets both the ring colour a
    dial reads and the fill a lit button reads. The four families and their exact colour values are
    a design choice: the waveform controls, level, rate, and pitch/modulation/feedback.
    Asserted by nothing.
  - The stop colour is not a family. It means "this stops the instrument" or "this closes
    something", and nothing else wears it. The transport button wears it only while the instrument
    is sounding, since red on a silent instrument would offer to stop something that is not
    happening. The cog and the algorithm button wear it only while what they open is showing.
    Asserted by nothing.
  - An icon on a lit button, and a caret on one, are drawn dark against the fill, by their own
    rules beside the lit rule: `.btn.on .icon`, and `.btn.on .arrow` with the cog's caret named
    alongside. The page has a second set of rules for the icon; the icon does not inherit the
    button's colour. Asserted by nothing.
- **How it fails:** it does not. A button in no family lights amber, which is an answer rather than
  an omission.

## What it depends on

- **`CAP.UI.LAYOUT`, from `CMP.UI`**: the tile, the half-tile, the padding and the scaling factor.
  Nothing here computes a size of its own.

**No external dependency.** Every button is built from the page's own elements.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.BUTTON"
provides = [
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
]

[consumes]
"CAP.UI.BUTTON.PRESS" = ["CAP.UI.LAYOUT"]
"CAP.UI.BUTTON.LIT" = ["CAP.UI.LAYOUT"]

[stories]
# ST.SCREEN.01 criteria 1, 2 and 5 — whole tiles, nothing crowded, a label never leaves its
# button. ST.SCREEN.04 criterion 1 — a run of pictures names the current choice.
"CAP.UI.BUTTON.PRESS" = ["ST.SCREEN.01", "ST.SCREEN.04"]
# The mechanism by which a switch shows its state. The settings themselves belong to other
# capabilities, and no story asks for the mechanism.
"CAP.UI.BUTTON.LIT" = ["internal"]
```

## How it will be tested

Five named tests are built and pass in the verification command. The four in
`crates/tooling/tests/what_the_running_screen_shows/` need the release build of the instrument and a
virtual display, so they are marked ignored and the verification command runs them with
`--ignored`; without either, each fails. The verification command builds the release binary
first, with `cargo build --release -p phaisor-ui`.

| Postcondition | Test |
|---|---|
| A run of buttons measures whole tiles | `every_tile_sits_on_the_grid`, in `crates/tooling/tests/what_the_running_screen_shows/layout.rs`, indirectly |
| Two neighbouring buttons in one tile are twice the padding apart | `nothing_is_crowded_against_its_neighbour`, in the same file |
| A run of picture buttons names the current choice | `every_icon_choice_shows_its_name`, in the same file |
| The LFO's waveforms and the keyboard level scaling curves show no words, and their hover text names each choice | `the_lfo_shapes_and_the_keyboard_curves_show_no_words`, in the same file |
| One rule defines the lit appearance | `no_rule_of_the_screen_is_written_twice`, in `crates/ui/tests/the_pages_markup_and_styles.rs` |

**What is asserted by nothing**: that a button centres its contents; that a lone button nearly fills
its tile, the same in a table cell; that a button in a run is half a tile; that a long run wraps
rather than shrinking; that a disabled button cannot be pressed and is greyed out; that a lit button
takes its family's colour and glow; that one class joins a control to a family; what the stop colour
means and when it is worn; and that an icon or caret on a lit button is drawn dark.

Each is reachable from what the screen measurement already reports. It returns every button's box,
and it could be asked for computed colours as readily as for positions. None is built because the
measurement was written to answer the grid's questions and has not yet been asked a colour question.

## What is deliberately not here

- **The grid**, and that a label stays inside its button. `CAP.UI.LAYOUT`.
- **What any particular button does.** A button does not know what it switches.
- **The drop-down's button.** A drop-down is a button, a chevron and a list; `CMP.UI.CHOOSER` owns
  that and consumes this.
- **The chips**, the pill-shaped pair showing whether an operator's frequency is a ratio or fixed.
  They are the last switches on the screen that are not a run of tile buttons, and folding them in
  would describe a control that is not this one. They stay with `CAP.UI.OPERATOR.PITCH`.
