> Source template: docs/templates/specification.template.md

# CMP.UI.OPERATOR — one operator's panel

- **Identifier:** `CMP.UI.OPERATOR`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes. It is where a person edits the operator being edited: its waveform, its
  frequency, its envelope, and its keyboard level scaling.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 8, 2026-11-14, Vel sens only reduces level; additions of 2026-11-21 |
| Implemented | complete, in `crates/ui/` |
| Tested | by machine, in part — every postcondition names the test that asserts it, or says that nothing does |

**Current edition:** 8

## What it is

The panel that edits one operator, the one being edited. It draws that operator's waveform and
gives the four controls that shape it, with the level and modulation amounts beside them; sets its
frequency; draws and sets its envelope, with keyboard rate scaling and velocity sensitivity beside
it; and draws and sets its keyboard level scaling either side of a break point.

Which operator is being edited, and which others are selected with it, is `CMP.UI.ALGORITHM`'s.
Every control here is a dial, which is `CMP.UI.DIAL`'s.

## What drives it

Called on demand by the running interface `CAP.UI.RUN` opens, when the person operates one of the
controls here. It holds no clock: redrawing is caused by change, which is `CMP.UI`'s rule for the
whole screen.

## What the person will see

One envelope is edited at a time, the one belonging to the operator outlined in amber in the
algorithm, with the shape drawn as a line and the release marked. Six envelopes are not shown at
once, because that makes every one of them too small to work with.

## Constraints it must hold under

Every constraint `CMP.UI` sets holds here, the first above all: sound comes first, and nothing here
runs on the audio thread or makes it wait. Where each control sits and how large it is comes from
`CAP.UI.LAYOUT`.

## Capabilities it owns

### CAP.UI.OPERATOR.SHOW — draw the current waveform

- **What it does:** draws the current waveform, showing at least one full cycle, from samples the
  engine produces.
- **Serves:** ST.WAVEFORM.04, criteria 1 and 3 — that a drawing of the waveform is on screen, and
  that it is drawn from what the engine computes rather than from a separate approximation.
- **Takes in:** the four control values that define the waveform, each a number from 0 to 1
  inclusive, and the operator's two waveform switches; and the width and height to draw into, in
  pixels, each at least 1.
- **Gives back:** a drawing of the waveform, as a vector picture.
- **True before it is used:** the four control values are within range. Nothing else; it opens
  no device and needs no audio.
- **Guaranteed afterwards:** the drawing is produced from the engine's own sample values for those
  control values and no other source, asserted by `the_drawing_follows_the_engine`; it is the
  waveform actually sounding, inverted or reversed where the switches say so: the samples drawn
  are the samples the audio path is given, in every combination of the two switches, asserted by
  `what_is_played_is_what_is_drawn`; it shows at least one full cycle; and it draws nothing outside
  the box it was given, asserted by `the_drawing_stays_inside_its_box`.
- **How it fails:** a control value out of range is refused, naming the control and the value. A
  width or height of zero is refused rather than producing an empty picture, because an empty
  picture is indistinguishable from a drawing of silence.

### CAP.UI.OPERATOR.CONTROLS — four controls that change the waveform

- **What it does:** shows four controls, one per value that shapes the waveform, and reports a
  change as the person moves one.
- **Serves:** ST.WAVEFORM.04, criteria 2, 4 and 6 — that moving a control changes the drawing
  while it is being moved, that the whole of a control's travel does something, and that the
  controls show the values in force when the instrument opens. And `ST.VOICE.03`, for the
  selection: a movement here gives every selected operator the whole waveform of the one being
  edited, leaving their envelopes and their other per-operator settings alone, asserted by
  `moving_one_control_shares_that_whole_panel_across_the_picking`. Where no other operator is
  selected, only the one being edited changes.
- **Takes in:** a movement from the person, and the four values currently in force.
- **Gives back:** the four values after the movement, each still from 0 to 1 inclusive.
- **True before it is used:** the values in force are within range.
- **Guaranteed afterwards:** a control's position and the value it reports correspond over the
  whole of its travel with no dead region, asserted by `every_part_of_the_travel_changes_the_value`;
  and the values shown when the instrument opens are the ones in force, asserted by
  `the_controls_open_showing_what_is_in_force`. A value never leaves the range, whatever the
  person does with the pointer.
- **How it fails:** it does not. A movement beyond the end of a control's travel produces the
  value at that end, which is the ordinary behaviour of a control and not an error.
- LFO depth gives every selected operator that one setting, and touches nothing else on them;
  Level, Modulation and Feedback stay each operator's own, as `ST.VOICE.03` says (`ST.VOICE.03`
  criterion 11).
  Asserted by `lfo_depth_acts_on_every_picked_operator`.

The narrowed dials and the two switches (`CAP.ENGINE.WAVE.FOLD`):

- The Knot dial runs from the start of the cycle to its middle, laid out over that half as the
  whole travel was, and Departure from the sine to a waveform with no energy at the fundamental, a
  quarter turn, reading 0 to 90 degrees; Bearing and Tilt keep their whole travel. Each shape is
  on these dials once. Asserted by `a_control_never_leaves_its_range`, which drives every control
  past both ends, and in the engine by `each_shape_is_on_the_narrowed_dials_exactly_once`.
- Every operator has two switches, Invert and Reverse, which play its waveform inverted and
  reversed. They are kept. Switching one
  changes nothing else: no dial moves, and the sound heard is the previous one inverted or
  reversed; both off again gives back exactly the sound there was; a dial moved with a switch on
  leaves it on. Asserted by
  `the_switches_turn_the_waveform_over_and_play_it_backwards_and_nothing_else`. A movement here,
  of a dial or a switch, gives every selected operator the whole waveform, switches included.
- A patch whose waveform lies beyond the narrowed dials, such as one saved before they were
  narrowed or a HOME patch, is shown on them, with the switches lit that reach it, and is not
  changed until a dial or a switch on that operator is. Asserted by
  `a_patch_from_beyond_the_narrowed_dials_comes_onto_them_with_its_switches`; that every saved patch
  this project holds then plays the same is asserted by
  `every_saved_sound_plays_the_same_on_the_narrowed_dials`, in `crates/tooling/tests/`, and that
  every patch in the patch directory of whoever runs it does, by
  `every_sound_in_your_own_sound_directory_plays_the_same_on_the_narrowed_dials` beside it, run
  deliberately outside the verification command because that directory is not part of the project.
- The switches reach the audio, across the handover to the audio thread, asserted by
  `CMP.IO`'s `a_setting_handed_over_arrives_whole`, which compares the whole patch, sent with at
  least one switch on at every operator and no two neighbouring operators alike.
- On the screen: Invert over Reverse, two switches in one tile, the fourth of the row Level,
  Modulation and Feedback stand in, under δ; each the tile's width less the lone button's inset, and
  twice the tile padding apart, lit in the shape family's colour when on. LFO depth stands beside
  Vel sens in the Keyboard scaling group, the two per-operator sensitivities, which frees that
  tile. That every tile still sits on the grid and nothing is crowded is asserted by
  `every_tile_sits_on_the_grid` and `nothing_is_crowded_against_its_neighbour`; that a saved switch
  is reached by a control drawn in the Waveform group, by
  `the_patch_panel_holds_what_a_patch_saves`.

The four are named for what they do. Their former names are listed because the patch file still
calls the Knot `interior`, and because the former names mean different things:
the new controls are a different set of coordinates on the same sphere, not renamed ones.
`CAP.ENGINE.WAVE.SINE` owns the conversion and what it guarantees.

| Was | Is | What the number does |
|---|---|---|
| Interior | Knot | Moves the point where the waveform's two curved pieces are joined, from the start of the cycle to its middle; the other half is Reverse's. In mathematics a join in a piecewise curve is a knot |
| Latitude | Departure | How far the waveform departs from the one closest to a sine at the current δ: that waveform at 0, and no energy at the fundamental at the end of its travel, a quarter turn. The other quarter turn, to the inverted sine, is Invert's |
| Spin | Bearing | Which way the waveform departed from a sine. An angle, so it wraps |
| Twist | Tilt | The second angle of that direction. It does not wrap: it runs from one pole to the other |

**Three consequences visible on the screen:**

- Only Bearing wraps. Departure's two ends are a sine and a waveform with no energy at the
  fundamental: two places, not one. Tilt runs from one pole of the direction to the other.
- Bearing and Tilt do nothing while Departure is at either end, because at a pole there is no
  direction to have departed in. That departs from `ST.WAVEFORM.02` criterion 2 at exactly two
  points of the range, and it is held as a test,
  `the_direction_controls_do_nothing_at_the_ends_of_the_departure`, so that it stays a known
  property.
- The even-travel layout is used for the Knot only. Departure, Bearing and Tilt are even by
  arithmetic: measured spread 1.0000 across twelve Knots, against 4.49 for the control Departure
  replaces. Laying out only the Knot saves 512 distance measurements on each of three controls every
  time one of them moves.

The modulation control is labelled `Modulation`.

The four shape controls sit in a block of two by two with the two amounts beside them. The order
the dials are drawn in is the screen's and is deliberately not the order the engine takes them in:
the engine takes the four shape controls by position, and each dial names the position it sets
rather than relying on the drawing order, so the two cannot be confused.

Bearing wraps, and this is a guarantee about the value rather than about the drawing. It is
taken as a full turn, so 0 and 1 are the same waveform: measured at the engine's own map from the
controls to the sphere, the two ends differ by 1.9 × 10⁻¹⁶, a rounding step, while Departure's two
ends differ by 0.95. How a wrapping control is drawn is `CAP.UI.DIAL.DRAW`'s, and what a gesture
does at either end is `CAP.UI.BAND`'s. Asserted by `an_angle_control_wraps_at_both_ends`.

### CAP.UI.OPERATOR.PITCH — one frequency, set by three bands, or fixed, with the imported detune beside it

- **What it does:** splits an operator's frequency ratio into a coarse ratio, a fine multiplier and
  a detune in cents, and puts the three back together into the single number the engine plays. It
  also chooses the operator's frequency mode — a ratio of the note's frequency, or fixed at a
  frequency in Hz — and offers the one control that mode has. And it holds and moves the reference
  instrument's own Detune either side of the ratio, as a control of its own beside the pitch control
  and not inside it; that control is offered for a fixed-frequency operator as well, where the same
  setting shifts the operator upward only, by the same amount at every frequency, and the control
  says where it is doing nothing.
- **Serves:** `ST.PLAY.01`, `ST.WAVEFORM.04` criterion 4, and `ST.PATCH.03` criteria 1 to 7 and 9 to
  11, the last five as they bear on the imported Detune. A detune shows a reading a designer can
  write down and set again, rather than a position on a control. No story asks for this; it is a
  property of this control all the same.
- **Takes in:** the three band values, or one frequency ratio to be split into them; or a frequency
  in Hz, or a request to return to a ratio of the note's frequency.
- **Gives back:** the frequency ratio the operator plays, or the three bands that produce it; or the
  fixed frequency it sounds at and where that sits along its own band.
- **True before it is used:** the coarse value is one of the steps; the fine value is at least 1
  and less than 2; the detune is within its range in cents. A fixed frequency is between 1 Hz and
  about 9,772 Hz.
- **Guaranteed afterwards**, each part asserted by a named test:
  - An operator has exactly one frequency mode at a time, and the screen is told which: a
    fixed-frequency operator reports a fixed frequency and no ratio, and a ratio operator reports a
    ratio and no fixed frequency — `the_two_new_settings_survive_a_save_and_a_load`.
  - A fixed-frequency operator sounds at the same frequency at every key, asserted by rendering
    the same patch at two keys three octaves apart and comparing bit for bit —
    `the_fixed_pitch_and_the_rate_scaling_are_heard`. It renders rather than checking a setting,
    because a control can pass a settings check and still be silent.
  - Switching to a fixed frequency and back gives the sound that was there before, the ratio
    coming back at whatever the three bands read — same test.
  - The band a fixed frequency is set on is in decades, so every part of its travel moves the
    frequency by the same musical interval; a linear run from 1 to 9,772 would leave everything
    below 100 Hz in the first hundredth of the travel. The page's copy of that arithmetic is checked
    against this component's by `the_page_works_a_pitch_out_the_same_way_the_instrument_does`.
  - The ratio played is the three multiplied together, the detune converted from cents at
    1,200 cents to the octave — `the_three_bands_multiply_to_the_pitch`.
  - Splitting a ratio and putting it back gives the same ratio, to a tolerance in the table —
    `splitting_a_pitch_and_rebuilding_it_returns_it`. This lets a saved patch keep one number: the
    file stores the ratio, and the bands are recovered from it on loading.
  - The coarse steps, and the steps a fine multiplier and a fixed frequency are held on, are the
    import's, the fine multiplier held to five places and a fixed frequency to six significant
    figures, so a frequency an imported patch arrives with splits onto the three bands, or reads as
    a fixed frequency, exactly — `every_pitch_the_reference_instrument_can_hold_types_back_exactly`,
    in `crates/ui/src/run/typed_back.rs`, for every frequency a DX7 operator can hold.
  - The note's own frequency is reachable exactly: coarse at ×1, fine at ×1.000, detune at 0
    gives exactly 1.0, bit for bit — `the_notes_own_pitch_is_exact`.
  - Every ratio in the range is reachable, because the fine band spans the gap between any two
    coarse steps — `every_pitch_between_two_steps_is_reachable`.
  - The imported Detune is offered in both frequency modes, and moving it leaves the three bands
    exactly as they were —
    `the_shift_is_offered_for_a_fixed_part_and_leaves_the_pitch_bands_alone` — and it is heard on
    a fixed-frequency operator by the amount the reference shifts one, measured from the frequency
    that operator sounds at — `a_fixed_parts_shift_is_offered_on_screen_and_is_heard`. It survives a
    switch between the two frequency modes in both directions —
    `the_shift_survives_a_switch_between_the_two_kinds_of_pitch`.
  - The Detune is one setting with two rules, and the screen is told which applies. A ratio
    operator is shifted either way, the shift shrinking as the key rises; a fixed-frequency operator
    is shifted upward only, by the same amount at every frequency, so the lower eight of the fifteen
    positions sound alike on one. All fifteen are offered in both cases, because the reference packs
    the setting in the same four bits for both and a patch arriving with a lower one set must come
    back reading it.
- **How it fails:** it does not. Values outside a band's range are held at that range's end before
  being combined, and a fixed frequency outside what the instrument can sound settles at the nearest
  it can, asserted over seven entries including zero, a negative number and one not a number, by
  `the_two_new_controls_hold_what_is_typed_inside_their_ranges`. What the screen then shows is what
  was settled on, which is what `ST.PATCH.03` criterion 4 asks for.

### CAP.UI.OPERATOR.ENVELOPE — see and change an operator's envelope

- **What it does:** draws the envelope of the operator being edited as a line, as set, with the
  release point marked, and gives the eight controls Rate 1 to Rate 4 and Level 1 to Level 4. A
  ninth control sets keyboard rate scaling, 0 to 7 in whole steps, placed between the four rates
  and the four levels because it is a property of the rates. A tenth beside it sets velocity
  sensitivity, also 0 to 7. The tenth is not part of the envelope and is not shared with it across
  a selection: it scales the operator's whole output rather than any of the envelope's segments, and
  the two sit together because they are the pair that says how the operator responds to playing:
  one to position on the keyboard, one to velocity.
- The four levels read and are typed in decibels below full, to a tenth, or `off`, on the
  operator Level's fader taper. The amplitude each sets is the nearest
  of the DX7's own envelope levels, the steps an imported patch arrives on, so the reading never
  changes the amplitudes a patch holds or what it plays. How the reading and the taper work is
  `CMP.UI.DIAL`'s. The four rates read 0 to 99.
- **Serves:** story `ST.TONE.04` — I shape how a note grows and fades — `ST.PATCH.03` criteria 1, 2,
  5 to 7 and 9 to 11, and `ST.VOICE.03`: a movement here gives every selected operator the whole
  envelope of the one being edited, the ninth dial included, leaving their waveforms alone, asserted
  by `moving_one_control_shares_that_whole_panel_across_the_picking` and
  `the_rate_scaling_dial_shares_with_the_rest_of_the_envelope`.
- **Takes in:** the settings of the operator being edited and what the person does with the
  controls.
- **Gives back:** the changed settings.
- **True before it is used:** an operator is selected. One always is.
- The Envelope group's All Ops switch, a lit switch in the graph's
  top right corner, off by default. On, every operator takes the selected operator's envelope,
  rate scaling included, at once, and from then on a change to one operator's envelope is made to
  every operator's, an operator added or reset taking the linked envelope too. Off, each
  operator's envelope is set on its own, or across a selection. It is saved with the patch. Asserted
  by `the_envelopes_all_ops_switch_links_every_operator`.
- **Guaranteed afterwards:** the line drawn matches what is heard: the point at which it peaks is
  the point the note is loudest, and the point it reaches zero is the point it falls silent,
  asserted by `the_envelope_drawn_is_the_envelope_heard`, which compares the drawn line against the
  amplitude of the samples produced. The line is the envelope as set, and playing never moves
  it: no graph moves while the instrument is played. It changes
  only when a control changes. With keyboard rate scaling at 0, every key plays exactly the line
  drawn. With rate scaling set, the line is how the envelope runs at the bottom of the keyboard,
  below C1, and higher keys run it faster than drawn; the graph does not follow them. Asserted by
  `playing_keys_never_moves_the_envelope_graph`, which plays a low key and a high key into a running
  instrument with rate scaling at its highest, on both sides of a split, and reads the graph the
  page is sent after each. The instrument sends the page no graph of its own when a key is played.
  Changing a control while a note sounds does not click, asserted by
  `changing_an_envelope_while_sounding_does_not_click`. The ninth control is heard: at the
  highest setting a note played well up the keyboard renders differently, and at 0 a note renders
  identically to one from a patch that has never carried the setting, both asserted by
  `the_fixed_pitch_and_the_rate_scaling_are_heard`, which renders rather than reading settings back.
  The tenth control is heard as timbre and not only as level, which is what `ST.PATCH.03`
  criterion 1 asks and what a test of the value arriving cannot establish: at the highest setting on
  an operator that modulates another, a low velocity and a high one differ after both renders are
  scaled to the same peak, so the difference is not one of level; and at 0 the two velocities render
  identically to the bit. Both are asserted by
  `following_velocity_changes_the_tone_and_not_only_the_loudness`, which renders. Its value
  survives a save and a reload and shows what an imported patch carries —
  `the_velocity_sensitivity_is_shown_saved_and_reloaded`.

  Vel sens only reduces level (`CAP.ENGINE.OP.STRENGTH`). At maximum
  velocity the operator plays at its Level, Modulation and Feedback whatever the setting, and a
  higher setting makes softer playing quieter and less bright; a higher velocity is never quieter,
  and above 0 always louder. Moving it leaves the Level where it is and recalculates the
  headroom the operator has across the keyboard (below), asserted by
  `moving_vel_sens_moves_the_room_above_and_not_the_level`.

  Moving it gives every selected operator the same Vel sens, and touches nothing else on them.
  Asserted by
  `vel_sens_acts_on_every_picked_operator`.

  What this specification does not promise, because the instrument does not do it.
  `ST.PATCH.03` criterion 2 says that above setting 3 the operator's output at maximum velocity
  rises with the setting. That is not true of this instrument and no test asserts it: at maximum
  velocity the output is the operator's Level at every setting, by design, and that is what
  `velocity_only_takes_level_away` asserts. The criterion is recorded here as not met, rather than
  satisfied or dropped without notice.
- **How it fails:** it does not. Every setting the controls can express is one the engine accepts,
  because the controls' range is the engine's range, including the ninth, whose top comes from the
  engine rather than from the screen, and which holds a number outside 0 to 7 at the nearer end
  rather than refusing it.

### CAP.UI.OPERATOR.KEYBOARD — see and set an operator's keyboard level scaling

- **What it does:** draws the keyboard level scaling of the operator being edited as one line in a
  box, and gives four controls under it: the break point, a depth either side of it, and a choice of
  four curves either side. It says when the five currently change nothing.
- **Serves:** `ST.PATCH.03`, criteria 7 to 11. Thirty of the reference instrument's 155 settings are
  these, five on each of six operators, and 27.9% of its factory operators use them. And
  `ST.VOICE.03` criterion 12, for the selection (below).
- **Takes in:** the operator being edited, and what the person does with the controls.
- **Gives back:** the changed settings, and the line to draw.
- **True before it is used:** an operator is selected. One always is.
- **Guaranteed afterwards**, each part asserted by a named test:
  - Each of the four curves is heard as that curve and not another —
    `each_of_the_four_keyboard_shapes_is_heard_as_that_shape`, which renders notes at three keys
    away from the break point and measures them rather than reading the setting back. Two properties
    separate all four: whether the level rises or falls away from the break point, and whether it
    changes linearly or exponentially, the exponential curve's middle key sitting off the straight
    line between its ends.
  - The five settings survive a save and a reload, and a loaded patch puts them on screen —
    `the_keyboard_settings_are_shown_saved_and_reloaded`.
  - Every control is held inside its range rather than refusing what arrives, including a value
    that is not a number — `every_keyboard_control_is_held_inside_its_range` — and a curve beyond
    the four leaves the setting where it was — `a_shape_that_does_not_exist_changes_nothing`, the
    rule the LFO's waveforms already follow.
  - Each side changes only its own side — `each_side_moves_only_itself`.
  - The drawn line stays inside its box and spans it, and a setting that changes nothing draws
    along the middle — `the_line_stays_inside_its_box_and_spans_it`. The second half matters as
    much as the first: a line scaled to whatever it reaches would draw a flat setting as a
    full-height wander.
  - A key reads as a note name — `a_key_reads_as_a_note_and_an_octave`. The break point is a key
    on a keyboard, so it reads as one rather than as a number. Keys are named in scientific pitch
    notation, MIDI key 60, middle C, as C4, as the Split reading and the computer keys text name
    them; the DX7's charts call the same key C3. Asserted with the Split
    reading by `the_split_names_its_keys_as_the_break_reading_does`.
  - The two curves that raise an operator's level do so, driven exactly as a person drives them
    — `the_louder_shapes_across_the_keyboard_do_something_when_driven_from_the_screen`.
  - Moving one of the five gives every selected operator that one setting, and each keeps its own
    other four — `keyboard_scaling_acts_on_every_picked_operator`. The five do separate jobs and
    an imported patch usually gives each operator its own, so the keyboard level scaling of the
    operator being edited is not copied whole as the waveform and the envelope are.
  - The Keyboard scaling group's All Ops switch, a lit switch in the graph's top right corner as
    the Envelope group's is, off by default. On, every operator takes the selected operator's five
    keyboard level scaling settings and its Vel sens at once, and from then on a change to one
    operator's is made to every operator's, an operator added or reset taking the linked settings
    too; each operator's headroom is worked out from its own Level. Off, each is set on its own, or
    across a selection. It is saved with the patch. Asserted by
    `the_keyboard_scalings_all_ops_switch_links_every_operator`.
- **What it deliberately does not offer.** An operator's headroom is neither shown nor settable. It
  is how much louder that operator can be made before it reaches the DX7's ceiling, it follows
  entirely from the operator's output level and its Vel sens, and a control for it would invite
  somebody to set it to something those contradict.
- An operator's headroom follows from its output level and its Vel sens, and the interface works
  it out again whenever either changes. The ceiling is the DX7's: its full output level raised by
  what the operator's Vel sens adds at maximum velocity, since the DX7 holds an operator's level
  plus keyboard scaling at its full output before velocity is added (every imported patch plays as
  it did, this included). It is not carried through from wherever the
  patch came from. This is part of the contract because the opposite disables both raising curves
  entirely: were the headroom worked out only when a patch is read from the reference instrument,
  every patch built on screen would carry none, which means "already at full", so both curves that
  raise an operator's level would do nothing at any depth while drawing a flat line, and turning the
  operator's Level down would not help, because nothing would recalculate the number.
- An operator set at its ceiling cannot be raised, and the panel says so. This is the reference
  instrument's own limit, and the original hardware's: an operator already at full output gets
  nothing from a curve that would raise it, so the line is correctly flat. Here that is a Level of
  −5.3 dB at Vel sens 0, about 0.75 dB higher for each step of Vel sens, and 0.0 dB at Vel sens 7. A
  hint beside the heading says which of the two is happening, because otherwise nothing on the
  screen tells a correct flat line from a broken one.
- **How it fails:** it does not. Every setting the controls can express is one the engine accepts,
  because the controls' ranges are the engine's.

## What it depends on

- `CAP.ENGINE.WAVE.EVALUATE`, consumed by `CAP.UI.OPERATOR.SHOW`, to compute the sample values the
  drawing is made from. The drawing is made from the engine's own output: that is criterion 3 of the
  story, and consuming this capability is what makes it true rather than merely claimed.
  `CAP.ENGINE.WAVE.ORIENT`, also consumed by `CAP.UI.OPERATOR.SHOW`, to draw the waveform inverted
  or reversed as the switches say.
- `CAP.ENGINE.WAVE.EVALUATE`, `CAP.ENGINE.OP.FEEDBACK` and `CAP.ENGINE.WAVE.TRAVEL`, consumed by
  `CAP.UI.OPERATOR.CONTROLS`: the controls read the shape they are editing, set an operator's
  feedback amount, and lay the Knot out by how far the waveform travels. `CAP.ENGINE.WAVE.FOLD`, and
  `CAP.UI.BUTTON.PRESS` and `CAP.UI.BUTTON.LIT` from `CMP.UI.BUTTON`, also consumed by
  `CAP.UI.OPERATOR.CONTROLS`, for the narrowed dials and the Invert and Reverse switches.
- `CAP.ENGINE.OP.STRENGTH`, consumed by `CAP.UI.OPERATOR.ENVELOPE`.
- `CAP.ENGINE.OP.KEYBOARD`, consumed by `CAP.UI.OPERATOR.KEYBOARD`.
- `CAP.PATCH.IMPORT`, from `CMP.PATCH`, consumed by `CAP.UI.OPERATOR.PITCH`, for the coarse steps
  and the steps a fine multiplier and a fixed frequency are held on, which an imported frequency is
  put on.
- `CAP.UI.DIAL.DRAW`, from `CMP.UI.DIAL`, consumed by `CAP.UI.OPERATOR.CONTROLS`,
  `CAP.UI.OPERATOR.PITCH`, `CAP.UI.OPERATOR.ENVELOPE` and `CAP.UI.OPERATOR.KEYBOARD`: every dial on
  this panel is built by the capability whose setting it moves.
- `CAP.UI.BUTTON.PRESS` and `CAP.UI.BUTTON.LIT`, from `CMP.UI.BUTTON`, consumed by
  `CAP.UI.OPERATOR.KEYBOARD`: the four curves either side of the break point are a run of buttons
  with the chosen one lit.

No external dependency beyond those `CMP.UI` names.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.OPERATOR"
provides = [
    "CAP.UI.OPERATOR.SHOW",
    "CAP.UI.OPERATOR.CONTROLS",
    "CAP.UI.OPERATOR.PITCH",
    "CAP.UI.OPERATOR.ENVELOPE",
    "CAP.UI.OPERATOR.KEYBOARD",
]

[consumes]
"CAP.UI.OPERATOR.SHOW" = ["CAP.ENGINE.WAVE.EVALUATE", "CAP.ENGINE.WAVE.ORIENT"]
# The waveform controls read the shape they are editing, measure how far a movement travels, and set
# an operator's feedback amount.
#
# **One dependency is deliberately not listed, and its absence is a known gap.** The Detune either
# side of an operator's ratio is worked out in CMP.ENGINE.OP, this component's control depends on
# it, and CMP.ENGINE.OP declares no capability for it at all, so there is nothing to name.
# The code carries no `uses:` line for it either. Recording a dependency on a capability that is not
# declared is a separate question, not settled here.
"CAP.UI.OPERATOR.CONTROLS" = [
    "CAP.ENGINE.WAVE.EVALUATE",
    "CAP.ENGINE.OP.FEEDBACK",
    # The dials lay their handles out by how far the waveform travels between one control value and
    # the next, so that turning a dial by an inch changes the sound by about as much wherever the
    # dial is standing.
    "CAP.ENGINE.WAVE.TRAVEL",
    "CAP.UI.DIAL.DRAW",
    # The narrowed dials, the two switches, and a patch from beyond the dials folded onto them.
    "CAP.ENGINE.WAVE.FOLD",
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
]
"CAP.UI.OPERATOR.PITCH" = ["CAP.UI.DIAL.DRAW", "CAP.PATCH.IMPORT"]
"CAP.UI.OPERATOR.ENVELOPE" = ["CAP.ENGINE.OP.STRENGTH", "CAP.UI.DIAL.DRAW"]
"CAP.UI.OPERATOR.KEYBOARD" = [
    "CAP.ENGINE.OP.KEYBOARD",
    "CAP.UI.DIAL.DRAW",
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
]

[stories]
"CAP.UI.OPERATOR.SHOW" = ["ST.WAVEFORM.04"]
# `ST.VOICE.03`: a movement here shares the whole waveform across a selection.
"CAP.UI.OPERATOR.CONTROLS" = ["ST.WAVEFORM.04", "ST.VOICE.03"]
# `ST.PATCH.03` asks that every setting an imported patch uses be changeable, and the fixed-frequency
# switch is one of the two that could not be. Its criteria 1, 2 and 4 are about the sound and are
# tested in `CMP.ENGINE.OP` while being promised by no capability there.
"CAP.UI.OPERATOR.PITCH" = ["ST.PLAY.01", "ST.WAVEFORM.04", "ST.PATCH.03"]
# `ST.PATCH.03` for the rate scaling dial, the other of the two settings that story is about;
# `ST.VOICE.03` because a movement here shares the whole envelope across a selection.
"CAP.UI.OPERATOR.ENVELOPE" = ["ST.TONE.04", "ST.PATCH.03", "ST.VOICE.03"]
# `ST.VOICE.03` because a movement here gives every selected operator that one setting.
"CAP.UI.OPERATOR.KEYBOARD" = ["ST.PATCH.03", "ST.VOICE.03"]
```

## How it will be tested

The rule `CMP.UI` sets holds here: every capability gets a test on its own and a test of it working
with what it consumes. The envelope's and the keyboard level scaling's tests are named in their own
postconditions above. The three screen tests named here, `every_tile_sits_on_the_grid`,
`nothing_is_crowded_against_its_neighbour` and `the_patch_panel_holds_what_a_patch_saves`, need the
release build of the instrument and a virtual display, so a plain `cargo test` skips them, as it
does `every_sound_in_your_own_sound_directory_plays_the_same_on_the_narrowed_dials`, which reads the
patch directory of whoever runs it; *Running the tests* in `README.md` gives the command that runs
the three screen tests, and the fourth is run deliberately, by hand.

- **`CAP.UI.OPERATOR.SHOW`, on its own.** `the_drawing_stays_inside_its_box` renders a waveform and
  asserts the outer row and column of the picture carry no ink, which measures 1.0 brightness when
  clean and 0.10 when clipped.
- **`CAP.UI.OPERATOR.SHOW`, with the engine.** `the_drawing_follows_the_engine` draws the waveform
  for a fixed set of control values, draws a second picture directly from the engine's sample values
  for the same settings, and asserts the two are the same picture. Bit-for-bit equality, under the
  project's rule that where a specification says two things are identical the test says so exactly;
  a tolerance here would hide the very substitution criterion 3 forbids.
- **`CAP.UI.OPERATOR.CONTROLS`, on its own.** `every_part_of_the_travel_changes_the_value` steps a
  control through its whole travel in equal steps and asserts every step changes the value it
  reports. `the_controls_open_showing_what_is_in_force` opens the interface and compares the four
  values shown with the four in force.
- **`CAP.UI.OPERATOR.CONTROLS`, the wrapping guarantee.** `an_angle_control_wraps_at_both_ends`
  drags a wrapping band, the kind of band Bearing uses, past each end and asserts it continues from
  the other, that several whole turns bring it back where it started, and that a band that does not
  wrap stops at its end instead. That Bearing at 0 and at 1 give the same waveform is a measurement,
  1.9 × 10⁻¹⁶ apart, not an assertion: no test asserts it.
- **`CAP.UI.OPERATOR.PITCH`, on its own.** `the_three_bands_multiply_to_the_pitch`;
  `splitting_a_pitch_and_rebuilding_it_returns_it`, over the whole range;
  `the_notes_own_pitch_is_exact`, which asserts bit-for-bit equality with 1.0 under the project's
  rule about exact guarantees; and `every_pitch_between_two_steps_is_reachable`.

One criterion cannot be checked this way. Criterion 2 of the story, that the drawing changes
while a control is moving rather than only after it is released, is about what happens between two
states. A screenshot cannot show it. It is checked by eye, at the running instrument.

## What is deliberately not here

- **Which operator is being edited, and adding, removing and routing operators.**
  `CMP.UI.ALGORITHM`.
- **What a dial is, and what a gesture on one does.** `CMP.UI.DIAL` and `CAP.UI.BAND`.
- **Two criteria that belong to the engine rather than to the screen**, named here because a reader
  would otherwise assume the interface covers them.
  - `ST.WAVEFORM.01` criterion 4, that moving a control quickly produces no click, thump or gap,
    asks what is heard. It is `CAP.IO.PLAY`'s and is asserted by
    `moving_a_control_quickly_makes_no_click`.
  - `ST.WAVEFORM.02` criteria 1, 3 and 4, that a control's travel produces evenly sized changes with
    nothing wasted at the ends, are properties of the engine's control mapping.
    `CAP.UI.OPERATOR.CONTROLS` guarantees the control's position maps evenly to its value; it
    guarantees nothing about the value mapping evenly to the sound. That is
    `CAP.ENGINE.WAVE.TRAVEL`'s, which lays the first control out along the path a person dragging it
    takes, measured at 1.10 to 1.54 times uneven against 2.27 to 13.40 for the travel not laid out.
