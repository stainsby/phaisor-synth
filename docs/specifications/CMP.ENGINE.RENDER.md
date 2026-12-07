> Written from `docs/templates/specification.template.md`.

# CMP.ENGINE.RENDER — rendering notes to samples

- **Identifier:** `CMP.ENGINE.RENDER`
- **Parent:** `CMP.ENGINE`
- **Sub-components:** none
- **User-facing:** no. A person chooses the oversampling setting it defines in `CMP.UI.SETUP`, a
  different component, which cites this one.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 10, 2026-12-01, an output peak limiter in `CMP.IO` keeps the output inside full scale; edition 9, 2026-11-21, the carriers' sum is divided by the total of their Level settings, never by less than one carrier at full Level; edition 8, 2026-11-13, a pitch envelope per operator |
| Implemented | complete, in `crates/engine/src/render.rs` and the modules under `crates/engine/src/render/`, with the LFO in `crates/engine/src/lfo.rs` and `crates/engine/src/lfo/` |
| Tested | complete — fourteen tests, plus one beyond them, six for keyboard spread and eight for the divisor. The three that measure which frequencies are present live among `CMP.TOOLING`'s cross-component tests, in `crates/tooling/tests/` |

**Current edition:** 10

## What it is

This component turns the algorithm, which has a value at every moment, into a stream of samples at a
fixed rate. It also places each note in the stereo field by its key (`CAP.ENGINE.RENDER.SPREAD`),
because a note's position belongs to the note rather than to the whole instrument.

**Aliasing.** Phase modulation produces partials without limit in principle, so part of what the
operators produce lies above the Nyquist frequency and aliases, usually to frequencies unrelated to
the note. Story `ST.TONE.01` is about this.

Oversampling is cheap here. Because `CAP.ENGINE.OP.VALUE` gives a value at any moment rather than
only on a sample grid, the renderer evaluates at a multiple of the output rate and decimates through
a filter that removes what the output rate cannot carry before it aliases. In an engine built on
lookup tables this is expensive and awkward; here it means asking for more values.

**What this component owns:** the oversampling settings, the production of a block of samples at the
output rate, and the decimation filter.

**What it does not own:**

- Producing operator values. That is `CMP.ENGINE.OP`.
- Sending samples to a sound device. That is `CMP.IO`.
- Measuring how much aliasing remains. That is `CMP.TOOLING`, deliberately separate, because a
  component must not measure its own quality.
- Choosing the oversampling setting on a person's behalf. The inherited design document,
  `docs/reference/neo-dx7-design-v0.2.md`, suggests a formula for recommending one; that
  recommendation belongs with the interface and is out of scope here.

## What drives it

Called on demand by `CMP.IO`, on the sound hardware's schedule and no other. The sound system
asks for a block when it needs one; the request reaches this component, which produces the block and
hands it back. Nothing here has a clock, a thread or a timer of its own, and nothing here decides
when a sample is wanted, so the signal path is a chain of calls that cannot stall waiting for
anything.

What it calls in turn is `CMP.ENGINE.GRAPH`, once per sounding note, which calls `CMP.ENGINE.OP`
and `CMP.ENGINE.WAVE`; and `CMP.ENGINE.LFO` for the modulation that belongs to a whole note. The
measuring tools in `CMP.TOOLING` also call this component directly, without a sound device, which is
how a measurement can be taken without a sound card.

## Constraints it must hold under

- **Language and platform:** Rust, on Linux, fixed for the whole project.
- **Arithmetic:** 64-bit floating point as the IEEE 754 standard defines it.
- **Repeatability:** the same settings give bit-for-bit identical samples, every time. This is
  inherited from `ST.WAVEFORM.03`, and it is what allows any render to be regenerated and
  compared byte for byte.
- **Real-time rules.** This component owns the path that produces sound in real time, so the
  project's real-time rules are stated here. On the path that produces samples:
  - no memory allocation. Every buffer the renderer needs is obtained when the settings are
    chosen, not while samples are being produced. A pause to allocate is a gap in the sound, heard as
    a click.
  - no locks. Waiting for another thread on this path has the same effect for the same reason.
  - no operation that can stop the program. No division that can be by zero, no access that can
    run past the end of a buffer, no path that can panic. Where a value could in principle be out of
    range, the type prevents it or the value is clamped, and the choice is recorded in the code.
  - no reading from disk, no logging, no system calls of any kind.
  - These are testable rather than only asserted: `producing_samples_asks_for_no_memory` counts
    allocations across a block and requires zero, which is what makes this list a contract rather
    than an intention. It counts the keyboard spread, the chorus and the reverb too, which run on
    the same thread.
- **Headroom.** At a Level of 1 the output does not exceed full scale. The waveform layer guarantees
  a bounded crest factor, so a level exists below which nothing can clip; the renderer holds to it
  rather than assuming it. The Level dial goes above 1, and there the output grows with the Level
  and can exceed full scale; what the device receives is held inside full scale by `CMP.IO`'s output
  peak limiter.

## Capabilities it owns

### CAP.ENGINE.RENDER.SETTINGS — the oversampling settings, and what each is for

- **What it does:** gives the available oversampling settings, each with a name saying what it is
  for, and the one used when nobody has chosen.
- **Serves:** story `ST.TONE.02` — choosing the oversampling setting and seeing its cost.
- **Takes in:** nothing.
- **Gives back:** the settings, in order, each with its oversampling factor and its name.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - There is more than one setting, and one of them is the default. Asserted by
    `there_is_more_than_one_setting_and_a_default`, which holds criterion 1 of `ST.TONE.02` for
    the settings and their names. The description of what each setting is for is the interface's,
    asserted by `every_setting_says_what_it_is_for` under `CAP.UI.SETUP.RATES`.
  - The factors are 1, 2, 4, 8 and 16. These are the inherited design document's settings. They
    are structural constants, saying what the component *is* rather than how well it performs, so the
    template permits them here.
  - The cheapest setting is named as a choice of character, not as the bottom of a quality
    ramp. At a factor of 1 there is no oversampling, and a bright tone audibly aliases. That is a
    legitimate sound, the sound of the instruments this design descends from, and criterion 4 of
    `ST.TONE.01` keeps the setting from being deleted to make a test pass. Asserted by
    `the_roughest_setting_is_named_as_a_character_choice`.
  - The default is a middle setting rather than the best or the cheapest, so that the
    instrument sounds right before anybody has chosen anything.
- **How it fails:** it does not fail.

### CAP.ENGINE.RENDER.BLOCK — produce a block of samples

- **What it does:** given an oversampling setting, an output sample rate, an algorithm and a starting
  moment, produces a block of samples at the output rate.
- **Serves:** stories `ST.TONE.01`, `ST.TONE.02` and `ST.TONE.03` — a note grows and fades —
  which holds of the samples this produces because every operator's level comes from
  its envelope. Its consumers include `CMP.IO` and the measurement tooling,
  `CMP.TOOLING`, which declare the dependency in their own wiring. They are named here in words rather
  than by capability identifier, because the template's rule is that a capability another component
  provides is cited by whoever consumes it.
- **Takes in:** an oversampling setting; an output sample rate greater than zero; an algorithm of up
  to six operators, with each operator's own settings and its envelope; a starting moment in
  seconds; the moment the note's key was released, or nothing if it is still held; the number of
  samples wanted; and the memory belonging to the note being played, which the caller owns for
  the reason `CAP.ENGINE.GRAPH.VALUE` gives: one renderer produces every sounding note, so a memory
  kept here would be shared between unrelated notes. A fresh memory starts a note from silence.

  And the following, each of which changes nothing at all at its resting value, so a patch that
  leaves all of them at rest renders identically, to the bit, to one computed without them:

  - The instrument's LFO, as part of the voice, and separately its position, as one reading
    taken per block rather than per note. The position is passed in rather than computed here because
    the LFO belongs to the whole instrument: every sounding note must read it at the same moment, and
    taking it as one number per block makes that true by construction. At rest it modulates nothing.
  - The pitch envelope: one shared by every operator (All Ops, the DX7's arrangement), or one for
    each operator. Flat, it modulates nothing. A shared envelope leaves a fixed-frequency operator
    unaffected; an operator's own envelope moves it even at a fixed frequency, asserted by
    `an_own_pitch_envelope_moves_a_fixed_operator_and_a_shared_one_does_not`; and it moves that
    operator alone, asserted by `an_operators_own_pitch_envelope_moves_that_operator_alone`. Six
    different moving envelopes cost about 38% more than one shared, and two cost about 9%; one shared
    costs nothing more (measured with `benchmark` on 2026-11-13).
  - Velocity, which scales an operator's whole output rather than only its level as a carrier, so
    a harder strike is brighter and not only louder. At a Vel sens of zero the factor is exactly one.
  - Keyboard level scaling for each operator, taken from the key pressed rather than from the
    frequency the operator sounds at, because a fixed-frequency operator is still scaled by the key
    played. With no scaling the factor is exactly one.
  - Each operator's amplitude modulation sensitivity. At zero that operator is untouched, to the
    bit.
  - The LFO depth the performance controls reach, and the phase offset the LFO's pitch modulation
    already owes for changes of that depth, or of the patch's own LFO, before this block, carried by
    the caller from block to block as a glide's travel is. `lfo_phase_offset_change` gives the caller
    what a change of either adds, so the phase continues from where it was when the mod wheel moves or
    the LFO's rate, depth or sensitivity is changed. With no control depth and nothing owed, nothing
    changes by a bit.

  Which operators are computed is decided here. Before asking `CAP.ENGINE.GRAPH.VALUE` for
  anything, this component decides which operators are to be computed and passes that decision
  down. That capability's precondition is that the operators skipped cannot alter the result, so
  meeting it is this component's obligation, not the graph's. It is built from which operators
  send anything along their connections, which carriers add anything to the output, and which
  operators have feedback. An operator with feedback is never skipped, and neither is any operator
  feeding one, because the loop carries state from one moment to the next, and state stepped
  without its modulator is wrong. Asserted through this component by
  `a_feedback_loop_is_stepped_with_its_modulator_even_when_nothing_is_heard`.

  And the divisor for the carriers' sum, which this component computes once per block and passes
  to `CAP.ENGINE.GRAPH.VALUE`: the total of the carriers' Level settings over one carrier at full
  Level, never less than one, from the algorithm and each operator's Level. Full Level is the top of
  the Level dial, `Level::LOUDEST`, the 0.0 dB the player sees. The Level settings and nothing
  else: the level at each moment includes the envelope and velocity, and dividing by it would cancel
  the envelope wherever the total exceeded one, which
  `the_envelope_keeps_its_shape_when_the_carriers_total_more_than_one` asserts does not happen. The
  headroom this component keeps for each carrier is outside the divisor, so a single carrier anywhere
  on the dial is divided by one, asserted by `one_carriers_level_still_sets_its_loudness`, and no
  total of Level settings is louder than one carrier at full Level, asserted by
  `nothing_is_louder_than_one_carrier_at_full_level`; a carrier raised by keyboard level scaling is
  not divided for the raise and can exceed that bound at the keys it raises, asserted by
  `keyboard_scalings_raise_is_not_divided`. The rule and its reasons are `CMP.ENGINE.GRAPH`'s.

  It takes an algorithm, which `CMP.ENGINE.GRAPH` owns and which this component asks for a value
  rather than computing it itself.
- **Gives back:** that many samples, each a 64-bit floating-point number.
- **True before it is used:** the sample rate is finite and greater than zero; the starting moment is
  finite and not negative; the number of samples wanted is not zero; and, where any operator has
  feedback, blocks are requested in order with a given memory.
- **Guaranteed afterwards:**
  - Blocks join seamlessly. Asking for one block of 2N samples gives exactly the same samples as
    asking for two blocks of N, the second starting where the first ended, given the same memory.
    There is no discontinuity at a block boundary. Asserted by `two_blocks_join_exactly_as_one`, and
    while the LFO's delay climbs by `two_blocks_join_exactly_as_one_while_the_lfo_delay_climbs`.
    This guarantee makes a click at a block edge impossible rather than unlikely. Where feedback is
    on it holds for a different reason: not because nothing is carried across, but because each
    step of a feedback loop is computed once and never revised, so the moments two blocks share give
    back what they gave the first time.
  - Changing the oversampling setting between blocks introduces no click. The samples across the
    change contain no jump larger than the bound asserted by
    `changing_quality_mid_note_does_not_click`. This is criterion 5 of `ST.TONE.02`, and it can be
    checked by machine because a click is a discontinuity in the numbers, whatever it sounds like.

    This does not deliver criterion 4 of `ST.WAVEFORM.01`. That criterion is about moving the
    waveform's shape controls quickly; this guarantee is about changing the oversampling setting.
    `CAP.ENGINE.RENDER.BLOCK` takes one fixed prepared waveform per operator per call, so nothing
    here covers a waveform that changes within or across a block. The criterion is delivered by
    `CAP.IO.PLAY`, which crosses the change of waveform from one block to the next, and asserted by
    `moving_a_control_quickly_makes_no_click`.
  - Nothing clips at a Level of 1. No sample exceeds full scale, at any setting and any modulation
    amount. Asserted by `no_setting_and_no_amount_can_clip`. Above a Level of 1 no sample exceeds
    full scale times the Level, at the highest-crest waveform a grid of the shape controls finds:
    `at_the_top_of_the_level_dial_nothing_adds_gain_beyond_the_level`.
  - Aliasing stays below the audibility level, at every setting except the cheapest, measured as
    `CMP.TOOLING` measures it. Asserted by `folding_stays_below_the_bar_inside_the_clean_range`,
    whose bound is the audibility level; see *Two design choices* below.
  - A cleaner setting is never worse than a rougher one. For the same patch, the aliased energy at
    a higher factor is no greater than at a lower one. Asserted by `a_cleaner_setting_is_never_worse`,
    and it is criterion 5 of `ST.TONE.01`. A quality ramp that is sometimes backwards is a fault
    whatever the absolute levels.
  - A cleaner setting costs more time than a rougher one, by an amount that can be stated.
    Asserted by `a_cleaner_setting_costs_more_time`, which is criterion 3 of `ST.TONE.02`. Every
    timing figure is a projection, measured on a shared development container and not on a
    machine where the instrument has the processor almost to itself, and is labelled as one
    wherever it appears.
  - It is repeatable to the bit. Asserted by `the_same_settings_give_the_same_samples`, which is
    criterion 4 of `ST.TONE.02` and inherits `ST.WAVEFORM.03`.
  - Every note begins and ends in silence, because every operator's level comes from its
    envelope. A block containing the start of a note begins at silence; a block containing the end of
    a released note reaches silence and stays there. Asserted by `a_note_begins_and_ends_in_silence`.
    This is what `ST.TONE.03` asks for, and it is why this capability takes a release moment.
  - It obeys the real-time rules above.
- **How it fails:** it does not fail. Every precondition is enforced by the type of the input or
  clamped, with the choice recorded.

### CAP.ENGINE.RENDER.REDUCE — decimate oversampled values to the output rate

- **What it does:** takes values produced at a multiple of the output rate and produces one sample per
  output period, removing what the output rate cannot carry before it can alias.
- **Serves:** story `ST.TONE.01`. Consumed by `CAP.ENGINE.RENDER.BLOCK`.
- **Takes in:** the oversampled values, and the factor they were produced at.
- **Gives back:** one sample per output period.
- **True before it is used:** the number of values is a whole multiple of the factor.
- **Guaranteed afterwards:**
  - What it removes, it removes below the audibility level, asserted by
    `the_reducer_removes_what_the_rate_cannot_carry`, whose bound is set by the audibility level.
  - What it keeps, it keeps unchanged. Frequencies well below the limit pass with their amplitude
    unaltered, to the bound asserted by `the_reducer_passes_what_it_should_keep`. A filter that dulls
    the sound it is protecting has traded one fault for another.
  - Its delay does not vary with the setting. Any delay it introduces is the same at every factor,
    or is compensated, so changing the setting does not shift the sound in time, which is half of why
    a change of setting mid-note could otherwise click.
  - A factor of 1 passes the values through untouched, bit for bit, asserted by
    `a_factor_of_one_changes_nothing`. The cheapest setting must be the raw sound, not a filtered
    approximation of it.
- **How it fails:** it does not fail.

### CAP.ENGINE.RENDER.SPREAD — place each note in the stereo field by its key

- **What it does:** turns the mono sum of the notes, and a second sum in which each note is weighted
  by its key's position, into a left and a right channel. Position runs linearly across an 88-key
  keyboard, from the lowest key at the left to the highest at the right, and keys beyond either end
  sit at that end. The amount, from zero to full width, scales every position together and sets how
  far the keyboard's ends sit from the centre: at one they are hard left and hard right. The
  instrument opens at a third (`Spread::OPENS_AT`), the subtle setting.
- **Serves:** `ST.PLAY.26`. Consumed by `CAP.IO.PLAY`, which forms the two sums as it adds the notes.
- **Takes in:** the mono sum, which becomes the left channel; a buffer for the right channel; the
  weighted sum; the amount as at the end of the previous block, and as at the end of this one.
- **Gives back:** nothing. The left channel is written in place and the right channel into its
  buffer.
- **True before it is used:** nothing. An amount that is not a real number is off, and one past
  either end is held at that end.
- **The pan law.** A note at position `p` is given `1 - p` of itself on the left and `1 + p` on the
  right. It preserves the mono sum, not the power. Preserving `L + R` and preserving `L² + R²`
  coincide only at the centre; this law chooses the first, so a mono fold-down is the sound the
  instrument always produced, and the cost is a rise in level in stereo of `1 + p²` at position `p`:
  0.46 dB at the keyboard's ends at the opening amount, 3.0 dB at full width.
- **Guaranteed afterwards**, each postcondition naming the test that asserts it:
  - At the opening amount, the keyboard's ends sit no further from the centre than the bound in the
    component's tolerance table, measured as `(R - L) / (R + L)` of the two channels' RMS levels,
    low keys to the left and high keys to the right; and the rise in level at the ends is within its
    bound — `the_ends_of_the_keyboard_stay_near_the_middle`. The bound is set by listening; the
    starting figure is a third of the way from the centre to a side.
  - At full width the lowest key is in the left channel alone and the highest in the right channel
    alone, and the rise in level is within its bound —
    `at_the_full_width_the_ends_are_hard_to_each_side`.
  - The two channels summed and halved are the mono sum, to within rounding, at every amount and
    while the amount moves — `the_two_sides_sum_to_the_mono_sound`.
  - Off, both channels are the mono sum bit for bit — `off_puts_every_note_in_the_centre`.
  - The amount is ramped across the block, so moving it makes no click, thrown to the opening
    amount and to full width — `moving_the_spread_makes_no_click`.
  - An amount that is not a real number is off — `a_spread_that_is_not_a_number_is_off`.
- **How it fails:** it does not fail. Buffers of unequal length are processed as far as the shortest
  goes.

## Two design choices

1. **The audibility level.** It is set by ear. Three postconditions above are stated
   against the audibility level: how far down an alias must be before it does not matter. That is a
   fact about hearing, not about this component. The number was set in listening tests over real
   stimulus ladders. The number lives in the tolerance table of
   `crates/tooling/tests/renderer_cleanliness.rs`, as every number does;
   `folding_stays_below_the_bar_inside_the_clean_range` enforces it over the stated clean range,
   whose membership is recorded beside it, and the baseline test in `aliasing_regression.rs`
   guards everything outside that range against getting worse.
2. **Spectral analysis.** Every guarantee about aliasing depends on measuring which frequencies are
   present. That measurement uses `rustfft`, the established Rust library, rather than an analysis
   written here, because the project does not write numerical libraries of its own. Version
   confirmed at the public registry on 2026-08-09: 6.4.1. It is consumed by `CMP.TOOLING`, not by
   this component, because the renderer produces sound and does not measure itself.

## What it depends on

- `CAP.ENGINE.GRAPH.VALUE`, from `CMP.ENGINE.GRAPH`, which gives the output of a whole algorithm of up
  to six operators at a moment; and `CAP.ENGINE.OP.STRENGTH`, from `CMP.ENGINE.OP`, which gives each
  operator's envelope level at a moment in a note.
- `CAP.ENGINE.OP.KEYBOARD`, from `CMP.ENGINE.OP`, which gives the keyboard level scaling factor for an
  operator at the key played.
- `CAP.ENGINE.LFO.STANDING`, `CAP.ENGINE.LFO.PITCH`, `CAP.ENGINE.LFO.QUIETEN` and
  `CAP.ENGINE.LFO.SWOOP`, from `CMP.ENGINE.LFO`, for the LFO and the pitch envelope.
- This component does not consume `CAP.ENGINE.OP.VALUE` or `CAP.ENGINE.OP.MODULATE` directly. The
  order in which six operators are computed belongs to the algorithm, and having the renderer know it
  as well would decide the same thing in two places.
- `X.RUSTFFT` 6.4.1, for spectral analysis. Version checked at the public registry on 2026-08-09,
  not recalled. It is consumed by `CMP.TOOLING`, not by this component —
  the renderer produces sound and does not measure itself. Recorded here because four of the tests
  this specification names depend on it: the three that measure frequency content, listed under *How
  it will be tested*, and the baseline test in `aliasing_regression.rs`,
  `no_setting_gets_worse_than_the_baseline_by_more_than_one_decibel`.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.RENDER"
provides = [
    "CAP.ENGINE.RENDER.SETTINGS",
    "CAP.ENGINE.RENDER.BLOCK",
    "CAP.ENGINE.RENDER.REDUCE",
    "CAP.ENGINE.RENDER.SPREAD",
]

[consumes]
# CAP.ENGINE.RENDER.SPREAD has no row: it is arithmetic on two sums it is handed.
# The renderer does not compute operators itself: it asks the algorithm for a value and asks each
# operator's envelope for its level. The operator capabilities that compute values are reached
# through CAP.ENGINE.GRAPH.VALUE, which owns the order of evaluation.
"CAP.ENGINE.RENDER.BLOCK" = [
    "CAP.ENGINE.GRAPH.VALUE",
    "CAP.ENGINE.OP.STRENGTH",
    "CAP.ENGINE.OP.KEYBOARD",
    # The LFO and pitch envelope.
    "CAP.ENGINE.LFO.STANDING",
    "CAP.ENGINE.LFO.PITCH",
    "CAP.ENGINE.LFO.QUIETEN",
    "CAP.ENGINE.LFO.SWOOP",
]

[stories]
"CAP.ENGINE.RENDER.SETTINGS" = ["ST.TONE.02"]
"CAP.ENGINE.RENDER.BLOCK" = ["ST.TONE.01", "ST.TONE.02", "ST.TONE.03"]
"CAP.ENGINE.RENDER.REDUCE" = ["ST.TONE.01"]
"CAP.ENGINE.RENDER.SPREAD" = ["ST.PLAY.26"]
```

## How it will be tested

Every test runs under the project's one verification command, with fixed inputs and no random
numbers.

**The tolerance table.** Every number the guarantees above depend on lives in one documented table in
this component's test code, each entry carrying the measurement it came from and its date. No number
appears in this document. Tightening a bound is ordinary work; loosening one weakens a test, is made
only after an independent review, and is reported with the measurement that forced it.

| Test | What it establishes | Story criterion |
|---|---|---|
| `there_is_more_than_one_setting_and_a_default` | The settings exist and one is in use unless another is chosen | ST.TONE.02 (1) |
| `the_roughest_setting_is_named_as_a_character_choice` | The roughest setting still exists and still produces sound | ST.TONE.01 (4) |
| `two_blocks_join_exactly_as_one` | No discontinuity at a block boundary | — |
| `two_blocks_join_exactly_as_one_while_the_lfo_delay_climbs` | The same while the LFO's delay raises its pitch depth | — |
| `changing_quality_mid_note_does_not_click` | No jump across a setting change | ST.TONE.02 (5) |
| `no_setting_and_no_amount_can_clip` | Output stays within full scale at a Level of 1 | — |
| `at_the_top_of_the_level_dial_nothing_adds_gain_beyond_the_level` | Above Level 1, nothing adds gain beyond the Level | — |
| `folding_stays_below_the_bar_inside_the_clean_range` | Aliasing stays inaudible | ST.TONE.01 (1, 2, 3) |
| `a_cleaner_setting_is_never_worse` | The quality ramp is monotonic | ST.TONE.01 (5) |
| `a_cleaner_setting_costs_more_time` | The trade is real and can be stated | ST.TONE.02 (3) |
| `the_same_settings_give_the_same_samples` | Bit-for-bit repeatability | ST.TONE.02 (4) |
| `producing_samples_asks_for_no_memory` | Zero allocations on the sample path | — |
| `the_reducer_removes_what_the_rate_cannot_carry` | The decimation filter does its job | ST.TONE.01 |
| `the_reducer_passes_what_it_should_keep` | The decimation filter does not dull what it protects | — |
| `a_factor_of_one_changes_nothing` | The roughest setting is the raw sound | ST.TONE.01 (4) |
| `the_ends_of_the_keyboard_stay_near_the_middle` | Spread at the opening amount stays within the bound, low left and high right | ST.PLAY.26 (2, 3) |
| `at_the_full_width_the_ends_are_hard_to_each_side` | Spread at full width puts the ends hard left and hard right | ST.PLAY.26 (3) |
| `the_two_sides_sum_to_the_mono_sound` | Spread preserves the mono sum | ST.PLAY.26 (4) |
| `off_puts_every_note_in_the_centre` | Spread off changes nothing | ST.PLAY.26 (1) |
| `moving_the_spread_makes_no_click` | Moving the spread is ramped | ST.PLAY.26 (5) |
| `a_spread_that_is_not_a_number_is_off` | A corrupt amount is off | — |
| `a_quiet_second_carrier_barely_changes_a_full_first_one` | A carrier at a tenth beside one at full is their sum over 1.1 | — (`CMP.ENGINE.GRAPH`'s rule) |
| `two_full_carriers_are_divided_as_before` | Two at full Level are their sum over two, to the bit | — (`CMP.ENGINE.GRAPH`'s rule) |
| `two_carriers_at_the_dx7s_full_output_are_divided_by_their_total_over_the_dials_top` | Two at the DX7's full output are their sum over two over full Level | — (`CMP.ENGINE.GRAPH`'s rule) |
| `one_carriers_level_still_sets_its_loudness` | One carrier's Level scales it exactly, the dial's top included | — (`CMP.ENGINE.GRAPH`'s rule) |
| `nothing_is_louder_than_one_carrier_at_full_level` | No Levels make a patch louder than one carrier at full | — (`CMP.ENGINE.GRAPH`'s rule) |
| `keyboard_scalings_raise_is_not_divided` | Keyboard level scaling's raise is outside the divisor | — (`CMP.ENGINE.GRAPH`'s rule) |
| `the_envelope_keeps_its_shape_when_the_carriers_total_more_than_one` | The divisor comes from the Level settings, not the envelope | — (`CMP.ENGINE.GRAPH`'s rule) |
| `every_carrier_turned_down_alike_changes_nothing_while_they_total_one_or_more` | A change to every carrier's Level alike is divided back out | — (`CMP.ENGINE.GRAPH`'s rule) |

The three tests that measure frequency content —
`folding_stays_below_the_bar_inside_the_clean_range`, `a_cleaner_setting_is_never_worse` and
`the_reducer_removes_what_the_rate_cannot_carry` — live in
`crates/tooling/tests/renderer_cleanliness.rs`, because they need `X.RUSTFFT`.

**Not covered here.** Criterion 4 of `ST.WAVEFORM.01` — no click when the waveform's shape controls
are moved quickly — is not delivered by this component and is not claimed. It needs a guarantee about
a prepared waveform that changes within or across a block, and this capability takes one fixed
waveform per operator per call. It is delivered by `CAP.IO.PLAY`, and asserted by
`moving_a_control_quickly_makes_no_click`.

What cannot be tested here at all. Whether the result sounds clean, and whether two settings
sound different, are matters of hearing, and both are checked by listening. Criterion 2 of
`ST.TONE.02` is the clearest case: it allows the
difference between two settings to be documented as inaudible for a patch.

## What is deliberately not here

- The sound device is not here. Opening an output, handing it samples on its own schedule and
  releasing it are `CMP.IO`'s. This component is asked for a block and produces one; it never learns
  whether anybody heard it, which is what lets every measuring tool call it with no sound card at all.
- The reverb and the chorus are not here. `CMP.ENGINE.REVERB` and `CMP.ENGINE.CHORUS` are applied
  after this component has produced its samples, by `CMP.IO`, because they belong to the whole
  instrument rather than to one note.
- Polyphony and voice stealing are not here. How many notes may sound at once, and which one stops
  when there is no room, are `CMP.IO`'s: this component is handed the notes to produce and produces
  them.
- No setting is stored here. Everything this component needs arrives with the call, which is what
  makes two runs over the same inputs produce the same bits.
