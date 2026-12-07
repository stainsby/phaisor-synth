> Source template: docs/templates/specification.template.md

# CMP.TOOLING.ANALYSIS — spectrum analysis, and what is in a spectrum

- **Identifier:** `CMP.TOOLING.ANALYSIS`
- **Parent:** `CMP.TOOLING`
- **Sub-components:** none
- **User-facing:** no. It presents nothing to a player of the instrument. The aliasing table is read
  where `aliasing-table` prints it.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted as part of `CMP.TOOLING`, from which this text was moved without a change to any guarantee |
| Implemented | complete, in `crates/tooling/src/spectrum.rs`, `aliasing.rs` and `reproduce.rs` |
| Tested | complete |

**Current edition:** 1

## What it is

The measuring half of `CMP.TOOLING`. Given a stretch of audio, it works out which frequencies are
present, and separates what belongs to the note being played from what does not. A note produces
energy at its fundamental and at the harmonics; those are wanted however bright the sound. Energy
anywhere else was not played, and is called unrelated energy here. Aliasing produces exactly that —
frequencies above the Nyquist frequency fold back down and land between the harmonics — and this
component turns "it sounds dirty" into a figure in decibels.

It also checks that the instrument produces the waveform that was designed, measured on what comes
out of the signal path rather than inside the engine.

It is separate from the renderer for the reason `CMP.TOOLING` gives. The renderer's own tests call
into it.

It is a component because a reader looking for how a spectrum is measured, or for the aliasing
table, has no reason to read how this instrument is compared with the reference instrument or how a
screenshot is judged. The four capabilities here are one subject: the energy at each
frequency, and which of it belongs to the note.

Every spectrum states which window was applied to the samples before the transform, and carries
that in its result. Comparisons are windowed. A transform assumes what it is given repeats for
ever. A stretch of arbitrary real audio is periodic in no block, so without a window every block
boundary is a discontinuity whose energy spreads across the whole spectrum, and a comparison of two
engines measures that leakage as a difference between them. As an illustration, measured on
2026-09-10: a tone falling between two bins leaks 7.3 times less with a raised-cosine window than
without one.

What uses no window, and this is checked rather than assumed. The aliasing measurement chooses
its own test pitches and `Spectrum::note_at` refuses a pitch that does not land exactly on a bin, so
those blocks hold a whole number of cycles and join their own repetition smoothly. `reproduce` sets
its sample rate from the pitch for the same purpose.

## What drives it

It is called on demand, as `CMP.TOOLING` sets out for all its parts. The engine's own tests call
the measurement capabilities. `CMP.TOOLING.REFERENCE` calls `CAP.TOOLING.ANALYSIS.SPECTRUM`;
`aliasing-table` prints `CAP.TOOLING.ANALYSIS.ALIASING`'s table; and `CAP.TOOLING.BENCHMARK` times
the aliasing measurement's test waveform.

## Constraints it must hold under

Every constraint under `CMP.TOOLING`'s *Constraints it must hold under* binds this component. Two
bear hardest here:

- The measurement must not need the engine to change.
- Everything it produces must be reproducible byte for byte, which is why every capability
  below states that it is repeatable to the bit.

## Capabilities it owns

### CAP.TOOLING.ANALYSIS.REPRODUCE — does the instrument produce the waveform that was designed?

- **What it does:** designs a waveform, plays a note of it through this instrument's own signal
  path, and reports how much of the output sits at the frequencies the designed waveform put energy
  at, and how much sits everywhere else.
- **Serves:** `ST.WAVEFORM.01` and `ST.TONE.01` at one remove. It measures the output of the signal
  path, not the inside of the engine, because a fault after the engine is invisible to measurements
  taken inside it.
- **Takes in:** the four controls that choose a waveform; a note; an oversampling setting; and the
  sample format being requested from the audio device.
- **Gives back:** the share of the energy at the designed waveform's own harmonics, and the share
  anywhere else, with the loudest unrelated frequency named.
- **True before it is used:** nothing. Anything it cannot use it refuses rather than measures.
- **Guaranteed afterwards:**
  - The comparison is exact rather than approximate, and the arithmetic says why. A designed
    waveform repeats once per cycle, so all its energy sits at the harmonics of the note. The sample
    rate is chosen so that the fundamental lands exactly on a bin, and then every harmonic lands
    exactly on one too. Nothing is smeared across neighbouring bins, so nothing has to be argued
    about.
  - The sample rate is adjusted and the note is not. A key's pitch is fixed by the keyboard and
    an audio device grants a rate rather than being told one, so a rate near but not exactly 48,000
    is an ordinary thing to run at.
  - The same inputs always give the same figures, which is the repeatability rule the rest of
    this project holds to.
- **How it fails:** it says so plainly and produces nothing. It never reports a figure it could not
  measure.

### CAP.TOOLING.ANALYSIS.SPECTRUM — how much energy sits at each frequency

- **What it does:** takes a stretch of samples and gives back how much energy sits in each of a
  fixed set of evenly spaced bins, from 0 Hz up to half the sample rate.
- **Serves:** internal. It is the arithmetic the two capabilities below are built on, and it
  makes no claim about the instrument by itself.
- **Takes in:** a stretch of samples, whose count is a power of two; the sample rate they were
  produced at, greater than zero; and which window to apply before the transform: none, or a
  raised cosine. The caller states it; there is no default, because the right answer differs by call
  site and a default would be silently wrong at half of them.
- **Gives back:** one energy figure per bin, together with the bin spacing, so a caller can tell
  which figure belongs to which frequency without knowing how the calculation was done, and the
  window that was applied.
- **True before it is used:** the count of samples is a power of two and is not zero; the
  sample rate is finite and above zero; every sample is a real number.
- **Guaranteed afterwards:**
  - Energy is conserved. The total across all bins equals the total in the samples after the
    window has been applied, to the bound asserted by `the_spectrum_conserves_energy` with no
    window and by `a_faded_spectrum_conserves_the_faded_energy` with one. This catches a scaling
    mistake, which is the commonest fault in this kind of arithmetic and is invisible without it.
    The identity is exact under either window; the bound is the same for both.
  - A pure tone at a bin frequency puts all its energy in that bin, with no window, to the bound
    asserted by `a_pure_tone_lands_in_one_place`. This is what makes the separation below exact
    rather than approximate.
  - A tone falling between two bins leaks far less with the raised cosine than without it, to
    the bound asserted by `a_fade_stops_a_tone_between_places_smearing`. This is the guarantee that
    says the window is worth having, rather than merely that it does no harm.
  - The result says which window produced it, so two figures cannot be compared across
    different windows without that being visible. Asserted by the type: the window is a field of the
    result and cannot be absent.
  - It is repeatable to the bit, asserted by `the_same_samples_give_the_same_spectrum`.
- **How it fails:** it does not fail. The count being a power of two is enforced by the type of the
  input rather than checked at run time, and the remaining preconditions are properties of numbers
  the caller has already produced.

### CAP.TOOLING.ANALYSIS.UNRELATED — separating the note from what was never played

- **What it does:** given a stretch of audio and the pitch of the note in it, works out how much of
  the energy belongs to that note and how much does not, and reports the second relative to the
  first, in decibels.
- **Serves:** internal. It measures; it does not deliver anything a person asked for. What it
  measures is a guarantee the renderer makes, and citing that guarantee here would be claiming
  credit for another component's contract.
- **Takes in:** a stretch of samples whose count is a power of two; the sample rate; the pitch of
  the note; and a guard width, the number of bins either side of each of the note's harmonics that
  count as part of the note rather than apart from it.
- **Gives back:** three figures and one record: the energy belonging to the note, the unrelated
  energy, the DC offset reported on its own, and the guard width that was used.
- **True before it is used:** the pitch is above zero and below half the sample rate; the window
  length is such that the fundamental falls exactly on a bin; the guard width is not negative.
- **Guaranteed afterwards:**
  - A note with nothing wrong with it measures as such. A stretch of samples containing only
    the note's own harmonics reports unrelated energy below the bound asserted by
    `a_clean_note_measures_as_clean`. Without this the measurement could report anything and nobody
    would know.
  - A tone deliberately placed between the harmonics is reported as unrelated, at a level that
    matches the level it was given, to the bound asserted by `a_planted_tone_is_found_and_measured`.
    This test proves the measurement can detect what it exists to detect, rather than merely
    producing a plausible number.
  - The DC offset is never counted as unrelated energy, and is reported separately, asserted by
    `a_constant_offset_is_reported_on_its_own`. A DC offset is a different fault with a different
    cause, and including it in the aliasing figure would hide both.
  - The guard width it used is part of the result, so that two measurements can be compared
    only when they were taken the same way.
  - It is repeatable to the bit.
- **How it fails:** it does not fail. A pitch whose fundamental does not fall exactly on a bin is
  the one precondition a caller could plausibly break, and it is prevented by the capability below
  choosing the window length from the pitch rather than the other way round.

### CAP.TOOLING.ANALYSIS.ALIASING — the aliasing table

- **What it does:** runs the measurement above across every quality setting the renderer offers,
  for a fixed set of test sounds, and gives back the resulting table.
- **Serves:** internal. It produces the evidence that the renderer's guarantee holds; the guarantee
  itself is the renderer's.
- **Takes in:** nothing. The set of test sounds is fixed and is part of what this capability is:
  varying it between runs would make two tables incomparable, which is the one thing a measurement
  of this kind must not allow.
- **Gives back:** one row per test sound and quality setting, each giving the setting, the pitch,
  the modulation amount, the unrelated energy in decibels, and the guard width used.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - Every pitch in the fixed set falls exactly on a bin at the window length used, asserted by
    `every_test_pitch_lands_exactly`. This removes the need for a window function and the
    approximation one brings, and it is a design decision rather than a convenience: choosing the
    test pitches to suit the measurement is free, and correcting for badly chosen ones is not.
  - No pitch in the fixed set lets aliased energy land on or beside the note's own harmonics,
    within the guard width, for energy folded from up to the multiple of the sample rate the test
    names. Energy that lands there is counted as the note, and the table would report a sound
    cleaner than it is. Asserted by `no_test_pitch_lets_folding_land_on_a_harmonic`, which follows
    each harmonic and folds it, for the full table's set and the quick set.
  - The set of test sounds covers the worst case, the highest pitch together with the largest
    modulation amount, asserted by `the_hardest_case_is_in_the_set`. That is where aliased energy
    has the furthest to fold, and a table that omitted it would understate the fault.
  - The table is repeatable to the bit across runs.
  - What it does not guarantee: it does not guarantee that any figure in the table is good. How
    quiet unrelated energy must be before it stops mattering is a fact about hearing, not about this
    component. It is set by listening, from this table's own figures, and this capability reports
    and judges nothing.
- **How it fails:** it does not fail.

## What it depends on

- `CAP.ENGINE.RENDER.SETTINGS` and `CAP.ENGINE.RENDER.BLOCK`, from `CMP.ENGINE.RENDER`. This is the
  dependency that component's own specification says is declared here rather than written into the
  provider's document.
- `CAP.ENGINE.WAVE.PREPARE` and `CAP.ENGINE.WAVE.EVALUATE`, from `CMP.ENGINE.WAVE`, for designing
  the waveform `CAP.TOOLING.ANALYSIS.REPRODUCE` plays and measuring its own harmonics.
- `CAP.IO.PLAY`, from `CMP.IO`, which `CAP.TOOLING.ANALYSIS.REPRODUCE` plays its note through.
- `X.RUSTFFT` 6.4.1, the established Rust FFT library, adopted rather than writing a numerical
  library of our own here.

## Wiring, in a form a program can read

```toml
component = "CMP.TOOLING.ANALYSIS"
provides = [
    "CAP.TOOLING.ANALYSIS.SPECTRUM",
    "CAP.TOOLING.ANALYSIS.UNRELATED",
    "CAP.TOOLING.ANALYSIS.ALIASING",
    "CAP.TOOLING.ANALYSIS.REPRODUCE",
]

[consumes]
"CAP.TOOLING.ANALYSIS.ALIASING" = ["CAP.ENGINE.RENDER.SETTINGS", "CAP.ENGINE.RENDER.BLOCK"]
# CAP.TOOLING.ANALYSIS.SPECTRUM is used here too and is deliberately not listed: it belongs to this
# same component, and internal structure is not modelled as a dependency.
"CAP.TOOLING.ANALYSIS.REPRODUCE" = [
    "CAP.ENGINE.WAVE.PREPARE",
    "CAP.ENGINE.WAVE.EVALUATE",
    "CAP.ENGINE.RENDER.SETTINGS",
    "CAP.IO.PLAY",
]

# Every capability here measures. None of them delivers an acceptance criterion of any story: what
# the stories ask for is delivered by the engine, and this component is what makes the delivery
# checkable. Claiming a story here would be claiming credit for another component's contract.
[stories]
"CAP.TOOLING.ANALYSIS.SPECTRUM" = ["internal"]
"CAP.TOOLING.ANALYSIS.UNRELATED" = ["internal"]
"CAP.TOOLING.ANALYSIS.ALIASING" = ["internal"]
"CAP.TOOLING.ANALYSIS.REPRODUCE" = ["ST.WAVEFORM.01", "ST.TONE.01"]
```

## How it will be tested

The rules `CMP.TOOLING` sets for testing all its parts apply here, including where the numbers the
guarantees above depend on are kept.

| Test | What it establishes |
|---|---|
| `the_spectrum_conserves_energy` | The total energy across all bins equals the total in the samples |
| `a_pure_tone_lands_in_one_place` | A tone at a bin frequency puts its energy in that bin and nowhere else |
| `the_same_samples_give_the_same_spectrum` | Bit-for-bit repeatability |
| `a_clean_note_measures_as_clean` | A stretch containing only the note's own harmonics reports almost no unrelated energy |
| `a_planted_tone_is_found_and_measured` | A tone deliberately placed between the harmonics is found, and its reported level matches the level it was given |
| `a_constant_offset_is_reported_on_its_own` | A DC offset is never counted as unrelated energy |
| `every_test_pitch_lands_exactly` | Every pitch in the fixed set falls exactly on a bin |
| `no_test_pitch_lets_folding_land_on_a_harmonic` | No pitch in the fixed set lets aliased energy land within the guard of one of the note's harmonics |
| `the_hardest_case_is_in_the_set` | The highest pitch and the largest modulation amount appear together in the test set |

Three of the renderer's tests are here because they need this component.
`folding_stays_below_the_bar_inside_the_clean_range`, `a_cleaner_setting_is_never_worse` and
`the_reducer_removes_what_the_rate_cannot_carry` are in
`crates/tooling/tests/renderer_cleanliness.rs` and belong to `CMP.ENGINE.RENDER`'s contract rather
than to this one. Two of them need the audibility level, which is set by listening, from the table
this component produces.

## What is deliberately not here

- **Judging whether a figure is good.** `CMP.TOOLING` rules this out for all of its parts.
- **Comparing this instrument with the reference instrument.** That is `CMP.TOOLING.REFERENCE`,
  which builds on `CAP.TOOLING.ANALYSIS.SPECTRUM`.
