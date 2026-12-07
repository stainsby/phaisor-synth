> Written from `docs/templates/specification.template.md`.

# CMP.PATCH — a whole instrument setting, saved and loaded

- **Identifier:** `CMP.PATCH`
- **Parent:** `CMP.PHAISOR`
- **Sub-components:** none
- **User-facing:** no. A person sees a list of saved patches and buttons to save and load, but that is
  `CMP.UI`, which cites this one. This component owns what a patch is when it is not being played, and
  the file it is stored in.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 29, 2026-12-07, a HOME file holding only the start of HOME's own contents is written again rather than moved into MY SOUNDS, a directory whose name is not valid UTF-8 is not offered as a bank, and an import into a bank that cannot be read is refused before anything is written, unless replacing is asked for; edition 28, 2026-12-05, the patch file format is contents version 1, the only version read; edition 27, a field present in a patch file but not a value the instrument can use is refused rather than read as its default, and the guarantees name the tests as they now stand; 2026-12-02, HOME's presets carry the keys of the current contents version, renamed by the program, every value unaltered, and every save, rename and removal a player makes survives a power cut once it has returned, and an import once it has finished; additions of 2026-11-21, 2026-11-28 and 2026-11-29; edition 26, 2026-11-14, HOME loses nothing put into it by hand and asks nothing; edition 25, the same day, replacing a patch always asks first, and no bank is ever replaced wholesale |
| Implemented | complete, in `crates/patch/` |
| Tested | complete |

**Current edition:** 29

## What it is

A patch is everything that decides what the instrument sounds like: each of the six operators'
waveform settings, frequency ratio, envelope and level; which operators modulate which; and which are
carriers. It is the whole setting, not a part of it: loading a patch gives back the sound exactly,
with nothing left over from what was there before.

A collection is a set of patches kept together as one thing, so that a player's experiments move
between machines as a unit rather than as scattered files.

This component keeps the patches a player makes, and it is also how DX7 patches are imported.

## What drives it

Called on demand, by the interface, when a person saves or loads. Nothing here runs of its own accord,
and nothing here runs on the audio thread.

## Constraints it must hold under

- **Loading later.** A patch saved today must load tomorrow, or say plainly why not. This is the whole
  value of the component, and every decision below is made against it.
- **Not on the audio thread.** It may allocate memory and read files freely, unlike almost everything
  else in this project. Saving or loading while notes are sounding is the interface's problem, not
  this component's.
- **Text format.** The file is YAML, so that a person can open a saved patch, see what it is, and
  repair a damaged one by hand rather than throw it away.
- **Charter:** saving a patch and loading it back unchanged, and keeping banks of patches, are named in
  item 5 of the charter's Success list. The files stay on the player's own machine; nothing here
  publishes them.

## Capabilities it owns

### CAP.PATCH.SAVE — write a patch to a file

- **What it does:** writes a complete instrument setting to a file as readable text, under a name a
  person chose.
- **Serves:** story `ST.PATCH.01` — saving and loading patches.
- **Takes in:** the setting to save — every operator's waveform settings, frequency ratio, envelope and
  level, the connections between operators, and which are carriers — and where to write it.
- **Gives back:** nothing, or a refusal saying what could not be written and why.
- **True before it is used:** the setting is one the engine would accept; the place to write is one
  this program may write to.
- **Guaranteed afterwards:** what was written can be read back by `CAP.PATCH.LOAD` and gives a setting
  that produces bit-for-bit identical samples, asserted by `a_saved_sound_loads_back_identical`. The
  file carries the version of what a patch contains, so a later version can tell what it is reading.
  Writing is all-or-nothing: an interrupted save leaves either the previous file or no file, never half
  of one, asserted for a save over a patch that fails part-way by
  `a_replacing_save_that_fails_part_way_leaves_the_patch_as_it_was`, and for a failed save beside one
  by `a_failed_save_beside_a_patch_leaves_it_as_it_was`.
  - This holds across a power cut, and a save that has returned survives one. The file's data is
    flushed to the disk before the file is put under its name, and the folder it is in once it is
    there. Asserted by `a_save_flushes_its_data_before_it_takes_its_name_and_the_bank_after`, which
    watches the flushes a save makes, in order, with what the folder held at each, and has the disk
    refuse the first flush and asserts that the save is refused and leaves nothing.
  - It never writes over a patch already there unless replacing is asked for. The ordinary save
    refuses a file that is there and leaves it byte for byte as it was; only the replacing save
    writes over one. Replacing a patch always asks first: the asking is
    `CMP.UI.LIBRARY`'s, and this is what ensures that no route which did not ask can replace a
    patch. Asserted by `saving_never_writes_over_a_patch_unless_replacing_is_asked_for`. Of two
    saves of one new name at the same moment, as two instruments open on one patch directory can
    make, one succeeds and the other is refused, asserted by
    `two_saves_of_one_new_name_at_once_never_both_succeed`; the file each writes beside the target
    first is its own and never another writer's, asserted by
    `a_file_written_beside_another_never_shares_a_writer_s_file`. The callers that replace are the
    screen once the person has chosen Replace, an import asked to replace, and two that keep files
    of their own rather than a person's patches: the remembered patch of each side of the split, and
    HOME's source files regenerated from their designs.
- **How it fails:** a place it cannot write to is refused with the reason, in words naming the file. A
  patch already there, where replacing was not asked for, is refused naming the file and is left alone.
  It never partially writes over an existing patch. A flush the disk refuses is refused in the same
  words as a write; where it is the last, of the folder, the patch is in place and may not survive a
  power cut.

### CAP.PATCH.LOAD — read a patch back

- **What it does:** reads a file written by `CAP.PATCH.SAVE` and gives back the setting it holds.
- **Serves:** stories `ST.PATCH.01` and `ST.TONE.09`, the second for criteria 4 and 5 — oscillator
  key sync survives a save and a reload, and a file that does not name the setting loads with it on.
- **Takes in:** where to read from.
- **Gives back:** the setting, or a refusal saying what is wrong with the file.
- **True before it is used:** nothing. Anything at all may be offered to it, including a file that is
  not a patch.
- **Guaranteed afterwards:**
  - A patch written by this version loads back exactly, asserted by
    `a_saved_sound_loads_back_identical`.
  - A file naming a contents version this version does not read is refused, naming both versions:
    the file's, and the ones this version reads. It is never loaded silently wrong, and never
    called newer, whatever its number. Asserted by
    `a_patch_in_a_format_this_version_does_not_read_is_refused`. This and the rule below are the
    criterion `ST.PATCH.01` names as the one that destroys trust in saving at all.
  - Every field follows one rule: a field a file leaves out loads at its stated default; present but
    not a value the instrument can use, the file is refused, naming the field. No field is read as
    its default because its value was unusable. The defaults are asserted, field by field, by the
    tests in `crates/patch/src/tests/absent.rs`; the refusals by
    `rubbish_is_refused_in_plain_words`, whose cases include a switch that is neither true nor
    false, a detune that is not a whole number in range and an operator number outside one to six.
  - A patch's own name survives a save and a reload, whatever characters it holds, asserted by
    `a_name_a_file_name_cannot_hold_survives_a_save_and_a_reload`, which uses names a file name cannot
    carry — a slash, a colon, a quotation mark — because an ordinary name also survives as a file name,
    and a test using one would pass whether or not anything worked. A file that carries no name of its
    own takes its file's name. `ST.PATCH.01`.
  - Oscillator key sync survives a save and a reload, asserted by
    `osc_key_sync_is_saved_and_reloaded`, and a file that does not name it loads with it on, asserted
    by `a_patch_with_no_osc_key_sync_named_loads_with_it_on`. It is written only where it is off.
    `ST.TONE.09`, criteria 4 and 5.
  - Each operator's two waveform switches, Invert and Reverse, survive a save and a reload, and each is
    written only where it is on, so a patch with both off writes what it always wrote; a switch that is
    neither on nor off is refused, naming it. Asserted by `the_waveform_switches_are_saved_and_reloaded`,
    and by `a_saved_sound_loads_back_identical`, whose patch carries every combination of the two across
    its operators.
  - Both All Ops switches are saved and reloaded: each operator's own pitch envelope, written only
    where the operators do not share one, and the link between the operators' envelopes, written only
    where it is on — asserted by `both_all_ops_switches_survive_a_save_and_a_reload`. A file that
    names neither loads with the operators sharing one pitch envelope and their envelopes unlinked,
    and a patch with neither switch set writes neither line — asserted by
    `a_patch_naming_neither_all_ops_switch_loads_with_one_shared_pitch_envelope`.
  - The Keyboard scaling group's All Ops switch is saved and reloaded, written as
    `keyboard scaling linked: true` only where it is on; a file that does not name it loads with it off
    — asserted by `the_keyboard_scaling_link_is_saved_and_loaded`.
  - An operator's Level, Modulation and Feedback are written as they are at maximum velocity, which
    is where Vel sens leaves them, since it only reduces level.
  - A feedback loop from one operator into another, as in DX7 algorithms 4 and 6 and any routing
    edited from them, is saved and reloaded: written as `feedback loop: [4, 6]`, the operator it is
    taken from and the operator it returns into, only where the algorithm has one. A file that does
    not name one has none. Asserted by
    `a_feedback_loop_through_several_operators_survives_the_round_trip`; a loop that no ready-made
    algorithm has is refused, naming it, asserted by `a_feedback_loop_no_algorithm_has_is_refused`.
  - An operator's keyboard level scaling is written wherever it holds anything a reader cannot work
    out, so a voice whose depths are 0 keeps its break point and curves, which are heard as soon as a
    depth is raised, and its headroom. A file that omits it reads as no scaling with the headroom
    that follows from Level and Vel sens; the screen sets that headroom on every operator as a patch
    loads, whatever the file holds. Asserted by
    `keyboard_level_scaling_without_depth_survives_the_round_trip` and
    `no_keyboard_level_scaling_is_not_written_at_all`.
  - Every key is the standard term: `carriers`, `oscillator key sync`, an `lfo` block of `rate`,
    `delay`, `pitch modulation depth`, `amplitude modulation depth`, `pitch modulation sensitivity`,
    `waveform` and `key sync`, and on each operator `modulation index`, `rates`, `velocity
    sensitivity` and a `keyboard level scaling` block of `break point`, `left depth`, `right depth`,
    `left curve`, `right curve` and `headroom`.
  - How a patch is written: its four waveform numbers as the patch holds them, each switch where it
    is on, and the dial positions as positions on the narrowed dials. A patch edited on the narrowed
    dials holds four numbers on them; a patch opened and saved without its waveform being touched
    keeps the four numbers it had, so opening and saving never changes a patch.
  - Anything that is not a patch is refused in plain words, asserted by
    `rubbish_is_refused_in_plain_words`, which offers damaged, truncated and unrelated files.
  - A refusal changes nothing. Whatever the instrument was set to before is what it is set to after.
- **How it fails:** by refusing, always with the reason and the file named. It does not fail in any
  other way: no input can make it stop or produce a setting it cannot describe.

### CAP.PATCH.IMPORT — read a DX7 voice

- **What it does:** reads a bank of thirty-two voices made for the reference instrument this one
  follows, and turns one of them into a setting of this instrument.
- **Serves:** story `ST.PATCH.02` — importing and playing DX7 banks; `ST.TONE.09` criterion 6, that
  an imported patch takes oscillator key sync from the voice rather than from a default;
  `ST.PATCH.10`, that an imported DX7 patch sounds as it did on the DX7; and `ST.SCREEN.04`
  criterion 2, that a value read off the screen and typed back gives exactly the setting, which
  holds for an imported patch because it arrives on the screen's steps.
- **Takes in:** the bank, as the bytes of the file, and which of its thirty-two voices is wanted.
- **Gives back:** the setting, together with a plain statement of what could not be honoured; or a
  refusal saying what is wrong with the file.
- **True before it is used:** nothing. Any file at all may be offered, including one that is not a
  bank.
- **Guaranteed afterwards:**
  - What it cannot honour, it names. A voice is never imported silently wrong: the parameters this
    instrument has no equivalent for are reported for that particular voice, not in general terms.
    This is `ST.PATCH.02`'s criterion 3, and it is the guarantee the capability exists for: a patch that
    loads quietly and plays wrong is worse than one that is refused.
  - A fixed-frequency operator is read at the frequency it names, and is not refused — asserted by
    `a_fixed_pitch_operator_is_read_at_the_pitch_it_names`.
  - The routing is faithful: the thirty-two algorithms are checked against their source document
    routing by routing, asserted by `an_imported_sound_is_wired_as_its_algorithm_is_wired`.
  - Oscillator key sync is read from the voice, asserted by
    `an_imported_sound_reads_its_osc_key_sync` on built banks holding both states beside every
    feedback setting, and by `an_imported_sound_in_the_dx7_collection_reads_its_osc_key_sync` over a
    collection of 1,312 voices, where it finds both: 897 on and 415 off. The bit is byte 111 bit 3 of
    a packed voice. `ST.TONE.09`, criterion 6.
  - The frequencies are faithful, and an operator's output level follows the reference instrument's
    own scale rather than a linear one, a difference of 45 decibels at the quiet end. The bound is the
    one asserted by `loudness_follows_the_reference_scale`, and the level tables the engine and the
    importer hold cannot drift apart because `the_two_level_tables_agree` fails if they do.
  - All eight feedback settings are reachable.
  - Each operator's Level, Modulation and Feedback are raised by what its Vel sens added at maximum
    velocity, because Vel sens only reduces level. The reference
    instrument stores them as a firm strike plays them and adds level above that, up to about 5.3 dB
    at Vel sens 7; this instrument stores them at maximum velocity, so a patch plays as the
    reference plays it at every velocity. The headroom above each operator for keyboard level
    scaling is the reference's own, computed before velocity is added as that instrument does, so an
    operator at full output with keyboard level scaling that would raise it is raised no further
    than on the reference. At every velocity from 1 to 127, every operator is within the steps below
    of the same operator played by the reference's own velocity rule, asserted on a built bank whose
    settings cover every parameter's range by
    `an_imported_operator_plays_as_the_dx7_played_it_at_every_velocity`,
    and over every voice of a DX7 bank collection by
    `an_imported_operator_from_the_dx7_collection_plays_as_the_dx7_played_it_at_every_velocity`;
    rendered, the
    factory bank at four velocities and three keys is within the bounds asserted by
    `every_factory_sound_of_the_dx7_collection_plays_as_the_dx7s_velocity_rule_plays_it`, and
    patches raised by keyboard level scaling by
    `an_operator_raised_across_the_keyboard_stops_at_the_dx7s_ceiling` on a voice built for it and
    by `an_operator_of_the_dx7_collection_raised_across_the_keyboard_stops_at_the_dx7s_ceiling` on
    a factory voice, all in `CMP.TOOLING`'s test directory. Not bit for bit: each figure is held on a
    step from the reference's own figure, on both sides, so the two can differ by a step; and a chaotic
    feedback loop turns a difference in the last place into a different waveform, which is why the
    rendered comparison is of level, timbre and envelope shape.
  - An imported patch arrives on the steps the screen reads it to. A ratio is held on the screen's
    coarse step times a fine multiplier to five places; a fixed frequency to six significant figures; a
    Modulation and a Feedback to four places, each moved by at most half of one; an operator's Level to
    a step the Level dial reads — a tenth of a decibel of the reference's full output level, up to the
    loudest an operator can be — which moves it by no more than 0.05 dB from the reference's figure,
    asserted over all hundred of the reference's output levels at every Vel sens by
    `an_imported_level_moves_by_no_more_than_a_twentieth_of_a_decibel`; and every operator plays the
    most sine-like waveform the four waveform dials can describe. What this costs the patch is bounded:
    a frequency moves by no more than the bound asserted by
    `an_imported_pitch_moves_by_no_more_than_its_bound`, over every setting the reference can hold,
    and by `an_imported_pitch_from_the_dx7_collection_moves_by_no_more_than_its_bound` over every
    voice of a bank collection; and a shape control by no more than the bound asserted by
    `an_imported_shape_moves_by_no_more_than_its_bound`, and over a bank collection by
    `an_imported_shape_from_the_dx7_collection_is_the_sine_on_the_dials`; all in
    `crates/patch/src/reading/tests.rs`. The tests that read a bank collection need one, named by the
    environment variable `PHAISOR_DX7_COLLECTION`, which the project does not supply, and are run on
    their own (`README.md`, "Running the tests").
    That the steps are the screen's is asserted by
    `every_pitch_the_reference_instrument_can_hold_types_back_exactly` and
    `an_imported_shape_is_the_opening_shape_on_the_dials`, in `crates/ui/src/run/typed_back.rs`.
  - How closely an operator's modulation of another, and its feedback, match the reference is measured
    evidence and not a bound this component can assert. The figures are in
    `docs/reference/dx7-comparison.md`: the modulation figures measured across all hundred settings,
    and the two feedback figures marked stale there rather than re-taken, because they predate the
    correction below and have not been measured since. No test owns them, for a stated reason:
    measuring them needs the reference renderer, which is deliberately not part of this project's
    build; it is another project's program, fetched and built outside the tree. A test here could only
    re-assert a number typed from that measurement, which would restate a figure rather than measure
    anything.
  - The same bank and voice always give the same setting, which is the repeatability rule the rest of
    this project holds to.
  - Anything that is not a bank is refused in plain words, and a refusal changes nothing about what
    the instrument was already set to.
- **How it fails:** by refusing, always with the reason. It does not fail in any other way.

**How a feedback setting is read.** The loop gain is two to the power of the setting minus eight,
which follows from both instruments measuring phase in cycles, multiplied by the feedback operator's
own output level. The second factor is part of what the setting means, not a refinement: the
reference instrument computes one gain-scaled value per operator and passes the same number both to
whatever that operator modulates and to its own feedback path, so an operator's output level is inside
its loop gain. Without it, patches whose feedback operator is below full output render up to 3.7
octaves too bright. Two tests own the behaviour:
`a_feedback_operators_own_output_level_is_part_of_its_loop_gain` asserts the relationship, and
`every_feedback_setting_is_reachable_and_a_silent_operator_feeds_back_nothing` asserts that all eight
settings stay distinct and increasing and that an operator with no output feeds back nothing.

**What is not reproduced sample for sample.** At the settings whose loop never settles the sound is
chaotic by design: its character is reproduced and its exact samples are not. The loop is still
deterministic. A loop started from silence and the same loop started from a deliberate disturbance
converge to a difference of exactly zero, at six frequencies and four gains — the loop forgets how the
note began — so the reference's top settings are reproducible in principle. What is true is that above
the limit the output is not a function of the operator's phase: the same point of the cycle gives
different values on different cycles, which is why no value computed from the moment alone can
produce it. `docs/overview/what-feedback-is-and-why-it-is-different.md` carries the derivation and the
measurements, and the importer says what it could not honour rather than leaving a reader to assume
the samples match.

**What it reads: every parameter of a DX7 voice.** The catalogue is
`docs/reference/dx7-parameter-coverage.md`; the count is not repeated here, because a count in two
places goes stale in one of them. Oscillator key sync is read, from byte 111 bit 3, but the
reference renderer does not implement it, so no comparison against the reference covers it.

### CAP.PATCH.GATHER — the banks under the places you were given

- **What it does:** turns a list of places a person named into the list of bank files an import should
  read, and says what it passed over and why.
- **Why it is a capability rather than a few lines inside the command.** It can be answered without
  writing anything, so it can be tested against a real directory tree with nothing at stake, which is
  where the surprises are. A directory of cartridges holds `.LIB`, `.VBk` and `.mid` files beside the
  banks; the same file can be reached both by being named and by being under a named directory; and
  the order it settles on decides the names an import writes, so it has to be fixed rather than
  whatever the operating system happened to return.
- **Serves:** `ST.PATCH.02` — importing and playing DX7 banks. Its person has a collection rather than
  a file, and pointing at the collection is what this makes possible.
- **Takes in:** the places, each of which is meant to be a file or a directory.
- **Gives back:** the bank files to read, in a fixed order, each saying whether the person named it or
  it was found; and separately, everything passed over, each with the reason in words a person reads.
- **True before it is used:** nothing. Every place is judged when it is looked at, and a place that is
  not there is an answer rather than a fault.
- **Guaranteed afterwards:**
  - A directory is searched to its full depth, not only its top level. Asserted by
    `a_bank_nested_three_deep_is_found`.
  - From a directory, a file whose name ends in `.syx`, in any case, is taken and nothing else is.
    Asserted by `only_the_bank_files_are_taken_from_a_directory`, which offers `.LIB`, `.mid` and `.VBk`
    files of the kind a real collection of DX7 banks holds.
  - A file the person named is taken whatever it is called, because naming it is their claim that it
    is a bank. Asserted by `a_named_file_is_taken_whatever_it_is_called`.
  - The same file reached two ways is read once. Asserted by
    `a_file_named_and_also_found_under_a_directory_is_read_once`.
  - The order does not vary between runs. Asserted by `the_same_sources_give_the_same_order_every_time`.
    Without this the names an import writes would depend on the order a directory listing happened to
    come back in, and the guarantee that two runs write the same patches would be false.
  - A place that is not there, or that cannot be read, is passed over with the reason and does not stop
    the others. Asserted by `a_place_that_is_not_there_is_named_and_the_rest_go_ahead`.
- **How it fails:** it does not. Every place produces either banks or a stated reason.

### CAP.PATCH.ADOPT — a whole bank becomes patches you can play

- **What it does:** reads a bank made for the reference instrument and writes its voices where this
  instrument looks for patches, so that a person can play them.
- **Why it is a capability and not a line in the importer.** `CAP.PATCH.IMPORT` turns one voice into a
  setting; nothing else writes an imported patch anywhere the instrument can open it.
- **Serves:** `ST.PATCH.02` — importing and playing DX7 banks; and `ST.PATCH.15` — importing a DX7
  bank from the instrument's screen. `ST.PATCH.02`'s criteria 1 and 2 are this capability's alone:
  without it a person can see a bank's names only in a measurement command's output, and can play none
  of them.
- **Takes in:** one or more banks, worked out from the sources by `CAP.PATCH.GATHER`; where to write
  the patches; optionally one voice number rather than all thirty-two, which then means that voice of
  every bank; and whether an existing patch of the same name may be replaced.
- **Gives back:** what happened to each voice asked for, in bank order: either the name it will appear
  under, with what could not be honoured about it — how many things, and what each of them is in the
  words a person reads — or the reason it was refused. A count alone does not answer the story:
  `ST.PATCH.02` asks the instrument to name every parameter of a voice it could not honour.
- **Grouping.** Those items are grouped for a person by this capability, not by the command that
  prints them. The same handful of items recurs across a whole bank, so what a reader needs is each
  item once with every patch it affects named beside it, rather than thirty-two copies of five
  sentences. That grouping lives here — `shared_across` and `affected_in_words` — because inside the
  printing command it could not be tested; and a single-voice import never claims that its items
  affect every patch in the bank. Asserted by
  `a_single_sound_import_never_claims_to_speak_for_the_bank` and
  `every_item_is_gathered_once_with_the_sounds_it_affects`.

  Across many banks the same grouping runs a second time, over the banks. Each item appears once with
  how many patches carry it and which banks they are in, because naming all of them for a tree of
  several hundred banks is tens of thousands of names and nobody reads them. Which patches in one bank
  lost what is had by importing that bank on its own, and the report says so. This is a real narrowing
  of what a person is told for a large import, and it is recorded as one. Asserted by
  `an_item_across_banks_names_every_bank_it_appears_in`.
- **True before it is used:** nothing. A file that is not a bank is refused, and a voice number outside
  the thirty-two is refused.
- **Guaranteed afterwards:**
  - Every patch written is one the instrument can open. Asserted by
    `every_sound_written_is_one_the_instrument_can_load`, which loads each written file back through
    `CAP.PATCH.LOAD` itself rather than through a copy of its rules written for the test.
  - A voice that cannot be imported does not stop the others, and no well-formed voice is refused. A
    fixed-frequency operator, found in about one in sixteen factory voices and a third of the voices in
    one large collection, is read rather than refused. Every remaining fault is about the file
    rather than about what is in it, so a valid bank yields all thirty-two of its patches. Asserted by
    `every_sound_in_a_bank_is_written_including_the_ones_once_refused`. The machinery for reporting a
    refusal is kept, because the next thing this importer cannot read will need it; what that test pins
    is that it is not being used.
  - Two voices sharing a name become two patches. A bank does repeat names, and the second replacing
    the first would lose one of the thirty-two with nothing said. Asserted by
    `two_sounds_with_the_same_name_both_survive`.
  - Nothing already there is replaced unless replacing was asked for. Asserted by
    `a_second_import_does_not_quietly_replace_the_first` and `asking_to_replace_replaces`. A command
    that can quietly replace something a person made is one they cannot run twice with confidence.
  - Asking to replace never lets one bank of the same import write over another's patches. Replacing
    means "you may write over what was already here", not "later banks may write over earlier ones".
    Asserted by `replacing_never_lets_one_bank_overwrite_another_in_the_same_import`, and that replacing
    still does what it is for by `replacing_still_writes_over_what_was_already_there`. Without this
    rule, importing a collection of 41 DX7 banks (1,312 patches) would report all 1,312 written and
    leave 1,206 files, because a `BRASS 1` in the fortieth bank would write over the one from the
    second.
  - What could not be honoured is counted from each voice's own bytes and reported per patch, not as a
    general statement about DX7 patches. Asserted by `what_was_not_honoured_is_counted_and_reported`.
  - A file that is not a bank at all is refused before anything is written, so it cannot leave a
    directory half full of patches. This is checked for every named source before the first one is
    imported, not one bank at a time, so a mistyped fourth file name cannot leave the first three
    imported and the rest not. Asserted by
    `a_named_file_that_is_not_a_bank_stops_the_whole_import_before_anything_is_written`.
  - A file found by searching a directory that is not a bank is passed over and named, and the others go
    ahead. This differs from the rule above on purpose: naming a file is a claim that it is a bank, and
    finding one under a directory is not. Asserted by
    `a_stray_file_in_a_directory_is_passed_over_and_the_rest_are_imported`.
  - Names are kept unique across the whole import, so a name recurring in four hundred banks gives four
    hundred patches rather than a few and a great many refusals. Asserted by
    `a_name_in_two_banks_of_one_import_gives_two_sounds`, which imports seventy banks sharing one name.
  - The same import run twice into a clean directory writes the same patches under the same names. The
    order banks are imported in is fixed by `CAP.PATCH.GATHER`, and the names depend on that order.
    Asserted by `importing_a_directory_twice_writes_the_same_names_in_the_same_order`.
  - An import that has returned survives a power cut. Every patch it wrote is flushed to the disk
    once, at its end, and then the bank's folder, rather than as each is written, which for a large
    collection would cost seconds. A power cut during an import can leave the patches written so far
    empty or partly written, and the bank's list then reports each as a file it cannot read. A patch
    the disk refuses to flush is reported as not saved. Asserted by
    `an_import_flushes_every_patch_once_at_its_end`.
- **What it costs, accepted.** An imported patch is a copy. Improving the importer later does not
  change patches already written, and importing the same bank again writes nothing new, since every
  voice in it is a repeat of one already there (below), unless replacing is asked for. What removes
  the cost is the interface reading bank files directly, which is planned for the interface.
- **Destination.** An import goes into one bank (`ST.PATCH.15`), named by the person: an existing
  bank, or a new one named after the file or directory. HOME is refused as a destination, asserted
  by `importing_into_home_is_refused`. Unless replacing is asked for, a destination bank that is
  there and cannot be read is refused before anything is written, and the refusal says the bank
  cannot be read, since the patches already in it cannot be checked for repeats or for names in
  use. Asserted by
  `a_destination_that_cannot_be_read_stops_the_whole_import_before_anything_is_written`.
  - A placeholder slot is skipped and counted, not written. A slot whose name, once padding is removed,
    is empty or holds only hyphens is an empty slot: one large collection holds 3,217 slots named with
    ten hyphens. The report gives the count of skipped slots for each bank. `ST.PATCH.15`
    criterion 3. Asserted by `a_placeholder_slot_is_skipped_and_counted` and
    `a_placeholder_is_a_name_of_nothing_or_only_hyphens`.
  - A repeated voice is skipped and counted, not written, whatever it is called, because real
    collections hold the same voice in many bank files. A voice is a repeat when it is the same patch
    as one this import has already written, or as one already in the destination bank, including one
    saved there by hand. The same patch means the patch file each would be saved as is the same, its
    name and dial positions aside: every setting it holds, as this instrument holds it. So two DX7
    voices differing only in a setting this instrument does not reproduce play identically here and
    count as repeats. The first one met keeps its name, and nothing is renamed. When replacing is asked
    for, what is already in the bank is not compared, since it is what is being replaced; repeats within
    the import still are. The report gives the count of repeats for each bank. Asserted by
    `a_repeated_sound_is_skipped_whatever_its_name`, `a_repeat_across_banks_of_one_import_is_skipped`,
    `a_sound_already_in_the_bank_is_not_imported_again` and
    `a_sound_differing_in_one_setting_is_not_a_repeat`.
  - A file of a bank's size whose names hold control characters is not a voice bank, and is refused
    before anything from it is written. The test is more than four of its thirty-two names holding a
    byte below 32 other than a trailing zero; one such name in a real bank is a typing slip and is
    kept. `ST.PATCH.15` criterion 5. Asserted by
    `a_file_whose_names_are_not_text_is_refused_before_anything_is_written`, at four such names and at
    five.
  - Names, numbering and refusal are reported per file, so the caller can say what came of each file in
    a directory. `ST.PATCH.15` criterion 2. Asserted by
    `each_file_of_a_folder_is_reported_with_what_came_of_it`.
  - The number of patches written so far is reported after each bank, rising to the whole count, so a
    caller can show a large import progressing. Asserted by
    `the_number_of_sounds_written_so_far_is_told_after_each_bank`.
- **How it fails:** by refusing, always with the reason, and per voice wherever the fault is a voice's
  rather than the file's.

### CAP.PATCH.BANKS — patches kept in named banks

- **What it does:** keeps patches in banks. A bank is a directory directly inside the patch directory,
  holding patch files. It lists the banks, creates, renames and deletes them, and on first use moves
  patches kept loose in the patch directory into a bank called MY SOUNDS.
- **Serves:** `ST.PATCH.11` — patches kept in named banks; `ST.PATCH.13`, for creating, renaming and
  deleting banks.
- **Takes in:** the patch directory, and a bank's name where one is acted on.
- **Gives back:** the banks, HOME first and the rest in name order, each with its number of patches and
  anything else it holds, or that it cannot be read; or a refusal saying why.
- **True before it is used:** nothing. A directory copied in from outside is a bank like any other.
- **Guaranteed afterwards:**
  - Every directory in the patch directory is offered as a bank, including one copied in by hand since
    the list was last asked for, except two kinds: a hidden one, since a directory whose name begins
    with a full stop is how this platform hides things and nothing this instrument writes is hidden;
    and one whose name is not valid UTF-8, since a bank's name is shown and typed as text and such a
    name cannot be turned back into its directory's. `ST.PATCH.11` criterion 4. Asserted by
    `every_directory_in_the_sound_directory_is_offered_as_a_bank` and
    `a_hidden_directory_is_not_offered_as_a_bank`; no test asserts the UTF-8 exclusion.
  - Loose patches are moved once, and nothing is lost. Every patch file found directly in the patch
    directory is moved, unchanged, into MY SOUNDS; where MY SOUNDS already holds a file of that name, or
    one arrives under it at the same moment, the arriving one is numbered as `CAP.PATCH.NAME` numbers a
    repeat. A file that is not a patch is left where it is. `ST.PATCH.11` criterion 3. Asserted by
    `loose_sounds_are_moved_into_my_sounds_unchanged_and_nothing_is_lost`.
  - A bank's name is made safe by `CAP.PATCH.NAME`'s rule for a typed name, and two banks cannot share a
    name. Asserted by `a_banks_name_is_made_safe_and_two_banks_cannot_share_one`.
  - A bank or patch name that could reach outside its directory is refused wherever a name given is
    turned into a path — a bank, a patch in a bank, and the interface's lists: a name that is empty, is
    `.` or `..`, or holds a slash or the platform's separator. Nothing this instrument lists can be any
    of them. Asserted by `a_name_that_could_leave_its_directory_is_refused`.
  - HOME cannot be renamed or deleted, and no other bank may be named HOME. Asserted by
    `home_cannot_be_renamed_or_deleted_and_no_other_bank_may_be_called_home`.
  - Deleting a bank needs its count confirmed: the caller passes the number of patches it showed the
    person, zero for an empty bank, and a bank holding a different number is not deleted. Deleting a
    bank always asks first; the asking is `CMP.UI.LIBRARY`'s. `ST.PATCH.13`
    criterion 6. Asserted by `deleting_a_bank_needs_its_count_confirmed`.
  - A bank holding anything other than patches, such as a folder or a file of another kind, is not
    deleted, and the bank list and the refusal both name what is in the way; a bank whose folder
    cannot be read is listed as unreadable, not as holding no patches. `ST.PATCH.13` criterion 6.
    Asserted by `a_bank_holding_anything_but_patches_is_not_deleted` and
    `a_bank_that_cannot_be_read_is_listed_as_unreadable`.
  - No bank is ever replaced wholesale. Creating a bank, or renaming one,
    onto a name another bank has, in any capitals, is refused. Patches arriving in a bank that
    exists — copied or moved by `CAP.PATCH.ARRANGE`, gathered loose into MY SOUNDS, or imported by
    `CAP.PATCH.ADOPT` — are numbered where their names are taken or skipped as repeats, and an
    import into a new bank named like an existing one makes a bank of its own, numbered. So every
    patch a bank holds is still there, byte for byte, after anything but its own deletion. Asserted
    by `a_banks_name_is_made_safe_and_two_banks_cannot_share_one`, and through every route the bank
    manager offers by `CMP.UI.LIBRARY`'s `nothing_the_bank_manager_does_replaces_a_patch_or_a_bank`.
    - This holds when two patches arrive under one name at the same moment, as two instruments open on
      one patch directory can make happen. A file is linked under its new name and then removed from its
      old one, and the link is refused where the name is taken, at the moment it is taken, so the
      arriving file takes the next number; a folder, which cannot be linked, first claims its name with
      an empty folder, which is refused the same way. A file on a file system that cannot link claims
      its name with an empty file, and there a save or a move cut short between the claim and the move
      leaves that empty file behind, with nothing lost; a folder cut short the same way leaves its empty
      folder behind, on any file system. Asserted, for HOME kept while loose patches are gathered, by
      `keeping_home_while_loose_patches_are_gathered_loses_nothing`; for a move, a copy and a gathering
      into one bank at once, by `sounds_arriving_in_a_bank_at_the_same_moment_are_all_kept`; for two
      saves, under `CAP.PATCH.SAVE`; that nothing is put where anything already is, a file, a folder or
      an empty folder, by `nothing_is_put_where_something_already_is`, with the claiming route by
      `a_file_that_cannot_be_linked_arrives_by_claiming_its_name`; for a patch moved while a patch is
      saved under its name in the bank it goes to, by
      `a_move_never_replaces_a_patch_saved_under_its_new_name_at_the_same_moment`; for one loose
      patch gathered by two at once, by `a_loose_sound_gathered_by_two_at_once_is_kept_once`; and
      for several, each gatherer linking every patch into MY SOUNDS before any leaves the patch
      directory, by `several_loose_sounds_gathered_by_two_at_once_are_each_kept_once`.
  - A bank created, renamed or deleted, and patches gathered into MY SOUNDS, survive a power cut
    once the operation has returned: the patch directory is flushed to the disk after the change, a
    folder made for the patch directory or for MY SOUNDS is flushed in the folder it is made in, and
    every gathered patch is put in MY SOUNDS, which is flushed once, before any leaves the patch
    directory, which is flushed once they have left it, so that a power cut neither loses a patch
    nor brings one back to be gathered twice. Asserted by
    `a_bank_created_renamed_or_deleted_and_patches_gathered_are_flushed`, which also has the disk
    refuse the flush of MY SOUNDS and asserts that no patch has left the patch directory and none
    is left in MY SOUNDS. A gathering that stops part-way, because another instrument took a loose
    patch meanwhile, still flushes the patch directory for the patches that left it, asserted by
    `a_gathering_stopped_part_way_flushes_the_patch_directory_for_the_patches_that_left`.
- **How it fails:** by refusing, always with the reason and the bank named.

### CAP.PATCH.HOME — the bank that is always there

- **What it does:** keeps the HOME bank. HOME's patches are built into the program; this writes them
  out as files when HOME is missing, incomplete or altered, and marks the files read-only. Anything a
  person put into HOME is moved into MY SOUNDS first.
- **Serves:** `ST.PATCH.12` — HOME, a read-only bank of presets.
- **Takes in:** the patch directory.
- **Gives back:** nothing, or a refusal where the directory cannot be written.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - HOME holds exactly the patches built into the program, byte for byte. A missing file is
    written and an altered one rewritten. It runs when the instrument opens and when the bank list is
    asked for. `ST.PATCH.12` criterion 3. Asserted by
    `home_holds_exactly_the_built_in_sounds_byte_for_byte`.
  - Nothing a person put into HOME is lost, and nothing is asked. A patch
    put into HOME by hand, and anything else there that is not HOME's, is moved into MY SOUNDS
    unchanged. A HOME file edited by hand is moved into MY SOUNDS before HOME's own is written
    again, so the edit is in MY SOUNDS and HOME is as shipped. Each arrival is numbered where MY
    SOUNDS already has its name, as `CAP.PATCH.NAME` numbers a repeat and as a loose patch is
    numbered, among what MY SOUNDS holds with the same ending, and MY SOUNDS is made where it is not
    there. `ST.PATCH.12` criterion 3. Asserted by
    `a_patch_put_into_home_by_hand_moves_into_my_sounds` and
    `a_home_file_edited_by_hand_is_copied_into_my_sounds_before_home_is_put_back`, which includes an
    edit that left the file read-only, and on opening a bank selector by `CMP.UI.LIBRARY`'s
    `opening_a_selector_moves_a_patch_put_into_home_into_my_sounds`; a folder with what it holds and
    a link as a link, by `a_folder_and_a_link_put_into_home_arrive_in_my_sounds_as_they_were`. A
    file arriving in MY SOUNDS from HOME is made readable and writable by its owner, since there it
    is the person's, and a HOME file edited by hand can arrive marked read-only as HOME's own are;
    its contents are unchanged. Asserted by `a_file_moved_into_my_sounds_from_home_can_be_written`.
    One exception to the moving above: a HOME file holding only the start of HOME's own contents, or nothing, as a
    write cut off part-way leaves it, is HOME's and is written again in full, with nothing moved.
    A file a person shortens by hand to the start of its own contents looks the same and is
    treated the same; nothing of theirs is lost, since every byte left in it is HOME's. Asserted by
    `a_home_file_left_short_by_an_interrupted_write_is_written_again_and_not_kept_as_a_persons`.
  - HOME is kept by one caller at a time for each patch directory, whether the others are in the same
    program or in another instrument open on the same directory; a second waits for the first.
    Otherwise one reads a file another is part-way through writing and keeps it in MY SOUNDS as a
    person's edit. The wait is the operating system's advisory lock on the patch directory, so nothing
    is left on the disk. Asserted by `keeping_home_from_several_places_at_once_copies_nothing_of_its_own`,
    which keeps one directory from eight threads at once, twenty times.
  - No write through this component reaches HOME other than this capability's own: saving, importing,
    moving into or out of, removing and renaming are refused for HOME by the capabilities that do them.
    `ST.PATCH.12` criterion 2. Asserted by `no_write_through_this_component_reaches_home`.
  - HOME holds the maintainer's presets, the ones `ST.PATCH.12` names and no others, each built from
    its own file in `crates/patch/home/`, at the current contents version, every value as the
    maintainer saved it from the instrument; and each file reads and writes back byte for byte.
    `ST.PATCH.12` criteria 1 and 4. Asserted by `home_holds_its_presets_as_given` and
    `every_home_file_reads_and_writes_back_byte_for_byte`. Anything in HOME that is not one of these
    presets, a patch or any other file, moves into MY SOUNDS, as anything else a person put there
    does.
- **How it fails:** a patch directory that cannot be written is reported with the reason; the
  instrument still opens, with HOME as it was. Something in HOME that cannot be moved into MY SOUNDS is
  left where it is and reported the same way, so nothing is lost.

### CAP.PATCH.ARRANGE — copy, move and remove patches between banks, and rename one in its bank

- **What it does:** copies, moves or removes one or more patches, by file, between two banks; and
  renames one patch in its bank.
- **Serves:** `ST.PATCH.13` — organising patches between banks; `ST.PATCH.17` — renaming or deleting
  the current patch beside Save.
- **Takes in:** the patches, the bank they are in, and for a copy or a move, the bank they go to; for a
  rename, the one patch and its new name.
- **Gives back:** where each patch ended up, or a refusal.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - A copy is the same file, so it plays exactly as the original. `ST.PATCH.13` criterion 2. Asserted
    by `a_copy_is_the_same_file`.
  - A move leaves the patch in the second bank and not the first, and puts it in the second before
    taking it from the first, so it cannot leave the patch in neither. `ST.PATCH.13` criterion 3.
    Asserted by `a_move_leaves_the_sound_in_the_second_bank_and_not_the_first`, and with the patch saved
    over in the first bank at the same moment by
    `a_move_never_removes_a_patch_saved_over_it_at_the_same_moment`. A move into a bank whose folder has
    gone is refused at once, the patch staying where it was, asserted by
    `a_move_into_a_folder_that_has_gone_is_refused_at_once`. A patch whose old name something else
    removes outright while it is being moved stays under its new name, whether it arrives in its
    turn or the move has stopped at a patch before it, asserted by
    `a_file_whose_old_name_something_else_removed_stays_under_its_new_one` and
    `a_file_after_the_one_refused_whose_old_name_went_stays_under_its_new_one`.
  - A copy, a move and a removal survive a power cut once they have returned, and a power cut part-way
    loses nothing. A copy's data is flushed to the disk before the copy takes its name. A move links
    every patch into the bank it goes to and flushes that bank once, before any patch leaves the
    bank it came from; a patch the file system will not link is moved after them, on its own, with a
    flush of its own. Each bank changed is flushed once every patch is done. Asserted by
    `a_copy_a_move_and_a_removal_flush_what_they_change`, which watches the flushes each makes, in
    order, with what the bank held at each, and has the disk refuse a move's first flush and asserts
    that no patch has left its bank and none is left in the bank they were going to; for a patch
    moved on its own, as one arriving again under the next number is, by
    `a_file_moved_on_its_own_whose_flush_is_refused_stays_where_it_was`; and for a patch that cannot
    be linked by `a_file_that_cannot_be_linked_is_moved_once_the_others_are_flushed`.
  - A patch arriving where its name is taken is numbered, as `CAP.PATCH.NAME` numbers a repeat. Asserted
    by `a_sound_arriving_where_its_name_is_taken_is_numbered`, and for patches arriving under one name
    at the same moment by `CAP.PATCH.BANKS`'s `sounds_arriving_in_a_bank_at_the_same_moment_are_all_kept`.
  - HOME may be copied from and nothing else. `ST.PATCH.13` criterion 5. Asserted by
    `home_may_be_copied_from_and_nothing_else`.
  - One patch is renamed in its bank: its file, and the name it carries inside, the new name made safe
    by `CAP.PATCH.NAME`'s rule for a typed name; what it plays and where its waveform dials were left are
    unchanged, and nothing is left beside it. Asserted by
    `renaming_a_sound_renames_its_file_and_the_name_it_carries`. A name another patch in the bank has is
    refused and nothing is replaced, decided on the file the name would be written to and again at the
    moment the file is put in place, as for a save that did not ask to replace; and HOME is refused.
    Asserted by `renaming_onto_a_name_already_in_the_bank_is_refused_and_replaces_nothing` and
    `renaming_is_refused_for_home_and_for_a_sound_not_there`; a name taken at the moment the file is
    put in place, by another instrument's save or by a second rename to the same name, by
    `a_sound_renamed_onto_a_name_taken_at_that_moment_replaces_nothing`. A rename to the name the
    patch already has, file and name inside alike, touches nothing, asserted by
    `renaming_a_sound_to_its_own_name_touches_nothing`. A file that is not a patch is refused and left
    as it was, asserted by `renaming_a_file_that_is_not_a_patch_leaves_it_where_it_was`. `ST.PATCH.17`.
  - A rename writes the patch under its new name first, and removes the old file last, only where it
    is still the file that was read: its contents are compared with what was read. Where it has
    changed meanwhile, because another instrument saved over it, it is kept under its old name beside
    the renamed patch. So a rename cut short leaves the patch under its old name, or under both, in
    the bank's list, with nothing lost. To be compared, the old file is first taken off its name onto
    a name ending `.renaming`, so that nothing is removed by a name another instrument writes to; cut
    short between that and its removal, the renamed patch is listed and the old file is beside it
    under the `.renaming` name. A refused rename leaves the patch under its own name, untouched.
    Asserted by `a_rename_cut_short_leaves_the_patch_in_view_and_loses_nothing`, by
    `a_save_over_the_old_name_at_any_moment_of_a_rename_is_kept`, which saves over the old name at
    each step of a rename, and with the save racing the rename by
    `a_save_over_a_sound_while_it_is_renamed_is_never_lost`.
  - Where the renamed file is in place but the disk refuses to flush it there, or the old file cannot
    then be taken off its name, the rename is refused, saying that the patch is under both names, and
    both stay listed, with nothing lost. Asserted for the refused flush by
    `a_rename_flushes_its_new_name_before_it_removes_the_old_one`; for the old file that cannot be
    taken, by nothing: taking it needs only what putting the renamed file in place has just had, the
    right to change the bank's folder, so no test has found a way to make the one succeed and the
    other fail.
  - A rename that changes only the name the patch carries inside, its file name staying the same,
    puts the renamed file in the old one's place: the old file is taken off its name and compared
    with what was read, and the renamed file put under the name. Where the old has changed meanwhile,
    it is kept as saved and the rename is refused; where a save lands on the name while the old file
    is off it, the save stands and the patch as read comes back under the next name beside it, which
    the refusal names. Cut short while the old file is off its name, the patch is beside it under a
    name ending `.renaming`, with nothing lost and nothing listing it. Asserted by the same tests and
    by `a_rename_refused_says_the_name_the_sound_came_back_under`.
  - A rename that has returned survives a power cut, and a power cut part-way leaves what a rename
    cut short at that point leaves. The renamed file's data is flushed to the disk before it takes
    its name, the bank's folder once it has the name and before the old file is removed, and the
    folder again once the old file is gone. Asserted, for both kinds of rename, by
    `a_rename_flushes_its_new_name_before_it_removes_the_old_one`, which also has the disk refuse the
    flush of the new name and asserts that the old file is not removed.
- **How it fails:** by refusing, always with the reason and the patch named. A refusal part-way through
  several patches says which were done, asserted by `a_refusal_part_way_says_which_were_done`, and
  every patch after the one refused is where it was: a move that finds, as its patches leave their
  bank, that one has been taken by another instrument stops there, and the patches after it are
  taken back out of the bank they were going to, asserted by
  `files_moved_together_stop_at_one_another_mover_took_and_the_rest_stay_where_they_were`. A patch
  that has gone from its bank by the time it is put in the other stops the move the same way, and
  the refusal says so, asserted by `files_moved_together_stop_at_one_that_has_gone_and_say_so`.
  Where every patch was done and the disk then refuses to flush the bank, the refusal names the last
  of them. A rename whose last flush the disk refuses is refused as a file not written, with the
  patch renamed.

### CAP.PATCH.NAME — a patch's own name as a file name

- **What it does:** turns the ten characters a voice's author gave it into a name that works as a file
  on this machine and still reads as the name they chose.
- **Why it is a capability rather than two lines inside the command.** The file name is what a person
  sees wherever a patch carries no name of its own: `CAP.PATCH.COLLECT` lists a directory and shows
  each such file's stem. So this decides what can appear on screen, not only where bytes go. And the
  names come from 1983, when nothing stopped an author using a slash, a full stop, or nothing at all: a
  slash means a directory here, a leading full stop hides the file, and two patches sharing a name
  means one of them is silently lost.
- **Serves:** `CAP.PATCH.ADOPT`, and `ST.PATCH.02` criterion 1 — that a person sees the names their
  author gave them; and `ST.PATCH.15` criterion 4, that they see them as a DX7 shows them.
- **Takes in:** the name, and the voice's place in the bank for the case where the name is empty.
- **Gives back:** a name usable as a file, and separately a way of making one different from every name
  already taken.
- **True before it is used:** nothing. Any bytes a name can carry and any place in the bank are
  accepted.
- **Guaranteed afterwards:**
  - As much of the author's name survives as safely can. Letters, digits, spaces, hyphens and full stops
    are kept; everything else becomes a hyphen, so the name still reads as itself rather than being
    replaced wholesale. Asserted by `an_ordinary_name_survives_untouched_but_for_its_padding`.
  - No name can produce a file that cannot be found: no path separator, no leading full stop, no padding
    at either end, and never nothing at all. Asserted over every byte a name can carry by
    `every_name_a_real_bank_can_hold_gives_a_usable_file_name`, since nothing in the file format
    restricts them.
  - An empty name becomes its place in the bank, so thirty-two unnamed voices stay thirty-two patches.
    Asserted by `a_name_with_nothing_in_it_becomes_its_place_in_the_bank`.
  - A repeated name is numbered rather than lost. Asserted by
    `a_repeated_name_is_numbered_rather_than_lost`.
  - The name shown is the name the DX7 would show (`ST.PATCH.15` criterion 4). The DX7's display
    differs from ordinary text in three places: the backslash shows as ¥, the tilde as →, and the delete
    character as ←. A byte with its top bit set is read without it, as the DX7 reads it. The name kept
    inside the patch is the displayed one; the file name is made from it by the rules above. Asserted by
    `a_name_shows_as_the_dx7_shows_it` and, through the import, `an_imported_name_is_kept_as_the_dx7_shows_it`.
- **How it fails:** it does not. Every input produces a usable name.

### CAP.PATCH.COLLECT — keep several patches together

- **What it does:** lists the patches in a collection, so that a set of experiments moves and opens as
  one thing.
- **Serves:** story `ST.PATCH.01`.
- **Takes in:** where the collection is, and which of two questions is being asked: what the collection
  *plays*, or only what it is *called*.
- **Gives back:** for the first question, the patches in it, each with the name it was saved under. For
  the second, the names alone, in the same order, and nothing else.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** every patch in the collection that can be loaded is listed; anything in it
  that cannot be loaded is reported with its reason rather than silently left out, asserted by
  `a_collection_reports_what_it_could_not_read`. A collection with one damaged patch in it still opens;
  the alternative is losing a player's work to one bad file.
  - The names alone come back identical to the names the first question gives, including names
    carrying a slash, a colon, a quotation mark, a backslash or padding, and including a file that
    carries no name of its own — asserted by
    `the_cheap_listing_names_every_sound_the_same_as_opening_it`.
  - With one stated exception. Asking only for names reads each name from the line the writer puts it
    on, at the very start of that line. A hand-edited file that indents the field, or moves it inside
    something else, shows under its file's name instead. The file is not damaged and still loads under
    its own name when opened. Asserted by `an_indented_name_falls_back_to_the_file_name`, which exists
    so that the limit stays stated rather than being discovered.
  - And with one deliberate difference in how failure is handled, below.
- **How it fails:** a collection that does not exist is refused with the reason. An empty one is not a
  failure; it is an empty collection. Asking only for names skips a file it cannot read rather than
  reporting it, because a file it cannot read is a file it cannot name, and the person meets the reason
  when they try to load it; asking what the collection plays exists to open patches and must say why
  one would not open.

## Two design choices

They are set out here rather than folded into the text above, so that a reader can see which parts
of the contract are a choice rather than a consequence.

1. **The text format: YAML**, because it is much more widely used than the alternatives.
   - `X.YAML-RUST2` 0.11.0 is used.
   - `serde_yaml` is not used although it is the most used, with 364 million downloads against 50
     million: its author deprecated it in 2024 and it has not been updated since. Widely used here
     means widely used and maintained.
   - Only the library's reading side is used. What a patch file looks like is written by this project,
     so its shape is this project's own.
2. **Where patches live by default: a directory in the player's own home**, not inside the project.
   - The consequence: patches found by experiment are not version-controlled, so a good one survives
     because the player kept it, not because someone committed it. Nothing in this project will
     notice one being lost.
   - What follows for this component: the default location is read from the environment rather than
     written into the code, so that it is the machine's business and not the program's; and a
     collection is a directory, so that moving a player's work is moving a folder.
   - Which directory: `patches` in the standard Linux data folder, `$XDG_DATA_HOME/phaisor-synth/patches/`,
     by default `~/.local/share/phaisor-synth/patches/`. Asserted by `with_no_variables_the_folders_are_the_standard_defaults` and
     `each_variable_moves_its_own_folder` in `crates/patch/src/places/tests.rs`.

## What it depends on

**One capability of this project's.** Reading a DX7 voice turns its algorithm number into an
algorithm, which is `CAP.ENGINE.GRAPH.CLASSIC`'s business and not this component's;
`crates/patch/src/dx7.rs` calls it directly. Otherwise this component describes a setting, produces no
sound and reaches no device.

It uses one external component, `X.YAML-RUST2`, to read the text format back.

## Wiring, in a form a program can read

```toml
component = "CMP.PATCH"
provides = [
    "CAP.PATCH.SAVE",
    "CAP.PATCH.LOAD",
    "CAP.PATCH.COLLECT",
    "CAP.PATCH.IMPORT",
    "CAP.PATCH.ADOPT",
    "CAP.PATCH.NAME",
    "CAP.PATCH.GATHER",
    "CAP.PATCH.BANKS",
    "CAP.PATCH.HOME",
    "CAP.PATCH.ARRANGE",
]

[consumes]
# CAP.PATCH.ADOPT composes CAP.PATCH.GATHER, CAP.PATCH.IMPORT, CAP.PATCH.SAVE and CAP.PATCH.NAME,
# all of which belong here, and the graph does not model a component's internal structure as a
# dependency on itself. This component describes a setting; it neither produces sound nor reaches a
# device. One real dependency: reading a DX7 voice turns its algorithm number into an algorithm.
"CAP.PATCH.IMPORT" = ["CAP.ENGINE.GRAPH.CLASSIC"]

[stories]
"CAP.PATCH.SAVE" = ["ST.PATCH.01"]
"CAP.PATCH.LOAD" = ["ST.PATCH.01", "ST.TONE.09"]
"CAP.PATCH.COLLECT" = ["ST.PATCH.01"]
"CAP.PATCH.IMPORT" = ["ST.PATCH.02", "ST.TONE.09", "ST.PATCH.10", "ST.SCREEN.04"]
"CAP.PATCH.ADOPT" = ["ST.PATCH.02", "ST.PATCH.15"]
"CAP.PATCH.NAME" = ["ST.PATCH.02", "ST.PATCH.15"]
"CAP.PATCH.BANKS" = ["ST.PATCH.11", "ST.PATCH.13"]
"CAP.PATCH.HOME" = ["ST.PATCH.12"]
"CAP.PATCH.ARRANGE" = ["ST.PATCH.13", "ST.PATCH.17"]
"CAP.PATCH.GATHER" = ["ST.PATCH.02"]
```

## How it will be tested

- **`a_saved_sound_loads_back_identical`** is the strongest test here and the one the whole component
  rests on. It builds a setting, saves it and loads it back, and compares every field exactly;
  `a_saved_sound_loads_back_identical_in_a_fresh_process` does the same with the load in a separate
  process, comparing every field of the setting as the second process read it. A separate process
  matters: anything held in memory from the save would hide exactly the fault this is looking for.
  Neither renders: comparing every field exactly is the stronger check, since a passage can sound
  the same with a field lost that it does not exercise.
- **`a_patch_in_a_format_this_version_does_not_read_is_refused`** writes a patch at a contents
  version after the current one, and at 18, another number larger than the current one, and
  asserts that each is refused, naming both versions and not calling the file newer. **The tests in
  `crates/patch/src/tests/absent.rs`** each write a patch whose field is away from its default, take
  the field out of the file, load it, and assert that the field is at its stated default and
  everything else is as written.
- **`rubbish_is_refused_in_plain_words`** offers an empty file, a truncated one, one with the right
  shape and impossible values, and a file of another kind entirely, and asserts that each is refused,
  that the message names the file, and that nothing about the instrument's current setting changed.
- **`a_replacing_save_that_fails_part_way_leaves_the_patch_as_it_was`** saves over an existing patch
  with a write that fails part-way, after the new file is written beside it and before it takes the
  patch's name, and asserts that the original is byte for byte as it was and nothing is left beside
  it. `a_failed_save_beside_a_patch_leaves_it_as_it_was` does the same for a save that fails beside
  an existing patch.
- **The five tests of what reaches the disk** —
  `a_save_flushes_its_data_before_it_takes_its_name_and_the_bank_after`,
  `a_copy_a_move_and_a_removal_flush_what_they_change`,
  `a_rename_flushes_its_new_name_before_it_removes_the_old_one`,
  `a_bank_created_renamed_or_deleted_and_patches_gathered_are_flushed` and
  `an_import_flushes_every_patch_once_at_its_end` — watch the flushes through a seam in the code,
  not by timing: each flush is recorded with what the folder concerned held at that moment, and made.
  Where the order is what keeps a patch from being lost, the disk is made to refuse a flush and the
  test asserts that the step after it was not taken: for a move and a gathering, that with the
  folder they go to unflushed, no patch has left the folder it came from.
  `a_file_that_cannot_be_linked_is_moved_once_the_others_are_flushed` watches a move of several
  files the same way, one of them a file the system will not link.
  `a_gathering_stopped_part_way_flushes_the_patch_directory_for_the_patches_that_left` does, through
  the same seam, what another instrument does at the flush of MY SOUNDS. Elsewhere in this
  component's own tests nothing is flushed, so that the thousands of saves the race tests make do
  not each wait for the disk. The components that use this one build their own tests with its
  `testing` feature, which flushes nothing, for the same reason; the instrument is never built
  with it. No test here can confirm that a flushed file survives a real power cut; that rests on the
  file system keeping the promise a flush makes.
- **`a_collection_reports_what_it_could_not_read`** puts one damaged patch among several good ones and
  asserts that the good ones are all listed and the damaged one is reported.
- **Every message a person could see** is asserted to name the file and say what to do, in the same way
  `CMP.IO`'s faults are.
- **The thirteen tests covering many-bank imports**, all against a real directory tree built for the
  test rather than against a mock. Six belong to `CAP.PATCH.GATHER` —
  `a_bank_nested_three_deep_is_found`,
  `only_the_bank_files_are_taken_from_a_directory`,
  `a_named_file_is_taken_whatever_it_is_called`,
  `a_file_named_and_also_found_under_a_directory_is_read_once`,
  `the_same_sources_give_the_same_order_every_time` and
  `a_place_that_is_not_there_is_named_and_the_rest_go_ahead`. Four belong to `CAP.PATCH.ADOPT` —
  `a_named_file_that_is_not_a_bank_stops_the_whole_import_before_anything_is_written`,
  `a_stray_file_in_a_directory_is_passed_over_and_the_rest_are_imported`,
  `a_name_in_two_banks_of_one_import_gives_two_sounds` and
  `an_item_across_banks_names_every_bank_it_appears_in`. Two more belong to `CAP.PATCH.ADOPT`, both
  about replacing across the banks of one import —
  `replacing_never_lets_one_bank_overwrite_another_in_the_same_import` and
  `replacing_still_writes_over_what_was_already_there`. A further one,
  `importing_a_directory_twice_writes_the_same_names_in_the_same_order`, drives both capabilities.
- **The tests of `CAP.PATCH.BANKS`, `CAP.PATCH.HOME`, `CAP.PATCH.ARRANGE`, and of the bank import and
  DX7 names in `CAP.PATCH.ADOPT` and `CAP.PATCH.NAME`**, are named in the guarantees they assert above.
  Each runs against a real patch directory of its own, not a mock.

What no test here can confirm is whether the saved file is readable to a person. A test can confirm
that the settings appear in it as text; whether someone can make sense of it is checked by a person
reading one.

## What is deliberately not here

- **What HOME's patches are.** `CAP.PATCH.HOME` keeps them; making them is the work of
  `ST.PATCH.12`, and which release does it is the build order's.
- **Anything that decides when to save.** Prompting a person before losing unsaved work, asking whether
  to replace a patch, remembering what was last open — all of that is `CMP.UI`. `CAP.PATCH.SAVE` only
  refuses to replace a patch unless it is told to.
- **Sharing patches with anyone outside the player's machine.** Not needed; if it is ever wanted it
  is a separate decision.
- **A format compatible with any other instrument.** Reading a real DX7's patch files would be a
  different component with a different purpose, and nothing here is shaped to prevent it later.
