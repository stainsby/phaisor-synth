> Source template: docs/templates/specification.template.md

# CMP.TOOLING.REFERENCE — measuring against the reference instrument

- **Identifier:** `CMP.TOOLING.REFERENCE`
- **Parent:** `CMP.TOOLING`
- **Sub-components:** none
- **User-facing:** no. It presents nothing to a player of the instrument. Its reports are read by
  whoever runs its commands.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-12-07, `CAP.TOOLING.REFERENCE.CHARACTER` states what it refuses; `CAP.TOOLING.REFERENCE.SWEEP` refuses a sweep that cannot measure a sound its baseline measured, refuses a baseline before measuring, refuses a baseline measured at other notes, release time, render length or velocity, names unreadable folders; edition 2 judges each band on a perceptual weighting curve, with the text moved here from `CMP.TOOLING` without a change to any guarantee |
| Implemented | complete, in `crates/tooling/src/compare.rs`, `character.rs` and `sweep.rs` (with `sweep/figures.rs` and `sweep/reference.rs`), and the commands `compare-with-reference`, `calibrate-feedback`, `compare-spectra`, `compare-character`, `sweep-corpus`, `closeness-check` and `which-sound-sounded`, with the plain measurements in `measures.rs` |
| Tested | complete |

**Current edition:** 3

## What it is

The part of `CMP.TOOLING` that renders the same patch here and on the reference instrument — the DX7
this instrument follows — and says in numbers how far apart they are, so that the project knows how
far rather than believes it is close. It does that three ways: window by window and band by band; as
whether two renders are the same kind of sound; and across every patch in a library, ranked by the
worst.

The reference instrument itself is not part of this project. It is a separate program, built
from third-party source kept outside this project's tree and described in
`docs/reference/dx7-reference-renderer.md`. This component consumes its output as it would any
other audio file. It is called with a bank, a voice, a note, a velocity, the time the key is held
and the length of the render, and writes a 32-bit floating-point mono WAV file at 44,100 Hz;
`crates/tooling/src/sweep/reference.rs` states the call exactly.

It is a component because a reader looking for how close this instrument is to the one it follows
has no reason to read how a spectrum is computed or how a screenshot is judged, and the
reverse holds too. The three capabilities here are one subject: this instrument's sound measured
against the reference instrument's, one note, one patch or a whole library at a time.

## What drives it

It is called on demand, as `CMP.TOOLING` sets out for all its parts. Each capability is run
deliberately through its command, and tested by its own tests.

## Constraints it must hold under

Every constraint under `CMP.TOOLING`'s *Constraints it must hold under* binds this component. Two
bear hardest here:

- Everything it produces must be reproducible byte for byte, which is why each capability below
  states that the same renders always give the same figures.
- The measurement must not need the engine to change. It renders this instrument's side through
  the player's and the renderer's ordinary public capabilities.

## Capabilities it owns

### CAP.TOOLING.REFERENCE.COMPARE — this instrument measured against the one it follows

- **What it does:** renders the same patch twice, once by this instrument and once by the reference
  instrument it follows, and reports in numbers how far apart they are, so that the project knows
  how far rather than believes it is close.
- It also covers calibration, which is the same comparison run in reverse: sweeping one of this
  instrument's own settings to find the value whose sound comes closest to the reference at a given
  setting of the reference's, which `calibrate-feedback` does. The two belong together: a
  calibration is a comparison whose answer is a setting instead of a distance, and everything the
  guarantees below say about normalising, repeatability and what cannot be said applies to it
  unchanged.
- **Serves:** ST.PATCH.02 — I play the patches I already own. That story's criterion 8 asks whether
  a loaded patch is recognisably the patch it is named for, which only a person can answer; this
  capability turns everything short of that into a figure. And `ST.PATCH.10`, that a patch brought
  over from the reference instrument sounds as it did there.
- **Takes in:** a bank of patches made for the reference instrument and which patch of it to use; a
  render of that patch produced by the reference instrument, as an audio file; and the note to
  compare at.
- **Gives back:** for each of the two renders, its brightness, the number of partials carrying more
  than a hundredth of the loudest partial's energy, and its crest factor; and the difference in
  brightness expressed in octaves.
- **True before it is used:** nothing beyond the file being a bank of thirty-two patches, which is
  refused rather than assumed.
- **Guaranteed afterwards:**
  - Level is never compared, and the report says so in its own text. The two engines have no
    shared reference level — the reference's output runs several times past full scale and this
    instrument's does not — so every render is normalised to its own peak first and every figure is
    a shape rather than a level. A comparison that appeared to compare level would be comparing the
    normalisation.
  - The same two renders always give the same figures. This is the repeatability rule the whole
    project holds to, and it is what makes a difference between two runs mean something. Asserted by
    `the_same_rendering_always_measures_the_same`.
  - Each window is compared one critical band at a time, and a band too quiet to hear on both
    sides is left out, judged on the A-weighting curve, so that many agreeing bands in the treble
    cannot drown a difference in the bass.
    Asserted by `agreement_in_the_treble_does_not_drown_the_bass` and
    `an_inaudible_difference_does_not_count`, both seen to fail on the comparison they replace.
  - Which part of a note is scored is decided by the reference render alone. Two different
    renders by this instrument, compared against one reference, are scored over exactly the same
    windows, so their figures can be put side by side. A scope depending on both engines is not
    enough: a change that makes this instrument's notes end sooner would then shrink what is being
    measured, and a figure would improve because less of the note was scored. Asserted by
    `the_reference_alone_decides_which_windows_are_scored`.
  - Sound this instrument makes after the reference has stopped is counted and reported. A
    window in which the reference is silent carries no difference figure, since there is nothing to
    disagree with, so without this the clause above would hide a real fault behind a tidier number.
    Asserted by `sounding_on_after_the_reference_has_stopped_is_counted`.
  - It reports what it cannot say. Whether a difference matters is a question for the ear, and
    the report states that rather than implying the numbers settle it.
- **How it fails:** it says so plainly and produces nothing if the bank is not a bank, the patch
  number is outside the thirty-two, or either render cannot be read. A render holding a sample that is
  not a number, and a window whose length the spectrum cannot take, give no comparison rather than
  one of no difference, asserted by `a_window_the_spectrum_cannot_take_gives_no_comparison`.
- **What it deliberately does not own.** The reference instrument itself is not part of this project
  and nothing in `crates/` depends on it: it is a separate program, built from third-party source
  kept outside this project's tree, and described in `docs/reference/dx7-reference-renderer.md`.
  This capability consumes its output, as it would any other audio file.
- **A known limit of what it can establish.** The reference engine never clears its feedback buffer,
  so at its highest feedback setting it produces a family of answers rather than one, depending on
  where its own loop started. At that setting a difference this capability reports is not evidence
  about this instrument. Detail is in `docs/reference/dx7-reference-renderer.md`.

### CAP.TOOLING.REFERENCE.CHARACTER — whether two renders are the same kind of sound

- **The bar it measures against:** accuracy at low feedback settings and, at the higher ones, the
  same kind of sound, which may improve on the reference's.
- **What it does:** takes two renders of the same note and reports whether the energy sits in the
  same places, averaged over the whole note and grouped into third-octave bands; and, separately,
  whether the note's amplitude envelope is the same.
- **Why it is not `CAP.TOOLING.REFERENCE.COMPARE` done differently.** That capability asks, window
  by window and bin by bin, whether the two renders took the same trajectory. This one asks whether
  they are the same kind of sound. The first question is the right one everywhere in this engine
  except one place, and it is the wrong one there: the instrument being emulated does not
  reproduce its own trajectory at its top feedback settings, where its loop never settles; two
  builds of its own source measure 5,872.6 Hz and 5,839.8 Hz for the same note. There is no single
  correct trajectory to match, so a measure demanding one scores a faithful emulation and an
  unfaithful one almost equally badly; in measurement it ranked a dull wrong answer above a bright
  right one.
- **Serves:** ST.PATCH.02 — I play the patches I already own — alongside
  `CAP.TOOLING.REFERENCE.COMPARE`, and ST.TONE.05 — feedback — whose top settings nothing else here
  can judge. And `ST.PATCH.10`, that a patch brought over from the reference instrument sounds as it
  did there.
- **Takes in:** two renders of the same note, at the same sample rate. The first is the reference.
- **Gives back:** four things, and the separation between them is the design rather than a
  convenience.
  - **A timbre figure**, in decibels: how differently the energy is distributed across third-octave
    bands, weighted by the reference's loudness in each band as the ear hears it, on the
    A-weighting curve.
  - **The same figure with every band counted equally**, reported beside it so the weighting is
    visible rather than hidden.
  - **A shape figure**, in decibels: how differently the note's amplitude envelope runs over time.
  - **The single worst band and the single worst moment**, so a figure can be followed to a cause.
- **True before it is used:** nothing is assumed of the renders. One shorter than a single
  analysis window is analysed whole, asserted by
  `a_note_shorter_than_one_window_is_analysed_whole`. Renders that cannot be compared are
  refused, as *How it fails* says, rather than given a figure.
- **Guaranteed afterwards:**
  - A render compared with itself reports no difference at all, on both figures. Asserted by
    `a_rendering_compared_with_itself_is_identical_on_both_figures`.
  - The timbre figure and the shape figure measure different faults. Fading one of two identical
    sounds moves the shape figure a long way and barely moves the timbre figure. Asserted by
    `the_tone_figure_and_the_shape_figure_measure_different_faults`. This is why they are two
    numbers and not one: an envelope fault and a timbre fault are different faults, and one number
    would hide which it was.
  - It can fail, which is the property a measure most needs and most easily lacks. A sound
    missing two thirds of its harmonics, and the same tone an octave up, both read plainly apart.
    Asserted by `missing_harmonics_are_found` and `a_sound_an_octave_brighter_is_found`.
  - It agrees where the window-by-window measure disagrees, on two sounds a person would call the
    same. Asserted by `two_trajectories_of_one_character_agree_here_and_disagree_by_window`, which
    builds two broadband sounds from different starting points, no two samples alike. That test is
    the reason this capability exists, and it fails if this measure ever becomes a slower version of
    the other one.
  - The bands cover the audible range and meet exactly, so no energy falls between two of them.
    Asserted by `every_band_meets_the_next_and_the_audible_range_is_covered`.
  - What the ear barely hears counts for little, and what it cannot hear is not compared. A band
    is compared only if it is within sixty decibels of the loudest band as the ear hears it, and it
    counts by its loudness to the ear. Asserted by `a_band_the_ear_cannot_hear_is_not_compared` and
    `a_difference_the_ear_barely_hears_does_not_carry_the_figure`, both seen to fail on the measure
    they replace. A report says which way it counted, and a baseline counted the other way is
    refused — `a_baseline_counted_as_a_meter_reads_is_refused`.
  - It is checked against plain measurements of the same renders — level, brightness and
    noisiness, none computed from it — by `closeness-check`, which reports how closely each rises
    and falls with the timbre figure across a library. The measurements themselves are asserted by
    `each_measure_finds_its_own_difference` and
    `silence_between_partials_is_not_measured_as_purity`.
  - The same two renders always give the same figures.
- **Why the timbre figure is weighted.** Measured: a plain operator with no feedback reads 6.6
  decibels against the reference, and almost all of it came from one band 48 decibels below the
  note itself, where this instrument's very close approximation to a sine leaves its residue. A
  band 48 decibels down beside the fundamental is inaudible. Weighting each band by the reference's
  own energy is the plainest correction available, and the unweighted figure is reported beside it
  so that the correction can be seen rather than trusted. The energy is weighted as the ear hears it
  rather than as a meter reads it, so a strong rumble the ear barely hears does not carry the
  figure.
- It says what it cannot distinguish, and the report prints it. Two sounds with the same
  distribution and different structure; anything inside one third-octave band; whether the two are
  in tune with each other; and phase entirely, which is deliberate, phase being what the reference
  instrument does not reproduce for itself. This is text the command prints, not only a remark in
  this document, so that whoever reads a figure sees the limitation.
- **What it does not settle.** Whether a difference matters is a question for the ear. A good figure
  here means the sound is of the same kind; it does not mean it is the same sound, and it never
  replaces listening to it.
- `which-sound-sounded` names which candidate a recorded note was. It finds each note in a
  recording as the first loud sample after a silence of a fifth of a second, renders every candidate
  patch at that note, and names the one with the smallest timbre figure. It answers which, not how
  close. Finding the notes is asserted by `notes_are_found_where_they_start`, and choosing the
  closest by `the_closest_candidate_is_the_one_named`, both on synthetic tones; that it names the
  right saved patch in a real recording rests on a check against one real recording, not on a test.
- **How it fails:** it refuses, with the reason, where any figure would be arithmetic rather than
  measurement: a figure of 0 dB would read as the two renders being identical, and one of
  thousands of decibels as a fault in the sound, when nothing was compared. It refuses:
  - a render holding a sample that is not a finite number, naming which of the two, asserted by
    `a_render_that_is_not_a_number_is_refused`;
  - a reference that is silent where the two renders overlap, asserted by
    `a_silent_reference_is_refused`;
  - a reference holding nothing but the rounding of its own samples in the bands the ear hears,
    asserted by `a_reference_with_nothing_in_the_audible_bands_is_refused`. A reference with
    nearly all its energy below the audible range is still compared on what lies above it,
    asserted by `a_reference_mostly_below_the_audible_range_is_compared_on_what_is_heard`;
  - renders shorter than one frame of the amplitude envelope, 1,024 samples, asserted by
    `renders_too_short_to_compare_are_refused`.

### CAP.TOOLING.REFERENCE.SWEEP — how close this instrument is across a whole library of patches

- **Aim:** confidence that the instrument can produce every DX7 sound.
- **What it does:** measures every patch in every bank of a library against the reference
  instrument, at several notes each, and reports the distribution together with the patches
  furthest away by name.
- **Serves:** story `ST.PATCH.02` — I play the patches I already own — and `ST.PATCH.10`, that a
  patch brought over from the reference instrument sounds as it did there. This is the whole-library
  half of that story: closeness for whichever patches somebody thought to try is not what it claims.
- **Takes in:** a library of banks, the notes to measure at, how long the key is held, and one
  render of each patch by the reference instrument. That render comes from a program outside this
  project's tree and is therefore supplied to the command rather than depended on. It may also be
  given a baseline, a report an earlier sweep wrote, to be held to.
- **Gives back:** one reading per patch per note, and everything that could not be measured, named.
- **True before it is used:** nothing. A directory holding no banks, a file that is not one, and a
  folder or folder entry that cannot be read are reported rather than assumed away; an unreadable
  folder is named with its cause, asserted by `a_folder_that_cannot_be_read_is_named_not_skipped`.
- **Guaranteed afterwards:**
  - A patch is ranked by its worst note, never by the average of its notes. Asserted by
    `a_sound_is_ranked_by_its_worst_note`. This is the guarantee the capability exists for: a fault
    that appears only at one end of the keyboard is the kind this instrument most needs to find, and
    an average is exactly what hides it.
  - Each patch is named once however many notes it was measured at. Asserted by
    `each_sound_is_named_once`.
  - The same library and the same notes give the same figures, whatever order the machine
    finishes the work in and however many jobs it runs at once. Established by running the same
    sweep on eight and on three threads and comparing the reports, which are identical. Every job
    comes back measured or refused with its reason, in the order of the jobs however they
    finished, asserted by `every_job_is_measured_or_refused_with_its_reason_in_order`, and the
    readings are sorted before anything reads them.
  - A patch that cannot be measured is counted and named, never dropped. Asserted by
    `a_sweep_that_measured_nothing_says_so`. Each patch is measured against the render made for it:
    one whose render was not written is not measured against another's, and two sweeps running at
    once never share a render file. Asserted by
    `a_patch_whose_render_was_not_written_is_refused_not_measured_against_the_last` and
    `two_sweeps_at_once_never_share_a_render_file`.
  - A sweep that measured nothing says so rather than reporting an average of no numbers.
    Asserted by the same test.
  - Given a baseline, a sweep that has drifted further from the reference instrument than the
    allowance permits is refused, and one that has held or improved is not. Asserted by
    `drifting_further_from_the_reference_is_refused_and_improving_is_not` and
    `a_movement_inside_the_allowance_is_reported_but_does_not_refuse`. The refusal names every
    figure that moved the wrong way, with what it was and what it is now; the report lists every
    figure in both directions, because printing only the bad news leaves a reader unable to tell
    "nothing moved" from "the comparison did not run". The allowance itself is a number the tests
    own, not stated here, as this component's tolerances are.
  - A baseline that cannot be read is refused, never treated as nothing to beat. Asserted by
    `a_baseline_that_cannot_be_read_is_refused` and
    `a_baseline_measured_differently_cannot_be_compared`. A guard whose unreadable baseline reads as
    zero passes everything while reporting success, which is worse than having no guard. Only the
    rows under the report's own distribution heading are read, so nothing further down a report can
    be mistaken for one of them. The baseline is read, and refused if it must be, before any patch
    is measured and without writing a report, asserted by
    `a_baseline_from_another_taper_is_refused_before_any_sound_is_measured`.
  - Given a baseline, a sweep that could not measure, at one note or more, a sound the baseline
    measured at every note is refused, naming each such sound, by bank and number, or by its
    folder's path where a folder, or an entry in it, could not be read, even where every figure
    held. Asserted by `a_sound_the_baseline_measured_and_this_sweep_could_not_is_named`, which
    asserts the naming, and `a_sound_the_baseline_measured_and_this_sweep_could_not_refuses_the_sweep`,
    which asserts the refusal. The two are taken to be sweeps of the same library, as every
    comparison here is, and banks are told apart by their file names, so two bank files of one name
    count as one. So that this can be judged, a report names every measurement it could not make,
    asserted by `a_report_names_every_measurement_it_could_not_make`, and a baseline that counts
    more than it names is refused when it is read, asserted by
    `a_baseline_that_does_not_name_all_it_could_not_measure_is_refused`.
  - A report written by a sweep reads back as the figures that wrote it. Asserted by
    `a_report_reads_back_as_the_figures_that_wrote_it`. The comparison is made on the figures as
    published rather than as computed, so that the allowance is spent on real movement rather than
    on rounding.
  - The report carries a distribution of amplitude envelopes as well as of timbre, and the guard
    covers both. A sweep whose timbre is unchanged and whose envelopes move further from the
    reference is refused, asserted by
    `getting_worse_only_in_how_notes_grow_and_fade_is_still_refused`. A guard on timbre alone would
    miss a patch like `WATER GDN`, sound 25 of `ROM2B.syx`, which measured 0.5 decibels in timbre
    and 5.4 in envelope at note 84 (an illustration, measured by `sweep-corpus` on 2026-12-05): the
    right timbre with the wrong movement. Shape is the
    weaker half of the match: 52.1% of measurements within a decibel against 71.2% for timbre. A
    baseline carrying no shape figures remains a usable baseline for timbre, the comparison says in
    the report that shape was not compared, and shape is never passed silently, asserted by
    `an_older_baseline_guards_tone_alone_rather_than_passing_shape_silently`.
- **How it fails:** it does not stop for a bank or a patch. A file that is not a bank, a folder that
  cannot be read, or a patch that cannot be measured is counted and named in the report. It stops
  before measuring anything, writing no report, where no bank is found at all, naming every folder
  it could not read; where the report cannot be written where `--out` says, asserted by
  `a_report_that_cannot_be_written_is_refused_before_any_sound_is_measured`; and, given a
  baseline, where the baseline cannot be read or cannot be compared, being measured with another
  taper, another way of counting the bands or at other settings. After writing its report, a sweep
  given a baseline is refused, with the reasons, if a figure moved further from the reference than
  the allowance or a sound the baseline measured could not be measured, as above.
- **What it does not settle**, and the report prints this rather than leaving it here. Whether any
  patch is good; whether a person would call two renders the same, which the measure has never
  been checked against, so that a figure from a sweep orders patches rather than judging them;
  energy this instrument adds where the reference has little; and anything the reference leaves
  below its floor. The timbre figure weighs each band by the reference's loudness in it, so a band
  only this instrument fills is compared at the reference's floor, a millionth of the weight of the
  reference's loudest band, and moves the figure almost only through the share of the whole it
  takes from the other bands. As an illustration, measured on 2026-12-05 with `compare-character`
  on two-second renders of a 440 Hz sine: a 3 kHz partial 10 dB below it, added, moves the timbre
  figure by 0.4 dB, and the same partial missing moves it by 29.8 dB; the figure that counts every
  band equally counts the added partial in full, 32.3 dB. Asserted by
  `energy_added_where_the_reference_has_none_moves_the_tone_figure_only_by_its_share`. A moment
  too quiet in the reference to be heard beside its loudest is not compared, nor is a band too
  quiet in both renders. The floor is set by the reference render alone, asserted by
  `the_reference_alone_decides_which_bands_are_compared` and
  `the_reference_alone_decides_which_moments_are_compared`, so this instrument cannot improve a
  figure by leaving part of its sound out, and a figure says nothing about how either sounds below
  it.
- **What it is for.** It ranks where the differences are, so that work goes there. How many patches
  use a parameter says nothing about how far wrong ignoring it makes a patch: Transpose was second
  by share of patches using it, and ignoring it moved one patch by 49.5 decibels.

## What it depends on

- `CAP.PATCH.IMPORT`, from `CMP.PATCH`, for reading the reference instrument's banks of patches;
  `CAP.PATCH.LOAD`, for reading a saved patch to render; and `CAP.PATCH.GATHER`, for finding the
  banks under a folder a sweep is given, in the order an import of the same folder reads them.
- `CAP.IO.PLAY`, from `CMP.IO`, for rendering the same patch here: it is played through the
  instrument's own player, so that what is measured is what plays.
- `CAP.ENGINE.RENDER.BLOCK` and `CAP.ENGINE.RENDER.SETTINGS`, from `CMP.ENGINE.RENDER`, and
  `CAP.ENGINE.WAVE.PREPARE`, from `CMP.ENGINE.WAVE`, for the oversampling setting a render is made
  at, and for calibration, which renders a voice built from nothing rather than a patch.
- `CAP.TOOLING.ANALYSIS.SPECTRUM`, from `CMP.TOOLING.ANALYSIS`, for the spectrum of both renders. It
  is another component's capability, so it is listed.
- Nothing outside this project's tree. The reference instrument's renders are produced by a
  program outside it and are given to each command as files, which is why the reference instrument
  is not a dependency of anything here.

## Wiring, in a form a program can read

```toml
component = "CMP.TOOLING.REFERENCE"
provides = [
    "CAP.TOOLING.REFERENCE.COMPARE",
    "CAP.TOOLING.REFERENCE.CHARACTER",
    # The aim is confidence that this instrument can produce every sound the reference can, which
    # no figure covering a handful of hand-chosen patches can establish.
    "CAP.TOOLING.REFERENCE.SWEEP",
]

[consumes]
# Comparing this instrument with the reference means rendering the same patch here, through the
# player, or for calibration a voice built from nothing, which needs a waveform prepared, a setting
# chosen and blocks produced; reading the other instrument's patches; and measuring the spectrum of
# both.
"CAP.TOOLING.REFERENCE.COMPARE" = [
    "CAP.PATCH.IMPORT",
    "CAP.IO.PLAY",
    "CAP.ENGINE.RENDER.BLOCK",
    "CAP.ENGINE.RENDER.SETTINGS",
    "CAP.ENGINE.WAVE.PREPARE",
    "CAP.TOOLING.ANALYSIS.SPECTRUM",
]
# CAP.TOOLING.REFERENCE.CHARACTER is claimed by three commands. `compare-character` takes two audio
# files and needs only the spectrum; `compare-spectra` renders this instrument's side itself and so
# reaches the importer, the player and the oversampling settings as well; `which-sound-sounded` loads
# saved patches to render. The list is the union of what they need from outside this component.
"CAP.TOOLING.REFERENCE.CHARACTER" = [
    "CAP.PATCH.IMPORT",
    "CAP.PATCH.LOAD",
    "CAP.IO.PLAY",
    "CAP.ENGINE.RENDER.SETTINGS",
    "CAP.TOOLING.ANALYSIS.SPECTRUM",
]
# Sweeping a whole library means finding every bank in it, reading every patch in each and
# rendering each one here, through the player, and the report names the window its spectra were
# measured under. Its use of CAP.TOOLING.REFERENCE.CHARACTER, which does the scoring, is
# deliberately not listed: that capability belongs to this same component, and internal structure
# is not modelled as a dependency. The reference instrument's own render is produced by a program
# outside this project's tree, which is why it is given as an argument and is not a dependency of
# anything.
"CAP.TOOLING.REFERENCE.SWEEP" = [
    "CAP.PATCH.GATHER",
    "CAP.PATCH.IMPORT",
    "CAP.IO.PLAY",
    "CAP.TOOLING.ANALYSIS.SPECTRUM",
]

# ST.PATCH.02's criterion 8 asks whether a loaded patch is recognisably the patch it is named for.
# No engine capability can deliver that; what these deliver is everything short of the ear, which is
# what makes the criterion arguable at all. ST.PATCH.10 is the other half: that a patch brought over
# from the reference instrument sounds as it did there.
[stories]
"CAP.TOOLING.REFERENCE.COMPARE" = ["ST.PATCH.02", "ST.PATCH.10"]
"CAP.TOOLING.REFERENCE.CHARACTER" = ["ST.PATCH.02", "ST.TONE.05", "ST.PATCH.10"]
# Same reasoning as CAP.TOOLING.REFERENCE.COMPARE above, across a whole library rather than for
# whichever patches somebody thought to try.
"CAP.TOOLING.REFERENCE.SWEEP" = ["ST.PATCH.02", "ST.PATCH.10"]
```

## How it will be tested

The rules `CMP.TOOLING` sets for testing all its parts apply here, including where the numbers the
guarantees above depend on are kept.

| Test | What it establishes |
|---|---|
| `a_sound_is_ranked_by_its_worst_note` | A sweep ranks a patch by its worst note, so a fault at one end of the keyboard is not averaged away |
| `each_sound_is_named_once` | A patch measured at three notes is one patch in the ranking, not three |
| `a_share_of_the_distribution_reads_off_it` | The distribution comes back sorted, and a median or a ninth decile reads off it |
| `what_falls_within_a_bound_is_counted` | How many readings fall within a bound is counted, at or below rather than below |
| `a_sweep_that_measured_nothing_says_so` | A sweep with no readings reports that, rather than an average of no numbers |
| `the_same_rendering_always_measures_the_same` | The same two renders always give the same figures, bit for bit — the guarantee `CAP.TOOLING.REFERENCE.COMPARE` states |
| `twice_as_loud_is_the_same_shape` | Level is never compared: the same sound at twice the gain measures the same brightness, the same partial count and the same crest factor |
| `a_rendering_too_short_to_measure_is_refused` | A render shorter than the measurement window produces a refusal saying how many samples are needed, not a figure |
| `a_file_that_is_not_a_rendering_is_refused` | A file with no sample data, and one that stops before its samples do, are both refused by name |
| `the_reference_alone_decides_which_windows_are_scored` | One reference compared against two renders of ours, one ending far sooner, gives the identical measured fraction and scored-window count, so a before-and-after measures the same thing |
| `sounding_on_after_the_reference_has_stopped_is_counted` | Two renders that stop together report nothing sounding alone; one that rings on after the reference has stopped is counted |
| `the_reference_alone_decides_which_bands_are_compared` | A band the reference has is never dropped from the comparison because of what this instrument does, and the reference's own level in it does not move |
| `a_report_reads_back_as_the_figures_that_wrote_it` | A sweep's own report, read back, recovers the figures that wrote it, which is what makes a baseline from an earlier day comparable at all |
| `a_report_is_written_in_the_form_a_later_sweep_reads` | The lines a later sweep reads (the count, the settings, taper and hearing lines, both distribution headings, both tables' columns and rows, the unmeasured table and "all of it") are pinned as text, so a change made to the writer and the reader together, which the round trip cannot see, fails rather than turning every earlier report into one that cannot be read |
| `a_baseline_that_cannot_be_read_is_refused` | A document that is not a sweep report, one missing a row, and a row that is not a number are each refused rather than read as nothing to beat |
| `a_baseline_measured_differently_cannot_be_compared` | A baseline taken at other notes, another release time, another render length or another velocity than the sweep is refused, naming the difference; one that does not record its settings, or records them in a form that cannot be read, is refused; the same notes listed in another order are the same settings. Every row is found by its label, so a baseline missing a row, or with a share counted within another bound, is refused naming the row, and one with its rows in another order is compared row by row; the comparison itself refuses two sets of figures whose rows differ in number, label or order, so it never compares position by position |
| `drifting_further_from_the_reference_is_refused_and_improving_is_not` | Both directions: a sweep no further away than its baseline is accepted, an improvement is reported as one, and a sweep that has drifted is refused with the figure named |
| `a_movement_inside_the_allowance_is_reported_but_does_not_refuse` | A movement of one printed step is reported and allowed; two steps is refused. Without the second half the first would pass for a guard that never refuses a share at all |
| `every_job_is_measured_or_refused_with_its_reason_in_order` | Every job of a sweep run on five threads comes back measured or refused with its reason, in the order of the jobs, in whatever order they finished |
| `a_folder_that_cannot_be_read_is_named_not_skipped` | A folder that cannot be read, and a path with nothing at it, are each named with the reason rather than leaving the library smaller without a word |
| `a_baseline_from_another_taper_is_refused_before_any_sound_is_measured` | A baseline measured under another taper is refused before the reference renderer is run once, and no report is written |
| `a_report_that_cannot_be_written_is_refused_before_any_sound_is_measured` | A report that cannot be written where `--out` says is refused before any sound is measured, rather than after the sweep it would have reported |
| `a_baseline_taken_at_other_settings_is_refused_before_any_sound_is_measured` | Through the program: a baseline taken at other notes, release time, render length and velocity is refused before the reference renderer is run once, naming each difference, and no report is written |
| `a_sound_the_baseline_measured_and_this_sweep_could_not_is_named` | A sound measured in the baseline and refused now is named, and one refused in both is not |
| `a_sound_the_baseline_measured_and_this_sweep_could_not_refuses_the_sweep` | Through the program: a sweep that could not measure a sound its baseline measured is refused, even where every figure held |
| `a_report_names_every_measurement_it_could_not_make` | A report naming fifty refused sounds reads back as fifty, so no refusal is left out of what a later sweep is held to |
| `a_baseline_that_does_not_name_all_it_could_not_measure_is_refused` | A baseline that counts more refusals than it names is refused when read, because a guard against it would miss the ones it does not name |
| `the_allowances_are_what_they_are_recorded_as` | The two allowances are pinned, so changing either is a deliberate act with a failing test in front of it |
| `getting_worse_only_in_how_notes_grow_and_fade_is_still_refused` | Identical timbre figures with every envelope further from the reference must still refuse the sweep, the case `WATER GDN` shows is possible |
| `an_older_baseline_guards_tone_alone_rather_than_passing_shape_silently` | A baseline without shape figures guards timbre alone, reports no shape movement, and says so rather than reading its own silence as agreement |

**What stands in for what no machine can judge.** Whether a difference matters is a question for
the ear, and each capability above says so in its report. Nothing here replaces listening.

## What is deliberately not here

- **Judging whether a figure is good.** `CMP.TOOLING` rules this out for all of its parts. Whether
  a patch is close enough is decided by listening to it.
- **The reference instrument.** It is a separate program outside `crates/`, for the reason under
  *What it is*.
- **How a spectrum is computed.** That is `CAP.TOOLING.ANALYSIS.SPECTRUM`, which every capability
  here builds on.
