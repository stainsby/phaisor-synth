# ST.TONE.01 — Brightness without audible aliasing

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R2

## The story

As a sound designer, I want a tone to brighten as I increase the modulation without audible
aliasing, so that its whole range stays usable.

## How the person interacts

They hold a single note and raise the modulation index, taking the tone from plain to very bright. They
listen, and they may also look at a spectrum analyser.

The instrument has no spectrum display of its own. The criteria are written in terms of what the
person hears and what a spectrum shows, so that the story outlives the way it is currently tested.

## Acceptance criteria

In the criteria below, energy "unrelated" to the note is energy at any frequency other than the
fundamental and its harmonics. Harmonics are wanted however bright the tone gets; aliasing produces
exactly the unrelated kind, as components above the Nyquist frequency fold back between the
harmonics.

1. **Given** a note sounding at a fixed pitch with the modulation index at its minimum,
   **when** the frequencies present are examined, **then** the energy at frequencies unrelated to the
   note is below the level at which it could be heard against the note itself.
2. **Given** the same note, **when** the modulation index is raised to its maximum,
   **then** the energy at unrelated frequencies is still below that level.
3. **Given** a pitch and a modulation index within the instrument's stated clean range, **when** the
   frequencies present are examined, **then** the energy at unrelated frequencies is below that
   level, at the cleanest setting. Outside that range the instrument aliases, and says so rather than
   promising otherwise. The range is not chosen: it is read from the measured table, and it moves
   whenever the engine improves.
4. **Given** the instrument is deliberately set to its lowest quality setting, no
   oversampling, **when** a bright patch is played, **then** unrelated frequencies may be plainly
   present, and this is a correct result rather than a failure. That setting exists as a choice of
   character, not as the bottom of a quality ramp, and a person who selects it has asked for what it
   gives.
5. **Given** any two of the oversampling settings — that is, any two other than the roughest, which
   criterion 4 places outside the ramp — **when** the same patch is played at each, **then** the
   higher setting produces no more unrelated energy than the lower one. A quality setting that is
   sometimes worse than a cheaper one is a fault regardless of the absolute levels involved.

Criterion 4 is the unwanted case and criterion 5 the boundary case. Criterion 4 matters most:
without it, the obvious way to pass this story would be to remove the rough setting, deleting a
musical option to make a test pass.

## The two corners this story does not reach, and the level it is measured against

The level is 30 dB below the note, set by listening. In listening tests at measured levels,
aliasing was audible at 23.2 dB below the note and not at 25.0, consistently across two pitches;
the bar sits one step of margin further down. Criterion 3 is enforced over the
clean range by `folding_stays_below_the_bar_inside_the_clean_range`, whose checked-in membership
list may grow as the engine improves but shrinks only with the maintainer's approval.

Criterion 5 excludes the roughest setting, because criterion 4 already states that it is a choice
of character and not the bottom of a quality ramp, and criterion 5 would otherwise place it in the
ramp. Excluding it removes a contradiction rather than lowering a bar. Every one of the twelve test
patches also improves from the roughest setting to 2× oversampling, so no measured patch depends on
the exclusion. Among the four oversampling settings the ramp holds everywhere measured.

Criterion 3 does not promise the highest pitch at the brightest setting, because that corner is not
clean at any setting: at 3002.93 Hz with heavy modulation, even 16× oversampling leaves aliasing at
−4.2 dB, nearly as much energy that was never played as note. This is a real limit of the instrument
and not a defect in the test. A very high note with heavy modulation spreads energy across hundreds
of kilohertz; 16× oversampling at 48 kHz does not reach far enough, and the decimation filter's
length has been measured and ruled out as the cause.

The high-pitch, heavy-modulation corner is a known limit of the instrument. Those corners are
outside the stated range at any bar a listener would recognise. The measurements are in the aliasing
table that `aliasing-table` prints.

Three ways to improve the corner are open:

- limit brightness as pitch rises, in the interface, as the design document
  `docs/reference/neo-dx7-design-v0.2.md` suggests;
- offer an oversampling factor above 16× for the cases that need it;
- band-limit the modulating operator so that the spread has a ceiling.

What this costs a player. The promise is narrowed only where narrowing it does not leave a poor
experience. The non-monotonic step is not a usability problem: both settings involved already alias
plainly on that patch, so nobody choosing between them is choosing between clean and dirty. The
high-pitch corner is different: a player who takes a very high note and pushes brightness to its
limit gets as much unrelated energy as note, which is the unusable region the story's benefit warns
about. It is narrow — it needs both extremes together — but it is real.

## How this could be checked by machine

Criteria 1, 2, 3 and 5 can be checked by machine in full, and should be. A machine can render a
note at a known pitch, measure how much energy sits at its harmonics and how much elsewhere, and
compare the second with a stated level. The measurement is deterministic: the same settings give the
same numbers every time, so it can be an automated test rather than a judgement.

The measurement exists, in `CMP.TOOLING`, and the table it produces bounds criteria 3 and 5 above.
Criterion 5 is asserted by the test `a_cleaner_setting_is_never_worse`. Criteria 1, 2 and 3 are
asserted by `folding_stays_below_the_bar_inside_the_clean_range`, which enforces that level over
the stated clean range.

Two things a machine cannot settle:

- **What level counts as "below the level at which it could be heard".** That is a fact about
  hearing, not about the engine. It is fixed as a written number, 30 dB below the note, set from
  the listening tests above rather than chosen by whoever writes the test; otherwise the test would
  measure nothing but its own threshold.
- **Whether the result actually sounds clean.** A patch can satisfy every number above and still
  have something wrong with it. That half is checked by listening.

Criterion 4 cannot be checked by machine as the others can, because it asserts that a result is
acceptable rather than that it is small. A machine can confirm that the rough setting still exists
and still produces sound; only a person can confirm it is worth having.
