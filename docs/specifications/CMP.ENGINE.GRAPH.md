> Written from `docs/templates/specification.template.md`.

# CMP.ENGINE.GRAPH — the routing of six operators

- **Identifier:** `CMP.ENGINE.GRAPH`
- **Parent:** `CMP.ENGINE`
- **Sub-components:** none
- **User-facing:** no. A person sees an algorithm drawn on the screen and changes it there, but that
  screen is `CMP.UI`, a different component, which cites this one.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 10, 2026-11-21, the carriers' sum is divided by the total of their Level settings, never by less than one carrier at full Level |
| Implemented | complete, in `crates/engine/src/graph.rs` and the modules under `crates/engine/src/graph/` |
| Tested | complete |

**Current edition:** 10

## What it is

This component owns the algorithm: which of the six operators modulate which, which are carriers,
and what their sum is at a moment.

Six operators is a structural constant: it says what this component is, and no measurement would
change it, so it appears here under the template's exception for structural constants.

It does not own the sound of any single operator. That belongs to `CMP.ENGINE.OP` and, below it,
`CMP.ENGINE.WAVE`.

## What drives it

Called on demand: by the renderer for a value at a moment, and by the interface to read and change
the routing, between notes and while they sound. Nothing here runs of its own accord.

## Constraints it must hold under

- It runs on the audio thread: allocation-free, lock-free, and never blocking. The audio thread
  has a fixed budget per block, and producing sound takes priority over the interface, a condition on
  `CMP.UI`. Measured by the benchmark that measures the renderer.
- The work per note is bounded and known in advance. Six operators is a fixed number, so the
  worst case is six operator values and every connection between them, whatever the algorithm. The
  cost is therefore predictable rather than dependent on what the sound designer built.
- An algorithm is resolved before the audio thread sees it. Computing the order in which the
  operators are evaluated, and refusing routings that have no such order, happens when the routing
  changes, not once per sample. Assumed here and asserted by the tests named below.
- No numerical library of this project's own. The arithmetic here is
  addition and multiplication over values the operator component provides, so nothing in this
  component needs one.

## Capabilities it owns

### CAP.ENGINE.GRAPH.CONNECT — change the routing, refusing loops

- **What it does:** adds or removes one connection between two operators, or changes whether an
  operator is a carrier. A connection that would make an operator modulate itself — directly, or
  through a longer chain that returns to it — is refused, because such an algorithm has no order of
  evaluation.
- **Serves:** story `ST.VOICE.02` — custom operator routing.
- **Takes in:** the algorithm to change; which operator modulates which, each a number from one to
  six; and whether the connection is being made or removed. For carriers, an operator and whether it
  is a carrier.
- **Gives back:** either the changed algorithm, or a refusal naming the two operators whose
  connection would have closed the loop.
- **True before it is used:** the operator numbers are within one to six. The algorithm given is one
  this capability produced, or one of the ready-made ones.
- **Guaranteed afterwards:** the algorithm it gives back always has an order of evaluation: no
  operator depends on itself by any route. Removing a connection that was just made gives back an
  algorithm that produces samples identical to those before it was made, asserted by
  `undoing_a_connection_restores_the_sound`. A refusal changes nothing.
- **How it fails:** an operator number outside one to six is a fault in the caller, and is refused in
  the same way as a loop rather than being allowed to reach the audio thread.

### CAP.ENGINE.GRAPH.ORDER — the order of evaluation

- **What it does:** gives an order for the six operators in which every operator's modulators are
  computed before it.
- **Serves:** internal. Consumed by `CAP.ENGINE.GRAPH.VALUE`, and computed when the routing changes
  rather than once per sample, which keeps this work off the audio thread.
- **Takes in:** an algorithm.
- **Gives back:** the six operators in an order that satisfies the above.
- **True before it is used:** the algorithm has an order of evaluation, which
  `CAP.ENGINE.GRAPH.CONNECT` and `CAP.ENGINE.GRAPH.CLASSIC` both guarantee, and which is the only
  reason this capability cannot fail.
- **Guaranteed afterwards:** every operator appears exactly once, and no operator appears before one
  that modulates it. Asserted by `every_algorithm_has_a_workable_order`, across all thirty-two
  ready-made algorithms and across every algorithm reachable by making one connection at a time from
  an empty one.
- **How it fails:** it cannot, given its precondition. An algorithm with no order of evaluation cannot
  be constructed, because the only two ways to obtain one both refuse loops.

### CAP.ENGINE.GRAPH.VALUE — the algorithm's output at a moment

- **What it does:** computes each operator in the order of evaluation, passing each the sum of the
  phase modulation from the operators that modulate it, sums the carriers, and divides the sum by the
  total of the carriers' Level settings counted in carriers at full Level, or by one where that total
  is less than one carrier at full Level. Full Level is the top of the Level dial, the 0.0 dB the
  player sees: `Level::LOUDEST`, the DX7's full output raised by what the highest Vel sens adds at
  maximum velocity. So a single carrier anywhere on the dial is divided by one, and no part of the
  dial is dead. The reason: a quiet carrier barely changes a loud one, where dividing by the number
  of carriers would let a quiet second carrier halve the first; and no set of Level settings makes a
  patch louder than one carrier at full Level. Keyboard level scaling is outside that bound. The
  divisor counts the Level settings, and a carrier that keyboard level scaling raises above its
  Level at the key played is not divided for the raise, so at such keys a note can exceed one
  carrier at full Level: by up to about 6 dB on the collection of 41 DX7 banks (1,312 patches), and
  more on a patch made to. Taking the raise into the divisor would undo keyboard level scaling on
  every patch whose carriers already total one full carrier. Asserted by
  `keyboard_scalings_raise_is_not_divided`.
- **Serves:** story `ST.VOICE.02` — custom operator routing; this capability decides what a routing
  sounds like. Also `ST.PLAY.06` — master volume, and a level that matches other instruments —
  criteria 1 and 7, which this rule decides for a patch with several carriers. The reference
  instrument sums its carriers without dividing, so an imported patch whose carriers' Levels total
  no more than one carrier at full Level plays its carriers summed, at the reference's level, and one
  whose carriers total more plays quieter than the reference by that total over full Level; the
  balance between its carriers is the reference's either way. No change at import can undo that,
  because the divisor cancels any change made to every carrier's Level alike, and there is
  deliberately no level per patch.
- **Takes in:** an algorithm with its order of evaluation; the note's pitch in hertz; the moment, as
  a time in seconds; each operator's own settings, which include a feedback amount, zero for an
  operator without feedback; the memory belonging to the note being played; and:

  - The patch's pitch modulation at this moment, as a phase offset per hertz of the frequency it
    modulates. It arrives on the same input as phase modulation from another operator, because a
    change of pitch and a phase offset are one integration apart. At exactly zero it is not added
    at all, so a patch that uses neither the LFO's pitch modulation nor the pitch envelope is
    unchanged to the bit. A fixed-frequency operator does not receive it, as on the reference
    instrument.
  - Each operator's own pitch modulation, where the patch gives each operator its own pitch
    envelope: one row per operator, added to that operator alone, and it moves a fixed-frequency
    operator too. Absent, nothing changes by a bit.
  - Which operators are to be computed, as one answer per operator. It is the caller's decision
    and this capability only obeys it; see *True before it is used* for what makes obeying it safe.
  - The divisor for the carriers' sum, computed by `Divisor::of` from the algorithm, each
    operator's Level setting and the Level of one carrier at full Level, which the renderer gives as
    the top of the Level dial. It is passed in rather than computed from the levels this capability
    receives, because those are the levels at each moment and already include the envelope and
    velocity: dividing by them would cancel the envelope wherever the total exceeded one. The caller
    computes it once per block, where the patch is known.

  The memory is passed in rather than kept here. An operator with feedback steps forward in time
  and so keeps its past output; see `CAP.ENGINE.OP.FEEDBACK`. That memory belongs to the note, not to
  this capability and not to the renderer: one renderer produces every sounding note, one call per
  note, so a memory kept there would be six loops shared between sixteen notes, each corrupting the
  others. Whoever owns a note owns its memory. An algorithm with no feedback anywhere leaves it
  untouched.
- **Gives back:** one value, a 64-bit floating-point number.
- **True before it is used:** the order was computed from this same algorithm; the pitch is greater
  than zero; at least one operator is a carrier, or the result is silence by definition rather than
  by accident. And the operators the caller says to skip cannot alter the result: none of them is
  a carrier at a level above zero, none of them sends anything to an operator that is, and none of
  them has feedback. A caller that skips an operator that could have been heard gets a quieter sound
  and no error, which is why this is stated as a precondition.

  An operator with feedback is the exception, and so is every operator feeding one. Such an
  operator is computed however inaudible it is, because its loop carries state from one moment to the
  next, and state computed with its modulator missing is wrong. The precondition above therefore
  does not permit skipping an operator that feeds a feedback loop, even though such an operator can
  satisfy all three of its clauses.

  Two helpers satisfy the precondition. `Algorithm::reaching` walks back from the carriers and
  marks every operator that can reach one, given what each path carries: an operator whose
  modulation amount is exactly zero sends nothing along its connections, and a carrier at a level of
  exactly zero adds nothing to the output, so neither is a path. Reading the routing alone would not
  be enough, because it skips nothing on an imported patch: every one of the thirty-two ready-made
  algorithms connects all six operators to a carrier, so across the collection of 41 DX7 banks
  (1,312 patches), all 7,872 operators would be computed at every sample, and 119 of them could not
  alter one bit of the output.
  Neither changes what this capability promises: the divisor is computed from the algorithm and
  the Level settings, not from what is skipped, and a carrier at a Level of zero adds nothing to it,
  so the divisor does not change and neither does the sound — asserted bit for bit by
  `skipping_an_operator_that_cannot_be_heard_changes_no_sample` and
  `treating_what_carries_nothing_as_no_route_changes_no_sample`.

  The second is `Algorithm::feeding`, the same backward walk from a starting set the caller passes
  in rather than from the carriers. It serves a walk from the operators with feedback, which are often
  not carriers at all, so `reaching` finds nothing for them.
  `what_feeds_a_loop_is_found_even_when_the_loop_is_not_heard` asserts both halves, including the
  wrong answer `reaching` gives there, which is the reason the second helper exists.
- **Guaranteed afterwards:**
  - The same inputs and the same memory always give the same value, bit for bit, asserted by
    `the_same_algorithm_gives_the_same_value`. Where any operator has feedback, moments must be
    requested in non-decreasing order with a given memory; that is the one precondition feedback
    adds, and the whole cost of reaching the reference instrument's top feedback settings.
  - No set of carriers, at any Levels, is louder than one operator at full Level, asserted by
    `every_classic_algorithm_stays_within_headroom` across every combination of carriers, at full
    Levels and at uneven ones up to above full, and through the renderer by
    `nothing_is_louder_than_one_carrier_at_full_level`.
  - Adding a carrier at full Level to carriers at full Level leaves the level unchanged, asserted
    by `adding_a_carrier_at_the_same_level_leaves_the_loudness_unchanged`. Through the renderer, two
    at full Level are their sum divided by two, to the bit, asserted by
    `two_full_carriers_are_divided_as_before`; two at the DX7's full output are their sum divided by
    their total over full Level, asserted by
    `two_carriers_at_the_dx7s_full_output_are_divided_by_their_total_over_the_dials_top`.
  - A quiet carrier barely changes a loud one: a carrier at a tenth of full Level beside one at
    full is their sum divided by 1.1, to the bit, asserted by
    `a_quiet_second_carrier_barely_changes_a_full_first_one`.
  - One carrier's Level sets its level anywhere on the dial, the top included, asserted by
    `one_carriers_level_still_sets_its_loudness`.
  - The envelope keeps its shape where the total exceeds one full carrier, asserted by
    `the_envelope_keeps_its_shape_when_the_carriers_total_more_than_one`.
  - Changing every carrier's Level alike changes nothing while they total one full carrier or
    more, asserted by
    `every_carrier_turned_down_alike_changes_nothing_while_they_total_one_or_more`.
  - An imported patch plays its carriers summed until they total more than one full carrier, and
    that sum over the total beyond, asserted by
    `an_imported_sound_plays_its_carriers_summed_until_they_pass_one_full_carrier` in `CMP.TOOLING`.
  - It allocates no memory and takes no lock: its working values are fixed-size arrays, and
    `an_algorithm_is_a_fixed_size_copy_value` asserts that an algorithm is one; that nothing is
    allocated is counted through the renderer by `producing_samples_asks_for_no_memory`.
- **How it fails:** it cannot fail on valid input. A pitch of zero or below, or an order computed from
  a different algorithm, is a fault in the caller and is caught in testing rather than handled at run
  time, in the same way `CMP.ENGINE.OP` treats an impossible modulation input.

### CAP.ENGINE.GRAPH.CLASSIC — the thirty-two ready-made algorithms

- **What it does:** gives the DX7's thirty-two algorithms, each as a fixed set of connections, a fixed
  set of carriers, and the operator its feedback is on. The transcription and its sources are in
  `docs/reference/dx7-algorithms.md`.
- **Serves:** story `ST.VOICE.01` — starting from one of the 32 DX7 algorithms.
- **Takes in:** which algorithm, a number from one to thirty-two.
- **Gives back:** that algorithm, ready to be evaluated, and its detail — connections, carriers, the
  operator the feedback is taken from and the operator it returns into — for whatever applies or
  draws it. The two are the same operator in thirty of the thirty-two, and differ in algorithms 4
  and 6, whose loops run through more than one operator.
- **True before it is used:** the number is within one to thirty-two.
- **Guaranteed afterwards:** every one of the thirty-two has an order of evaluation and none loses a
  connection, asserted by `every_classic_algorithm_can_be_worked_out`; the data matches the reference
  material, asserted by `the_classic_algorithms_match_the_reference`, which also asserts that the
  operator a loop returns into is never itself modulated — a loop cannot arrive where something else
  already arrives — and that exactly two of the thirty-two have a loop running through more than one
  operator; and no two of the thirty-two are the same algorithm once feedback is counted, asserted
  by `the_classic_algorithms_are_all_different`, which also counts how many share a routing and
  differ only in the placement of feedback: the measure of how much of this set's character the
  feedback carries.
- **How it fails:** a number outside one to thirty-two is refused rather than wrapped or clamped,
  because silently giving back a different algorithm from the one asked for is worse than refusing.

## What it depends on

- `CAP.ENGINE.OP.VALUE`, `CAP.ENGINE.OP.MODULATE` and `CAP.ENGINE.OP.FEEDBACK`, all from
  `CMP.ENGINE.OP`, consumed by `CAP.ENGINE.GRAPH.VALUE`. The first gives one operator's value; the
  second turns one operator's value into phase modulation for another; the third gives the value of
  an operator with feedback. None is reimplemented here. In particular this component does not know
  how the feedback value is found, only that it is asked for at a moment with the note's memory.
- No external components. The arithmetic is addition and multiplication.

## Wiring, in a form a program can read

```toml
component = "CMP.ENGINE.GRAPH"
provides = [
    "CAP.ENGINE.GRAPH.CONNECT",
    "CAP.ENGINE.GRAPH.ORDER",
    "CAP.ENGINE.GRAPH.VALUE",
    "CAP.ENGINE.GRAPH.CLASSIC",
]

[consumes]
"CAP.ENGINE.GRAPH.VALUE" = ["CAP.ENGINE.OP.VALUE", "CAP.ENGINE.OP.MODULATE", "CAP.ENGINE.OP.FEEDBACK"]
# CAP.ENGINE.GRAPH.VALUE also uses CAP.ENGINE.GRAPH.ORDER, which is stated in the prose above
# and not here: this block records dependencies between components, and a capability using one
# of its own component's capabilities is internal structure rather than a dependency.

[stories]
"CAP.ENGINE.GRAPH.CONNECT" = ["ST.VOICE.02"]
"CAP.ENGINE.GRAPH.VALUE" = ["ST.VOICE.02", "ST.PLAY.06"]
"CAP.ENGINE.GRAPH.CLASSIC" = ["ST.VOICE.01"]
# CAP.ENGINE.GRAPH.ORDER is internal: it serves CAP.ENGINE.GRAPH.VALUE and nothing else.
"CAP.ENGINE.GRAPH.ORDER" = ["internal"]
```

## How it will be tested

Every capability gets a test of its own and a test of it working with what it consumes.

- Refusing loops is tested exhaustively, not by sampling. Whether a routing has an order of
  evaluation depends only on the connections, not on any sound, so every connection that would close
  a loop can be enumerated and tried. `no_connection_that_closes_a_loop_is_accepted` does this on a
  chain of all six, and `from_every_algorithm_of_up_to_five_connections_no_loop_is_accepted` from
  every algorithm of up to five connections, which takes in the thirty-two ready-made ones, judging
  each refusal against a transitive closure of its own. Every algorithm there is, about 3.8 million,
  would take about ten seconds, too long for one test in the verification command (reasoned from
  the 0.7 s the five-connection walk takes over about a tenth as many). This is the strongest test
  in the component, and the story it serves says so.
- `undoing_a_connection_restores_the_sound` renders a short passage, makes a connection, removes
  it, renders again, and compares the two byte for byte. A routing change that cannot be undone
  exactly is a fault only an exact comparison finds.
- `every_algorithm_has_a_workable_order` checks the ordering guarantee across 900 algorithms:
  every single connection and every ordered pair of connections from an empty one.
- `the_same_algorithm_gives_the_same_value` renders the same passage twice in separate runs and
  compares byte for byte, as the waveform layer's tests do.
- `every_classic_algorithm_stays_within_headroom` renders every combination of carriers, at full
  Levels and at uneven Levels up to above full, and asserts that none is louder than a single
  operator alone at full Level, a level of one counting as full Level here. The bound is not one:
  this engine's waveforms peak at up to two and a half times full scale. What dividing the carriers by
  their total Level guarantees is that no set of carriers is louder than one at full Level, and that
  is what is asserted.
- `adding_a_carrier_at_the_same_level_leaves_the_loudness_unchanged` gives all six operators the
  same waveform, frequency ratio, starting phase and full Level, makes one a carrier, then two, up to
  six, and asserts that each gives the value one gives, sample by sample.
- The seven tests through the renderer named under *Guaranteed afterwards*, in
  `crates/engine/src/render/tests/carriers.rs`, play carriers as a note is played, at the raw setting so that
  the output is the carriers' sum itself, and compare renders to the bit or to rounding.
- `an_algorithm_is_a_fixed_size_copy_value` asserts that an algorithm is a fixed-size value, and
  `producing_samples_asks_for_no_memory` (in `CMP.ENGINE.RENDER`) counts allocations through the
  renderer, which evaluates the algorithm, rather than trusting the audio-thread constraint.
- `zero_feedback_changes_no_algorithm` renders passages across algorithms with every feedback
  amount at exactly zero and compares them byte for byte against the same passages computed with no
  feedback path at all: a patch without feedback pays nothing for it.
- `a_feedback_operator_is_felt_through_what_it_feeds` puts feedback on a modulator and asserts
  that the operator it modulates changes, so the setting is audible beyond carriers.
- `the_long_loop_reaches_round` renders operator 6 alone in algorithm 4 — an operator with no
  modulator — and shows that changing operator 4's waveform changes its output. Only the feedback
  loop can carry that change, so this one assertion covers loops through more than one operator. It
  also checks that the same does not happen in algorithm 3, whose feedback returns to the
  operator it is taken from.
- `a_wiring_whose_feedback_returns_to_itself_is_worked_out_as_it_was` renders the same passage
  through a ready-made algorithm and through one built by hand with the same connections, and asserts
  they are identical to the bit: the thirty algorithms whose feedback returns to the operator it is
  taken from are computed as they would be without loops through several operators.

What no test here can confirm is that two routings sound *different to a person*. A machine can
show that the spectral balance differs measurably; whether anyone would hear the difference is
checked by listening.

## What is deliberately not here

- Envelopes. How an operator's level changes over the life of a note belongs to `CMP.ENGINE.OP`
  (`CAP.ENGINE.OP.STRENGTH`). Stories `ST.TONE.03` and `ST.TONE.04` are served there, not here.
  Putting envelopes in the routing would specify the same thing twice.
- The interface for building an algorithm. Drawing the six operators, letting a person connect
  them, and showing the refusal in plain words is `CMP.UI`. This component provides the refusal and
  the reason; it does not decide how they are shown.
- Which algorithm is current, and what happens to a sound designer's own routing when they choose a
  ready-made one. The second is criterion 7 of `ST.VOICE.01`. Neither is decided here.
- Loops in the routing — one operator reaching itself through others by connections. Refused by
  `CAP.ENGINE.GRAPH.CONNECT`: a chain of operators whose values depend on each other has no order in
  which they can be computed one at a time. Feedback is not a connection in the routing. It is a
  separate path, from the operator it is taken from to the operator it returns into, stepped by
  `CAP.ENGINE.OP.FEEDBACK` with a memory the note owns, so the order of evaluation is untouched.
  - All thirty-two are present, because feedback there is a separate path and not part of which
    operator modulates which. Every one of the thirty-two *routings* has no loop, and it is the
    routings this component holds.
  - Every one of the thirty-two has exactly one feedback path, and ten differ from another only
    in where that path sits. That is why the feedback path is held apart from the routing.
- More or fewer than six operators. The number is fixed by what this instrument is. Nothing here
  is written in a way that would make changing it impossible, but no capability offers it.
