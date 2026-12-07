# What the DX7's envelope rates and levels do, measured

> Measured evidence, cited rather than obeyed. Produced 2026-08-14, using the reference renderer
> described in `docs/reference/dx7-reference-renderer.md`.

## Why this exists

The envelopes are parameterised as the reference instrument's four rates and four levels, and the
bar is that the result must match measurably, checked by test against the reference rather than
judged by ear. That bar needs a table of what each rate and level does. This is that table.

## How it was measured, and why there are two methods

The first method measures the audio. One operator, soloed, rendered for thirty seconds, and the
level of the result read in one-millisecond windows. It works, and it produced the attack table
below, but it has a floor: nothing faster than about two milliseconds can be resolved, and the DX7's
fastest rates are quicker than that. Below that floor, the top sixteen rate values all read the
same.

The second method reads the envelope itself. The reference renderer has an `envelope` mode that
prints the engine's own envelope value directly, once per block, with no audio in between. A block is
64 samples, about 1.45 milliseconds, and that is not a limit of the measurement but the rate at which
the engine recomputes the envelope: the envelope cannot change faster than that, so this is the
finest resolution the question has.

The two agree, which is why either can be trusted. Every rate the first method could resolve,
the second reproduces to within about one per cent:

| DX7 rate | time to 90%, from the audio | time to 90%, read directly |
|---|---|---|
| 4 | 28.321 s | 28.260 s |
| 8 | 16.993 s | 16.955 s |
| 16 | 7.080 s | 7.063 s |
| 32 | 1.326 s | 1.322 s |
| 60 | 0.054 s | 0.052 s |

The measurements were made with a measuring program that is not part of this repository, and the
tables below leave out some of the rows it printed.

**The value being read.** The engine holds its envelope in a logarithmic form in which 2^24 is one
doubling of amplitude. A straight line in that value is therefore a straight line in decibels, and a
curve in linear amplitude. Below, "decibels" always means that value converted, and "amplitude"
always means linear amplitude.

## Decay and release

Every decay and release is exactly linear in decibels. A linear fit gives a coefficient of
1.000000, not approximately but exactly, because the engine subtracts a fixed amount from its
logarithmic level every block. Fitted against linear amplitude instead, the same segments score 0.46
to 0.62: they are far from linear in amplitude.

| Segment | DX7 rate | linear in decibels? | linear in amplitude? |
|---|---|---|---|
| decay | 20 | 1.000000 | 0.614020 |
| decay | 40 | 1.000000 | 0.467500 |
| decay | 60 | 1.000000 | 0.467256 |
| decay | 80 | 1.000000 | 0.461873 |
| release | 20 | 1.000000 | 0.620409 |
| release | 40 | 1.000000 | 0.467616 |
| release | 80 | 1.000000 | 0.472214 |

The amplitude halves in a fixed time, then halves again in the same time, and so on: an exponential
decay. That is what a plucked or struck note does, and it is what a straight-line envelope cannot
imitate at any setting.

## The rate table for decay and release: one table for both

Decay and release (rates 2 and 4 of the envelope) behave identically. Every rate value tested gives
the same decay to within one block, so one table serves both, and an implementation needs one
rate-to-seconds conversion rather than two.

| DX7 rate | time to fall 6 dB (one halving) | dB per second |
|---|---|---|
| 0 | 23.777 s | 0.3 |
| 8 | 9.512 s | 0.6 |
| 16 | 3.963 s | 1.5 |
| 24 | 1.699 s | 3.5 |
| 32 | 0.743 s | 8.1 |
| 40 | 0.298 s | 20.3 |
| 48 | 0.125 s | 48.6 |
| 56 | 0.054 s | 113.3 |
| 64 | 0.019 s | 322.8 |
| 72 | 0.009 s | 774.6 |
| 80 | 0.004 s | 1,770.5 |
| 88 | 0.0015 s | 4,131.2 |
| 96 | 0.0015 s | 10,328.8 |
| 99 | 0.0015 s | 12,394.3 |

The table is geometric, close to doubling in speed every six steps, over a range of about forty
thousand to one from slowest to fastest.

The slowest rates do not finish. At rate 0 the decay is 0.3 dB a second: after a full minute it has
dropped 15 dB and is still going. Rates 0 to 12 all fail to reach the floor within sixty seconds.
This is a property to reproduce, not a fault to fix.

## The rate table for the attack, which has a different shape

| DX7 rate | time to 10% | time to 90% |
|---|---|---|
| 0 | 17.097 s | 42.391 s |
| 8 | 6.838 s | 16.955 s |
| 16 | 2.849 s | 7.063 s |
| 24 | 1.221 s | 3.026 s |
| 32 | 0.533 s | 1.322 s |
| 40 | 0.212 s | 0.528 s |
| 48 | 0.089 s | 0.219 s |
| 56 | 0.036 s | 0.093 s |
| 64 | 0.012 s | 0.031 s |
| 72 | 0.004 s | 0.012 s |
| 80 | 0.0015 s | 0.0044 s |
| 84 to 99 | within one block | within one block |

The attack is linear neither in decibels nor in amplitude. Fitted both ways it scores about 0.947 and
0.903: close to linear in both, exactly linear in neither. The engine moves the level by an amount
proportional to the distance still to go, measured in the logarithmic domain, which produces a third
shape belonging to neither family. An implementation that assumes the attack is the decay in reverse
will be wrong.

Rate 0 does finish, reaching 90% at 42.4 seconds; it is slower than any note anyone plays. A
measurement window of thirty seconds is too short to show this, and suggests that rate 0 never
finishes; the measurement has to run until the envelope arrives.

Rates 84 and above complete within a single block, so they cannot be distinguished at all: the
engine itself does not distinguish them in time, only in the level it jumps to. That is a measured
statement, not a floor of the method.

## What the level numbers mean

| DX7 level | decibels below the top |
|---|---|
| 0 | 89.933 dB |
| 5 | 79.773 dB |
| 10 | 72.247 dB |
| 15 | 64.721 dB |
| 20 | 58.701 dB |
| 40 | 43.649 dB |
| 60 | 28.598 dB |
| 80 | 13.546 dB |
| 99 | 0.000 dB |

Above level 20 the scale is linear in decibels: a fit of 0.999594, against 0.629 for linear in
amplitude. The steps alternate between 3.010 dB and 4.515 dB per five units, averaging about 0.75 dB
per unit.

Below level 20 the scale bends, and steeply: the step from 0 to 5 is 10.16 dB where the steps
higher up are under 4. The engine puts the bottom of its range through a table of its own rather
than continuing the line. An implementation that extends the linear part downward will be wrong by
tens of decibels at the quiet end.

## What this settles for the work it feeds

1. Decay and release are exponential, and the conversion is one table shared by both. This is
   the core of the reparameterisation, and it is specified by measurement.
2. The attack needs its own rule and is not the mirror of a decay.
3. The levels are linear in decibels above 20 and a table below it.
4. The DX7's fastest rates conflict with this instrument's click bound. The reference's rates
   above about 76 ask for movement faster than 3 milliseconds, and rates 84 and above complete
   within a single block of 1.45 milliseconds. The click bound was chosen over following the
   reference: `CAP.ENGINE.OP.STRENGTH` in `docs/specifications/CMP.ENGINE.OP.md` keeps the click
   bound by stretching a segment until its steepest point is inside it, which slows nine of the
   hundred rate settings.

## Still to measure

- How rate scaling changes these tables with the note played. Every figure here was taken with
  rate scaling at zero. A real patch uses it, and this instrument implements it: keyboard rate
  scaling is supported in every column of `docs/reference/dx7-parameter-coverage.md`.
