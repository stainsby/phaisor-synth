# What it would take to go faster

> This document asks how much faster the instrument can be made, including use of the host's
> RTX 4080 in a device-dependent way so as to take advantage of processors such as the Ryzen Max+,
> and argues which routes are worth taking. Where a figure appears, it was measured on 2026-08-22
> and the command that produced it is named.
>
> The measurements and the present-tense statements below describe the instrument as it was on that
> date. Several routes have since been taken: notes are rendered on a pool of worker threads
> (`crates/io/src/play/pool.rs`), the renderer works one operator at a time over chunks of 64 sample
> times (`CHUNK` in `crates/engine/src/graph/evaluate.rs`), and silent operators are skipped.
> *What has been built since*, below, gives what each bought.

## The short version

The instrument is at its limit, and the limit is exactly where it was set. At its default setting,
a real six-operator patch with all sixteen voices sounding takes 97.9% of the time available.
Sixteen voices is not a cautious number; it is the number this machine can just manage on one
processor core.

128-voice polyphony needs roughly eight times the speed. That is a large factor but not an
unreasonable one, and the largest part of it costs nothing: this instrument renders all of its audio
on one core of a sixteen-core processor. Using more of them is worth more than everything else on
this list together.

The GPU is the one route not recommended, and it was not available to the measurements here. The
reasons are below: it is a good tool for the measurement work and a poor one for the audio thread.

## What was measured, and how

```
cargo run --release --bin benchmark
```

on the development machine, 2026-08-22. Blocks of 512 samples at 48,000 samples a second, so each
block must be rendered in 10.67 milliseconds. The fastest of 200 runs is reported. Every figure is
projected, not measured on the machine the instrument will be played on, and is labelled as such; it
is also optimistic, because the development machine has a fast processor.

A real six-operator patch, at the default setting:

| Voices sounding | Time to render one block | Of the time available |
|---|---|---|
| 1 | 0.649 ms | 6.1% |
| 2 | 1.300 ms | 12.2% |
| 4 | 2.603 ms | 24.4% |
| 8 | 5.219 ms | 48.9% |
| 16 | 10.441 ms | **97.9%** |

The cost is exactly proportional to the number of voices. There is therefore no fixed overhead worth
attacking and no economy of scale to find: every voice costs the same as the first.

The oversampling setting multiplies all of it. The same patch at the same sixteen voices takes 23.9%
of the time at the lowest setting and 394% at the highest, so at the highest setting the instrument
cannot sustain four voices.

## The routes, most valuable first

### 1. Use more than one processor core

This is the whole of the factor of eight, and nothing else comes close. The instrument renders every
voice on the audio callback thread, which is one core of sixteen. Voices are independent of each
other: each is rendered on its own and the results are summed, so this is close to the easiest kind
of work to distribute.

What makes it delicate rather than easy: the audio thread asks the operating system for nothing,
takes no lock and cannot fail. That is a stated constraint of the component and the reason the
instrument does not drop out. Threads reintroduce each of those risks. The structure that keeps them
out is a pool of workers started once, fed through a queue on which neither side waits, with the
calling thread doing its share rather than idling: no allocation, no locks, no blocking.

Added latency: none, if done that way. The work is within one block, so the block still finishes
before it is handed over.

Realistic gain: six to twelve times, not sixteen. Coordination has a cost, and the machine has other
work.

### 2. SIMD: the same operation on several values at once

The processor here can perform the same operation on four values at a time, with the AVX2
instruction set and fused multiply-add. The engine works one sample at a time.

This is the device-dependent route, and it is genuinely device-dependent. This processor has AVX2
and not AVX-512; a newer AMD part has AVX-512; an ARM machine has a different instruction set on the
same principle. The way to write it is one portable version that always works and one or more faster
versions chosen at start-up by querying what the processor supports. Rust supports this directly,
and it needs a second copy only of the few inner loops, not of the whole engine.

Realistic gain: two to four times on the inner loops, and less overall, because not all of the work
has that form. It multiplies with the gain from more cores rather than overlapping with it.

### 3. Find the work that need not be done at all

Measurement has reduced almost everything first proposed here. Two candidates that look like obvious
waste in the source are worth 12% and 5%.

Where the time goes, measured on 2026-08-22. Each figure is the cost of one part of the work at one
sample, out of a total of 56.6 nanoseconds:

| | Nanoseconds | Share |
|---|---|---|
| Waveform evaluation | 14.3 | 25% |
| The routing's own arithmetic | 22.7 | 40% |
| The envelope | 6.9 | 12% |
| Rendering the block around all of that | 8.9 | 16% |
| Feedback on one operator | 3.8 | 7% |

There is no single expensive item. No one line of that table can be removed to gain a factor of two,
let alone the factor of eight that 128 voices need. The operators add up to 84% of the whole, which
is the check that the breakdown is real rather than plausible, and the total agrees with the
benchmark to within 7% although the two share no code.

A second measurement asks a different question and gets a better answer. The table says where the
time goes; it does not say whether the time needs spending at all. About a third of the per-operator
work is done on operators that have already fallen silent: the fourth item below, and the largest
single saving found in this document.

The effect on the candidates:

- The envelope is evaluated at every sample. It is 12% of the block, and evaluating it less often
  would cost accuracy. Worth at most an eighth, and probably less.
- Waveform evaluation rebuilds two matrices at every sample from values fixed for the whole
  block, which looks like plain waste. Doing it once saves 5%: the compiler already hoists most of it
  out. It is still worth doing, because it cannot make anything slower and the instrument already has
  a place for work that depends only on a setting; it is not a route to a factor of eight.
- Oversampling remains the largest multiplier and the least examined. Going from the lowest
  setting to the default costs a factor of four, and it is the one candidate the measurement did not
  reduce, because nobody has yet asked whether the same freedom from aliasing can be had for less.
- An operator whose output has fallen to exactly zero is still computed. This was measured
  second and is the largest item on the list. Across the 128 factory patches, 34.5% of the
  per-operator work is done on an operator already at exactly zero: 64% on a marimba, 63% on a harp,
  under 2% on a harpsichord, none on a chime. Struck and plucked patches are worst and sustained ones
  best, which is as expected and is the check that the measurement measures what it claims.

  It is about 29% of a block rather than 34.5%, because not all of a block's work is per-operator. It
  is therefore a factor of about 1.4, and it changes no sample, because an operator at exactly zero
  contributes exactly zero.

  It is not free. An operator with feedback keeps a memory of its output, and an envelope can in
  principle fall to zero and rise again while a key is held, so skipping it would leave that memory
  stale. That must be resolved before anything is built, which is why this is a piece of work rather
  than an edit.

No profiler was used, because none is available on the development machine: there is no `perf` and
no `valgrind`, and the kernel setting that would allow `perf` to sample reads 4, which refuses it.
Everything above is differential timing: the same arithmetic run in isolation and compared.
`valgrind` needs no special permission and would attribute instruction counts to lines.

### 4. The GPU

Recommendation: not for the audio, and possibly for the measurements.

Against it, for the audio thread, three arguments in order of weight:

- **It was not available to the measurements here.** The machine they were made on cannot reach
  the GPU. That is not a reason on its own, but it means nothing about it could be tried.
- The work is too small for it and too urgent. At 128 voices of six operators each, this
  instrument has 768 oscillators to advance per sample. That is a large number for one processor
  core and a trivial one for a GPU built for tens of thousands of parallel threads. The GPU would
  spend more time receiving the work and returning it than doing it.
- Every block is a deadline, and a round trip to the GPU is a new way to miss it. Handing work to
  a GPU and collecting it takes tens of microseconds at best, and the time is not consistent, because
  the GPU is shared with whatever is drawing the screen. The audio thread is designed never to be
  late. Adding a device outside the project's control to the one path that must never stall would
  trade a measured problem for an unmeasured one.

For it, away from the audio thread: the collection sweep (`sweep-corpus`) renders the collection of
41 DX7 banks (1,312 patches) against the reference renderer and takes minutes, and the spectral
comparison transforms long runs of samples. Neither has a deadline, both apply the same operation
to independent data, and both are exactly what a GPU is good at. If the GPU is worth using, it is
there.

### 5. Things not worth doing

- **Rewriting in a different language.** Nothing in the measurements points at the language.
- **Hand-tuning before profiling.** Three of the four routes above are guesses until someone
  measures.
- Lowering the oversampling to make the numbers look better. That spends audio quality rather
  than finding speed, and the player already has that control.

## Recommended order, and what remains open

The order these measurements recommend is: profile; stop computing operators that have fallen
silent, which is about 29% of a block and changes no sample; distribute the voices across cores,
the largest gain by a wide margin and the one that makes 128 voices possible at all; then measure
again; and keep the GPU out of the audio thread. The first three are done, and *What has been built
since* gives what each bought. Two questions remain open:

- Whether SIMD is worth its complexity, to be decided by measuring again, on evidence rather than
  because it exists.
- Whether the GPU is worth using for the measurement tools, which have no deadline. It stays out
  of the audio thread.

## What has been built since

Measured on 2026-08-28 on the same machine, with sixteen voices of a six-operator patch at the
default setting on one core unless stated. Each change was checked by rendering the whole
collection and comparing, and by the verification command. Most changed no sample. Two reorder or
fuse floating-point arithmetic, and moved one patch's distance from the reference by a few tenths
of a decibel, because a feedback loop driven hard amplifies differences in the last bits.

- **Waveform coefficients computed once.** A waveform's six coefficients are fixed once it is
  prepared, and were rebuilt at every sample. Computing them once saved 10.7%, against the 5%
  estimated above; folding the fixed basis matrix into one quintic as well took a block from
  10.52 ms to 8.56 ms, 18.6% in all.
- **One operator at a time over chunks of 64 sample times**, instead of one sample time at a time
  across all six operators: 8.56 ms to 4.73 ms, 1.81 times. This moved no arithmetic and needed no
  SIMD code: it made the inner loops independent, and the compiler now does slightly more than half
  of the arithmetic four values at a time. With two smaller changes after it, a block takes 4.43 ms,
  and 39 voices fit on one core where 16 did.
- **The voices of a block rendered in parallel**, on a pool of worker threads started once and fed
  through fixed-size ring buffers, so that the audio thread still asks the operating system for
  nothing. 128 voices fit within real time at the default oversampling setting and at the highest,
  on the development machine's sixteen cores. The pool costs about 4% against threads started for
  each block, which is what it pays for allocating nothing on the audio thread.
- **Silent operators skipped.** An operator whose envelope has fallen to exactly zero is skipped a
  whole chunk at a time, and the envelope reports once per block the moment after which it is
  silent. A struck patch two seconds after the note-on went from 2.65 ms to 1.33 ms, about twice as
  fast. Skipping alone gave 1.15 times, not the 1.4 predicted in section 3: until the envelope
  reported its own silence, half of what remained was spent finding out there was nothing to do.
- **Cheaper oversampling, declined.** The cost is linear in the oversampling factor, and the
  decimation filter is 6% of a block, which is the most any filter change can reach. Each extra
  value is a different value, so there is no repeated work to remove.

## What this document is not

It is not a plan and not a specification, and no component promises anything on the strength of it.
Every figure in it is projected: it was measured on the shared development container, where the
charter says real-time performance is neither required nor expected. A figure measured there is a
guard against getting worse, never a claim about the finished instrument.
