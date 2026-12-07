# The reference renderer: building it, and what it is for

> Inherited and background material, cited rather than obeyed. This describes how to build a
> program that is not part of this project, so that the measurements in
> `docs/reference/dx7-comparison.md` can be reproduced.

## What it is

A small command that renders one patch from a DX7 bank file to an audio file, using the reference
instrument's own arithmetic and nothing else. It exists so that this project can state how far its
engine is from the instrument it takes its ideas from, in numbers, instead of believing it is close.

It is not part of this project's build, is not shipped, and nothing in `crates/` depends on it.

## Where the code comes from, and under what licence

The engine is the `msfa` core inside Dexed, which is the DX7 engine Dexed itself uses. That core is
Google's *music synthesizer for Android* code, and every file used here carries an Apache-2.0
header, which was checked file by file rather than assumed. Dexed's own interface is GPL-3, and none
of it is used: no interface code, no plugin framework, no effects.

Two files in that directory carry no licence header: Dexed's tuning support, which depends on a
separate microtuning library and a user-interface framework. They are not used. In their place this
project supplies its own standard-tuning implementation, which is the two constants the engine
documents: a base of 50,857,777 and a step of 2^24 divided by 12 per semitone.

**Pinned version:** Dexed commit `2e182b3db85c09083ab13c8b9b00565ce7d9ff85`, dated 2026-03-15.
Dexed has been this project's reference since 2026-08-13.

## Building it

One command does the whole job:

```bash
docs/reference/dx7-reference-renderer/build.sh
# result: /tmp/refbuild/render
```

It fetches Dexed at the pinned commit, keeps only the files whose licence header it has checked,
adds the four files this project supplies from `supplied/` beside the script, and builds. It needs
`g++` and `git`. It does not need `cmake`.

The supplied files are under version control at `docs/reference/dx7-reference-renderer/supplied/`,
and the script is the only instruction, so the two cannot drift apart. The built command in `/tmp`
does not survive a reboot; the script rebuilds it.

## Running it

```text
render <bank.syx> <voice 1-32> <midi note> <velocity> <held seconds> <total seconds> <out.wav>
render envelope <r1,r2,r3,r4> <l1,l2,l3,l4> <output level 0-99> <held seconds> <total seconds>
```

The first form writes 32-bit floating-point audio files. That is deliberate: a single carrier at
full output level exceeds what a 16-bit file holds, and a 16-bit render clips it into a square wave
without warning. The measured crest factor then reads 1.06, which is a square, and the spectra
compared are those of the clipping rather than of the engine.

The second form prints the engine's own envelope, block by block, with no audio involved. It was
added for the measurements in `docs/reference/dx7-envelope-rates.md`, because measuring an envelope
through the level of the audio it produces has a floor of about two milliseconds, and the
reference's fastest rates are quicker than that. The engine recomputes its envelope once every 64
samples, so a block, about 1.45 milliseconds, is the finest step the envelope can make, and this
form reports exactly that.

## Three faults found while building it, recorded so nobody repeats them

1. Clearing the engine's controller object with a bulk memory wipe nulls a pointer to the
   core, and the first note crashes the program. The object has to be constructed and its fields
   set one at a time.
2. The algorithm byte and the feedback byte are one place apart, and reading them one place out
   fails silently. The symptom was four of six operators silent in an algorithm where all six are
   carriers. The cure is to read Dexed's own unpacking code rather than to trust a memory of the
   format. This project's own importer carries a test that pins both bytes across all thirty-two
   algorithms and all eight feedback steps, for the same reason.
3. An operator in fixed-frequency mode ignores the note played. The oscillator mode is the
   lowest bit of the same byte as the coarse frequency, and setting it by accident produces a tone of
   a few hertz that looks like a broken engine.

## What it implements, and what it silently does not

This is the most important section here. This command is built from the reference project's
Apache-licensed engine files alone. That project splits some behaviour between those files and a
layer licensed differently, which this project does not build, so a setting handled in that other
layer is silently absent from the reference render. Where this instrument also ignores such a
setting, the comparison reports agreement while both sides are wrong. Transpose was the first case
found.

Every remaining setting was tested the same way: render a patch twice, differing only in that
setting, and see whether the output changes at all. A setting that changes nothing is not
implemented here.

| Setting | Does the reference render respond to it? |
|---|---|
| Transpose | **Yes** — added to `supplied/render.cc`. The engine files do not do it; the other layer's rule, for standard tuning, is `data[144] - 24` semitones applied to the note |
| LFO pitch modulation | **Yes.** At full depth and sensitivity 7 the render differs by 1.9 dB from one with no LFO |
| LFO amplitude modulation | **Yes.** At full depth and sensitivity 3, 2.0 dB |
| The pitch envelope | **Yes.** A steep initial pitch sweep moves the render 2.9 dB from a flat one |
| Keyboard level scaling | **Yes.** Measured directly at eight notes on five settings |
| Envelope rate scaling | **Yes.** Measured |
| Key velocity sensitivity | **Yes.** Measured |
| The LFO's delay and starting phase | **Yes**, since the fix described below; before it they were read from uninitialised memory |
| **Oscillator key sync** | **No.** Sync on and sync off produce byte-identical output. The engine files carry an `oscSync` call and nothing in this command reaches it; the other layer is what calls it |

What the oscillator key sync gap means. This command builds a fresh note object for every
render, so every operator starts at the beginning of its cycle, which is the behaviour oscillator key
sync on describes. The reference render is therefore right for the 897 of the 1,312 patches loaded
from a collection of 41 DX7 banks that set it on, and wrong for the 415 that set it off, where the
DX7's operators run on regardless of when a key is pressed. This instrument honours the setting
(`osc_key_sync` in `crates/patch/src/lib.rs`), so for those 415 patches it is the reference render
that is wrong.

**The consequence:** oscillator key sync off cannot be measured against this command until its
operators' phases depend on absolute time rather than on the note.

## Its LFO was reading uninitialised memory

Found during the work on the LFO, and fixed. This is the second part of the reference engine found
doing this; the feedback buffer, below, was the first.

`Lfo lfo;` in `supplied/render.cc` was stack-allocated with no constructor. `Lfo::reset` sets only
the five parameters a patch carries; it never touches the running phase, the delay's own counter,
or the counter behind sample-and-hold. `Lfo::keydown`, which zeroes the delay and sets the phase
where a patch with LFO key sync expects it, was never called at all. The reference's LFO therefore
started from whatever was on the stack, its delay began part-way through, its sample-and-hold ran a
different sequence from one build to the next, and the key sync setting was read and then acted on
by nothing.

The fix is two characters and one line: `Lfo lfo{}` value-initialises all three, and
`lfo.keydown()` is what Dexed's own layer calls at each note.

**The fault had real effect.** Eight of ten test patches render differently after the fix, and 693
of the 1,312 loaded patches set some LFO depth, so more than half the library was being compared
against undefined behaviour. The figures already published are unaffected, as measured rather than
assumed: a sweep with the LFO switched off in this instrument gives exactly the same distribution
before and after the fix, 27.3% within 1 dB and 69.2% within 3, so nothing previously reported
moves. That was luck, not knowledge.

What it means for LFO key sync. With the fix, this command builds one note per run and starts
its LFO afresh each time, so a patch whose LFO should run freely regardless of the keyboard is
restarted anyway. A free-running LFO therefore cannot be measured against this command, any more
than oscillator key sync can, and for the same reason.

**How to repeat this check**, which must be repeated whenever this command is rebuilt from a newer
version of the reference project: for each setting, write two banks differing only in it, render
both, and compare the samples. The scripts that did it for transpose and for keyboard level
scaling are `docs/reference/dx7-reference-renderer/measure-transpose.py` and
`docs/reference/dx7-reference-renderer/measure-across-the-keyboard.py`.

## How the reference was checked before it was trusted

A carrier with no feedback, playing middle C, measures a spectral centroid of 261.7 Hz against
middle C's 261.6 Hz, with a crest factor of 1.41, the square root of two, which is a pure sine and
nothing else. A reference that cannot produce a clean sine is not a reference.

The current build was checked the same way, and against the figures recorded from the first build as
well. It produces the same clean sine, and it reproduces seven of the eight feedback brightness
figures in `docs/reference/dx7-comparison.md` exactly. The eighth is the subject of the next section.

## The reference's feedback depends on uninitialised memory

Seven of the eight feedback figures from the first build matched the current build to the decimal.
The top one did not: 5,872.6 Hz against the 5,839.8 Hz recorded, a difference of 0.8 per cent.

The cause is in the engine, not in the build. `Dx7Note` holds a two-element feedback buffer that
neither its constructor nor its `init` clears, so every note starts its feedback loop from whatever
happened to be in that memory. Two builds of the same source, differing only in an unrelated local
variable, were compared voice by voice: every feedback setting above zero rendered differently, bit
for bit.

In practice this is less serious than it sounds. For settings 1 to 6 the loop converges and
forgets where it started: the renders differ in their last bits, but every measured figure
(brightness, partial count, crest factor) is identical to the decimal place recorded. At setting 7
it does not converge, and the starting value stays in the result.

Why it mattered, and what it decided. Reproducing the character of the reference's top two
feedback settings was this project's largest gap; the work was done on 2026-08-14. This finding
decided how it could be judged: at setting 7 there is no single answer to match, since the
reference itself produces a family of answers depending on where its own loop began, so the bar
could not be "match the reference's number". It had to be the character.
That is why `CAP.TOOLING.REFERENCE.CHARACTER` was built before the engine was changed, rather than
reusing the window-by-window comparison, which asks whether two renders took the same path and would
have scored a faithful emulation and an unfaithful one almost equally badly. The 0.8 per cent
difference above is not a defect in either build, and neither figure is more correct than the other.
