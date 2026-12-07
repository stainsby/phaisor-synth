# How a sample is made

How this engine runs: what drives it, what it asks for, and in what order. This is a description of
the architecture, not of a component. Every component specification is written from inside one
operator and states what that operator provides; none of them says in which direction the whole
engine is driven.

The code described is `crates/engine/src/render.rs` and `crates/engine/src/op.rs`; the contracts
are in `docs/specifications/CMP.ENGINE.RENDER.md` and `CMP.ENGINE.OP.md`.

## What drives it

Nothing here happens until something requests it. An audio device requests its next buffer, or a
file is being rendered, and everything below happens because that block of samples was requested.
The description therefore runs in that direction: from the sample clock backwards, which is the
direction in which the engine runs.

## The model: ray tracing

The engine is designed as the audio equivalent of ray tracing, and that model explains every
decision below. A ray tracer does not start at the lights and trace photons forward in the hope that
some arrive; it starts at an output coordinate, a pixel, and works backwards, asking what arrives
there. This engine starts at an output coordinate, a sample, and asks the same question backwards
through the operators.

The correspondence is close:

| Ray tracing | This engine |
|---|---|
| Start at a pixel, work backwards | Start at a sample, work backwards |
| The scene can be sampled at any coordinate, not just pixel centres | An operator can be asked for any moment, not just sample times |
| Each pixel is independent, so pixels can be computed in any order or all at once | Each sample is independent, so a whole block can be computed at once |
| Supersample within a pixel, then filter down, to avoid jagged edges | Oversample within a sample period, then filter down, to avoid aliasing |

The last row is not a loose parallel. A jagged edge and an aliased partial are the same phenomenon
in two different dimensions: sampling a signal that carries detail finer than the sampling grid can
represent. Both fields call it aliasing because the mathematics is the same, and so is the remedy:
sample more finely than needed, then filter before discarding the extra samples.

The analogy stops at branching. Light bounces, so a ray tracer's questions branch and recur, and it
usually answers them by random sampling. Here the chain of questions is short, fixed and
deterministic: one operator may ask one other operator, and nothing asks itself. The property that
makes the approach work is that any sample can be computed on its own, without computing the one
before it. Feedback, an operator modulating its own phase, gives that property up: an operator with
feedback on keeps a memory and cannot be asked for a moment out of order (`CAP.ENGINE.OP.FEEDBACK`
in `CMP.ENGINE.OP.md`). This document describes the engine without feedback.

## 1. The request: N samples, starting here

A block is a range of sample numbers, not a span of seconds. The starting moment is snapped to the
sample grid at once, and from then on every moment is computed as an integer divided by the sample
rate.

This matters. If moments were computed by adding a step repeatedly from wherever a block happened to
begin, the same absolute sample reached by two routes, once as sample 130 of a long block and once as
sample 2 of the next short one, would get two slightly different moments, because floating-point
addition is not associative. The two would differ in their last few bits, and a block boundary would
eventually produce an audible click. Integers make the two routes identical, and
`two_blocks_join_exactly_as_one` in `crates/engine/src/render/tests/blocks.rs` asserts it.

## 2. Each output sample asks for several values, not one

A sampled signal can carry only frequencies below half the sample rate. A modulated tone has
partials without limit, and those above the Nyquist frequency do not disappear: they fold back and
appear as partials that were never played, usually inharmonic to the note, which is why aliasing
sounds wrong rather than merely bright.

The renderer therefore does not ask for one value per output sample. It asks for 1, 2, 4, 8 or 16,
whichever the player has chosen, spread evenly across that sample's period, plus a short run-up and
run-out on either side for the filter. Those values are at moments between output samples, where no
sample will ever be.

A traditional engine cannot take this step cheaply. An engine built on a lookup table answers only
for positions on its table's grid; asking sixteen times as often means a larger table or
interpolation between entries, and both have a cost. Here a value at an arbitrary moment costs
exactly what a value on the grid costs.

## 3. Each value is one question put to an operator

*"What is your value at this moment?"*

The operator computes its phase: its frequency multiplied by the moment, plus its starting phase.
The phase is computed from the moment, never by accumulating an increment per sample, so an operator
running for an hour is as accurate at the end as at the start.

If the operator is modulated, the same question is put to the modulator at the same moment, and the
modulator's output multiplied by the modulation amount is added to the phase. That is phase
modulation: the modulator changes where in the cycle the waveform is read, not the amplitude of the
result. An amount of zero gives exactly zero, so an unmodulated operator outputs exactly its
waveform.

The operator then reads its waveform at exactly that phase, with no table, no interpolation and no
rounding to a grid. The whole design rests on this guarantee, and it is what makes step 2 cheap.

Because the operator holds no state, the same question always gets the same answer, and questions
may be asked in any order. This is what allows a whole block to be computed at once, and it is what
feedback gives up.

## 4. The one thing prepared in advance: the waveform

Everything above is driven by the sample clock. The waveform is not.

Four control values, each from 0 to 1, define a waveform: the first sets the position of a single
movable point within the cycle, and the other three set the shape. Turning those four values into
the two smooth segments that meet at the movable point and wrap seamlessly at the end of the cycle
is the expensive step, and it happens when the controls move, never while audio is being produced.

Every prepared waveform has, by construction, no DC offset and the same RMS level as every other.
The second guarantee matters: because every waveform has the same level, an operator's level is its
loudness, and as a modulator its level is the modulation amount. On the instrument this design
descends from, the same number meant subtly different things depending on the operator's role.

## 5. The values return and become one sample

The requested values are combined by a filter, a weighted sum that removes what the output sample
rate cannot carry before it can alias, leaving a single number: the sample requested in step 1.

The filter is centred on that sample's own moment, so it adds no latency at any setting. That is why
the oversampling setting can be changed in the middle of a note without a click: every setting is
aligned in time with every other.

## The shape of the whole thing

Requests go down the left; values return up the right.

```
  "give me sample j"                                 sample j
          |                                              ^
          v                                              |
   snap to the sample grid                   filter the values together
          |                                              ^
          v                                              |
   ask for 1, 2, 4, 8 or 16 values      ------>   that many values
   around sample j's own moment                          ^
          |                                              |
          v                                              |
   "operator: your value at this moment?"           one value
          |                                              ^
          v                                              |
   position = pitch x moment + start                     |
              + modulator's answer x amount              |
          |                                              |
          v                                              |
   read the waveform at exactly that position  ----------'
          ^
          |
   prepared once, when the controls moved — not pulled by the clock
```

The oversampling factor is the player's choice, and the lowest setting is a choice of character
rather than the bottom of a quality scale: with no oversampling a bright tone audibly aliases, and
that is the sound of the instruments this design descends from. A player may want it.

## What this document does not decide

It describes the engine as built for release R2 and does not extend past it. Six operators routed in
the DX7 algorithms, envelopes, and the block boundary where the audio device takes over from the
caller are each specified in their own component documents. Where those documents and this one
disagree, the component document is right and this one is out of date.
