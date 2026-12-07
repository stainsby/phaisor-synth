> Source template: docs/templates/specification.template.md

# CMP.UI.DIAL — the rotary control

- **Identifier:** `CMP.UI.DIAL`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes. 32 are built, and it is the control a person spends most of their time on
  this screen operating.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 5, 2026-11-14, the top of the operator's Level as the loudest an operator can be, and Feedback's range, given that Vel sens only reduces level; edition 4, the envelope levels in decibels on the Level dial's fader taper; edition 3, the operator's Level in decibels |
| Implemented | complete |
| Tested | in part — five named tests and two lint rules assert five of the postconditions, wholly or in part; every postcondition says what asserts it, and those asserted by nothing are listed under *How it will be tested* |

**Current edition:** 5

## What it is

A rotary control with two or three concentric rings, a label above and one numeric readout per ring
below. It is set by dragging, by the mouse wheel, by double-clicking, or by typing into a readout.

It is the instrument's principal control: the four waveform controls, the eight envelope
parameters, the operator's frequency, the master gain, the LFO's five dials, and the rest.

It is a component, not part of one, because it is built by one function, `dial()` in
`crates/ui/ui/js/dial.js`. It holds state of its own (which of its rings
is selected) and takes part in state the whole screen shares. It routes five gestures. It consumes
two capabilities from elsewhere.

It is not the gesture arithmetic: how far a drag moves a value, what Shift does to it, what a wheel
notch is worth. That is `CAP.UI.BAND` in `crates/ui/src/band.rs`, which this consumes. The dial asks
how far a movement should take a value and is told; it never computes it. A second copy of that
arithmetic in the page is a known source of faults.

**Where it lives.** `crates/ui/ui/js/dial.js`: the `dial()` function and the state of which ring
on the screen is selected; `crates/ui/ui/js/bands.js` for the bands an ordinary dial is built from;
`crates/ui/ui/js/dials.js` for the pitch conversions; and `crates/ui/ui/styles/dial.css` for its
style rules. This departs from the project's rule that a
child component is a module inside its parent crate, and the departure is recorded rather than
worked around: that rule is written for Rust and this is not Rust.

## What drives it

Called on demand. A dial is constructed by whichever `CMP.UI` capability owns the settings it shows,
and repainted when that capability is told the instrument has changed. Nothing here runs on a clock
or polls.

## What the person will see

No drawing: every dial here is built, and the screen as built shows it.

## Constraints it must hold under

- It lays out on the grid and computes no size of its own. The tile, the padding and the scaling
  factor are `CAP.UI.LAYOUT`'s.
- The content security policy silently drops a `style` attribute. A dial's size and its cell's
  span are classes, never values written onto an element.
- It must be legible at every scaling factor, so every length that styles it is multiplied by
  the factor. A border is the exception and does not scale.
- The screen measurement must be able to see it. The instrument can be asked to render once and
  report where every dial ended up and which is selected. A behaviour the measurement cannot see
  cannot be asserted.

## Capabilities it owns

### CAP.UI.DIAL.DRAW — construct a dial and keep it showing the instrument's state

- **What it does:** constructs one dial from a description of its rings, and repaints it whenever
  the instrument's settings change.
- **Serves:** `ST.WAVEFORM.05` criterion 2, because a ring draws marks only where they stay legible,
  which keeps a crowded control from showing a smear; and `ST.SCREEN.04` criterion 1, because every
  ring shows its value as a number beneath the dial, criterion 2, as the guarantee on a reading
  typed back sets out, and criterion 3, as the guarantee on what number a readout shows sets out.
  What a dial sets belongs to whichever capability owns that setting; no story asks for a dial as
  such.
- **Takes in:** the element to build into; the label, the hover text, and the family; and one
  descriptor per ring giving how to read its value, how to format it, and the callback for a change.
- **Gives back:** the constructed control, and a handle its owner repaints it through.
- **True before it is used:** the instrument has published the settings the rings read.
- **Guaranteed afterwards:**
  - A dial has two rings or three, and the count sets its size. Three rings make it the larger
    size, two tiles by two, because at one tile three rings collide. The sizing is asserted by
    `every_tile_sits_on_the_grid`; that a three-ring dial is drawn larger is asserted by nothing.
  - A two-ring dial colours its outer ring only, showing the fine ring's position as a marker on
    a dark track. A three-ring dial colours all three. The distinction is between a setting and
    a trim: a two-ring dial's fine ring is not a second value competing with the first, and the
    pitch control's three rings are three settings. Asserted by nothing.
  - One knob, on the outermost ring, at the end of the coloured arc. Asserted by nothing.
  - A ring whose value wraps is drawn as a closed ring with no gap, so nothing suggests an end
    where there is none. Whether a value wraps is not this capability's to decide; it belongs to
    whichever capability owns the setting, and what a gesture does at either end is `CAP.UI.BAND`'s.
    Asserted by nothing: `an_angle_control_wraps_at_both_ends` asserts the value's behaviour, not
    the drawing.
  - A ring draws its tick marks only where they are distinguishable: the arc between two of them
    is at least the ring's stroke width, or none are drawn. This is a rule rather than a number, and
    it is what leaves the pitch control with no marks without anything saying "no marks" for it.
    Asserted by nothing.
  - A ring takes its family's colour from the class its cell carries, and amber where the
    control belongs to no family. Every control on the screen belongs to one of the four families,
    so the fallback is not reached at present; it stays because the next control
    added may need it. Asserted by nothing.
  - A readout being typed into is never overwritten by the instrument's own value. Asserted by
    nothing.
  - What number a readout shows. The dial shows what the descriptor's format gives; the format
    is written by the capability that owns the setting. As built, across every dial on the screen:
    - A setting the DX7 also has reads in the DX7's own number, except the operator's Level and
      the envelope's four levels (below): the envelope's four rates, 0 to 99; the pitch envelope's
      eight, 0 to 99 with 50 as no shift; the LFO's Rate, Delay, Pitch (pitch modulation depth) and
      Level (amplitude modulation depth), 0 to 99, and its Pitch sens, 0 to 7; each operator's LFO
      depth (amplitude modulation sensitivity), 0 to 3; Rate scaling and Vel sens, 0 to 7; keyboard
      level scaling Depth below and Depth above, 0 to 99, and Break as a key name over the DX7's
      whole break-point range; Detune, -7 to +7; the pitch bend Step, 0 to 12, and the mod wheel's
      range on the DX7's own scales. Step is not in semitones: as on the DX7, its jump is twelve
      divided by how many whole steps of that size fit in an octave, so 5 jumps by 6 semitones and 7
      to 11 by 12; its number is the DX7's setting.
    - The pitch control's three rings read what the DX7 shows for an operator's frequency: the
      ratio, as `x` and the coarse step's multiple, a fine multiplier to five places, and a detune
      in cents to two.
    - The operator's Level reads in decibels below the loudest an operator can be, to a tenth, or
      `off`: `0.0 dB` at the top of its travel and `off` at the bottom. The top is the loudest an
      operator can be, because Vel sens only reduces level: the DX7's full
      output level raised by what Vel sens 7 added at the DX7's maximum velocity, 224 of its level
      steps, so the DX7's full output level reads −5.3 dB, and an operator at the top plays at the
      top at any velocity. Its travel is a fader taper, the operator's amplitude being the travel
      cubed, so half the travel is about −18 dB, a quarter about −36 dB, and the last tenth fades to
      silence; the DX7's even steps put half its travel 37 dB down, which plays as near silence. The
      amplitude is held on a step the dial reads wherever it is set, so the reading types back
      exactly: a tenth of a decibel of the DX7's full output level, up to the top, which is a step
      of its own; the top is not a whole number of tenths above that level, so a reading names its
      step 0.03 dB low, inside the half a tenth any reading to a tenth carries, and a Level saved
      before the top was raised stays where it was. Below the floor, 90 dB under the DX7's full
      output level and reading −95.3 dB, it is off. A level typed in decibels, with the unit or
      without it, sets it; `off` or anything below the floor silences it. Asserted by
      `the_level_dial_is_a_fader_in_decibels` and by the typed-back test.
    - The envelope's four levels read in decibels below full, to a tenth, or `off`, on the same
      fader taper as the operator's Level: the travel cubed is the amplitude asked for, so a
      quarter, a half and three quarters of the travel read as Level does there. The amplitude set
      is the nearest of the DX7's envelope levels, through the same table the import uses
      (`phaisor_patch::dx7::envelope_strength`), so the amplitudes a patch holds, and so every
      patch, are unchanged by the reading, and every reading types back exactly. Those levels are
      about 1.5 dB apart, so a wheel notch on either ring moves the level one of them up or down.
      The lowest, about −89.9 dB, is where the engine's envelope gives silence, and reads `off`. A
      level typed in decibels, with the unit or without it, sets the nearest; `off` sets the lowest.
      Asserted by `the_envelope_level_dials_are_faders_in_decibels` and by the typed-back test.
    - A setting in a real unit reads in it: the pitch bend Range and Transpose in semitones,
      shown as `2 st` and read the same typed with the unit or without it, which the DX7 also has;
      and, where the DX7 has no such setting, the pitch control's detune ring in cents, a fixed
      frequency in Hz to six significant figures, Volume in decibels (at the bottom of its travel it
      reads `−∞ dB`, and `−∞ dB` or `-inf` typed back sets it there, asserted by
      `the_volumes_bottom_reading_typed_back_is_silence`), Glide time in milliseconds or seconds,
      Concert tuning in Hz, the cutoff's threshold and masking level in decibels and its hold and
      release in milliseconds, Reverb level in decibels below its largest, or `off`, and the
      waveform's three angles in degrees — Departure (α) 0 to 90, Tilt (γ) 0 to 180, Bearing (β) 0
      to 360 — because the engine turns Departure and Tilt through half a turn and Bearing through a
      whole one, and Departure's dial stops a quarter turn from the sine, the narrowed dial of
      `CAP.ENGINE.WAVE.FOLD` (`crates/ui/src/controls.rs`, `TOPS`).
    - A setting with no real unit reads as a plain number that types back exactly: Feedback,
      0.0000 to 1.3000, the amount of its own output by which an operator's phase is modulated, at
      maximum velocity, the top set so that every imported DX7 feedback (at most 1.2976, raised by
      what Vel sens 7 added at maximum velocity) is within reach; Modulation, 0.0000 to 8.0000, RMS
      phase deviation in cycles of the modulated operator at maximum velocity, the peak deviation
      being that times the modulator waveform's peak-to-RMS ratio, about √2 for the near-sine; the
      Knot (δ), 0.00 to 1.00, a place along a travel laid out by ear; and Room size, 0.00 to 1.00,
      which sets the comb feedback gain. `ST.SCREEN.04` criterion 3 asks for a real unit only where
      one exists, so this meets it.
    - Asserted by nothing as a whole. The formats are in the page. Some ranges behind them are
      asserted in Rust: `the_pitch_sensitivity_stops_at_seven_where_the_others_stop_at_ninety_nine`
      (the LFO's five) and `a_key_reads_as_a_note_and_an_octave` (Break). The text shown by every
      dial a saved patch carries is asserted, through the page's own rules, by the test under the
      next guarantee.
  - A reading typed back gives exactly the setting it was read from, for every dial a saved
    patch carries, and for the pitch bend Range and Step, with no exceptions: each setting is held
    on a step its reading can show, and the reading and the typed number pass through one
    conversion. An imported patch arrives on those steps: the import holds its frequencies on the
    steps the pitch control and the fixed-frequency reading show, and gives every operator the most
    sine-like shape the four waveform dials can describe, as the instrument's own opening operator
    has. Asserted by `every_reading_typed_back_gives_the_setting_it_was_read_from`, in
    `crates/ui/src/run/typed_back.rs`, bit for bit, on the opening patch, a patch built by dragging
    every dial, and the 32 patches of a bank drawn across every parameter's range; and by
    `every_reading_from_the_dx7_collection_typed_back_gives_the_setting_it_was_read_from`, same
    file, on the 32 patches of the DX7's first factory bank; by
    `every_pitch_the_reference_instrument_can_hold_types_back_exactly`, same file, for all 3,600
    frequencies a DX7 operator can hold, so every frequency of every bank; and by
    `an_imported_shape_is_the_opening_shape_on_the_dials`, same file, for the shape. What holding
    them costs the sound is bounded in `CAP.PATCH.IMPORT`. A patch saved by an earlier version of
    the instrument, including one imported then, may hold a setting between two steps; it reads as
    the nearer step and is exact once that dial is moved. `ST.SCREEN.04` criterion 2 is met.
  - A dial reads the current settings and never a copy captured at construction — two rules of
    the page's lint configuration, `crates/ui/eslint.config.js`: one in `no-restricted-syntax`
    reporting a copy of part of the view held in a variable, and
    `page/getters-read-the-view-of-the-moment`, both written in
    `crates/ui/eslint-rules/getters-read-the-view-of-the-moment.js`.
- **How it fails:** a typed value the instrument cannot parse is rejected and the dial reverts to
  the instrument's own value. A gesture that would take a value past an end yields the value at that
  end, which is `CAP.UI.BAND`'s postcondition rather than this one's.

### CAP.UI.DIAL.CHOOSE — which ring the wheel and a double-click act on

- **What it does:** holds which single control on the screen is selected, and which of its rings,
  and displays both.
- **Serves:** `ST.SCREEN.01` criterion 7.
- **Takes in:** a press on a ring.
- **Gives back:** the screen's selection state, changed.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - Exactly one dial on the screen is selected at a time, and the instrument opens with none —
    `only_one_control_is_selected_at_a_time`, which selects every ring of every dial in turn and
    reads back how many are lit. It tests every ring rather than a sample, so the assertion holds of
    whatever is added later without the test being changed. The requirement is one control in the
    selected state at any moment, exclusive of every other control in the application.
    - What it does not cover is a selected connection in the algorithm diagram, which keeps a
      selection of its own that a selected dial does not clear. A connection is not counted as a
      control. The measurement reports a selected connection either way,
      so the test fails the day that changes.
  - A disc behind the dial shows that the control is selected; the ring markings show which
    ring. The measurement reports the disc and not the rings, or one selected dial would count
    three times. That a disc is drawn is asserted by `only_one_control_is_selected_at_a_time`, which
    counts discs; that the ring markings show which ring is asserted by nothing.
  - Pressing a ring selects it immediately, so a drag never needs a preceding click. Pressing
    a selected ring deselects it. Asserted by nothing: `only_one_control_is_selected_at_a_time`
    selects rings by name, not by pressing them.
  - The wheel and a double-click act on the selected ring only. A dial with no selected ring
    ignores both rather than guessing. Asserted by nothing.
  - Which operator is being edited is a different thing and is unaffected. It is not a selected
    control but what the panels below are showing, and there is always exactly one. The distinction
    is what makes the postcondition assertable rather than sweeping. Asserted by nothing.
- **How it fails:** it does not.

## What it depends on

- **`CAP.UI.BAND`, from `CMP.UI`**: how a gesture becomes a value, consumed by `CAP.UI.DIAL.DRAW`:
  the drag, the wheel and the double-click are handled by the dial that draws the rings. It stays in
  `CMP.UI`: it is Rust, it is arithmetic, and the typed readouts and the split slider consume it
  too.
- **`CAP.UI.MARKS`, from `CMP.UI`**: where a ring carries a tick and how prominent it is, consumed
  by `CAP.UI.DIAL.DRAW`. Same reasoning.
- **`CAP.UI.LAYOUT`, from `CMP.UI`**: the tile, the padding and the scaling factor, consumed by
  `CAP.UI.DIAL.DRAW`. This dependency runs from child to parent and that is the right direction:
  the grid is arithmetic over three numbers the whole screen shares, and a second copy here would
  duplicate it.

`CAP.UI.DIAL.CHOOSE` consumes nothing from another component. Choosing a ring only records
which ring is selected and switches the selected colour on and off; it computes no size and handles
no gesture.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.DIAL"
provides = [
    "CAP.UI.DIAL.DRAW",
    "CAP.UI.DIAL.CHOOSE",
]

[consumes]
"CAP.UI.DIAL.DRAW" = ["CAP.UI.BAND", "CAP.UI.MARKS", "CAP.UI.LAYOUT"]
# CAP.UI.DIAL.CHOOSE has no row: it records which ring is selected and switches a colour on and
# off, and uses nothing from another component.

[stories]
# No story asks for a dial as such; what each one sets belongs to the capability that owns that
# setting. `ST.WAVEFORM.05` is here for its criterion 2: the ring's own rule is what keeps its marks
# legible.
"CAP.UI.DIAL.DRAW" = ["ST.WAVEFORM.05", "ST.SCREEN.04"]
# Criterion 7 — one control on the whole screen is selected at a time.
"CAP.UI.DIAL.CHOOSE" = ["ST.SCREEN.01"]
```

## How it will be tested

Five named tests and two lint rules pass in the verification command. The two tests in
`crates/tooling/tests/what_the_running_screen_shows/` need the release build of the instrument and a
virtual display, so they are marked ignored and the verification command runs them with
`--ignored`; without either, each fails. The verification command builds the release binary
first.

| Postcondition | Test |
|---|---|
| One dial selected at a time | `only_one_control_is_selected_at_a_time`, in `crates/tooling/tests/what_the_running_screen_shows/controls.rs` |
| A dial's size follows its ring count | `every_tile_sits_on_the_grid`, in `crates/tooling/tests/what_the_running_screen_shows/layout.rs` |
| No control reads a captured copy of the settings | The `no-restricted-syntax` rule on a copy of part of the view, in `crates/ui/eslint-rules/getters-read-the-view-of-the-moment.js`, run by `npm --prefix crates/ui run check` |
| Every accessor reads the current settings | `page/getters-read-the-view-of-the-moment`, same file |
| A reading typed back gives exactly the setting it was read from | `every_reading_typed_back_gives_the_setting_it_was_read_from`, `every_pitch_the_reference_instrument_can_hold_types_back_exactly` and `an_imported_shape_is_the_opening_shape_on_the_dials`, in `crates/ui/src/run/typed_back.rs` |

**How the running tests read the screen.** The instrument takes a scaling factor, a list of targets
to press and an output path; it renders once, reports where every control ended up and which is lit,
and exits. The page measures and the test judges: what laid the screen out is the only thing that
knows where an element ended up, and a measurer that also judged could agree with itself.

**What is asserted by nothing**, gathered here in one list. Of drawing: that a three-ring dial is
drawn larger; which ring carries colour; the single knob; that a wrapping ring is drawn closed; that
a ring drops ticks it cannot space; the family colour; that a readout being typed into is not
overwritten; and, for a dial a saved patch does not carry, what number its readout shows. Of
choosing: that the ring markings show which ring is selected; that pressing a ring selects it and
pressing it again deselects it; that the wheel and a double-click act on the selected ring only; and
that the operator being edited is unaffected by a selection. The typed readout and the pressing need
a browser driving the page.

## What is deliberately not here

- **The gesture arithmetic.** `CAP.UI.BAND`, and the reasoning is under *What it is*.
- **Where a ring's tick marks are.** `CAP.UI.MARKS`.
- **The grid.** `CAP.UI.LAYOUT`; a copy here would duplicate it.
- **What any particular dial sets.** A dial does not know what it is a dial of.
- **The split slider.** It is a native range input, not one of these, and making it a dial would
  change a control that is already settled.
