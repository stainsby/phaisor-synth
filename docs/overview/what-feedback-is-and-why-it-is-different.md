# What feedback is, and why it cannot be computed from the moment alone

This document compares the DX7's operator feedback with this instrument's, and answers one
question: since this engine can evaluate any moment in the past, why can it not build up at least an
approximation of feedback that way?

Every figure here is either computed or measured, and every measured figure is marked as measured.

## Two precise statements

1. A closed-form solution is not provably impossible. What is provable is narrower and more useful:
   above a certain feedback amount, an operator's output is not a function of its phase. It is still
   fully determined by time, because the recurrence is deterministic, but computing it means running
   every step from the start of the note. The accurate statement is therefore not that no formula
   exists, but that no formula in the phase exists, and the output must be run rather than looked up.

2. The reference instrument's top feedback settings are reproducible. The reference starts each
   note's feedback from whatever is left in its memory, yet two renders of the same patch do not
   differ. Measured: a loop started from silence and the same loop started with a deliberate
   disturbance converge to exactly the same samples; the difference falls to zero at every pitch
   tried from C2 to C6 and at every gain. The loop forgets how the note began.

Neither statement changes what is built. Both change what may be said about it.

## What the reference instrument does

Its operator produces one sample at a time, and each sample is computed from the two before it. This
is its own code, from `fm_op_kernel.cc`:

```
scaled_fb = (the previous two outputs, added) >> (fb_shift + 1)
y         = sine(phase + scaled_fb)
y         = y × gain
```

That is: take the mean of the last two outputs, scale it, add it to the phase, and read the sine
there. The shift `fb_shift` is `8 − the feedback setting`, so the eight settings scale that mean by
1/128, 1/64, and so on up to one half.

Three properties matter, and each has caused a mistake in this project.

- It averages the two previous outputs, not one. The averaging is a lowpass filter that removes
  the fastest oscillation the loop can produce. An implementation that feeds back only the previous
  output is a different instrument.
- The value fed back is taken after the gain multiplication. It is the same value the operator
  passes to anything it modulates, so the operator's amplitude, its envelope and its output level
  together, is part of its feedback strength. The consequence is described under *The output-level
  fault* below.
- It runs at the original hardware's own sample rate, 49,096 samples a second, and that rate is
  part of the sound.

## What this instrument does

Every operator here answers one question: *what is your value at this moment?* It computes that from
the moment alone, with no memory, no order and no history. This project calls that property a beam
trace, after the ray-tracing model described in [how-a-sample-is-made.md](how-a-sample-is-made.md).
Most of this engine's properties follow from it: blocks can be computed in any order, nothing can be
corrupted by what came before, and the same settings give the same output to the last bit,
indefinitely.

For feedback, the obvious approach, taken in release R6, is to ask for the value that is consistent
with itself at this moment: the value `v` satisfying

```
v = waveform(position + feedback × v)
```

This needs nothing but the moment, so it keeps the beam-trace property completely. Where it works it
is not an approximation: it is exactly the value the stepped loop settles to.

## Where that stops working, and why

The governing quantity is the loop gain, defined here as the feedback amount multiplied by the
waveform's maximum slope. While it is below one, the self-consistent equation has exactly one
solution and the stepped loop settles to precisely that solution. Above one, the loop does not
settle.

For a sine, the maximum slope is 2π, about 6.28, so the limit is a feedback amount of 0.159. The
reference's own settings are 0.0078, 0.0156, 0.031, 0.0625, 0.125, 0.25 and 0.5, so its top two
settings are 1.6 and 3.1 times past the limit. Its best-known patches use them: about two thirds of
the factory patches use setting 6 or 7.

![The stepped loop against the value a beam trace computes](feedback-1-stepped-against-solved.svg)

The left panel is feedback setting 3, below the limit. The dashed line, the value a beam trace
computes, is hidden because the solid line lies exactly on top of it. They differ by at most 0.015.
This is why imported patches at low feedback settings are right.

The right panel is setting 7. The two are unrelated: they differ by 1.7 on a signal whose range is
2. They are two different sounds, not two versions of one.

## Why the past cannot simply be evaluated

The question was: since a beam trace can evaluate any moment in the past, why can it not at least
build up an approximation?

Above the limit, the value being asked for does not exist. It is not hard to compute; it does not
exist. Ask a feedback operator for its value a quarter of the way through its cycle and there is no
single answer to give.

![The value at one point of the cycle, cycle after cycle](feedback-2-no-single-value.svg)

The diagram asks exactly that question over twelve successive cycles. At setting 3 the twelve
answers are one value; the dots lie on top of each other, and that value is what a beam trace
returns. At setting 7 the answers are spread across 1.6 of the available 2. The operator has no value
at a point in its cycle. It has a value only at a moment, and the moments that share a point in the
cycle disagree.

Evaluating an arbitrary moment in the past is therefore exactly what is unavailable, for a
structural reason rather than one of ingenuity or effort. For every other operator the value at a
moment is a function of that moment, so evaluating the past costs nothing extra. For this one, the
value at a moment is defined by the two moments before it, which are defined the same way, back to
the start of the note.

Building the value up from stored past samples is right: that is what stepping forward is. The
operator stops being something that can be evaluated at a moment and becomes something that is run.

Storing each feedback operator's two previous samples is what is built. The loop delay is held in
seconds rather than in samples, so the loop runs at the reference's own rate whatever sample rate
this instrument runs at, and oversampling is what makes so short a delay reachable at all.

What is given up is narrow. One operator, and only while its feedback is not zero, must have its
samples produced in order. Every other operator, and that one whenever feedback is off, is still a
beam trace exactly as before. At a feedback amount of exactly zero the stepped path is the plain
operator, identical to the bit.

## Where this instrument's own waveform comes into it

This project's operators do not play a sine. They play a smooth waveform with four controls, and for
imported patches those controls are set to the most sine-like waveform the layer can produce, better
than 0.9999 by the measure used.

That measure concerns shape, not amplitude, and the difference matters here. Measured across a
million points, the prepared waveform peaks at 1.409 where a sine peaks at 1, and its maximum slope
is 9.02 where a sine's is 6.28. It is the same curve at 1.41 times the amplitude.

Since the loop gain is the feedback amount times that slope, this instrument reaches the limit one
whole setting before the reference does.

![Where the eight settings sit against the limit](feedback-3-the-limit.svg)

This explains the measured stability threshold of 0.111: it is one divided by 9.02, where a sine's
would be 0.159. Both figures are correct, and they concern different waveforms.

## The output-level fault

The reference feeds back its operator's output after the gain multiplication, so the operator's own
output level is part of its loop gain. An importer that uses the feedback setting alone treats every
operator carrying a loop as if it were at full output level, and any patch whose feedback operator
is below full level feeds back several times too strongly. That fault was in this project's importer
and produced a harsh hiss and crackle on chime and string patches. The importer now scales the
feedback amount by the operator's modulation amount, which comes from the mapping of output level
to modulation amount, `MEASURED_AMOUNT` in `crates/patch/src/dx7.rs`: one value
measured for each of the hundred output-level settings, with a worst mismatch of 0.26 dB. The
residual difference from the reference therefore depends on that mapping.

![The fault, and what the fix did](feedback-4-the-fault.svg)

With the output level included, `CHIME-STRG` is 0.33 octaves brighter than the reference, where it
was 3.66. Across a collection of 41 DX7 banks, 1,312 patches, at three notes each, every figure
improved and none worsened. The test that prevents the fault returning is
`a_feedback_operators_own_output_level_is_part_of_its_loop_gain`, in `crates/patch/src/dx7/tests.rs`.

Two lessons follow. Only a minority of patches were badly affected, so a sweep reporting medians
looked healthy while its worst case was severe; the fault was found by ear, and no measurement here
reported it. And the modulation path never had the fault, because its mapping was calibrated by
measurement and absorbed the output level by construction, while the feedback mapping was derived
from the reference's bit shift and absorbed nothing. The calibrated value was right and the derived
one was wrong, and nothing marked which was which.

## What is still not settled

- `calibrate-feedback` was built to measure the feedback mapping, and its result is not
  applied. The eight steps are still the exact powers of two read off the reference's bit shift.
- The reference renderer used for every comparison here runs at 44,100 samples a second, while
  the original hardware ran at 49,096. Whether that difference matters is not established.

## Terms

- **Beam trace**: this project's term for how this engine works. Any moment can be evaluated
  directly, in any order, with no memory of what came before.
- **Loop gain**: the feedback amount times the waveform's maximum slope. Below one the loop settles;
  above one it does not.
