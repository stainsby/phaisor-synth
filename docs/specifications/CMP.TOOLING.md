> Written from `docs/templates/specification.template.md`.

# CMP.TOOLING — measuring the sound, and checking what the interface draws

- **Identifier:** `CMP.TOOLING`
- **Parent:** `CMP.PHAISOR`
- **Sub-components:** `CMP.TOOLING.ANALYSIS` — spectrum analysis and the aliasing table;
  `CMP.TOOLING.REFERENCE` — measuring against the reference instrument; `CMP.TOOLING.DEMO` — audio
  files, screenshots of the interface, and judging an image. `CAP.TOOLING.BENCHMARK` stays here, with
  the constraints all of them share.
- **User-facing:** no. It presents nothing to a player of the instrument. Its programs print reports
  and write files for whoever runs them.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | edition 9 narrows this component to measuring the sound, comparing it with the DX7's and checking what the interface draws, without changing a guarantee of what remains |
| Implemented | complete, in `crates/tooling/` |
| Tested | complete |

**Current edition:** 9

## What it is

Everything else in this project produces sound. This component measures it, compares it with the
DX7's, and checks what the interface draws.

It exists because of a rule the project applies to itself: a component must never be what measures
its own quality. The renderer guarantees that frequencies which were never played stay quiet. If the
renderer also owned the measurement of that, the guarantee and its evidence would come from the same
place, and a fault in one would hide a fault in the other. So the measurement lives here,
separately. `CMP.TOOLING.ANALYSIS` says how the renderer's tests use it.

Its work is divided four ways: the three sub-components named above, each of which says what it does
in its own specification, and, here, `CAP.TOOLING.BENCHMARK`, how long the work actually takes. Each
sub-component is one subject, so a reader looking for one has no reason to read the others.
`CAP.TOOLING.BENCHMARK` alone is too small to be a component, so it stays with the parent.

## What drives it

Called on demand, by a person or by a test, never on its own schedule. Nothing in the instrument
calls it while a note is sounding. `CAP.TOOLING.BENCHMARK` is run deliberately because it takes
seconds. What drives each sub-component is in its own specification.

## What the person will see

**Nothing of its own.** Its programs print reports and write files for whoever runs them, and each
sub-component's specification says which. `CAP.TOOLING.BENCHMARK`'s figures are read in its
reports.

## Constraints it must hold under

These bind every sub-component as well as what stays here. Each sub-component names the ones that
bear hardest on it and refers back here.

- Language and platform: Rust, on Linux, as for the whole project.
- Nothing here runs on the audio thread. The real-time rules — allocation-free, lock-free, no
  system calls — bind `CMP.ENGINE.RENDER` and do not bind this component, which may allocate freely,
  write files and take as long as it needs. Applying the real-time rules here would cost effort for
  nothing.
- Everything it produces must be reproducible byte for byte. The engine already guarantees
  bit-for-bit repeatable samples, so the only ways to break this are here: a timestamp written into
  a file, a value formatted differently on different runs, or anything ordered by chance. None of
  those is allowed.
- Nothing it produces may leave this machine.
- The measurement must not need the engine to change. It reads samples the engine already
  produces, through the renderer's ordinary public capability. If measuring something would require
  the engine to expose anything new, that is a finding to raise rather than a change to make without
  notice.

## Capabilities it owns

Only the one below. The other ten are specified by the sub-component that owns each.

### CAP.TOOLING.BENCHMARK — how long the work actually takes

- **What it does:** measures how long a piece of timed work takes and reports it against the time it
  has available. Two subjects: rendering a block of audio, and the interface responding to an
  interaction.
- **Serves:** ST.PLAY.02 — that the sound holds steady while playing; a block that takes longer to
  render than it lasts is a dropout, and this is the only thing that can say so before a player
  hears it. And ST.WAVEFORM.04, whose response bound depends on the second subject.
- **Why one capability and not two.** Both answer the same question, whether this finished in the
  time it had, and both must be taken on the same machine under the same load to be comparable at
  all. The second exists because of the first: giving the audio thread the better claim on the
  processor is what can make the interface feel slow, so measuring one without the other would hide
  the trade-off rather than expose it.
- **Takes in:** which subject to measure; for audio, the number of notes sounding, from 1 upward,
  the oversampling setting, the block size and sample rate; for the interface, the interaction to
  perform and the load to perform it under.
- **Gives back:** the time taken per block, the fraction of real time it represents, and the
  machine it was measured on.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - Every figure records the machine, the processor and the kernel it was taken on,
    automatically rather than by hand.
  - A figure is labelled measured or projected and never both. A projection is never reported as
    a measurement, however confident.
  - The work-per-block figures are exact and machine-independent, and are reported alongside
    the times so that a reader can tell what the machine contributed from what the arithmetic
    demands.
- **How it fails:** it cannot fail; it measures whatever it is given.
- This is the measure any statement of polyphony depends on. No polyphony target may be
  proposed until it has produced real figures.

## What it depends on

- `CAP.ENGINE.RENDER.SETTINGS` and `CAP.ENGINE.RENDER.BLOCK`, from `CMP.ENGINE.RENDER`, for
  rendering the blocks whose time is measured.
- `CAP.IO.PLAY`, from `CMP.IO`, when the measurement is of the audio thread.
- `CAP.TOOLING.ANALYSIS.ALIASING`, from `CMP.TOOLING.ANALYSIS`, whose fixed test waveform is the
  sound the benchmark times. It is another component's capability, so it is listed.
- What each sub-component depends on is in its own specification.

## Wiring, in a form a program can read

```toml
component = "CMP.TOOLING"
provides = [
    "CAP.TOOLING.BENCHMARK",
]

[consumes]
# Timing how long a block takes to render means rendering blocks, at a chosen setting, and playing
# them when the measurement is of the audio thread. The blocks are of the aliasing measurement's
# fixed test waveform, which belongs to CMP.TOOLING.ANALYSIS.
"CAP.TOOLING.BENCHMARK" = [
    "CAP.ENGINE.RENDER.BLOCK",
    "CAP.ENGINE.RENDER.SETTINGS",
    "CAP.IO.PLAY",
    "CAP.TOOLING.ANALYSIS.ALIASING",
]

[stories]
"CAP.TOOLING.BENCHMARK" = ["ST.PLAY.02", "ST.WAVEFORM.04"]
```

## How it will be tested

Every test runs under the project's one verification command, given in `CONTRIBUTING.md` under
"The checks a change passes", with fixed inputs and no random numbers, except where a
sub-component's specification names one that is run by hand.

**The tolerance table.** Every number the guarantees in this component and its sub-components depend
on lives in one documented table in `crates/tooling`'s test code, each entry carrying the
measurement it came from. No number appears in these documents. Tightening a bound is ordinary work;
loosening one weakens a test, and is made only with the measurement that forced it, after review.

No test is named here for `CAP.TOOLING.BENCHMARK`. Its tests are in
`crates/tooling/src/benchmark/tests.rs`, and the two timed measurements of the interface against the
audio are in `crates/tooling/tests/interface_cost.rs`, which the verification command runs on its
own at the end.

Each sub-component's tests are named in its own specification.

## What is deliberately not here

- **Judging whether a figure is good.** This component and its sub-components measure and report.
  Every bar against which a figure could be judged is either the maintainer's to set, or belongs to
  the component that made the guarantee. Building the judgement in here would recreate the fault
  this component exists to avoid.
- **A fourth sub-component for `CAP.TOOLING.BENCHMARK`.** One capability is not a component worth
  its own document.
