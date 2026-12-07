> Source template: docs/templates/specification.template.md

# CMP.UI.ALGORITHM — the operators present, and how they are routed

- **Identifier:** `CMP.UI.ALGORITHM`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes. It is the Algorithm panel.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted as part of `CMP.UI` edition 27, from which this text was moved without a change to any guarantee, with the additions of 2026-11-21 |
| Implemented | complete, in `crates/ui/` |
| Tested | by machine, in part — every postcondition names the test that asserts it, or says that nothing does |

**Current edition:** 1

## What it is

The Algorithm panel. It draws the operators present as boxes, with the modulation routing between
them and which of them are carriers; it adds, removes, resets and clones an operator; it selects the
operator being edited and any others selected with it; and it makes and breaks connections, or loads
one of the thirty-two DX7 algorithms. What is drawn is what the engine plays.

It is a component because its two capabilities are one subject: which operators a patch is built
from and how they modulate each other. A reader looking for how a connection is made has no reason
to read how one operator's envelope is edited.

## What drives it

Called on demand by the running interface `CAP.UI.RUN` opens, when the person operates one of the
controls here. It holds no clock: redrawing is caused by change, which is `CMP.UI`'s rule for the
whole screen.

## What the person will see

The algorithm is drawn as six boxes with arrows between them, laid out as the reference instrument's
own algorithm diagrams are, with carriers filled and the operator being edited outlined in amber.
The structure of the patch is visible at a glance without reading anything.

A refusal appears next to the routing picture, in the engine's own words, at the moment a connection
that cannot work is attempted.

It never scrolls, and that is a property of the instrument rather than a layout choice. With six
operators an algorithm is at most six deep and six wide; that worst case is known in advance and the
pane is sized for it, with operator boxes drawn more compactly as a chain deepens. There is no
scrollbar: it would hide part of a picture that is useful only when seen whole.

## Constraints it must hold under

Every constraint `CMP.UI` sets holds here, the first above all: sound comes first, and nothing here
runs on the audio thread or makes it wait. Where each control sits and how large it is comes from
`CAP.UI.LAYOUT`.

## Capabilities it owns

### CAP.UI.ALGORITHM.OPERATORS — add, remove and select the operators a patch is built from

- **What it does:** lets a person add an operator, remove one, reset one to its default settings,
  and clone one. Only the operators present are drawn, so a patch of two operators looks like a
  patch of two operators.
- **Takes in:** a press of Add op, Remove op, Reset op or Clone op, or of an operator's box with or
  without Shift or Ctrl, and which operators are selected.
- The eight actions of the Algorithm group are words, in one column at the group's left edge, all
  the same width and height: New, Save, Rename and Delete, which act on the patch
  (`CAP.UI.LIBRARY.PATCHES`), then Add op, Clone op, Reset op and Remove op. The column stands the
  tile's padding from the group's edge, in a tile of its own one wide and as deep as the group,
  three tiles; the routing picture has the three tiles beside it, two deep, and the Algorithm
  drop-down and Retrigger the two tiles under the picture's first two. They are the one exception to
  `CMP.UI`'s rule that a button is a whole number of half-tiles: eight in one column at twice the
  tile padding apart cannot be. Asserted by
  `the_eight_algorithm_actions_are_one_column_of_one_size`; the gap between two by
  `nothing_is_crowded_against_its_neighbour`, and every word inside its button by
  `no_word_leaves_its_button`.
- New is filled with the theme's green, Save and Rename with its blue, and Delete with its red,
  lettered dark as a filled button is, without a lit button's glow; the four operator actions are
  drawn as every other button is. A greyed-out one is greyed out as every button is. The column's
  buttons stand one tile padding apart. Asserted by `the_patch_actions_are_green_blue_and_red` and
  `nothing_is_crowded_against_its_neighbour`.
- **Gives back:** the screen redrawn with the operators present, selected and being edited.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  1. The instrument opens with one operator, present and already a carrier, so the player does not
     have to press Add op for the first operator every patch needs. Asserted by
     `the_instrument_opens_with_one_operator_present_and_a_carrier`.
  2. Add op adds the lowest-numbered operator not in use, as a carrier, at its default settings,
     and makes it the operator being edited. It is unavailable when all six are in use. Every
     operator the instrument creates, by opening, Add op or Reset op, has Level at the top of its
     dial; asserted by `a_new_operator_opens_at_full_level`.
  3. Remove takes an operator out, with every connection into or out of it. Whichever operator
     is being edited afterwards is one that is still present.
  4. The last operator cannot be removed. An instrument with no operators makes no sound and the
     only thing to do with it is press Add op.
  5. Reset restores an operator's own settings and leaves its connections alone: the connections
     belong to the algorithm rather than to the operator.
  6. Clone copies an operator's settings into a free operator, which becomes a pure carrier: a
     carrier with no connection in either direction. Guarantees 3 to 6, and the carrier and
     selection of guarantee 2, are asserted by `the_four_operator_actions_do_what_they_say`.
  7. An operator that is not present cannot be connected. Nothing on screen offers it; the guard
     exists because a connection to an operator that is not drawn is the one state the picture could
     not explain. Asserted by `an_operator_that_is_not_present_cannot_be_wired`.
  8. Several operators can be selected at once, and selecting is passive. Holding Shift or Ctrl
     while pressing a box adds that operator to the selection or removes it; pressing a box alone
     selects that operator only. Nothing about the sound changes when the selection changes,
     asserted bit for bit by `picking_several_parts_leaves_the_patch_alone`. The operator being
     edited cannot be deselected, because the two editing panels show it and there is nothing to
     show instead.
  9. Remove and Reset act on every selected operator. This narrows guarantee 4 rather than
     contradicting it: where the selection covers every operator present, Remove leaves one behind
     at its default settings instead of refusing, so the instrument is never left silent either
     way. Both halves are asserted by `reset_and_remove_act_on_the_whole_picking`.
  10. Clone is offered only when exactly one operator is selected and there is a free operator to
     copy into. Cloning several at once has no defined meaning. The
     instrument refuses it as well as the screen not offering it, so the rule has one home.
     - The page's lint rule `page/availability-decided-once`, in
       `crates/ui/eslint-rules/availability-decided-once.js`, guards it, reading every module of the
       page and failing where one control's availability is decided in more than one place.
- **How it fails:** an action that is not available — Add op with six in use, Clone op with other
  than one selected or no operator free — is refused by the instrument as well as not offered on the
  screen, and nothing changes.
- **What it deliberately does not do.** It does not change the engine. The engine still has six
  operators; one that is not present is silent and connected to nothing, which the engine already
  handles. Being present is a fact about the screen, not about the sound.
- **What a saved patch holds:** only the operators present, each saying which one it is. A file
  listing six and naming none of them is read as six present, which is what it meant: the numbers
  are optional within the current contents version, and no file is converted for them. Asserted by
  `a_sound_with_operators_missing_comes_back_the_same` and
  `a_patch_listing_six_operators_without_numbers_loads_as_six` in `CMP.PATCH`.
- **Serves:** `ST.PATCH.01`, and `ST.VOICE.03` — I shape several operators of a patch together,
  which is what guarantees 8 to 10 are about.
- **Uses:** `CAP.ENGINE.GRAPH.CONNECT`.

### CAP.UI.ALGORITHM.WIRE — see and change how the operators present are connected

- **What it does:** draws the operators that are present, which of them modulate which, and which
  are carriers; lets a person add and remove connections and change which operators are carriers;
  and shows a refusal in plain words at the moment a connection that cannot work is attempted.
- **How a person does it**:
  1. Click an operator: it is selected, and the waveform and envelope panels show it.
  2. Press anywhere on an operator's box, its speaker and feedback mark included, drag onto any
     part of another operator's box and release: the first modulates the second. A press that
     barely moves is not a drag, so a press on a mark released where it was does what that mark does
     (steps 6 and 7), and none of the three drags switches a speaker. A drag that starts anywhere
     but on a box changes no connection; asserted by nothing. Asserted by
     `an_operator_is_wired_by_a_drag_from_anywhere_on_its_box`, which drags from a speaker, a
     feedback mark and the middle of a box onto each of those three, as a pointer lands, and reads
     that every part of every box takes a pointer over its whole area.
  3. Boxes keep clear space between them: side by side, and between one row and the next.
     Asserted by `boxes_side_by_side_keep_their_distance`, across all thirty-two DX7 algorithms, and
     `every_box_is_inside_the_panel`, which own the two distances.
  4. A drag that would close a loop turns the target red while hovered, shows the engine's own
     refusal, and snaps back on release. Nothing changes.
  5. Click a connection: it turns amber, drawn thicker. Click it again or press Delete to remove
     it. A connection is drawn wide enough to see at a glance, inside a wider band that takes the
     press; under the pointer it turns near-white, so hovered and selected are told apart. The boxes
     are drawn over the band, so it never takes a press meant for a box. The two widths on the
     screen are asserted by `an_operator_is_wired_by_a_drag_from_anywhere_on_its_box`, which owns
     their least values.
  6. Click the speaker inside an operator's box: the operator becomes a carrier, or stops being
     one, and is selected. This is the only way an operator reaches the output, and it is one click
     rather than a menu because it is what is most often changed while listening.
  7. Click the feedback mark inside an operator's box: the operator is selected. The mark shows
     whether the operator has feedback; the Feedback dial sets it. Steps 6 and 7 are asserted by
     `an_operator_is_wired_by_a_drag_from_anywhere_on_its_box`.
- There is no undo in this release, deliberately. Removing a connection and making it again
  restores the sound bit for bit, which `CAP.ENGINE.GRAPH.CONNECT` guarantees, so the cost of a
  mistake is one click. General undo across every control is a larger feature and belongs to a
  release that asks for it.
- **Serves:** story `ST.VOICE.02` — I route the operators myself.
- **Takes in:** the current algorithm, and what the person does with the pointer.
- **Gives back:** the changed algorithm, or nothing when a change was refused.
- **True before it is used:** the interface is running and an algorithm exists, which is always the
  case, because an empty one is a valid algorithm.
- **Guaranteed afterwards:** what is drawn is what is playing, asserted by
  `the_wiring_drawn_is_the_wiring_played`, which reads the picture as data and compares it against
  the modulation graph the audio thread holds.
  - Every operator with feedback shows its own feedback icon, and no other operator does: one
    answer per box, read from that operator's own feedback amount. Asserted by
    `every_operator_with_feedback_shows_its_own_icon`. Any number of operators may have feedback at
    once, because feedback here is an amount each operator holds rather than a path in the routing.
    The DX7's single feedback loop is a property of its thirty-two algorithms, each of which names
    one operator to carry it, and not a limit on what a person may set afterwards. A refused
    connection changes neither the picture nor the sound, asserted by
    `a_refused_connection_changes_nothing`. The words shown on a refusal come from the engine, not
    from the interface, so there is one wording rather than two.
- **How it fails:** it does not. Every change either happens or is refused with a reason, and both
  leave the interface usable.

## What it depends on

- `CAP.ENGINE.GRAPH.CONNECT`, consumed by `CAP.UI.ALGORITHM.WIRE`, to make and break a connection
  and to have one that cannot work refused in the engine's own words.
- `CAP.ENGINE.GRAPH.CLASSIC`, consumed by `CAP.UI.ALGORITHM.WIRE`, for the DX7 algorithms.
- `CAP.UI.CHOOSER.CHOOSE`, from `CMP.UI.CHOOSER`, and `CAP.UI.BUTTON.PRESS`, from `CMP.UI.BUTTON`,
  consumed by `CAP.UI.ALGORITHM.WIRE`: the DX7 algorithms are offered by a drop-down whose button
  and whose thirty-two pictures are buttons.
- `CAP.UI.BUTTON.PRESS`, consumed by `CAP.UI.ALGORITHM.OPERATORS`: adding, removing, resetting and
  cloning an operator are four buttons, greyed out where the action cannot be taken.
- `CAP.ENGINE.GRAPH.CONNECT`, consumed by `CAP.UI.ALGORITHM.OPERATORS`: removing an operator breaks
  every connection into or out of it and stops it being a carrier.

No external dependency beyond those `CMP.UI` names.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.ALGORITHM"
provides = [
    "CAP.UI.ALGORITHM.OPERATORS",
    "CAP.UI.ALGORITHM.WIRE",
]

[consumes]
# Removing an operator breaks its connections through the engine's own routing rules.
"CAP.UI.ALGORITHM.OPERATORS" = ["CAP.UI.BUTTON.PRESS", "CAP.ENGINE.GRAPH.CONNECT"]
# The drop-down asks for one of the thirty-two algorithms by number.
"CAP.UI.ALGORITHM.WIRE" = [
    "CAP.ENGINE.GRAPH.CONNECT",
    "CAP.ENGINE.GRAPH.CLASSIC",
    "CAP.UI.CHOOSER.CHOOSE",
    "CAP.UI.BUTTON.PRESS",
]

[stories]
# `ST.VOICE.03`: selecting several operators at once.
"CAP.UI.ALGORITHM.OPERATORS" = ["ST.PATCH.01", "ST.VOICE.03"]
"CAP.UI.ALGORITHM.WIRE" = ["ST.VOICE.02"]
```

## How it will be tested

The rule `CMP.UI` sets holds here: every capability gets a test on its own and a test of it working
with what it consumes. Each is named in the postcondition it asserts, above.
`the_wiring_drawn_is_the_wiring_played` is the test of `CAP.UI.ALGORITHM.WIRE` with the engine: it
reads the picture as data and compares it against the graph the audio thread holds. The five
screen tests named here, in `crates/tooling/tests/what_the_running_screen_shows/`, need the release
build of the instrument and a virtual display, so a plain `cargo test` skips them; *Running the
tests* in `README.md` gives the command that runs them.

## What is deliberately not here

- **What an operator's own settings are.** `CMP.UI.OPERATOR`.
- **Undo.** No story asks for it. Removing a connection and making it again restores the sound bit
  for bit, so the cost of a mistake there is one click; general undo across every control is a
  larger feature and belongs to a release that asks for it.
