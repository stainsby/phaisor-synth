> Written from `docs/templates/specification.template.md`.

# CMP.ENGINE.OP — one operator

- **Identifier:** `CMP.ENGINE.OP`
- **Parent:** `CMP.ENGINE`
- **Sub-components:** none
- **User-facing:** no. It presents nothing to a person directly. What a person turns is a control on
  the screen, which is `CMP.UI`'s and cites this one.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 11: Vel sens only reduces level (2026-11-14); detune depends on the key played; a stage between two equal levels takes time |
| Implemented | complete, in `crates/engine/src/op.rs` and the modules under `crates/engine/src/op/` |
| Tested | complete — 46 named tests, every one listed under *How it will be tested* |

**Current edition:** 11

## What it is

**What this component owns:** a single operator producing a stream of values, given a frequency, a
waveform, and optionally phase modulation from other operators.

**Operator frequency.** An operator either follows the note at a frequency ratio, or is fixed at a
frequency in hertz. A ratio operator is detuned a few cents either side of its ratio, by an amount
that depends on the key played, by the reference instrument's own rule and within its range of seven
steps either way — asserted by `a_shift_either_side_follows_the_reference_rule_at_every_note`,
`a_shift_either_side_shrinks_as_the_note_rises`,
`an_operator_with_no_shift_sounds_at_exactly_its_multiple` and `a_shift_either_side_stops_at_seven`.
Two operators at the same ratio detuned in opposite directions beat, and that beating is much of the
sound of a vibraphone or an electric piano; `a_pair_shifted_opposite_ways_beats_at_the_right_speed`
asserts its rate. A fixed-frequency operator is detuned upward only, by the same interval at every
frequency, using the reference instrument's own ratio —
`a_fixed_operator_is_shifted_above_its_pitch_and_never_below_it`.

**What it does not own:**

- More than one operator, and the routing between them. That is `CMP.ENGINE.GRAPH`.
- Turning values into samples at a sample rate. That is `CMP.ENGINE.RENDER`, and the division
  matters: this component knows nothing about sample rates, oversampling, or how often it is asked
  for a value. It answers "what is your value at this moment?" and nothing else.

**Feedback.** The inherited design document, `docs/reference/neo-dx7-design-v0.2.md`, ruled out an
operator modulating its own phase, because a value depending on itself appeared to force one value
to be computed before the next. It does, above the point where the loop settles, which is why
`CAP.ENGINE.OP.FEEDBACK` steps a loop and keeps a memory; below that point the equation has exactly
one solution, and `CAP.ENGINE.OP.SETTLED` gives it with no history.

**Why the division is drawn where it is.** What makes this engine different from a traditional one
is that it can be asked for its value at any moment, not only at moments a sample clock lands on.
Keeping the operator ignorant of sample rates preserves that, and it is what makes oversampling a
cheap and unconstrained choice in the renderer rather than a property built into the oscillator.

## What drives it

Called on demand by `CMP.ENGINE.RENDER`, directly and through `CMP.ENGINE.GRAPH`: once per block for
the settings that hold for the whole block, and once per sample for an operator's value at that
moment. Nothing here holds a clock or decides when to run. Every answer is a function of the moment
asked about, so moments may be asked for in any order and skipping one costs nothing, which is what
lets the renderer skip an operator that cannot be heard.

The envelope is the one part of this that carries state across a call, because an envelope's level
depends on where in the note it is and on whether the key is still down. It is stepped by the
renderer and by nothing else.

## Constraints it must hold under

- **Language and platform:** Rust, on Linux, fixed for the whole project.
- **Arithmetic:** 64-bit floating point as the IEEE 754 standard defines it, asserted on the machine
  running them by five tests in `crates/engine/src/lib.rs`.
- **Repeatability:** the same inputs give bit-for-bit identical output, every time, in any order, on
  the same machine. Story `ST.WAVEFORM.03` asserts this for the waveform layer, and nothing built
  on top of it may weaken it.
- **Allocation-free and lock-free while producing values.** It runs on the audio thread, where a pause
  to allocate memory is an audible click. The full set of real-time rules is stated in
  `CMP.ENGINE.RENDER`, which owns that thread; this component holds to them.
- **Phase accuracy.** Phase does not drift. An operator running for an hour must be as accurate at
  the end as at the start. The failure to avoid is accumulating a small error once per sample, which
  after a few million samples is no longer small.

## Capabilities it owns

### CAP.ENGINE.OP.VALUE — the operator's value at a moment

- **What it does:** given a prepared waveform, a frequency, a starting phase, a moment in time, and an
  optional phase modulation input, gives the operator's value at that moment.
- **Serves:** internal. Consumed by `CAP.ENGINE.GRAPH.VALUE`, through which `CAP.ENGINE.RENDER.BLOCK`
  delivers the stories. This capability computes a value; it does not by itself satisfy any
  acceptance criterion, and citing a story here would be a claim its own contract does not back.
- **Takes in:** a prepared waveform from `CAP.ENGINE.WAVE.PREPARE`; a frequency in hertz, greater
  than zero; a starting phase from 0 up to but not including 1; a moment in time in seconds, not
  negative; and the phase modulation input — called the disturbance in the code and its tests — a
  number added to the phase before the waveform is evaluated, zero when the operator is not
  modulated.
- **Gives back:** the operator's value at that moment, as a 64-bit floating-point number.
- **True before it is used:** the frequency is finite and greater than zero; the moment is finite and
  not negative; the phase modulation input is finite. Any of these being otherwise is a fault in the
  caller, and the types enforce what they can.
- **Guaranteed afterwards:**
  - The value is exactly the waveform's value at the modulated phase: no table, no interpolation, no
    rounding of the phase to a grid. The whole design rests on this guarantee, and it is what makes
    oversampling cheap.
  - Its RMS level is the waveform's, unchanged by phase modulation: offsetting the phase at which the
    waveform is read does not change how much signal there is. Asserted by
    `modulation_does_not_change_loudness`, to the tolerance in that test's tolerance table.
  - It is repeatable to the bit for the same inputs, asserted by
    `the_same_inputs_give_the_same_value`.
  - Asking for the same moment twice gives the same answer, and asking for moments in any order gives
    the same answers as asking in sequence. The operator holds no state that depends on the order of
    requests, asserted by `moments_may_be_asked_for_in_any_order`. This is what makes a block of
    values computable at once, and it is the property feedback gives up.
  - Phase stays accurate over long runs, to the bound asserted by
    `position_does_not_drift_over_an_hour`, because the phase is computed from the moment rather than
    by accumulating steps.
- **How it fails:** it does not fail. Preconditions are enforced by the types of the inputs where they
  can be, and by the caller where they cannot; there is no runtime failure to report and nothing to
  recover from.

### CAP.ENGINE.OP.MODULATE — one operator modulating another

- **What it does:** given a modulator's value and a modulation amount, gives the phase modulation to
  apply to another operator.
- **Serves:** internal. Consumed by `CAP.ENGINE.GRAPH.VALUE`, for the reason given above.
- **Takes in:** the modulator's value, and a modulation amount that is not negative.
- **Gives back:** a phase modulation input, suitable to pass to `CAP.ENGINE.OP.VALUE`.
- **True before it is used:** both numbers are finite; the modulation amount is not negative.
- **Guaranteed afterwards:**
  - A modulation amount of zero gives a phase modulation input of zero, so an unmodulated operator is
    exactly the waveform at its frequency and nothing has been added by the existence of this
    capability. Asserted by `no_modulation_means_no_disturbance`.
  - The modulation amount is in the same units as level. Because every waveform this engine produces
    has unit RMS by construction, an operator's level is its RMS level, and as a modulator its level
    is the modulation amount. This is a real simplification over the instrument this design descends
    from, where the same number meant subtly different things depending on the operator's role.
  - Equal increases in the amount give equal increases in the phase modulation. Asserted by
    `the_amount_scales_the_disturbance_evenly`.
- **How it fails:** it does not fail.

- **The cost this capability carries, for the renderer.** The bandwidth of a modulated tone grows with
  the modulation amount and with how rich the modulated waveform already is. A waveform with energy
  up to its Pth harmonic behaves, when modulated, as though driven at P times the amount. The
  inherited design document gives the approximate bandwidth as
  `2 × (P·I + √(P·I) + 1) × modulator frequency`, where I is the amount. That is background, cited as
  illustration and not as a promise of this component: the promise about what happens to frequencies
  above what the sample rate can carry belongs to `CMP.ENGINE.RENDER`, where it can be measured.

### CAP.ENGINE.OP.FEEDBACK — the operator's value with feedback

- **What it does:** gives the operator's value at a moment when its own output, delayed and scaled by
  a feedback amount, is added to its own phase. This is the reference instrument's feedback, and as
  the amount rises it takes a tone from its plain waveform, through a richer saw-like spectrum, to a
  dense aperiodic one.
- **Serves:** story `ST.TONE.05` — operator feedback. Consumed by `CAP.ENGINE.GRAPH.VALUE` in the same
  way as `CAP.ENGINE.OP.VALUE`; the thirty-two algorithms, which are not the sounds they are named for
  without feedback, also depend on it; and so does `CAP.PATCH.IMPORT`, which cannot reproduce two
  thirds of the reference instrument's factory patches without it.
- **Takes in:** everything `CAP.ENGINE.OP.VALUE` takes in, plus a feedback amount — the same kind of
  number as a modulation amount, not negative, in cycles per unit of the operator's own value — and
  the operator's memory, which the caller owns and passes in.
- **Gives back:** the waveform's value at the phase `CAP.ENGINE.OP.VALUE` would compute, offset
  additionally by the amount times the mean of the operator's own values one and two reference periods
  earlier, where a reference period is 1/49096 of a second and the two delayed values are read from
  the memory.
- **True before it is used:** as for `CAP.ENGINE.OP.VALUE`, plus: the feedback amount is finite and
  not negative; and, where the amount is not zero, moments are asked for in non-decreasing order with
  the same memory, which is the only precondition feedback adds.
- **Guaranteed afterwards:**
  - At an amount of exactly zero it is `CAP.ENGINE.OP.VALUE`, identical to the bit, and the memory is
    left untouched. An operator without feedback pays nothing for this capability. Asserted by
    `no_feedback_is_exactly_the_plain_value`.
  - The loop runs at the reference instrument's rate and at no other, whatever rate this instrument is
    asked at. Two sample rates asked for a moment they share give one value, to the bit, not two close
    ones. Asserted by `the_loop_gives_the_same_values_whatever_rate_it_is_asked_at`. This keeps the
    character of a patch from changing when the oversampling setting changes, and it is a guarantee
    rather than a measurement.
  - Where the loop settles, it settles to the value `CAP.ENGINE.OP.SETTLED` solves for, to the
    tolerance in the tolerance table. Asserted by `the_stepped_loop_settles_to_the_solved_value`.
    Where the operator's phase is moving, the two differ by the loop's own delay and by its averaging
    of two past values, both of which the reference instrument has too; asserted to shrink with the
    amount by `the_loop_and_the_solved_value_converge_as_the_amount_shrinks`.
  - A note started from a fresh memory repeats to the bit. Asserted by
    `a_note_started_fresh_is_repeatable_to_the_bit`. The reference instrument does not manage this: it
    starts each note's feedback from whatever was left in its memory, so it does not reproduce its own
    top setting.
  - Past the point where the loop settles it still produces sound, bounded and real, and that sound is
    dense rather than stuck. Asserted by `past_the_boundary_the_loop_is_bounded_and_real` and
    `past_the_boundary_the_sound_is_dense_rather_than_stuck`. The second matters as much as the first:
    a loop that had collapsed to one value would pass the first.
  - Each step of the loop is computed once and never revised, so asking again for a moment already
    produced gives back what it gave the first time. That keeps `CAP.ENGINE.RENDER.BLOCK`'s promise
    that two blocks join exactly.
  - It is allocation-free and lock-free. The memory is a fixed-size array the caller already owns, and
    advancing the loop is a bounded walk.
- **What is given up.** An operator with feedback on can no longer be asked for a moment out of order.
  Blocks are still computed as blocks; what goes is the freedom to ask for the middle of a note
  without having produced the beginning. Nothing in this project relied on that except the property
  itself. The cost is forced: the reference's feedback is defined as a simulation stepped forward, so
  above the point where that simulation stops settling it has no value at an arbitrary moment and no
  stateless method of any kind can produce it, and 63.3% of the reference instrument's factory patches
  use settings there.
- **One approximation.** A step of the loop is computed using the phase modulation input and feedback
  amount current at the call that reached it, which may be up to one reference period — twenty
  millionths of a second — older than that step's own moment. A modulator's future value cannot be
  known; holding the last one is the only defensible choice, and the error is bounded by how far a
  modulator moves in that time.
- **What is not reproduced, and cannot be.** Past the point where the loop settles the sound is chaotic
  by design. Its character is reproduced; its exact samples are not, and the reference instrument does
  not reproduce them either: two builds of its own source measure 5,872.6 and 5,839.8 cycles a second
  for the same note. A comparison that demands the same samples is the wrong test here, which is why
  `CAP.TOOLING.REFERENCE.CHARACTER` exists.
- **How it fails:** it does not fail. Every value is the waveform evaluated somewhere, so it is finite
  and inside the waveform's own range whatever the memory holds. A moment far ahead of what the memory
  covers starts the loop again from silence rather than walking forward through history nobody asked
  for, which would be unbounded work on the path that must not stall. Asserted, out to a moment past
  the range of the loop's step counter, by
  `a_moment_far_beyond_any_note_restarts_the_loop_in_bounded_time`.

### CAP.ENGINE.OP.SETTLED — the value a feedback loop settles to

> It produces no sound. It is kept because it is the exact answer the stepped loop must converge to
> wherever a loop settles at all, and the test that says so is the only check anywhere that the loop
> is numerically right rather than merely plausible. Without it the low feedback settings would rest
> on a comparison with a recording rather than with the mathematics. Since its only consumer is a
> test, it is compiled only into the test build.

- **What it does:** gives the value that is consistent with itself at a moment — the `v` satisfying
  `v = waveform(phase + amount × v)` — with no history.
- **Serves:** internal. Nothing a person plays: it serves `CAP.ENGINE.OP.FEEDBACK`'s verification, and
  it is the only capability in this project whose stated consumer is a test.
- **Takes in:** exactly what `CAP.ENGINE.OP.FEEDBACK` takes in, less the memory.
- **Gives back:** a value satisfying that equation, to the tolerance in the tolerance table.
- **True before it is used:** what `CAP.ENGINE.OP.FEEDBACK` requires, less anything about the memory.
- **Guaranteed afterwards:**
  - The value satisfies its own equation, so any returned value can be checked with one evaluation.
    Asserted by `the_settled_value_satisfies_its_own_equation`.
  - It holds no state: same inputs, same value, to the bit; moments may be asked for in any order.
    Asserted by `the_settled_value_may_be_asked_for_in_any_order` and
    `the_settled_value_is_repeatable_to_the_bit`.
  - It moves continuously as the amount rises toward the boundary. Asserted by
    `the_settled_value_brightens_smoothly_toward_the_boundary`.
  - At an amount of exactly zero it is `CAP.ENGINE.OP.VALUE`, identical to the bit.
  - It is allocation-free and lock-free.
- **Where it ends, and why it produces no sound.** While the amount times the waveform's steepest
  slope stays below one, exactly one value satisfies the equation. Beyond that boundary — measured at
  0.111 for the waveform imported patches use, where the reference instrument's own settings 6 and 7
  ask for 0.25 and 0.5 — more than one does, and which one the solver lands on is its deterministic
  choice rather than a sound.
- **How it fails:** it does not fail. A bracket containing a solution always exists because the
  waveform's values are bounded, and the solver's step ceiling is chosen so that the bracket is
  narrowed to the precision of the arithmetic before the ceiling is reached.

### CAP.ENGINE.OP.STRENGTH — the operator's envelope level at a moment in a note

> The click bound is kept by stretching a segment until its steepest point is inside it, not by a
> floor on how long the segment takes. The distinction matters: a straight line between two levels
> moves at one speed the whole way, while an exponential decay covers most of its distance in the
> first fraction of its time, so at three milliseconds the fastest decays step about three and a half
> parts in a hundred, more than the click bound allows. This makes the promise stricter, not looser,
> and it costs speed at the top of the rate range: nine of the hundred settings are slowed, and the
> fastest full decay takes 15.0 ms where the reference instrument takes 6.2 ms, as
> `a_setting_faster_than_the_floor_is_played_as_the_floor` prints. For illustration, the click bound
> is 0.015 62 of full strength (`CLICK_BOUND` in `crates/engine/src/op/envelope.rs`): the DX7's own
> steepest envelope step, and about a sixth of the largest step judged inaudible in listening
> tests.

- **What it does:** gives the operator's envelope level, as a fraction of full, at a moment in a note.
  While the key is down the envelope moves through a series of levels at the rate set for each, and
  after release it falls to silence.
- **Serves:** stories `ST.TONE.03` — a note grows and fades — `ST.TONE.04` —
  editing each operator's envelope — and `ST.TONE.06` — exponential envelope decay; and `ST.PATCH.10`
  — imported DX7 patches sound as they did on the DX7 — criteria 1 and 3, which the held stage between
  equal levels and the attack at the operator's level serve.
- **Takes in:** the envelope, as four levels and four rates, and the rate scaling, which sets how much
  those four rates increase towards the top of the keyboard; the key the note is played at; the
  moment, as a time in seconds since the note began; and when the key was released, as a time in
  seconds since the note began, or nothing if it is still held.
  - Why the key is a separate input rather than part of the envelope. An envelope's levels and
    rates are what a patch says about itself; the key is what a player does. The two meet at one named
    step, which gives back the envelope as it is actually played. Everything that plays an envelope
    goes through that step, and everything that only describes one — saving it, drawing it, comparing
    two of them — does not. Applying the step twice gives the same answer as applying it once, so a
    note re-shaped every block does not drift.
  - Rate scaling is one setting per operator, from 0 to 7, applying to all four rates alike, which is
    the reference instrument's own scheme. At zero the envelope is the same at every key, which is
    how a patch without the setting plays.
  - The rule is the reference instrument's own and is measured against it. The keyboard is divided
    into groups of three semitones counted from three semitones below the lowest key of an 88-key
    piano, and the group number stops growing at thirty-one, a key four and a half octaves above
    middle C, which is above the top of such a piano. At the highest setting a note at middle C runs
    exactly seven times faster than one at the bottom of a piano, and the most a player can reach on
    that keyboard is eighty times. Asserted by `an_envelope_speeds_up_towards_the_top_of_the_keyboard`.
  - Velocity scales the operator's whole output, not only its level as a carrier. It multiplies the
    operator's carrier level, its modulation and its feedback alike, because on the reference
    instrument velocity enters the envelope's own level and everything after the envelope is scaled by
    it. This is the purpose of the setting rather than a detail of it: an operator that only got louder
    would have no effect as a modulator, and a harder strike would be louder without being brighter.
  - Velocity sensitivity is one setting per operator, from 0 to 7: Vel sens. At zero the operator is
    the same at every velocity, which is how a patch without the setting plays. The
    response curve is the reference instrument's own table, which is not linear: most of the change
    happens in the lower half of the velocity range, about eighty-four decibels across the whole range
    at the highest setting and twelve at the lowest worth having. Asserted by
    `an_operator_follows_velocity`.
  - Vel sens only reduces level. The level stored in a patch is the level
    at maximum velocity, at every setting, and softer playing reduces it; the gain is never above
    one. It is the reference instrument's gain at the velocity played divided by its gain at maximum
    velocity: that instrument stores a patch as a firm strike plays it, about four fifths of the way
    up, and adds up to 224 of its level steps, about 5.3 dB, above that at the highest setting. What
    it adds at maximum velocity is kept as the reference's own rule (`VelocitySensitivity::dx7_gain_at`),
    because a patch written for the reference is raised by exactly that when it is read, so it plays
    as it did at every velocity (`CAP.PATCH.IMPORT`, `CAP.PATCH.LOAD`). Asserted by
    `velocity_only_takes_level_away`; that the reference's rule gives the reference's own figures,
    worked from its own source and written into the test rather than taken from the table the code
    holds, by `the_dx7s_velocity_rule_gives_its_own_figures`.
  - What the click bound costs rate scaling. The guarantee below about steps still takes
    precedence, so an envelope sped up by rate scaling that would step harder than the click bound is
    stretched exactly as any other is. From a fast setting this removes the rate scaling altogether:
    nine of the hundred settings get none of it at all, and above setting 60 most of it is lost. The
    click bound deliberately takes precedence over following the reference, and the same test prints
    the whole rate range, so the cost is a measured figure rather than a claim.
  - Four levels and four rates, which is the reference instrument's own scheme and not a
    coincidence. Every patch written for that instrument describes its envelopes this way, so reading
    one needs no translation. The interface follows it: eight controls per operator, one operator
    shown at a time.
  - Each level is a fraction from zero to full. Each rate is a setting from 0 to 99, and what each
    setting means in seconds is measured, not chosen: the table is
    `docs/reference/dx7-envelope-rates.md`, produced by reading the reference instrument's own envelope
    directly. The figures live in the tolerance table, not here, as every number in this project does.
  - While the key is held the envelope moves to the first three levels in turn, at the first three
    rates, and stays at the third. On release it moves to the fourth level at the fourth rate.
  - A stage between two equal levels takes time; it is not skipped. The
    envelope stays where it is for a time set by that stage's rate, as the reference instrument's
    does, and a first stage whose level is zero waits at silence before the second begins. This is
    how a held level before a decay, and a delayed attack, are made. Levels 98 and 99 are the same
    level, so a stage between them is such a stage. The hold times are the reference's own table;
    asserted by `the_reference_envelope_is_matched_within_tolerance`.
  - The operator's output level, with velocity and keyboard level scaling applied, is an input when
    a note is played. The reference instrument runs its envelope with
    that level already in it, so an attack follows the same path whatever the operator's level and
    stops sooner at a lower one; a decay is the same either way. The level returned is still a
    fraction of the operator's own full level. A level above full is taken as full, so every promise
    about how long a note lasts still holds. Asserted by
    `the_reference_envelope_is_matched_within_tolerance`, at four output levels.
- **Gives back:** a fraction from zero to one, as a 64-bit floating-point number.
- **True before it is used:** the moment is not before the note began; the release, if there is one,
  is not before the note began either. Both are enforced by the types of the inputs, in the same way
  this component enforces a real frequency.
- **Guaranteed afterwards:**
  - It is never outside zero to one, so an envelope can only make an operator quieter, never louder.
    Asserted by `strength_never_leaves_nothing_to_everything`.
  - It reaches silence after release and stays there, so a note always ends. Asserted by
    `a_released_note_reaches_silence_and_stays_there`.
  - It never steps by more than the bound asserted by `strength_moves_smoothly`, measured across the
    whole of every setting's travel at the sample rates this project uses. A larger step is a click;
    the click bound lives in the tolerance table, as every number does. What makes the guarantee
    hold at every reachable setting: a segment set faster than a stated floor is played as the
    floor, every moving segment alike. The floor's figure is the tolerance table's too.
    - The floor takes precedence over fidelity, and the cost is stated. The reference instrument's
      rate settings above about 76 ask for movement faster than that floor, and its settings of 84 and
      above complete inside a single 1.45-millisecond step of its own envelope. Those settings are
      played at the floor and the difference is reported, which `ST.TONE.06`'s criterion 6 requires.
      The click bound deliberately takes precedence over exact reproduction, and may be revisited
      by ear.
  - Every decay is a straight line in decibels, not in amplitude: the level halves in a fixed time,
    halves again in the same time, and so on. It is measured rather than assumed: the reference
    instrument's decays fit a straight line in decibels to a coefficient of 1.000000, at every rate
    tested, for both the decay while the key is held and the decay after release. Asserted by
    `a_fall_is_straight_in_decibels`, which fails a fade linear in amplitude by a wide margin rather
    than marginally.
  - The attack is neither, and an implementation treating it as a decay reversed is wrong. Measured,
    the reference's attack fits about 0.947 as a straight line in decibels and 0.903 as one in
    amplitude: close to straight in both, exactly straight in neither. Asserted by
    `a_rise_is_not_a_fall_reversed`.
  - The decay after release and the decay while the key is held follow one rate table. Every rate
    setting gives the same movement in both, to within one step of the reference's own envelope, so
    there is one conversion from setting to seconds rather than two. Asserted by
    `one_speed_table_serves_both_falls`.
  - A patch saved in the superseded envelope format is refused, not reinterpreted. Four durations
    cannot be mapped onto four levels and four rates without inventing what the person meant.
    No migration is offered, and that does not permit loading such a file wrongly. Refusing is
    `ST.TONE.06`'s criterion 7 and belongs to `CMP.PATCH`, which owns reading files; it is named here
    because this component is what makes those files unreadable.
  - The same inputs always give the same value, bit for bit, asserted by
    `the_same_envelope_gives_the_same_strength`. This is the repeatability constraint above, not
    weakened.
  - A note released before its attack has finished still falls to silence, from wherever it had
    reached, asserted by `a_note_cut_short_still_ends_in_silence`. Fast playing creates this case, and
    an envelope written as a sequence of stages most often gets it wrong.
  - It is allocation-free and lock-free.
- **How it fails:** it cannot fail on valid input. Every input that could be out of range is refused by
  its type before this is reached, in the same way as elsewhere in this component.

### CAP.ENGINE.OP.KEYBOARD — keyboard level scaling

- **What it does:** gives the keyboard level scaling factor an operator's output is multiplied by for
  a note at a given key.
- **Serves:** story `ST.PATCH.02` — importing and playing DX7 banks.
- **Takes in:** the break point, either side of which the level starts changing; the depth on each
  side of it; which of four curves each side follows; how much louder the operator can be made before
  it reaches full; and the key played.
- **Gives back:** one number, which the operator's whole output is multiplied by.
- **True before it is used:** nothing. Any key and any settings are accepted.
- **Guaranteed afterwards:**
  - With both depths at zero the operator's level is the same at every key, exactly. Asserted by
    `no_depth_is_no_change_at_any_key`. This leaves every patch that does not use keyboard level
    scaling exactly unchanged.
  - The gain matches what the reference instrument actually produces, at every setting and note in a
    measured table. Asserted by `the_gain_matches_the_reference_instruments_own_output`.
  - A setting that would take an operator past full is held at full, and a setting that makes it
    quieter is not held at all. The two directions are not symmetrical, and that is the reference
    instrument's own behaviour rather than a simplification. Asserted by
    `the_ceiling_holds_a_rising_setting_and_leaves_a_falling_one_alone`.
  - Every setting reads back as the number it was made from, so a patch survives being saved. Asserted
    by `every_setting_reads_back_as_itself`.
- **How it fails:** it does not. Every key and every setting gives a number.
- **Which key.** The key is the key played, not the operator's frequency. A fixed-frequency
  operator is still scaled by the key played, which is the reference instrument's own behaviour and
  the same rule rate scaling follows.

## What it depends on

- `CAP.ENGINE.WAVE.EVALUATE`, from `CMP.ENGINE.WAVE`, consumed by `CAP.ENGINE.OP.VALUE`,
  `CAP.ENGINE.OP.FEEDBACK` and `CAP.ENGINE.OP.SETTLED`. An operator takes in a waveform already
  prepared by `CAP.ENGINE.WAVE.PREPARE`; this component does not call that capability itself.
- No external component. Nothing here needs a library: it is arithmetic specific to one capability,
  not the general numerical code the project takes from existing libraries.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.OP"
provides = [
    "CAP.ENGINE.OP.VALUE",
    "CAP.ENGINE.OP.MODULATE",
    "CAP.ENGINE.OP.STRENGTH",
    "CAP.ENGINE.OP.FEEDBACK",
    "CAP.ENGINE.OP.SETTLED",
    # Consumes nothing: it is arithmetic over a key and five settings, and reaches no other
    # component.
    "CAP.ENGINE.OP.KEYBOARD",
]

[consumes]
"CAP.ENGINE.OP.VALUE" = ["CAP.ENGINE.WAVE.EVALUATE"]
"CAP.ENGINE.OP.FEEDBACK" = ["CAP.ENGINE.WAVE.EVALUATE"]
"CAP.ENGINE.OP.SETTLED" = ["CAP.ENGINE.WAVE.EVALUATE"]

# CAP.ENGINE.OP.VALUE and CAP.ENGINE.OP.MODULATE are internal: they compute values that
# CAP.ENGINE.GRAPH.VALUE combines and CAP.ENGINE.RENDER.BLOCK turns into samples, and it is those
# capabilities that carry the stories. This follows the pattern CMP.ENGINE.WAVE sets for its own
# internal capabilities. CAP.ENGINE.OP.STRENGTH is different: what it does is directly what its
# stories ask for, so it names them.
[stories]
# Both of these say "Serves: internal" above, consumed by CAP.ENGINE.GRAPH.VALUE.
"CAP.ENGINE.OP.VALUE" = ["internal"]
"CAP.ENGINE.OP.MODULATE" = ["internal"]
"CAP.ENGINE.OP.STRENGTH" = ["ST.TONE.03", "ST.TONE.04", "ST.TONE.06", "ST.PATCH.10"]
"CAP.ENGINE.OP.FEEDBACK" = ["ST.TONE.05"]
# CAP.ENGINE.OP.SETTLED serves no story and says so in its text: it produces no sound and
# exists to be what CAP.ENGINE.OP.FEEDBACK is checked against. It is the only capability in this
# project whose stated consumer is a test.
"CAP.ENGINE.OP.SETTLED" = ["internal"]
"CAP.ENGINE.OP.KEYBOARD" = ["ST.PATCH.02"]
```

## How it will be tested

Every test below runs under the project's one verification command, with fixed inputs and no random
numbers.

**The tolerance table.** Every number any guarantee above depends on lives in one documented table in
this component's test code, each entry carrying the measurement it came from and its date. No number
appears in this document. Tightening a bound is ordinary work; loosening one weakens a test, is made
only after an independent review, and is reported with the measurement that forced it.

| Test | What it establishes |
|---|---|
| `modulation_does_not_change_loudness` | RMS level measured over a whole number of cycles is unchanged by phase modulation, at several amounts |
| `no_modulation_means_no_disturbance` | An amount of zero gives exactly zero, not merely something small |
| `the_amount_scales_the_disturbance_evenly` | Doubling the amount doubles the phase modulation, across the usable range |
| `the_same_inputs_give_the_same_value` | Bit-for-bit repeatability |
| `moments_may_be_asked_for_in_any_order` | A shuffled set of moments gives the same values as the same moments in order — the property that makes block computation possible |
| `position_does_not_drift_over_an_hour` | Phase computed from the moment agrees with the exact phase, worked out in integers, to within the tabled bound, over an hour of samples |
| `an_unmodulated_operator_is_the_waveform` | With no modulation, the operator's values are exactly the waveform's values at the corresponding phases |
| `no_feedback_is_exactly_the_plain_value` | An amount of exactly zero gives `CAP.ENGINE.OP.VALUE`'s value, identical to the bit |
| `the_settled_value_satisfies_its_own_equation` | The returned value, put back into the equation, comes out as itself to the tabled tolerance, across waveforms, amounts, frequencies and moments |
| `the_settled_value_is_repeatable_to_the_bit` | Bit-for-bit repeatability, for the solved value as for everything else here |
| `the_settled_value_may_be_asked_for_in_any_order` | A shuffled set of moments gives the same values as the same moments in order, for the solved value. The stepped loop that produces sound does not have this property, which is the cost feedback carries |
| `the_settled_value_brightens_smoothly_toward_the_boundary` | As the amount rises toward the stability boundary, the solved value at a fixed moment moves continuously, with no step or jump |
| `the_stepped_loop_settles_to_the_solved_value` | With the operator's phase held still, the loop settles to exactly what `CAP.ENGINE.OP.SETTLED` solves for, to the tabled tolerance. The only check anywhere that the loop is numerically right rather than merely plausible |
| `the_loop_and_the_solved_value_converge_as_the_amount_shrinks` | At a real frequency the two differ by the loop's own delay and its averaging of two past values, and the difference shrinks in proportion to the amount. A fault in the mechanism would leave a difference that did not shrink |
| `the_loop_gives_the_same_values_whatever_rate_it_is_asked_at` | A moment two sample rates share gives one value, to the bit. This is why the character of a patch cannot change with the oversampling setting: a guarantee, not a measurement |
| `a_note_started_fresh_is_repeatable_to_the_bit` | A note started from a fresh memory sounds the same every time, which the reference instrument cannot do at its top setting |
| `past_the_boundary_the_loop_is_bounded_and_real` | Past the point where the loop settles, every value is a real number inside the waveform's own range |
| `past_the_boundary_the_sound_is_dense_rather_than_stuck` | And it moves over far more of its range than a gentle setting does: the check that a bounded loop has not simply collapsed to one value |
| `the_reference_period_is_the_instrument_it_copies` | The loop steps at 49,096 a second, the rate of the reference instrument, held as a duration and never as a count of this instrument's samples |
| `strength_never_leaves_nothing_to_everything` | The envelope's level stays between zero and full, swept across the whole of every setting's travel |
| `a_released_note_reaches_silence_and_stays_there` | After release the level reaches exactly zero and never rises again: a note always ends |
| `a_note_cut_short_still_ends_in_silence` | A note released before its attack has finished falls to silence from wherever it had reached |
| `strength_moves_smoothly` | No step between one sample and the next exceeds the tabled bound, across every setting and the sample rates this project uses |
| `the_same_envelope_gives_the_same_strength` | Bit-for-bit repeatability, for the envelope as for everything else here |
| `the_shortest_and_longest_settings_span_the_reference_range` | The fastest setting is at least as fast, and the slowest at least as slow, as the range the reference instrument uses, which is the range chosen for this instrument. The figures are measured and in `docs/reference/dx7-envelope-rates.md` |
| `a_fall_is_straight_in_decibels` | Every decay halves in a fixed time and halves again in the same time, fitted against the logarithm of the level |
| `a_rise_is_not_a_fall_reversed` | The attack fits neither a straight line in decibels nor one in amplitude, matching the reference's measured shape |
| `one_speed_table_serves_both_falls` | The same rate setting gives the same movement whether the key is held or released, to within one step of the reference's own envelope |
| `the_reference_envelope_is_matched_within_tolerance` | Rendered against the reference renderer across the whole range of levels and rates, the level agrees to the tabled tolerance. The bar is measured, not settled by ear |
| `a_setting_faster_than_the_floor_is_played_as_the_floor` | The reference's fastest settings are played at the floor and the difference is reported, rather than the floor being crossed |
| `a_note_begins_quietly_and_reaches_full_strength` | A note begins from the low level the reference instrument jumps to, not from exact silence, well inside the click bound, and reaches its first level |
| `the_engine_and_the_tolerance_table_hold_one_click_bound` | The bound the engine limits its segments against and the bound this component's tests assert are one number |
| `the_speed_steps_reproduce_the_measured_ladder` | The reference instrument's own rate arithmetic, which the engine uses, gives back all hundred separately measured rates exactly |
| `no_speeding_up_leaves_an_envelope_exactly_as_it_was` | With rate scaling at zero the key played changes nothing, to the bit, at every key |
| `an_envelope_speeds_up_towards_the_top_of_the_keyboard` | Rate scaling follows the reference instrument's rule: nothing at the bottom of a piano, exactly seven times at middle C at the highest setting, and a limit above the top of a piano. It also prints what the click bound takes back |
| `applying_a_key_twice_is_the_same_as_applying_it_once` | Computing the played envelope again from an already-played one gives the same envelope, so a note re-shaped every block does not drift |
| `no_velocity_sensitivity_leaves_an_operator_exactly_as_it_was` | With Vel sens at zero, velocity changes nothing, at every velocity |
| `an_operator_follows_velocity` | The reference instrument's own table: the stored level at maximum velocity, and on the reference instrument at a firm strike with maximum velocity above it; about eighty-four decibels across the range at the highest setting, and harder never quieter |
| `velocity_only_takes_level_away` | At every setting and every velocity the gain is at most one, and exactly one at maximum velocity; it is the reference instrument's gain at the velocity over its gain at maximum velocity |
| `the_dx7s_velocity_rule_gives_its_own_figures` | The reference instrument's gain is its own figures, worked from its source: at every velocity at Vel sens 7, where any change to an entry of its table that the rule can show changes the figure, and at every Vel sens at nine velocities |
| `a_modulator_following_velocity_changes_the_tone` | Vel sens on a modulator changes the timbre; the same setting on a carrier changes only its level |
| `a_shift_either_side_follows_the_reference_rule_at_every_note` | The detune either side of an operator's ratio matches the reference instrument's own rule, recomputed from the two figures in its source, at eight notes and every setting |
| `a_shift_either_side_shrinks_as_the_note_rises` | The detune gets smaller at every step up the keyboard with no flat region, matching measured figures from 2.579 cents a step at the bottom of a piano to 0.501 at the top; and a constant figure of 1.7 cents is shown to be the reference's own value around note 44 and nowhere else |
| `an_operator_with_no_shift_sounds_at_exactly_its_multiple` | With no detune the frequency is the ratio exactly, to the bit, at four notes and five ratios |
| `a_pair_shifted_opposite_ways_beats_at_the_right_speed` | Two operators at the same ratio detuned seven steps each way beat at 1.646, 2.531 and 3.830 times a second at three notes, which is what the reference's own rule gives |
| `a_shift_either_side_stops_at_seven` | Seven steps either way is accepted and eight is refused, which is the reference instrument's own range |

**The slowest rates.** One figure at the slow end needs care rather than copying. The reference's
slowest rates do not finish: at its slowest setting a decay drops 0.3 decibels a second, so after a
full minute it is still going. That is a property to reproduce, not a fault to correct, and a test
that waits for such a note to end will wait forever.

**Not testable here.** Whether the resulting sound is free of aliasing is not a property of this
component at all: an operator has no sample rate, so nothing can alias. It becomes measurable only
once the values are sampled, which is `CMP.ENGINE.RENDER`'s job, and that is where `ST.TONE.01` and
`ST.TONE.02` are settled.

## What is deliberately not here

- **The routing between operators.** Which operator modulates which is `CMP.ENGINE.GRAPH`'s and
  belongs to a whole patch rather than to one operator. An operator knows what it is asked to produce
  and nothing about where its output goes.
- **The LFO**, on pitch and on amplitude. It is `CMP.ENGINE.LFO`'s, because it applies once per note
  across every operator rather than once per operator.
- **How samples are produced, oversampled and joined.** That is `CMP.ENGINE.RENDER`'s, and this
  component holds no clock and no block.
- **The waveform shapes themselves.** `CMP.ENGINE.WAVE` owns the shapes and their controls; this
  component asks it for a value and does not know how one is arrived at.
