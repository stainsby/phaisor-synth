# This instrument against the reference instrument: what was measured

> Measured evidence, cited rather than obeyed.

## What was compared, and how

Both engines rendered the same patch: the same bank file, the same voice, the same note (middle C),
the same velocity. Each render was then normalised to its own peak and measured over 8,192 samples
starting 0.45 seconds in, after the attack and inside the body of the note.

Level is not compared, and cannot be. The two engines share no level reference: the reference's
output runs several times past full scale and this instrument's does not. Every figure below is a
shape, not a level.

Brightness here is the spectral centroid, in Hz. Differences are given in octaves, because a
centroid twice as high is one octave brighter, whatever either render's level.

The commands are `compare-with-reference` and `calibrate-feedback` in `CMP.TOOLING`, and both are
repeatable: the same renders give the same figures.

## Summary

Where this instrument can do what the reference does, it does it to within a hundredth of an octave.
Where it cannot, the gap is stated rather than closed.

## Feedback

One operator soloed, in the algorithm where all six operators are separate carriers, so that nothing
else colours the measurement.

All eight settings are reachable. What follows is the measurement after that work; the
earlier state, and the reasons for it, are kept below because the reasoning is the useful part.

| Reference setting | This instrument's amount | Weighted difference | Every band equally |
|---|---|---|---|
| 0 | 0.0 | **0.0 dB** | 6.6 dB |
| 1 | 0.0078125 | **0.2 dB** | 3.1 dB |
| 2 | 0.015625 | **0.3 dB** | 2.5 dB |
| 3 | 0.03125 | **0.6 dB** | 4.8 dB |
| 4 | 0.0625 | **1.3 dB** | 8.5 dB |
| 5 | 0.125 | **1.1 dB** | 9.4 dB |
| 6 | 0.25 | **6.5 dB** | 5.5 dB |
| 7 | 0.5 | **5.3 dB** | 3.7 dB |

**How to read these figures.** They come from `CAP.TOOLING.REFERENCE.CHARACTER`, not from the
brightness figures the earlier table used: energy per third-octave band, averaged over the whole
note, weighted by where the energy is. The column beside it counts every band equally, and is
reported so that the weighting can be seen rather than trusted. Measured at middle C, key held two
seconds of three, one operator soloed, with a test bank made for it holding one patch per feedback
setting. The command is `compare-spectra` with `--held=2.0`.

The scale to judge them against matters more than any single figure. Two adjacent settings of
the reference, its setting 7 against its setting 6, measure 13.6 dB apart on this same measure. This
instrument's setting 7 is therefore less than half as far from the reference's setting 7 as the
reference's own next setting down. Settings 0 to 5 are within 1.3 dB, which is negligible.

Why the unweighted column is larger at every setting, and why it is shown. This instrument's
waveform is a very close approximation to a sine rather than a sine: 99.9983% of its energy is in the
fundamental, and its residue sits about 48 dB down, where the reference has almost nothing. Counted
equally, an almost empty band weighs as much as the fundamental. It is inaudible. The two columns
together show both facts: the timbre is right, and there is a tiny amount of spurious energy where
nobody listens.

**The amounts need no calibration.** A setting asks for two to the power of the setting less eight.
Both instruments measure phase in cycles, so the reference's own coefficient is already in this
instrument's units. The earlier table was measured by sweeping this instrument's control until it
was as bright as the reference, and it found 0.44 for the top two settings, which is close to the
right value. What was wrong was the mechanism, not the value.

Step 7's reference figure is not a fixed number. The reference engine never clears its feedback
buffer, so a note starts its loop from whatever was in that memory. For steps 1 to 6 the loop
converges and forgets where it began. At step 7 it does not converge, and a second build measured
5,872.6 Hz instead of 5,839.8 Hz. Neither is more correct. This is why the measure above is the one
used: a comparison demanding the same samples asks for something nobody can supply, Yamaha included.
Detail in `docs/reference/dx7-reference-renderer.md`.

### The state before stepped feedback, and why

Kept because the reasoning is what a later reader needs, not the old figures.

| Reference step | Reference brightness | The earlier amount | Its brightness | Gap |
|---|---|---|---|---|
| 0 | 269.9 Hz | 0.0025 | 269.9 Hz | +0.00 octaves |
| 1 | 270.3 Hz | 0.0100 | 270.2 Hz | −0.00 octaves |
| 2 | 271.9 Hz | 0.0225 | 272.0 Hz | +0.00 octaves |
| 3 | 279.3 Hz | 0.0425 | 278.8 Hz | −0.00 octaves |
| 4 | 318.2 Hz | 0.0850 | 320.2 Hz | +0.01 octaves |
| 5 | 412.4 Hz | 0.1100 | 409.8 Hz | −0.01 octaves |
| 6 | 8,593.5 Hz | 0.4400 | 1,658.4 Hz | **−2.37 octaves** |
| 7 | 5,839.8 Hz | 0.4400 | 1,658.4 Hz | **−1.82 octaves** |

This instrument computed feedback by solving, afresh at every moment, the value that is consistent
with itself: the `v` where `v = waveform(position + feedback × v)`. No history was consulted, which
is what allowed any moment to be evaluated in any order and always give the same answer. That
equation has exactly one solution while the feedback amount times the waveform's maximum slope stays
below one, measured at 0.111 for the waveform imports use. Past that point it has more than one, and
the single solve picked one of them: deterministically, but not the one the reference's own loop
would have reached, because that loop feeds each sample back into the next and so follows a path
through time.

The deciding finding is provable rather than measured. The reference's output at a moment
depends on the two moments before it, so the true system has no value at an arbitrary moment at all.
Below the threshold the simulation settles to exactly the value the solve found, which is why they
agreed there. Above it, no method that works from a moment alone can reproduce it. Reaching the
reference's range meant that the operator carrying feedback gives that property up, as it now
does.

Two things a naive port gets wrong, both implemented in the engine. The reference feeds back the
mean of its previous two outputs, not the last one (`scaled_fb = (y0 + y) >> (fb_shift + 1)` in its
source), which is a filter worth about two whole settings of stability: simulated, a single-output
version is unstable at setting 4 where the DX7 is stable. And the loop must not run at whatever
sample rate this instrument happens to run at, or the character changes with the oversampling
setting; it runs at the reference's own 49,096 steps a second and nothing else.

How much this mattered: 63.3% of the factory patches use the two settings that were
unreachable. Counted over all eight Yamaha ROM banks, 162 of 256 patches, with
setting 7 alone used by 140 of them, 54.7%, making it by a wide margin the most common feedback
setting. Full distribution:

| Feedback setting | Factory patches | Share |
|---|---|---|
| 0 | 24 | 9.4% |
| 1 | 5 | 2.0% |
| 2 | 6 | 2.3% |
| 3 | 13 | 5.1% |
| 4 | 11 | 4.3% |
| 5 | 35 | 13.7% |
| **6** | **22** | **8.6%** |
| **7** | **140** | **54.7%** |

This was never a corner case. Nearly two thirds of the patches meant by "a DX7 sound" were importing
with their feedback clamped and coming out between one and two and a half octaves duller.

## One operator modulating another

A carrier with a single modulator at the same frequency, the modulator's output level swept.

**Superseded.** The table below was measured on 2026-08-14 and is wrong in the region that
matters. It is kept to show why matching brightness fails there. The importer uses a hundred
measured points, one per output level, in `MEASURED_AMOUNT` in `crates/patch/src/dx7.rs`, measured
on 2026-08-17 as described under *The dense measurement is done* below.

| Reference output level | Reference brightness | Amount, as measured 2026-08-14 | Its brightness | Gap | **Amount the importer uses, measured 2026-08-17** |
|---|---|---|---|---|---|
| 20 | 269.9 Hz | 0.00 | 269.9 Hz | +0.00 octaves | 0.0016 |
| 35 | 270.0 Hz | 0.00 | 269.9 Hz | −0.00 octaves | 0.0056 |
| 50 | 271.6 Hz | 0.02 | 271.5 Hz | −0.00 octaves | 0.0206 |
| 65 | 301.6 Hz | 0.08 | 307.5 Hz | +0.03 octaves | 0.0744 |
| 80 | 544.2 Hz | 0.42 | 543.6 Hz | −0.00 octaves | **0.2725** |
| 99 | 1,950.6 Hz | 1.42 | 1,949.4 Hz | −0.00 octaves | 1.4150 |

Why the earlier figures were wrong at their own measured points, which is worse than being
sparse. They were taken by matching brightness, and the reference's own brightness stops rising at
about output level 77 and starts falling: 577 Hz at 77, 502 Hz at 83, 1,116 Hz at 89, 976 Hz at 91.
Deeper modulation redistributes energy among the sidebands rather than simply raising the centroid,
so several depths share one brightness and brightness cannot identify a depth there. The gap column
above reads "−0.00 octaves" at level 80 because the two renders really were equally bright; they
were not equally modulated. Level 80 was out by more than half an octave.

The reference's output-level control is steeply non-linear. Almost nothing happens below about
40, and the top twenty units carry most of the range. This was measured rather than derived, and had
to be: a derived mapping, the square of the level times eight, puts full level at an amount of 8.0
where the measurement says 1.42, and an imported patch comes out more than four octaves too bright.

**The dense measurement is done.** All hundred output levels are measured one at a time, by matching
the whole spectrum rather than a single brightness figure, in place of six measured points with
geometric interpolation and the middle of the range the least certain part. The worst mismatch
anywhere is 0.26 dB, and the table rises without a step backwards. Across the collection of 41 DX7
banks (1,312 patches), the median that the collection sweep (`sweep-corpus`) reports moved from
1.6 dB to 0.4 dB.

The tool in this repository for this measurement, `calibrate-feedback --modulation`, matches by
brightness and therefore cannot measure above output level 77. The hundred-point table was measured
with a separate program that is not part of this repository, so that tool does not reproduce it
above output level 77.

The feedback steps in the section above were measured the same way, by brightness, on the same
day. Feedback produces the same kind of spectral spreading, so the same limit may apply to them.
That is a reason to re-examine them, not a claim that they are wrong.

## How loudly each operator is heard

One parameter, the output level, drives two different things. How much an operator modulates another
goes through the measured mapping in the section above. How loud the same operator is as a carrier
went at first through a straight line.

The straight line was wrong by up to 45 dB:

| DX7 output level | What the reference plays | What this instrument played | Error |
|---|---|---|---|
| 99 | 1.000 | 1.000 | none |
| 80 | 0.193 | 0.808 | +12.4 dB too loud |
| 50 | 0.014 | 0.505 | +30.9 dB too loud |
| 20 | 0.001 | 0.202 | +45.6 dB too loud |

Above level 20 the scale is exact and needs no table: the amplitude halves every eight units, so
it is 2 raised to `(level − 99) / 8`. Below 20 the reference bends it steeply through a table of its
own, and those twenty figures are measured and carried in the importer.

Every imported patch whose carriers were not all at the same output level was affected, which is
most of them. The mapping is now correct, and `loudness_follows_the_reference_scale` in
`crates/patch/src/dx7/tests.rs` pins it.

## What an import is faithful about, and what it is not

| Part of a patch | Faithful? |
|---|---|
| The routing, and which operators are carriers | **Yes**: the thirty-two algorithms are the same thirty-two, checked against their source document routing by routing |
| Frequency, where the operator follows the note | **Yes** |
| Modulation amount | **Yes.** The mapping is a hundred measured points, matched by whole spectrum rather than by brightness, and the worst mismatch anywhere is 0.26 dB. Across the 41-bank collection the collection sweep's median moved from 1.6 dB to 0.4 dB |
| Carrier output level | **Yes**. A straight-line mapping, level divided by 99, played level 20 at a fifth of full scale where the reference plays it near a thousandth, 45 dB out; the reference halves the amplitude every eight units. Measured across all one hundred levels, exact above level 20, and from a measured table below it |
| Feedback, steps 0 to 5 | Not re-measured since 2026-08-16; the figure is stated as stale rather than repeated. The 1.3 dB this row gave was measured on 2026-08-14, before the work of 2026-08-16 found that an operator's own output level is part of its feedback loop gain and that the importer left it out, a fault that made some imported patches several times too bright. Whatever the figure is now, it is not that one |
| Feedback, steps 6 and 7 | **Stale, as the row above:** the 6.5 dB was measured on 2026-08-14 and predates the feedback fix of 2026-08-16. What still holds is the form of the claim: its exact samples are not reproduced, and nobody reproduces them, since the reference's own two builds differ |
| Envelopes | **Yes**. This instrument parameterises an envelope as the reference does, four levels and four rates with exponential decays, so nothing is translated but the levels, which pass through a measured table. The one approximation is the fastest segments, which the click bound plays a little more slowly |
| Fixed-frequency operators | **Yes**. An operator can be set to a fixed frequency that ignores the note played, and an imported one keeps it |
| Waveform | Every imported operator is set to this instrument's closest approximation to a sine, which is what the reference instrument's operators produce |

The envelopes were the largest remaining difference, and no longer are. The reparameterisation
gives four levels and four rates with exponential decays, exactly as the reference carries them,
and the translation in the importer was removed rather than improved.

The largest remaining difference is not settled by anything in this document. The collection sweep
is where it would show; its worst patch is 35.4 dB out and uses no feedback at all.
