> Source template: docs/templates/specification.template.md

# CMP.UI.PERFORMANCE — the whole instrument's settings

- **Identifier:** `CMP.UI.PERFORMANCE`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes. It is the settings that belong to the whole instrument rather than to
  one operator.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-11-13, the Pitch envelope group's All Ops switch; the rest as part of `CMP.UI` edition 27, from which this text was moved without a change to any guarantee |
| Implemented | complete, in `crates/ui/src/instrument.rs`, the commands in `crates/ui/src/run/performance.rs` and `modulation.rs`, and the page in `crates/ui/ui/` |
| Tested | by machine, in part — every postcondition names the test that asserts it, or says that nothing does |

**Current edition:** 3

## What it is

The settings that belong to the whole instrument rather than to one operator. For its sound: Volume,
the LFO, the pitch envelope and Transpose, the reverb, the chorus and Spread. For playing it: what
the pitch bend and mod wheels and the sustain pedal do, concert tuning, polyphony, portamento, and
the split point between two patches.

## What drives it

Called on demand by the running interface `CAP.UI.RUN` opens, when the person operates one of the
controls here. It holds no clock: redrawing is caused by change, which is `CMP.UI`'s rule for the
whole screen.

## What the person will see

### Six details of the controls

1. The portamento control has five buttons, one for each of the instrument's five distinct modes:
   off; glide on every note; stepped glide on every note; and the two legato modes, which act only
   when the next key goes down before the last comes up, one gliding and one stepped. They are
   `GLIDE_CHOICES` in `crates/ui/src/instrument.rs`. The names of the two legato modes are
   provisional; each must fit a half-tile button.
2. Neither the reverb nor the chorus has a Mix dial. The reverb is set by its three dials
   (detail 6) and the chorus by its run of switches.
3. The order of the three mod wheel destinations is not fixed. LFO Pitch is shown first, but this
   instrument does not rely on the claim that a mod wheel is nearly always assigned to pitch.
4. The group for the patch's pitch is labelled "Pitch envelope" and carries Transpose, in the
   tile to the right of its graph. The group holds everything about the patch's pitch rather than
   only its envelope, and the label is a deliberate choice.
5. Spread is one dial, one tile, to the right of the chorus switches in the Effects group. It
   pans each note by key, and reads `off` at zero and a percentage of the full width above it; a
   number typed into it is a percentage. It opens at 33%, where the keyboard's ends are panned a
   third of the way to each side, and double-clicking returns it there; at 100% the ends are panned
   hard to each side.
6. The reverb has three dials, Reverb level, Room size and Width, filling its three tiles. Width
   reads `mono` at zero and a percentage of the full width above it; it opens at 50%, a moderate
   width, and is greyed out, like Room size, while Reverb level is at zero.

## Constraints it must hold under

Every constraint `CMP.UI` sets holds here, the first above all: sound comes first, and nothing here
runs on the audio thread or makes it wait. Where each control sits and how large it is comes from
`CAP.UI.LAYOUT`.

## Capabilities it owns

### CAP.UI.PERFORMANCE.INSTRUMENT — the settings that say how the whole instrument sounds

This capability and `CAP.UI.PERFORMANCE.SETTINGS` below are divided because they change for
different reasons: how the instrument sounds against how it is played.

- **What it does:** holds and moves the settings that belong to the whole patch rather than to one
  operator — Volume, the LFO, the pitch envelope, the reverb and Spread — says which of them
  currently changes nothing, and draws the pitch envelope as a line. It also holds and moves
  Transpose, in whole semitones, as far either way as the patch format allows, showing it in words,
  such as "1 octave and 1 semitone up", as well as a number; and oscillator key sync (Retrigger),
  which decides whether every note of the patch is identical or each differs a little from the last.
- **Serves:** `ST.PLAY.06`, `ST.TONE.07`, `ST.TONE.08`, `ST.TONE.09`, `ST.PATCH.03` criteria 3,
  4 and 9 to 11, and `ST.PLAY.26` through the Spread dial.
- **Takes in:** which setting, and where a person put its control.
- **Gives back:** the settings as they now stand, each as the whole number the reference instrument
  holds, together with the largest each may be and the value each opens on. The count is not stated
  here, because a count in the text goes out of date as commands are added.
- **True before it is used:** nothing. A value arriving from the screen may be any real number at
  all, including one that is not a number.
- **Guaranteed afterwards**, each part asserted by a named test:
  - Moving one setting moves that setting and no other —
    `each_of_the_oscillators_five_settings_moves_only_itself` and
    `each_of_the_pitch_envelopes_eight_settings_moves_only_itself`. This guarantee matters here
    because most of these settings are whole numbers in the same range, so one written into the
    wrong place would still read back correctly from the control it was set from.
  - A control taken past either end gives the value at that end, and a value that is not a
    number leaves the setting at zero rather than carrying into the sound —
    `a_dial_taken_past_its_end_gives_the_value_at_that_end`.
  - A value between two settings goes to the nearer one —
    `a_value_between_two_settings_goes_to_the_nearer_one`.
  - Every one of the six LFO waveforms can be chosen, and a place beyond them changes nothing —
    `all_six_shapes_can_be_chosen_and_a_seventh_changes_nothing`.
  - Every one of these settings reaches what the audio thread is given —
    `every_control_on_the_instrument_pane_reaches_the_sound` — and comes back on the next screen
    at the value it was set to — `every_control_on_the_instrument_pane_reaches_the_next_view`.
    Spread is in the first of these, at three amounts so that one wired to a constant fails, and it
    comes back after a restart at the value it was left at —
    `the_interface_comes_back_set_the_way_it_was_left`. A Spread that is not a real number is off.
    So is the reverb's Width, at three widths, and it is kept when Reverb level or Room size is
    moved, which is a different command; it comes back after a restart in the same test. The
    instrument opens with Spread at a third and Width at a half, asserted in the first.
  - A patch loaded from a file puts its own LFO and pitch envelope on the pane, and what the pane
    shows is what is played —
    `a_loaded_patch_puts_its_oscillator_and_pitch_envelope_on_the_pane`.
  - Oscillator key sync is a switch of its own, labelled Retrigger so that it cannot be confused
    with the LFO's Key sync switch. One restarts the LFO; the other restarts the phase of the six
    operators. What each does to the sound is `CMP.IO`'s to guarantee and is asserted there by
    `osc_key_sync_restarts_every_operator_at_each_key_or_lets_them_run_on`; what this capability
    guarantees is that the switch reaches the audio thread and comes back on the next screen, which
    `every_control_on_the_instrument_pane_reaches_the_sound` and its companion above cover by
    construction. That the right one of the two is driven is checked by screenshot, because the two
    switches both produce a changed picture and either would pass the screen-driving program's own
    check.
  - Transpose moves what is heard by that many semitones, and leaves a fixed-frequency operator
    exactly where it was —
    `transposing_the_patch_moves_the_pitch_and_leaves_a_fixed_part_alone`, which measures the
    pitch of a render rather than reading the setting back, and which asserts the fixed-frequency
    operator is unmoved bit for bit. Transpose reads in words —
    `the_shift_reads_in_a_musicians_words` — is held inside the range the patch format allows —
    `the_shift_is_held_inside_the_range_the_format_allows` — and survives a save and a reload onto
    the pane — `the_shift_is_saved_and_comes_back_onto_the_pane`. The range is the format's and is
    not written here, under this project's rule that a specification states the guarantee and the
    test owns the number; the patch format and the player hold it in one type,
    `phaisor_engine::op::Transpose`, whose range is held by
    `the_range_is_the_furthest_transpose_either_way` and
    `the_nearest_transpose_is_rounded_and_held_inside_the_range`.
  - The Pitch envelope group's All Ops switch, a lit switch in the
    graph's top right corner, on by default. Off, each operator has its own pitch envelope: a
    ratio operator takes the shared envelope as its own and a fixed-frequency operator a flat one,
    so nothing sounds different at the moment it is switched off, and the eight dials and the graph
    then show and set the selected operator's, shared across a selection. On, every operator takes
    the selected operator's envelope. An operator added or reset while it is off starts flat; a
    clone takes its source's. Asserted by
    `the_pitch_envelopes_all_ops_switch_gives_each_operator_its_own_and_back`.
  - The pitch envelope drawn is the pitch envelope played, point for point rather than as an
    approximation of the shape — `the_pitch_envelope_drawn_is_the_pitch_envelope_played`. It also
    asserts that an envelope which moves nothing draws along the middle with no release point
    marked, and that a line agreeing with the engine spans its box, so that agreeing with a flat
    engine cannot pass for agreeing with a moving one.
  - Volume survives a round trip between the control's position and the gain it means —
    `the_volume_controls_travel_and_its_gain_are_exactly_reversible` — and silence, unity gain and
    the maximum are all exactly reachable —
    `the_volume_control_reaches_the_settings_that_have_names`.
  - The component says which of its controls currently changes nothing —
    `the_pane_says_which_of_its_dials_currently_change_nothing`.
  - The LFO's pitch modulation alone, and its amplitude modulation alone, are heard on the patch
    the instrument opens with — `the_oscillator_is_heard_on_the_patch_the_instrument_opens_with` —
    and so is moving any of the pitch envelope's four stages, a level with its rate —
    `the_pitch_envelope_is_heard_on_the_patch_the_instrument_opens_with`. These compare rendered
    samples, and they are the only guarantees here stated in terms of what is heard. Everything
    above them can be true while turning a dial produces silence.
  - The opening patch's non-zero pitch and amplitude modulation sensitivities do not change how it
    sounds — `the_opening_sound_is_unchanged_by_opening_the_oscillators_gates`, compared bit for
    bit with the same patch at zero sensitivity.
- **How it fails:** it does not. A setting named that does not exist leaves everything as it was,
  rather than falling back to a setting that does: a screen asking for something that is not there
  is a fault in the screen, and silently changing the sound is a worse answer than changing nothing.

Volume is not saved with a patch, and that is a guarantee rather than an omission. It is a
property of the room and the speakers, not of the patch, so loading another person's patch must not
change how loud the instrument plays.

The control's travel is a curve, by design. The gain runs from silence to eight times; spread
linearly, every setting anybody would use would sit inside the first eighth of the control. A
square-root travel puts the default a little past the middle. The page never works the curve out for
itself: it sends a position or a typed level and is told what to display, because a second copy of
that rule on the page could disagree with the instrument's.

### CAP.UI.PERFORMANCE.SETTINGS — the settings that say how the instrument is played

Divided from `CAP.UI.PERFORMANCE.INSTRUMENT` along the line between how the instrument sounds and
how it is played; the reasoning is above.

- **What it does:** holds and moves the settings that say how the instrument responds to playing
  rather than what it sounds like: what the pitch bend wheel, the mod wheel and the sustain pedal
  do, concert tuning, polyphony, portamento mode and time, and the split point between two patches.
- **Serves:** `ST.PLAY.08`, `ST.PLAY.09`, `ST.PLAY.10`, `ST.PLAY.11`, `ST.PLAY.12`, `ST.PLAY.13`,
  `ST.PLAY.14`, `ST.PLAY.15`, `ST.PATCH.09` — the side the instrument opens on, whose guarantee is
  `CAP.UI.REMEMBER`'s, with the tests that assert it and the part nothing asserts; and
  `ST.PLAY.22`, that a player can see a wheel will do nothing before reaching for it.
  - One withdrawn story, which asked to show the positions of the two wheels, is not served: the
    status bar holds three readings only. It is named in the wiring block below, where a withdrawn
    story may be named without this document claiming to serve it.
- **Takes in:** which setting, and either where a person put its control or which place in a list
  they chose.
- **Gives back:** the settings as they now stand, each with what it currently means in the words a
  player uses.
- **True before it is used:** nothing. A value arriving from the screen may be any real number at
  all, including one that is not a number, and a place beyond the end of a list is an answer the
  screen may send.
- **Guaranteed afterwards**, each part asserted by a named test:
  - Moving one of the four performance settings moves that setting and no other —
    `each_of_the_four_performance_settings_moves_only_itself`. The same guarantee, for the same
    reason, as its counterpart for the sound: these are whole numbers in overlapping ranges, so one
    written into the wrong place would still read back correctly from the control it was set from.
  - A performance control taken past either end gives the value at that end —
    `a_performance_dial_taken_past_its_end_gives_the_value_at_that_end` — and a value between two
    settings goes to the nearer one —
    `a_performance_value_between_two_settings_goes_to_the_nearer_one`.
  - Each of the mod wheel's destinations is switched on its own —
    `each_mod_wheel_destination_is_pointed_at_on_its_own`, so that switching one on does not switch
    another off.
  - A mod wheel destination the loaded patch cannot respond to is shown greyed out, and it stays
    fully settable — `a_mod_wheel_destination_the_patch_cannot_answer_is_marked_idle`. The second
    half is a rule: the next patch loaded may respond to the destination, so greying it out says
    what it would do now and never takes the setting away. The marking follows the patch, changing
    as a patch is loaded without anything being pressed. `ST.PLAY.22`.
    - Which destinations can be inactive, and it is not all three. The mod wheel raises the
      LFO's pitch modulation depth and amplitude modulation depth to at least its own amount, so
      neither depth decides this. What decides it is the patch's pitch modulation sensitivity, and
      whether any operator in use has an amplitude modulation sensitivity above zero. Volume is
      direct and is never inactive.
    - The instrument decides and the page only draws it, like every other inactive marking on
      this pane, so the page holds no second copy of the rule.
    - The marking is true: moving the mod wheel while its destination is greyed out changes
      nothing in the sound. The wheel only raises the LFO's depth for that destination, and the
      patch's own sensitivity then multiplies it by zero. `ST.PLAY.22` criterion 3. For LFO Pitch
      this is asserted bit for bit through the player by `the_mod_wheel_reaches_the_sound_path`, in
      `crates/io/src/play/tests/performance.rs`, which renders a patch at pitch modulation
      sensitivity zero with the wheel down and fully up and compares the two. For LFO Level it is asserted in the engine
      only: `an_operator_that_does_not_ask_is_untouched`, in `crates/engine/src/lfo/tests.rs`, shows
      that an operator at amplitude modulation sensitivity zero is not attenuated at full amplitude
      modulation depth. No test moves the mod wheel at LFO Level on such a patch and compares the
      render.
  - Concert tuning reads in a player's words — `the_tuning_reads_in_a_players_words` — rather
    than as the number underneath it.
  - Choosing a portamento mode makes the instrument glide —
    `choosing_a_glide_mode_makes_the_instrument_glide`, which compares what the audio thread is
    given rather than reading the setting back.
  - Glide time reads as inactive only while portamento is off —
    `the_glide_time_reads_as_inert_only_while_glide_is_off` — and a glide time the player chose is
    left alone when portamento is switched off and on again —
    `a_travel_the_player_chose_is_left_alone`.
  - The upper split comes back with its own patch, and a patch that has since been deleted does
    not break it — `the_patch_on_the_upper_side_comes_back_and_a_missing_one_does_not_break_it`,
    and `reopening_gives_the_upper_side_its_own_patch_rather_than_the_one_below`, which is the one
    that can detect a copying fault. The first puts the same patch on both sides, so a copy of the
    lower patch onto the upper split is invisible to it; the second uses two patches that differ.
    Both are named because the first still covers the deleted-patch half.
  - Each side of the split always holds a patch of its own, which `CAP.UI.LIBRARY.PATCHES`
    states and asserts with `the_far_side_always_holds_a_patch_of_its_own`.
  - A file the list offers that is not a usable patch is refused by name and changes nothing —
    `a_file_that_is_not_a_usable_patch_is_refused_by_name_and_the_upper_side_stays_put`.
  - Every one of these settings reaches what the audio thread is given, and comes back on the
    next screen at the value it was set to —
    `every_control_on_the_instrument_pane_reaches_the_sound` and
    `every_control_on_the_instrument_pane_reaches_the_next_view`, which sweep both halves of the
    pane and are named by both guarantees rather than split between them.
  - With every one of them at rest the instrument produces what it produced before any of them
    existed — `nothing_changes_while_every_control_is_at_rest`, and across the collection of 41 DX7
    banks (1,312 patches) `nothing_in_the_dx7_collection_changes_while_every_control_is_at_rest`.
    This guarantee protects every existing patch: none of these sixteen settings may change a patch
    nobody has touched.
- **How it fails:** it does not. A setting named that does not exist, or a place beyond the end of a
  list, leaves everything as it was rather than falling back to something that does exist: the same
  answer, for the same reason, as for the sound.

**What is deliberately not guaranteed here.** The positions of the two wheels at a moment are not
this capability's, and the interface does not read them: these are the settings that say what the
wheels do, which is different from reading where a hand has left one. The distinction is
deliberate: the settings are restored at start-up, and the wheel positions are not.

## What it depends on

- `CAP.ENGINE.LFO.SWOOP`, consumed by `CAP.UI.PERFORMANCE.INSTRUMENT`, to draw the pitch envelope
  from the engine's pitch at every point.
- `CAP.UI.DIAL.DRAW`, from `CMP.UI.DIAL`, and `CAP.UI.BUTTON.PRESS` and `CAP.UI.BUTTON.LIT`, from
  `CMP.UI.BUTTON`, consumed by both capabilities here: every setting on the pane is a dial or a
  button, and each is built by the capability whose setting it moves. Volume, Transpose, the LFO,
  the pitch envelope, the reverb and Spread are dials, and the LFO waveforms, its Key sync switch,
  Retrigger and the chorus are buttons; Concert tuning, the pitch bend Range and Step, Mod depth,
  Glide time and Polyphony are dials, and the mod wheel's destinations, the Pitch bend switch and
  the five portamento modes are buttons.

No external dependency beyond those `CMP.UI` names.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.PERFORMANCE"
provides = [
    "CAP.UI.PERFORMANCE.INSTRUMENT",
    # Divided from CAP.UI.PERFORMANCE.INSTRUMENT along the line between how the instrument sounds
    # and how it is played.
    "CAP.UI.PERFORMANCE.SETTINGS",
]

[consumes]
"CAP.UI.PERFORMANCE.INSTRUMENT" = [
    # The pane draws the pitch envelope by asking the engine for the pitch at every point, rather
    # than approximating the shape here.
    #
    # **The LFO, the reverb and the chorus are deliberately not here.** The pane stores their
    # settings, which is constructing a value rather than consuming a behaviour; `CMP.IO` applies the
    # reverb and chorus and declares both.
    "CAP.ENGINE.LFO.SWOOP",
    "CAP.UI.DIAL.DRAW",
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
]
"CAP.UI.PERFORMANCE.SETTINGS" = [
    "CAP.UI.DIAL.DRAW",
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
]

[stories]
"CAP.UI.PERFORMANCE.INSTRUMENT" = ["ST.PLAY.06", "ST.TONE.07", "ST.TONE.08", "ST.PATCH.03", "ST.TONE.09", "ST.PLAY.26"]
# `ST.PLAY.17` is withdrawn and not served: the status bar holds three readings only. `ST.PATCH.09`
# is here because `reopening_gives_the_upper_side_its_own_patch_rather_than_the_one_below` is that
# story's first criterion and none of the eight `ST.PLAY` stories asks for it.
# `ST.PLAY.22` is served by the guarantee that a mod wheel destination the loaded patch cannot
# respond to is shown greyed out and stays settable. The behaviour existed before the guarantee;
# the story adds the guarantee alone.
"CAP.UI.PERFORMANCE.SETTINGS" = [
    "ST.PLAY.08", "ST.PLAY.09", "ST.PLAY.10", "ST.PLAY.11",
    "ST.PLAY.12", "ST.PLAY.13", "ST.PLAY.14", "ST.PLAY.15",
    "ST.PATCH.09", "ST.PLAY.22",
]
```

## How it will be tested

The rule `CMP.UI` sets holds here: every capability gets a test on its own and a test of it working
with what it consumes. Each is named in the postcondition it asserts, above; the tests that render
audio are the ones that test a setting with what it consumes.

## What is deliberately not here

- **What each setting does to the sound.** The engine's components and `CMP.IO`, which these
  capabilities cite where they rely on them.
- **The note cutoff's settings.** `CAP.UI.SETUP.CUTOFF`, behind the cog.
