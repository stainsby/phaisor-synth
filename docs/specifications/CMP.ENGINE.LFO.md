> Source template: docs/templates/specification.template.md

# CMP.ENGINE.LFO — the LFO and the pitch envelope

- **Identifier:** CMP.ENGINE.LFO
- **Parent:** CMP.ENGINE
- **Sub-components:** none
- **User-facing:** no. Its thirteen controls belong to `CMP.UI`.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-11-13, a pitch envelope per operator |
| Implemented | complete, in `crates/engine/src/lfo.rs` and the modules under `crates/engine/src/lfo/`, `pitch_envelope.rs` among them |
| Tested | complete — forty-nine tests, thirty-six in `crates/engine/src/lfo/tests/` and eleven in `crates/engine/src/lfo/pitch_envelope/tests.rs`, and two on rendered notes in `crates/engine/src/render/tests/lfo_and_pitch.rs` |

**Current edition:** 3

## What it is

Two modulation sources that act on all six operators of a note together: the LFO and the pitch
envelope.

The pitch envelope has four levels and four rates: three segments while the key is held and a
fourth after release.

A patch's operators share one pitch envelope (All Ops, the DX7's arrangement), or each operator has
its own. A shared envelope leaves a fixed-frequency operator unaffected; an operator's own envelope
moves it even at a fixed frequency. There is one LFO for the whole patch in either case.

The pitch envelope runs per voice. The LFO is global: one LFO for the instrument, not one per voice,
so every operator of every sounding voice reads the same LFO phase and a chord modulates in step
(`ST.TONE.07` criterion 6). That sharing is the hardest property here to keep, and it would be lost
if these postconditions were folded into the operators that consume them, which is why the two are
a component rather than two sets of operator parameters. A chord on this instrument modulates as one
block rather than shimmering; this follows from the sharing and is deliberate (see *What is
deliberately not here*).

The LFO's delay restarts at the first note of a phrase, a note struck while no other note is
sounding. With Key sync on, the LFO phase restarts there too; with it off, the LFO runs freely from
when the instrument began producing sound. A note added while others sound joins the LFO at its
current phase and restarts neither the LFO nor its delay (`ST.TONE.07` criterion 7), and a note
still releasing from an earlier phrase keeps that phrase's LFO, so a restart never moves the LFO
under a note that can still be heard. Each side of a split modulates by its own patch's LFO
settings, timed from the same phrase. This component holds none of that state: its caller, `CMP.IO`,
keeps where the phrase began and records it with each note (`HeldNote::lfo_from` in
`crates/io/src/notes.rs`), and gives each note how long the delay and the LFO have been running
(`lfo_clock_at` in `crates/io/src/play/voice.rs`).

Both reach the signal as a phase offset, not as a frequency change. Phase is the integral of
frequency, so a frequency scaled by a modulation factor is a phase offset by the integral of that
factor. The engine already sums phase offsets for phase modulation, so these two join that path
rather than needing one of their own.

## What drives it

Called on demand by `CMP.ENGINE.RENDER`, once per sample for pitch and once per operator for
amplitude, with the parameters resolved once per block. It is stateless and holds no clock: every
value is a closed-form function of the moment asked about, so moments may be requested in any order
and skipping one costs nothing.

The reference instrument computes all three modulating quantities by stepping; each has a closed form
here. The phase advances by a fixed increment. The delay integrates at one rate and then a second, so
it is two linear segments with a known join. The sample-and-hold waveform steps a counter whose
sequence repeats after 128 steps, so its value after any number of cycles is a table lookup.

## What the person will see

This section is kept although the component is not user-facing, which departs from the template, so
that it says nothing here is drawn and where the controls are. `CMP.ENGINE.REVERB` and
`CMP.ENGINE.CHORUS` depart in the same way.

Nothing of this component directly. The LFO's five dials and the pitch envelope's eight belong to
`CMP.UI`, on the global settings pane and the operator panel respectively.

## Constraints it must hold under

- It runs on the audio thread: allocation-free, lock-free, and with nothing that can fail. Every
  value is arithmetic on numbers already in hand.
- A patch using neither pays for neither. Each answers "does this modulate anything" with one
  comparison, and a patch that uses neither renders bit for bit as it would without them.
- No constant here is this project's own. Every one was read out of the reference instrument's
  engine — `lfo.cc` and `dx7note.cc` — and expressed in seconds and hertz, so that this instrument's
  sample rate never enters. The rate a modulation runs at is part of the patch, and it is the
  reference's rate.

## Capabilities it owns

### CAP.ENGINE.LFO.STANDING — the LFO's phase and delay at a moment

- **What it does:** gives the LFO's phase at a moment, and the fraction of the modulation the delay
  has faded in by then.
- **Serves:** `ST.TONE.07`.
- **Takes in:** the LFO settings; the moment; and how long the delay and the LFO had each been
  running when the block began (`LfoClock`), which the caller computes as *What it is* describes.
- **Gives back:** a phase from 0 to 1, and a delay fraction from 0 to 1.
- **True before it is used:** nothing. Every setting is held inside its range on the way in, and a
  setting above the reference instrument's own range is refused rather than wrapped.
- **Guaranteed afterwards**, each part asserted by a named test:
  - Any moment is answerable directly and in any order —
    `any_moment_is_answerable_directly_and_in_any_order`. The whole engine is organised around this
    property, and it is why this component holds no state.
  - The phase does not drift — `the_position_does_not_drift_over_an_hour`, which a stepping
    implementation could not promise.
  - Each of the six waveforms is the waveform it is named for —
    `each_shape_is_the_shape_it_is_named_for`.
  - Sample-and-hold holds one value for a whole cycle —
    `the_random_shape_holds_each_value_for_one_whole_cycle` — and the table it draws from is the
    reference instrument's own rule written out, asserted by
    `the_random_walk_table_is_the_rule_written_out`.
  - The hundred Rate settings cover the range the reference instrument covers —
    `the_rates_cover_the_range_the_reference_instrument_covers`.
  - A held note is modulated at the rate its Rate setting names —
    `a_held_note_moves_at_the_frequency_its_rate_setting_stands_for`. It counts cycles rather than
    reading the table: it renders ten seconds of a held note, counts the upward crossings of the
    modulation's mean, and compares the count with the rate table. The test above checks the table
    itself and would pass whatever the engine did with it. This test holds `ST.TONE.07`'s second
    criterion.
  - With no delay the modulation is present from the first sample —
    `no_delay_means_the_movement_is_there_at_once`, which is how a patch without a delay setting
    plays.
  - A delay holds the modulation off and then fades it in —
    `a_delay_waits_and_then_fades_the_movement_in` — and the Delay settings span from an instant to
    seconds, `the_delay_settings_span_from_a_moment_to_seconds`.
  - An LFO at rest modulates nothing — `an_lfo_at_rest_moves_nothing`.
- **How it fails:** it does not.

### CAP.ENGINE.LFO.PITCH — the LFO's contribution to voice pitch

- **What it does:** gives the LFO's pitch modulation at a moment, as a phase offset per hertz of the
  frequency being modulated.
- **Serves:** `ST.TONE.07`; `ST.PLAY.09` for the depth from the mod wheel.
- **Takes in:** the LFO settings, the pitch modulation depth the performance controls reach, the
  moment, and how long the delay and the LFO had each been running, as for
  `CAP.ENGINE.LFO.STANDING`.
- **Gives back:** one number, a phase offset in seconds. Exactly zero where neither the patch nor the
  controls ask for LFO pitch modulation.
- **True before it is used:** nothing.
- **Guaranteed afterwards**, each part asserted by a named test:
  - Pitch modulation needs both a depth and a sensitivity —
    `the_pitch_needs_both_a_depth_and_a_sensitivity`. The depth from the performance controls is
    scaled by the patch's pitch modulation sensitivity, as the patch's own depth is.
  - Depth from the performance controls is heard from the first moment of a note, whatever the LFO
    delay, while the patch's own depth waits out the delay; the larger of the two is used —
    `a_control_depth_comes_in_at_once_and_the_sounds_own_still_waits`. With no control depth the LFO
    is the patch's own, bit for bit. This is the DX7's arrangement: in `Dx7Note::compute` the patch's
    depth is multiplied by the delay ramp and the controls' depth is not. This follows the DX7
    deliberately.
  - The greatest pitch modulation is just under an octave either way —
    `the_largest_pitch_movement_is_just_under_an_octave_either_way`, and at that depth the swing is
    what the reference asks for, `the_deepest_lfo_swings_by_what_the_reference_asks_for`.
  - The modulation arrives as a phase offset rather than as a change of frequency —
    `the_pitch_movement_arrives_as_a_position_disturbance`. This is the most important guarantee
    here. Applied as a frequency change, the same modulation read 2,210 Hz where the reference read
    291 Hz, and carried 742 partials where the reference carried eight; at middling depths the same
    wrong arithmetic matched to a hundredth of an octave, which is why the fault is easy to miss.
  - The integral of every waveform returns to zero over a cycle —
    `the_area_under_each_shape_returns_to_nothing_over_a_cycle` — so the LFO does not drift the pitch
    over a long note.
  - The depth is exact in octaves, not linearised at the centre —
    `the_exact_area_agrees_with_adding_two_to_the_swing_up`, with
    `the_exact_area_becomes_the_linear_one_as_the_depth_vanishes` checking that the exact and linear
    forms agree where they must, and `the_closed_form_area_agrees_with_adding_the_swing_up` checking
    the closed form against summing the swing step by step. The bound is measured rather than
    asserted: rendered by this instrument and by the reference renderer on 2026-08-20 and read back
    at eleven depths from 5 to 99 on each of the five waveforms whose swing can be read, the swing
    is within half a per cent at every depth on every waveform, and within 0.07% on the two that
    hold their extremes long enough to be read cleanly. The form is exact for five of the six
    waveforms and a bounded series for the sine, and costs three to twelve times as much as the
    linear form, which is 0.1% to 0.7% of real time per voice.
  - Deep pitch modulation runs sharp, and the offset accumulates over whole cycles —
    `whole_cycles_accumulate_because_a_deep_lfo_runs_sharp`. This follows from the depth being in
    octaves, not from a fault: two raised to the modulation is not symmetric about the centre.
  - It never bends a note further than its own depth setting allows, however long the synth has
    been running — `a_note_is_not_shifted_in_pitch_by_how_long_the_instrument_has_been_open`. The
    pitch modulation is measured from the moment the note began, not from the moment the instrument
    opened. No
    comparison against the reference engine can check this: every render it makes starts the LFO
    with the note, which is the one case in which a fault here would not appear.
    - This holds while the delay fades the depth in as well as after: the pitch at each moment is
      the one the depth reached by that moment gives, at every rate and on every waveform, with or
      without depth from the performance controls —
      `while_a_long_delay_ramps_the_pitch_stays_within_the_lfo_depth` and
      `the_pitch_is_the_depth_reached_at_each_moment`. The integral is taken with the depth as it was
      at each moment along the way, in closed form where the depth is constant and piece by piece,
      half an LFO cycle at a time, while it climbs. The phase offset does not step where the pieces
      join, `the_phase_offset_does_not_step_where_the_climb_is_cut`; it agrees with adding the
      pitch up moment by moment, `the_climb_agrees_with_adding_the_pitch_up`; and a moment reads the
      same whichever block asks for it, `a_moment_reads_the_same_whichever_block_asks` here and
      `two_blocks_join_exactly_as_one_while_the_lfo_delay_climbs` on a rendered note. Where the depth
      does not change during a note, the offset is exactly the closed form's,
      `a_note_with_no_ramp_in_it_is_what_it_was`.
- **How it fails:** it does not.

### CAP.ENGINE.LFO.QUIETEN — the LFO's amplitude modulation of one operator

- **What it does:** gives the amplitude reduction the LFO applies to one operator at a moment, given
  that operator's amplitude modulation sensitivity.
- **Serves:** `ST.TONE.07`; `ST.PLAY.09` for the depth from the mod wheel.
- **Takes in:** the LFO's phase and delay fraction, the amplitude modulation depth the performance
  controls reach, and that operator's amplitude modulation sensitivity, 0 to 3.
- **Gives back:** the amplitude reduction, on the reference instrument's own scale.
- **True before it is used:** nothing.
- **Guaranteed afterwards**, each part asserted by a named test:
  - The tremolo runs in antiphase with the pitch modulation —
    `amplitude_modulation_moves_against_the_pitch`, as on the reference instrument.
  - An operator with zero sensitivity is untouched — `an_operator_that_does_not_ask_is_untouched`.
    This is why all of a patch's operators share pitch modulation while only some have tremolo.
  - A higher sensitivity reduces more — `a_higher_amp_mod_sensitivity_takes_more_away`.
  - Amplitude modulation depth from the performance controls is heard at once, whatever the delay,
    and the larger of it and the patch's own delayed depth is used —
    `a_control_depth_comes_in_at_once_and_the_sounds_own_still_waits`, as for pitch.
  - A discontinuity in the LFO waveform does not click. The square, both saws and sample-and-hold
    have discontinuities. The reduction crosses each one with a linear ramp over a fixed short time
    after it, `EDGE` in `crates/engine/src/lfo/prepared.rs`, rather than between two samples, so an operator's
    level never changes faster than the click bound, at the highest sensitivity, the greatest depth
    and the fastest rate. Asserted on a rendered note by
    `a_jumping_lfo_waveform_does_not_click_in_amplitude`, in `crates/engine/src/render/tests/lfo_and_pitch.rs`; that the
    ramp meets the waveform at both ends and is the waveform itself everywhere else, by
    `each_jump_is_crossed_and_joins_the_shape_on_both_sides`. Pitch modulation is not ramped: a
    discontinuity in pitch changes the frequency and not the value of any sample, as on the reference
    instrument.
- **How it fails:** it does not.
- **What it reaches.** The reduction applies to an operator's output as a carrier, as a modulator,
  and in its own feedback. Tremolo on a modulator therefore reduces its modulation as well as its
  level, which is why it changes the timbre rather than only the level.

### CAP.ENGINE.LFO.SWOOP — the pitch envelope's contribution to voice pitch

- **What it does:** gives the pitch envelope's contribution at a moment, in the same form as the
  LFO's: a phase offset.

  The identifier `SWOOP` is kept because code, tests and documents cite it. The text uses the
  standard term.
- **Serves:** `ST.TONE.08`.
- **Takes in:** the envelope's four levels and four rates, the moment the key came up if it has, and
  the moment.
- **Gives back:** one number, a phase offset in seconds. Exactly zero for a flat envelope.
- **True before it is used:** the four levels and four rates are each within the reference
  instrument's own range; a setting outside it is refused rather than held, asserted by
  `a_setting_outside_the_range_is_refused`.
- **Guaranteed afterwards**, each part asserted by a named test:
  - A patch with no pitch envelope is unchanged to the bit —
    `a_sound_with_no_pitch_envelope_is_unchanged_to_the_bit`. This lets every patch without a pitch
    envelope render exactly as it would if the pitch envelope did not exist.
  - An envelope that goes nowhere is flat whatever its rates —
    `an_envelope_that_goes_nowhere_is_flat_whatever_its_rates`.
  - A note begins at the envelope's fourth level, where its release stage ends, not at its first
    — `a_note_begins_where_the_last_stage_says`. This is the reference instrument's own algorithm,
    and it is easy to get wrong.
  - Each stage arrives at its level and stops there — `each_stage_arrives_at_its_level_and_stops`.
  - What it gives the engine is the phase offset, the integral of the pitch, not the frequency —
    `the_area_it_hands_the_engine_is_the_area_under_the_pitch`; it starts at zero and follows the
    pitch from there, `the_area_starts_at_nothing_and_follows_the_pitch`.
  - A key released before the held stages finish starts the release from the pitch reached —
    `releasing_early_leaves_from_where_the_pitch_had_reached`, rather than jumping to where the held
    stages would have ended.
  - Any moment gives the same answer in any order — `any_moment_answers_the_same_in_any_order`.
  - The reference tables have the length they should —
    `the_reference_tables_are_the_length_they_should_be`.
- **How it fails:** building an envelope from settings outside the range gives nothing back. Asking a
  built envelope about a moment cannot fail.

## What it depends on

Nothing inside this project. It takes a moment and a set of settings and answers from them. It
uses `CMP.ENGINE.OP`'s `Moment` as the type that carries a moment, which is a value rather than a
behaviour and so is not a consumed capability; `CMP.ENGINE.REVERB` treats the sample rate it is given
the same way.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.LFO"
provides = [
    "CAP.ENGINE.LFO.STANDING",
    "CAP.ENGINE.LFO.PITCH",
    "CAP.ENGINE.LFO.QUIETEN",
    "CAP.ENGINE.LFO.SWOOP",
]

[consumes]

[stories]
"CAP.ENGINE.LFO.STANDING" = ["ST.TONE.07"]
"CAP.ENGINE.LFO.PITCH" = ["ST.TONE.07", "ST.PLAY.09"]
"CAP.ENGINE.LFO.QUIETEN" = ["ST.TONE.07", "ST.PLAY.09"]
"CAP.ENGINE.LFO.SWOOP" = ["ST.TONE.08"]
```

## How it will be tested

Every guarantee above is a named test under `crates/engine/src/lfo/tests/` or in
`crates/engine/src/lfo/pitch_envelope/tests.rs`, except the two on rendered notes, which are in
`crates/engine/src/render/tests/lfo_and_pitch.rs`. All of them pass under the project's one verification command.

Two of them matter most. `the_pitch_movement_arrives_as_a_position_disturbance`, because applying the
modulation as a frequency change puts a note two and a half octaves out at full depth while matching
to a hundredth of an octave in the middle of the range. `a_sound_with_no_pitch_envelope_is_unchanged_to_the_bit`,
because the stability of every existing patch rests on it.

**The global LFO and Key sync.** These are arranged by `CMP.IO` and asserted there, in the player's tests under
`crates/io/src/play/tests/`: `the_slow_oscillator_is_shared_between_notes_rather_than_one_each`
that the LFO is shared between notes;
`a_later_phrase_joins_the_slow_oscillator_where_it_has_run_to_unless_it_is_asked_to_restart` that
two phrases are identical to the bit with Key sync on and land at different LFO phases with it off;
and `changing_notes_does_not_pop_while_the_lfo_runs` that a restart does not move the LFO under a
note still releasing. No comparison against the reference renderer can check any of this: it renders
one note per run and restarts its LFO each time, which `docs/reference/dx7-reference-renderer.md`
records beside oscillator key sync, which is in the same position.

**Not tested by machine.** Whether the pitch modulation is heard as vibrato rather than as a wobble is
a matter of hearing, and is checked by listening.

## What is deliberately not here

- **An LFO per voice.** With one per voice, two notes struck a moment apart would sit at different
  points in its cycle and a chord would shimmer instead of modulating as one block. The LFO is
  global, as `ST.TONE.07` criterion 6 requires.
- **A second LFO, or one per operator.** There is one for the instrument, as on the instrument this
  follows, so that a whole patch moves together. A per-operator LFO is a different instrument, not a
  setting.
- **Any control.** Every dial belongs to `CMP.UI`. This component knows nothing about a screen.
