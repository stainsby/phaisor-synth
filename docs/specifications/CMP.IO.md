> Source template: docs/templates/specification.template.md

# CMP.IO — audio out and MIDI in

- **Identifier:** CMP.IO
- **Parent:** CMP.PHAISOR
- **Sub-components:** none
- **User-facing:** yes. It is the boundary between this project and the world: audio leaves through
  it, and the player's keyboard reaches the instrument through it.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 23, 2026-12-01, an output peak limiter keeps the output inside full scale; edition 22, 2026-11-21, the carriers' sum is divided by the total of their Level settings, never by less than one carrier at full Level; edition 21, 2026-11-14, the make-up gain at the output is removed |
| Implemented | complete, in `crates/io/` |
| Tested | complete |

**Current edition:** 23

## What it is

This component connects the engine to an audio output, and a MIDI keyboard to the engine.

It does two things that look separate and are not. It hands the operating system a continuous stream
of samples, on the schedule the audio hardware sets. And it reads MIDI messages as they arrive, on no
schedule at all. Its job is to join those two clocks safely, so that a key pressed at any moment
changes what the next block contains without the audio ever stuttering.

**Polyphony.** It sounds several notes at once, which is criterion 6 of `ST.PLAY.01`.
`CAP.ENGINE.RENDER.BLOCK` renders one algorithm per call, so several notes means calling the renderer
once per sounding note and summing the results, not one more elaborate call. Two consequences follow,
and neither is optional:

- The cost of a block grows with the number of notes sounding. Eight notes cost eight times one note,
  plus the summing. The player chooses the polyphony (`CAP.IO.NOTES`), but that the larger choices
  can be rendered in real time is not promised: it depends on the machine, and is not promised until
  it has been measured on the machine in question.
- The sum can be louder than any one note and must not be allowed to distort. How the sum is kept in
  range is a guarantee of `CAP.IO.PLAY` below: headroom keeps ordinary playing below full scale, and
  an output peak limiter holds everything else at it.

Polyphony and the six operators within each note are different things; the algorithm is
`CMP.ENGINE.GRAPH`'s.

## What drives it

Self-driven, on the audio device's clock. The operating system's audio system calls this component
when it needs the next block, at whatever rate the device runs; nothing in this project decides
when. MIDI arrives independently, on its own thread, driven by the keyboard. Everything else in the
engine is called from here.

## What the person will see

**Nothing drawn.** This component draws no window, no dial and no reading; every control that
reaches it belongs to `CMP.UI`, and every picture of one is there. What a person meets of this
component directly is the audio out of a loudspeaker, and their own keyboard playing the instrument,
which is why the header above says *User-facing: yes*.

A person notices two things when this component is wrong, and neither is drawn: a note that
stutters or clicks, and a key press that does not sound. This document's guarantees are written
against both.

## Constraints it must hold under

- **The audio thread.** It may not stall, and this is measured, not assumed. The function that fills
  a block runs under a deadline set by the hardware, and a missed deadline is an audible click. It is
  therefore allocation-free and lock-free, performs no input or output, and cannot panic. These are
  structural properties of the code, and the tests named below assert them rather than describing
  them. That every voice handed to a render thread comes back, so that a block cannot wait for one
  for ever, is asserted by `a_thread_given_more_voices_than_it_can_return_at_once_hands_every_one_back`
  and `a_few_render_threads_hand_back_every_voice_of_a_full_keyboard`; that an operator level that is
  not a number plays as silence rather than panicking, by
  `a_level_that_is_not_a_number_plays_as_silence_rather_than_stopping_the_instrument`. A change of
  the oversampling setting reaches every note on every render thread from the next block, without a
  click: `a_change_of_oversampling_reaches_every_note_on_every_thread` and
  `changing_oversampling_while_notes_sound_does_not_click_on_the_render_threads`.
- **Every thread that makes a block runs at real-time priority where the system allows.** The audio
  thread waits for every voice it hands to a render thread before the block goes out, so a delay to
  either, by another program on a busy machine, is a late block. Each asks for real-time priority
  against the stream's block size and sample rate (`X.AUDIO-THREAD-PRIORITY`): a render thread of
  the running instrument as it starts, and the audio thread on the device's first request for a
  block, the first moment this component's code runs on it, before it fills that block. That
  request, made once, is the only system call this component makes on the audio thread besides
  waking a render thread, and a refusal allocates the error it is reported with, once. On Linux it is
  `SCHED_FIFO`, which the system grants to a process holding `CAP_SYS_NICE` or an `RLIMIT_RTPRIO`
  above zero. Where it refuses, the thread runs on at ordinary priority and the refusal is counted
  with the output's faults (`OutputFaults::refused_priority`); nothing is shown on the screen.
  Priority decides when a block is ready, never what it holds, so every sample is the same either
  way. Rendering that is not filling a device's blocks asks for no priority. No thread of a stream
  on ALSA's null output asks, and none is counted, because that output requests blocks as fast as
  they are filled and threads keeping up with it at real-time priority would hold their cores to
  play nothing. Asserted by
  `each_render_thread_asks_for_real_time_priority_and_renders_on_where_refused`, which reads each
  render thread's scheduling policy after it starts, and requires every one at ordinary priority to
  have been counted, and the samples to match a player whose threads asked for nothing bit for bit;
  by `on_an_output_that_plays_every_thread_that_makes_a_block_asks_for_real_time_priority`, which
  does the same for the audio thread and the render threads of a stream on an output other than the
  null output; by `on_the_null_output_no_thread_asks_for_real_time_priority`, which requires every
  thread of a null-output stream at ordinary priority and none counted; and by
  `the_null_output_is_given_no_deadline_and_every_other_output_one`, the decision alone. The two
  that open an output run where one exists. Each shows whichever outcome the machine running it
  gives.
- **Nothing left running.** Nothing may be left running after the program stops. An audio stream
  can outlive the program that started it. Stopping the stream is part of the component's contract,
  not a courtesy, and the test asserts that the device is released.
- **Note start and end.** A note may not start or end with a step. The two halves of this
  requirement are not symmetrical.
  - Starting is safe at phase zero. Every prepared waveform is exactly zero at the start of its
    cycle by construction — stated in `crates/engine/src/wave.rs`, and a consequence of how the two
    pieces are fitted — so a note beginning there rises from silence with no jump. This
    specification therefore requires a note to start at phase zero while oscillator key sync is on,
    without which the guarantee would be accidental rather than designed. With oscillator key sync
    off, each operator starts where it would have reached since the instrument began producing sound
    (`CAP.IO.PLAY`), so the start is not zero by construction, and the guarantee is asserted
    instead: `a_note_without_osc_key_sync_still_begins_without_a_click` requires such a note's
    first sample to be within the click bound, and its largest step to stay within the bound that
    test sets against the same note with oscillator key sync on.
  - Ending is not safe. A note stops at whatever phase it has reached, where the waveform is generally
    not zero, so the output jumps to silence. That is a step discontinuity, a click, and it happens on
    every note-off, not in a corner case. Stealing the oldest note to make room ends that note the same
    way and carries the same fault.
  - The remedy is a short fixed fade at the end of a note, and it is deliberately not an envelope: a
    ramp of a few milliseconds, of fixed length, with nothing to set and nothing to choose. It removes
    a discontinuity; it does not shape a sound. Asserted by `a_note_ending_has_no_step` for a note
    released and by `a_stolen_note_ends_without_a_step` for one stolen to make room.
- **Fade length.** The fade's length is a tolerance, not a promise. It lives in this component's
  tolerance table with the date of the measurement that set it:
  long enough to remove the step, short enough that a released key still stops the note when the
  player expects.
- **Released notes.** A released note is rendered until its carriers are silent, and then stops. Not
  longer, because a note held open past its own silence occupies a voice another note could use; and
  not shorter, because stopping a note that is still sounding is the step the constraint above
  forbids. Where a patch is written so that its carriers never reach silence, the note does not end
  at all: it sounds until it is stolen to make room, as on the original instrument. Which operators
  of a patch are carriers is the algorithm's answer, not this component's. Asserted by
  `a_released_note_is_dropped_no_later_than_it_falls_silent` and
  `a_note_whose_heard_part_never_falls_silent_is_not_cut_off`, and against real patches by
  `a_released_note_from_the_dx7_collection_falls_silent_within_its_own_tail`.
  - "Not longer" means the note's own release, not the patch's longest possible one. Two things make
    a real note's release shorter than the written envelope says: rate scaling makes the envelope run
    faster towards the top of the keyboard, and a note released before its attack has finished starts
    its release from lower than the highest level the operator can reach. Measured across the
    collection of 41 DX7 banks (1,312 patches), at a note lasting a fiftieth of a second an octave
    above middle C: judged by the longest possible release, notes are rendered a median of 1.71
    seconds past the point they could be heard, and taking the key and the moment of release into
    account removes a median of 0.93 of that and a mean of 3.61. On `STRINGS 8` it takes 3.70
    seconds to 0.82, where the note is inaudible after 0.58. The samples a person hears do not
    change: the envelope level is exactly zero from the moment the note is dropped. Asserted by
    `a_released_note_is_dropped_when_its_own_fall_has_ended`,
    `what_is_dropped_early_was_already_exactly_zero` and, for a transposed note,
    `a_transposed_note_is_dropped_when_its_fall_has_ended_at_the_key_it_sounds`.
  - The three-millisecond guard is added after the release's end rather than used as a floor under
    it. The envelope reaches exactly zero, but the renderer's decimation filter carries a few
    samples of tail past that, so stopping at the envelope's own end would leave a small step at the
    join where there should be none. The guard covers the filter's tail many times over and costs a
    hundredth of what is saved.
- **Note cutoff.** A released note may also be ended before it is silent, by note cutoff
  (`CAP.IO.CUTOFF`). A note that has fallen a stated number of decibels below its own peak, or below
  everything the instrument is producing, is taken to zero over a short ramp and dropped. How far
  the note has fallen is not read from the block just gone, but from its peak, allowed to fall no
  faster than a stated rate; without that, a patch with LFO amplitude modulation is ended in its
  first dip. A new instrument opens with note cutoff on, at its opening settings (`ST.PLAY.21`
  criterion 1), and the player can turn it off or move its thresholds, because where "silent" is
  exact, "too quiet to hear" is a judgement. A note whose
  key is down, or which the sustain pedal is holding, is never shortened. The ramp is required by
  the constraint above and not optional: at 40 dB below its own peak a note still stands at about a
  hundredth of it, three times the level at which a stop was measured as inaudible. Asserted by the
  named tests under `CAP.IO.CUTOFF`.
- **No sound without a key.** The instrument makes no sound while no key has been pressed. Asserted
  on a bank of patches drawn across every parameter's range by
  `no_sound_comes_out_while_no_key_has_been_pressed`, and across the collection's 1,312 patches by
  `no_sound_comes_out_of_the_dx7_collection_while_no_key_has_been_pressed`, because without it a
  report of a patch seeming to play on its own could not be answered from the tests.
- **Long sessions.** Memory may not grow over a long session. The audio thread is allocation-free,
  which covers the path that matters most, but that does not bound the MIDI side or the bookkeeping
  of sounding notes, and an instrument left running for hours is the case a short test never
  reaches. Asserted by `a_long_run_does_not_grow`, which drives a large number of note-on and
  note-off messages through the component and compares memory in use at the end against the start.
- **MIDI by machine.** MIDI behaviour is verifiable by machine. Messages are fed in from software
  and the resulting behaviour checked automatically. Only the physical cable and the physical
  keyboard are exempt, and what they cover is stated under *What is deliberately not here*.
- **Real hardware.** The instrument has been played from a MIDI keyboard through a real audio
  interface. A test that needs an audio output or a MIDI input says so and is left out of an
  ordinary test run; run where the device exists, it fails rather than passes when the device is
  missing.

## Capabilities it owns

### CAP.IO.AUDIO.OPEN — open and close an audio output

- **What it does:** opens a stream to a chosen audio output at a chosen sample rate and block size,
  and closes it again, releasing the device.
- **Serves:** ST.PLAY.01, because nothing sounds until an output is open; ST.PLAY.03, which is about
  what happens when it cannot be; and ST.PLAY.04, whose second and fourth criteria are about opening
  the output the player named and refusing to substitute another. Internally, `CAP.IO.PLAY` uses it.
- **Takes in:** a device selection (the system default, or a named device); a requested sample rate
  in samples per second; a requested block size in samples.
- **Gives back:** an open stream carrying the sample rate and block size the device actually granted,
  which may differ from what was requested, or an error saying why it could not open.
- **True before it is used:** nothing. It is the entry point.
- **Guaranteed afterwards:** the stream reports the settings actually in force rather than those
  requested, so a caller can never silently run at the wrong rate; and closing it releases the device,
  asserted by `closing_the_stream_releases_the_device`.
- **Latency.** The block size decides whether the instrument feels playable. A key pressed just
  after a block was handed over cannot be heard until the following one, so the latency from key to
  sound is at least one block and at most two, plus the output peak limiter's lookahead
  (`LOOKAHEAD_MILLISECONDS` in `crates/io/src/play/limiter.rs`), plus whatever the operating system
  adds. At 48,000 samples per second a block of 512 samples is about 11 milliseconds and a block of
  2,048 is about 43. Those two figures are illustration, from arithmetic, not promises. The latency
  is measured and reported, and the acceptable figure is a matter of playing the instrument.
  `the_delay_from_message_to_sound_is_measured` records the number of samples between a message
  arriving and the first sample affected by it. It enforces nothing, because no bar is set: this is
  criterion 4 of `ST.PLAY.01`, which sets no bound. Aliasing, by contrast, has a bar, set by ear and
  enforced by `folding_stays_below_the_bar_inside_the_clean_range`.
- **How it fails:** it returns an error naming the device and the reason. No audio device, a device
  held by another program, and an unsupported sample rate are all ordinary outcomes, not faults: a
  machine's outputs come and go.

### CAP.IO.PLAY — fill each block the device asks for

- **What it does:** answers the audio system's request for the next block by asking the renderer for
  exactly that many samples, at the moment the stream has reached.
- **Serves:** ST.PLAY.02 — uninterrupted audio while playing — because it is where unbroken audio is
  produced or lost; ST.TONE.09, whose choice between oscillator key sync on and off is made here,
  because it concerns where a note's operators start rather than the file the patch came from;
  ST.PLAY.06, criteria 2, 3 and 5, because the volume is applied here, after the chord headroom; and
  `ST.PLAY.26`, where the two stereo sums are formed. Internally, it is what `CAP.IO.AUDIO.OPEN`'s
  stream calls.
- **Takes in:** a buffer the caller owns, whose length is the block size; the moment the stream has
  reached, in samples since the stream opened.
- **Gives back:** nothing. It writes into the caller's buffer.
- **True before it is used:** the stream is open, and the sample rate the device granted is known.
- **Guaranteed afterwards:** every element of the buffer is written; consecutive blocks join exactly,
  with no discontinuity at the boundary, asserted by `consecutive_blocks_join_without_a_seam`; the call
  allocates no memory, asserted by `no_buffer_grows_while_blocks_are_filled` and, counting every
  allocation and release on the filling thread through changes of patch and of every instrument
  setting, by `a_block_filled_through_every_change_asks_for_no_memory`; and where a note ends inside
  the block, or is stolen for another, the fade required by the constraints above is applied within
  it, so the block contains no step, asserted by `a_note_ending_has_no_step` and
  `a_stolen_note_ends_without_a_step`.

  **Oscillator key sync.** Every note of a patch is identical, or each one is slightly different,
  and the patch chooses which; the screen label is Retrigger. With oscillator key sync on, every
  operator starts at the beginning of its cycle at each key, so the same key struck at any two
  moments gives the same samples; with it off, each operator is advanced by however far it would
  have turned since the instrument began sounding, so each key catches the operators at a different
  phase. Asserted by `osc_key_sync_restarts_every_operator_at_each_key_or_lets_them_run_on`, which
  asserts the first as equality rather than as a tolerance, and by
  `a_note_without_osc_key_sync_still_begins_without_a_click`, because a note that no longer
  starts where every waveform is exactly zero must still begin without a step. Story `ST.TONE.09`,
  criteria 1, 2, 3 and 7. The reference renderer this project measures against does not implement
  oscillator key sync, so both promises are this instrument agreeing with itself. Struck at the very
  beginning of a stream the two settings are identical by construction, which is why every closeness
  figure this project takes, each of them one note from a cold start, is unaffected by the setting
  and cannot detect it.

  **Nothing the device receives exceeds full scale.** With several notes sounding, the block carries
  their sum, which can exceed what a single note reaches; a sample past full scale is clipped by the
  device into distortion. Two stages keep the output inside full scale.

  - **Headroom.** Every note is scaled by a fixed factor, `HEADROOM` in `crates/io/src/play.rs`, so
    that a full chord at the opening polyphony, briefly held, stays below full scale without the
    limiter acting, asserted by `many_notes_together_stay_in_range`. Dividing by the number of notes
    would make a chord quieter than one note, which a player would notice and dislike, and is not
    done.
  - **The output peak limiter.** The last stage, after the volume and the
    reverb: a brick-wall lookahead limiter, both channels taking one gain, its ceiling at full scale.
    It holds what headroom does not catch: a chord held for seconds while its notes drift into phase,
    more notes than the opening polyphony, Level at the top of its dial, the Volume above its mark,
    and the reverb at its largest on a resonant pitch. No sample leaves it above full scale, asserted
    by `nothing_leaves_above_full_scale` on a signal built to pass it and through the whole
    instrument by `nothing_the_device_receives_exceeds_full_scale`, with every level control at the
    top of its travel, on two channels and on one. The gain does the work, not a clip: the final clamp behind it never acts,
    asserted by those two and by `the_gain_does_the_work_on_long_falling_peaks`, and the gain held
    for each sample is the true minimum of what its window needs,
    `the_window_holds_the_true_minimum`. The gain ramps down across the lookahead, by at most one
    window's share of full gain a sample, `the_gain_ramps_down_rather_than_stepping`, and brings the
    loudest peak of a passage to full scale and no lower,
    `a_peak_is_brought_to_full_scale_and_no_lower`; a quieter peak close before a louder one, or
    during the release, leaves below full scale. It releases at `RELEASE_MILLISECONDS` in
    `crates/io/src/play/limiter.rs`, asserted by `after_the_peaks_it_returns_to_a_plain_delay`.
  - **Below full scale the limiter changes nothing but the timing.** The output is its input delayed
    by the lookahead, bit for bit, asserted by `below_full_scale_it_is_only_a_delay`; after a peak, it
    returns to exactly that once its release has run out. So every guarantee here that says the
    output is unchanged, the same samples or identical, holds with the limiter in place, compared at
    the same delay. Where the output returns to mono, the right channel is carried for one more
    block, so the samples still in the limiter's right delay line are played rather than dropped:
    `the_right_channel_is_carried_until_it_matches_the_left`, and through the player
    `with_spread_off_and_the_room_dry_both_channels_are_the_same`.
  - The lookahead and the release time are choices, not measurements; how the limiter sounds is
    judged by ear.

  **No make-up gain.** Nothing is added to the level after the chord headroom and the volume.
  `CMP.ENGINE.GRAPH` divides the carriers by the total of their Level settings
  over one carrier at full Level, never by less than one, full Level being the top of the Level
  dial, so a quiet carrier barely changes a loud one and no set of Level settings is louder than one
  carrier at the dial's top. Keyboard level scaling's raise is not divided, so at the keys it raises
  a note can exceed that, by up to about 6 dB on the collection's 1,312 patches; one such note can
  exceed full scale at the opening volume. What is asserted is that the loudest set of Level
  settings, six carriers in unison at the DX7's full output, which total more than one carrier at
  the dial's top and play as one there, fits within full scale on one note and on a full chord at
  the opening volume, by `the_opening_volume_keeps_a_note_and_a_full_chord_inside_the_range`. The
  opening volume, the mark on the Volume dial, is where six keys held at maximum velocity stay
  within what an audio device accepts on every one of HOME's patches, asserted by
  `six_keys_at_the_opening_volume_stay_inside_the_range` in `CMP.TOOLING`'s tests; it is
  `Volume::OPENS_AT` in `crates/io/src/sound.rs`. Both assert that the limiter did not act. Above
  the mark a chord would exceed full scale, and the limiter holds it there.

  **Why the fade is applied here rather than in the renderer.** The renderer holds no state of its
  own: everything a block needs, a note's feedback memory included, is passed in by the caller,
  which is what lets one renderer produce every sounding note.
  Whether a note is fading is state of the same kind, so it belongs to this component, which already
  holds the sounding notes.

  **Stereo.** It produces two channels only where something asks for them: keyboard spread, the
  chorus, or the reverb. Each note, sounding, fading or crossfading from one setting to another, is
  added into a second sum weighted by its key's position, scaled by the same volume as the mono sum,
  and passed with it to `CAP.ENGINE.RENDER.SPREAD` before the chorus; the chorus then choruses each
  channel from its own input; and a reverb that is on, where nothing before it made a right channel,
  starts one as a copy of the left. Asserted through the player in
  `crates/io/src/play/tests/stereo.rs`:
  - With the spread, the chorus and the reverb all off there is one channel, the sound as it always
    was, bit for bit, so a device's two channels are identical; and a spread turned off returns to one
    channel once it has ramped to the centre —
    `with_spread_off_and_the_room_dry_both_channels_are_the_same`.
  - At the opening amount of spread the lowest key sits left and the highest right, each within the
    bound, and at full width each is hard to its side —
    `spread_at_its_widest_keeps_the_ends_near_the_middle`.
  - The two channels summed and halved are the sound with the spread off, to within rounding, across a
    chord, a change of patch and the release —
    `the_mono_sum_of_a_spread_chord_is_the_sound_it_always_was`.
  - Moving the spread while notes sound makes no click —
    `moving_the_spread_while_notes_sound_makes_no_click`.
  - The reverb produces two channels, identical at zero width and the left the reverb it always was,
    whose tails differ more as the width grows and whose mono sum is never louder than one reverberator
    — `the_room_through_the_sound_path_is_stereo_and_no_louder_in_mono`.
  - Spread and chorus together keep both — `spread_and_the_chorus_together_keep_both`.
  - The spread and the stereo reverb together cost within the chorus's bound out of a block's time,
    timed alone in the verification command's last part —
    `what_the_chorus_costs_beside_the_spread_and_the_stereo_room`.

  A mono device receives the left channel, by the chorus's rule. With keyboard spread on, that
  channel leans towards the low keys by as much as the spread places them: at the opening amount the
  highest key is 6 dB quieter there than the lowest, and at full width it is silent. This is accepted
  rather than solved: mono devices are rare, and summing would cancel the chorus.
- **How it fails:** it cannot fail. It has no fallible step: the buffer is the caller's, its length is
  known, and the renderer is infallible by its own contract. If the renderer were ever to become
  fallible this guarantee is void and the specification must change.

### CAP.IO.MIDI.LISTEN — read MIDI messages as they arrive

- **What it does:** opens a MIDI input port and delivers each incoming message as it arrives.
- **Serves:** ST.PLAY.01, since a keyboard that cannot be read plays nothing; ST.PLAY.03, whose second
  criterion is about a port another program is holding; and ST.PLAY.04, whose third and fourth
  criteria are about reading the keyboard the player named and no other. Internally, `CAP.IO.NOTES`
  consumes it.
- **Takes in:** a port selection (the first available port, a named port, or no MIDI input at all).
- **Gives back:** an open connection, or an error saying why it could not open. With no MIDI input
  asked for, it opens nothing, cannot fail, and reports the port as `none`.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** messages are delivered in the order they arrived; closing the connection
  releases the port.
- **How it fails:** it returns an error naming the port, and says what is present instead when the
  named one is not there.

  A port that will not open is not usually held by another program. `midir` uses ALSA's *sequencer*
  on Linux, where several programs may subscribe to the same port at once, not the *raw* MIDI device,
  which is exclusive.

  So the error reports what it knows and does not guess. It names the port and reports what the MIDI
  system said, without asserting a cause it cannot see. A port that genuinely refuses to open here
  means the device has gone away, or the MIDI system itself will not start, not that something else is
  using it.

### CAP.IO.SEND — play a note from software, as a MIDI input would

- **What it does:** puts a note-on or note-off into the running instrument, on the same queue the MIDI
  input writes to.
- **Serves:** `ST.PLAY.24`. `CMP.UI` consumes it for the computer keyboard.
- **Takes in:** a running instrument and one note message.
- **Gives back:** whether the message fitted on the queue.
- **True before it is used:** the instrument is running.
- **Guaranteed afterwards:** the message is applied in the next block, in the order it was sent
  relative to every other message from the same writer, whether or not a MIDI input is also writing.
  The queue has two writers, the MIDI input and the interface, which take turns through a lock only
  writers take; the audio side never waits. Asserted by `a_note_sent_with_no_midi_input_is_heard` and
  `two_writers_and_one_reader_agree`.
- **How it fails:** with the queue full it drops the message and counts it, as the MIDI input does.

### CAP.IO.DEVICES — list this machine's devices, so a person can choose

- **What it does:** names every audio output and every MIDI keyboard this machine offers, so that a
  person can be shown a list and pick from it.
- **Serves:** ST.PLAY.04, which is the whole of this capability: a player choosing which keyboard they
  play and which output they hear. `CAP.IO.AUDIO.OPEN` and `CAP.IO.MIDI.LISTEN` each accept the choice
  that results, but neither produces the list to choose from. And ST.PLAY.19 criterion 3, that a
  remembered output and keyboard are found again by name, which the matching rules below decide.
- **Takes in:** nothing. It asks the machine.
- **Gives back:** two lists, one of audio outputs and one of MIDI keyboards. Each audio output is one
  entry a person can actually choose, labelled with what it will run at: the name the device reports,
  then the sample rate and channel count it granted.
- **True before it is used:** nothing. It may be called before anything is open, and usually is.
- **Guaranteed afterwards:** an empty list is an answer, not a failure. A machine with no sound card
  or no keyboard attached is an ordinary situation, so this reports nothing available rather than an
  error, and a caller may always ask. Nothing is opened, held or changed by asking, so it is safe to
  call while the instrument is running. With the audio outputs it says where a list with nothing
  chosen starts: the system's default output where the list holds it; otherwise the first entry
  that is not the null output; the null output only where it is the only entry. Asserted by
  `with_nothing_chosen_the_list_starts_on_an_output_that_plays`.
- **How it fails:** it does not. Where the underlying audio or MIDI system cannot be reached at all,
  the corresponding list is empty and the failure surfaces later, from whichever capability tries to
  open something. That is a deliberate choice and it has a cost: a machine whose audio system is broken
  looks the same here as a machine with no sound card. The cost is accepted because the alternative,
  an error from a question that only lists things, would make the ordinary case of no equipment look
  like a fault.
- **The raw list.** Two things are done to the raw list the audio system gives. On one Linux machine
  ALSA reported sixty-two entries for about eight real outputs.
  - An output that cannot say what it supports is left out, because it cannot be opened either, so
    offering it is offering a choice that fails when taken. Twenty-one of the sixty-two were of this
    kind.
  - Entries that would behave identically are shown once. The audio system lists the same physical
    output once per sample format it accepts, and the format is not something a person chooses here,
    because whatever the device wants is produced for it. Two entries are the same when their name,
    granted rate and channel count all match.
  - The label is also the name to hand back, and matching tolerates the extra detail, so a caller may
    return either the label it was shown or the bare device name. Asserted by
    `every_output_offered_can_be_opened_by_the_name_it_was_offered_under`, which exists because a list
    and a matcher that drift apart would silently open a different output from the one chosen.
  - A remembered name is found in the list by the same rule: the whole label first, then the device's
    name alone, and nothing nearer than an equal name. It gives the entry's place or says the device is
    not there. Asserted through `CMP.UI.SETUP` by
    `a_device_saved_as_listed_is_found_attached_on_reopening`.
  - A remembered keyboard is found the same way: the whole port name first, then the name without the
    client and port numbers that end it ("... MIDI 1 28:0"), which the audio system assigns afresh when
    a keyboard is plugged in. Only those numbers are set aside; part of a name, or another port on the
    same keyboard, is not found. Asserted by the same test.
  - Where no keyboard is asked for, the first port that is not the "Midi Through" loopback is chosen,
    and the loopback only where it is all there is. One rule serves both callers: the first-port
    selection of `CAP.IO.MIDI.LISTEN`, and the interface choosing which entry its keyboard list starts
    on. Asserted through `CMP.UI.SETUP` by
    `with_no_keyboard_remembered_the_list_starts_on_a_real_keyboard`.
  - Asking each device what it supports is slow, so only the list asks, once, which takes about
    360 ms; matching a chosen name asks nothing.

### A granted rate the engine will not render at is refused

This is a further guarantee of `CAP.IO.AUDIO.OPEN`, not a capability of its own. The engine renders
at whatever rate the audio device grants, so the two can never disagree; the one case where that
could break down is a granted rate the engine rejects. Substituting 48,000 samples per second would
play every note at the wrong pitch into a device running at some other rate, with nothing to see or
hear that said why. So it refuses, before anything opens, naming the device and the rate. Asserted by
`a_rate_the_engine_will_not_render_at_is_refused_rather_than_substituted`. Nothing is played, which is
the outcome a person can act on.

### CAP.IO.NOTES — turn MIDI messages into sounding notes

- **What it does:** interprets note-on and note-off messages, and hands the renderer the set of notes
  that should be sounding: at what pitch each starts, how it glides into the next, and which side of
  the split it plays on.
- **Serves:** ST.PLAY.01 above all — playing notes from a MIDI keyboard — of which it is the whole bar
  the audio leaving the machine. Also ST.TONE.01 and ST.TONE.02, which it makes audible rather than
  only measurable; ST.PLAY.13 and ST.PLAY.14, portamento and glissando; and ST.PLAY.15 and
  ST.PLAY.23, the keyboard split.
- **Takes in:** one MIDI message.
- **Gives back:** nothing directly; it updates the sounding set that `CAP.IO.PLAY` reads.
- **True before it is used:** the sounding set exists.
- **Guaranteed afterwards:**
  - With oscillator key sync on, a note-on starts the note at the beginning of the waveform's cycle,
    which is what makes a note begin without a step. Asserted by
    `a_note_starts_at_the_beginning_of_the_cycle`. With it off, the note starts where its operators
    have run to, and still begins without a step, as the constraints above state.
  - A note-off for the sounding key stops it, and the note is no longer heard after the fade required
    by the constraints above. Asserted by `a_note_off_stops_the_sounding_note`.
    - "After the fade" is however long the patch itself says, and it is not always finite. A patch
      written so that its carriers never reach silence goes on sounding after the key comes up, until
      it is stolen to make room. Reading this line as "the note is silent shortly afterwards" is true
      of every patch this project built by hand and false of nineteen of the collection's 1,312
      patches.
  - A note-on for the key already sounding retriggers that note rather than sounding it twice.
  - A note-off for a key that is not sounding is ignored rather than being an error.
  - Several keys held together each sound at their own pitch, and releasing one stops only that one.
    Asserted by `several_keys_each_sound_at_their_own_pitch` and by
    `letting_one_key_go_stops_only_that_note`. This is criterion 6 of `ST.PLAY.01`.
    - The polyphony is a player setting, chosen from 1, 2, 3, 4, 6, 8, 12, 16, 20, 24, 32, 64 and
      128, and a new instrument opens at 16 (`Polyphony` in `crates/io/src/notes/polyphony.rs`). Room for 128
      notes is reserved when the instrument starts, so a choice changes how many notes sound and
      never asks for memory while sound is being produced. Raising it disturbs nothing; lowering it
      below what is sounding stops the oldest notes through the same fade a released key uses.
      Asserted by `the_instrument_holds_the_number_of_notes_chosen_and_no_more`,
      `lowering_the_choice_while_playing_comes_down_to_it_without_cutting_anything_off`,
      `raising_the_choice_while_playing_disturbs_nothing`,
      `at_one_note_a_new_key_takes_over_from_the_one_before` and
      `only_the_listed_choices_are_choices`, in `crates/io/src/notes/tests.rs`.
    - That the larger choices can be rendered in real time is not promised: it depends on the
      machine, and `ST.PLAY.12` criterion 6 records that it has not been measured.
    - When more keys are held than the chosen polyphony allows, the oldest sounding note is stolen.
      It is the common choice and the one a player is least likely to notice, because the oldest
      note has usually decayed furthest. It is stopped through the same fade as an ordinary
      note-off, so that voice stealing never causes a click, asserted by
      `running_out_of_room_stops_a_note_cleanly`.
      - The alternatives, and why neither was taken: stealing the quietest note needs the engine to
        report level per note, and ignoring the new key makes the instrument feel broken under the
        fingers.
  - Note number maps to frequency in twelve-tone equal temperament, asserted by
    `middle_a_is_the_reference_pitch`.
  - Velocity sets the note's level, so a harder strike is louder, asserted by
    `a_higher_velocity_is_louder`.
  - The update is visible to the next block and never to a block already being filled, asserted by
    `a_key_press_reaches_the_next_block_whole`.
  - With Glide off, or its time at the shortest setting, every note starts at its own pitch and the
    output is bit for bit what it was before glide existed, asserted by
    `glide_off_or_at_nought_changes_nothing`.
  - A glide travels from the pitch of the note it leaves to the note played, at a fixed rate per
    octave, which is the reference instrument's rule: an octave takes twelve times as long as a
    semitone. Asserted by `a_glide_travels_to_the_note_and_arrives_when_it_should`,
    `an_octave_glide_takes_twelve_times_as_long_as_a_semitone` and, for a glide shorter than one
    sample, `a_glide_shorter_than_one_sample_starts_the_note_on_its_key`. The setting is a time per
    octave, chosen from a fixed list.
  - A glide can be continuous (portamento) or step through the semitones between (glissando), one
    setting for both, which is `ST.PLAY.14` against `ST.PLAY.13`. Asserted by
    `running_steps_through_the_notes_and_gliding_does_not`. That a glissando holds each semitone
    rather than sliding between them, and steps without a click, is asserted in the engine, where
    the glide's phase offset is integrated (`PitchGlide`, in `crates/engine/src/render/glide.rs`),
    by `glissando_holds_each_semitone_at_every_glide_time` and `a_glissando_makes_no_click`, and as
    the player carries the glide from block to block by `a_glide_makes_no_click`, which glides with
    glissando off and on.
  - A third key turns the glide towards it from wherever the pitch had reached, asserted by
    `a_third_key_turns_the_glide_from_where_it_had_reached`.
  - Set to glide only when notes overlap, a note whose key went down after the last one came up starts
    at its own pitch, asserted by `legato_glide_leaves_separated_notes_alone`.
  - A fixed-frequency operator does not glide, asserted by
    `a_glide_leaves_a_fixed_frequency_operator_alone`.
  - A glide makes no click, measured against the same passage with glide off, asserted by
    `a_glide_makes_no_click`, `a_gliding_note_does_not_step_at_a_block_boundary` and
    `a_sound_without_osc_key_sync_glides_without_a_click`.
  - With more than one note sounding, a new note glides from the newest note still sounding,
    `ST.PLAY.13`'s seventh criterion, asserted by `a_new_note_glides_from_the_newest_of_several_held`.
  - With the keyboard not split, every key plays the patch it played before the split existed, bit
    for bit, asserted by `an_unsplit_keyboard_plays_what_it_played_before`.
  - Split at a key, every key below it plays the lower patch and every key at or above it the upper,
    each exactly as that patch plays alone, asserted by
    `each_side_of_a_split_keyboard_plays_its_own_sound` and `the_same_sound_on_both_sides_has_no_seam`.
    Split below the lowest key, every key plays the upper patch; not split, every key plays the lower,
    which is what the split control's two ends set. Asserted by
    `a_split_at_either_end_of_the_keyboard_does_not_fail` and
    `a_split_carried_over_the_handover_still_plays_the_side_it_names`, the second by the route the
    running instrument uses.
  - A note keeps the side it began on when the split point moves, and the next key obeys the new split,
    asserted by `moving_the_split_point_does_not_interrupt_what_is_sounding`. Turning the split off is
    one such move: a note sounding on the upper split goes on with the upper patch, asserted by
    `turning_the_split_off_does_not_interrupt_a_note_on_the_upper_split`, and the next key plays the
    lower patch, asserted by `a_key_struck_after_the_split_is_turned_off_plays_the_lower_patch`.
  - A change of one side's patch leaves the other side's notes as they were, a crossfade still running
    on that side included, asserted by `a_change_on_one_split_leaves_the_other_splits_crossfade_alone`.
- **How it fails:** it cannot fail. Every MIDI message is either understood or ignored, and malformed
  input is ignored.
  - **Which messages are understood:** note-on with velocity, note-off, pitch bend, the mod wheel and
    the sustain pedal. Everything else is ignored deliberately rather than by omission — aftertouch,
    the breath and foot controllers, and every other control change — and the reference document names
    what each of those would reach if it were ever wanted.

### CAP.IO.PERFORM — what the controls other than keys do

- **What it does:** interprets the messages a player sends with the performance controls rather than
  the keys, and applies each to what is sounding.
- **Serves:** ST.PLAY.08 pitch bend, ST.PLAY.09 the mod wheel, ST.PLAY.10 the sustain pedal,
  ST.PLAY.11 tuning the instrument; and the second half of ST.PLAY.01's ninth criterion, that a
  keyboard without a wheel or a pedal loses only that control.
- **Takes in:** one MIDI message, and the instrument's settings for what each control reaches and how
  far.
- **Gives back:** nothing directly; it updates what `CAP.IO.PLAY` reads.
- **True before it is used:** the sounding set exists.
- **Guaranteed afterwards:**
  - With every control at rest, the samples produced are identical to those produced before this
    capability existed, bit for bit, across the collection's 1,312 patches. Asserted by
    `nothing_in_the_dx7_collection_changes_while_every_control_is_at_rest`, and on a bank of patches
    drawn across every parameter's range by `nothing_changes_while_every_control_is_at_rest`. This
    guarantee is written first because it protects every existing patch. It is also what a
    keyboard without a wheel or a pedal gets: a
    control whose message never arrives stays at rest, so the instrument plays as if it were there and
    untouched.
  - Pitch bend is a musical interval, the same for every sounding note, so a chord keeps its voicing.
    Asserted by `the_wheel_bends_every_note_by_the_same_interval`.
  - A fixed-frequency operator is not bent, asserted by `the_wheel_leaves_a_fixed_part_alone`; and is
    tuned, asserted by `tuning_moves_a_fixed_part_as_well`. The two are asserted separately and in
    opposite directions, because the rules are opposite and one test would let either be mistaken for
    the other.
  - A note held by the sustain pedal is indistinguishable from a note whose key is down, asserted by
    `a_note_held_by_the_pedal_matches_a_note_held_by_the_key`, compared bit for bit.
  - A destination nothing is pointed at cannot be reached by the wheel, asserted by
    `a_wheel_pointed_at_nothing_changes_nothing`; and the Volume destination is fully open in that
    case rather than closed, asserted by `an_unassigned_volume_destination_is_wide_open`. The second
    is the trap: without it an instrument with nothing assigned would play silently.
  - The mod wheel's LFO depth is heard from the first moment a note sounds, whatever the patch's LFO
    delay, while the patch's own LFO depth still waits out its delay, as on the DX7, and the larger of the two is used at each moment. Asserted by
    `the_mod_wheels_lfo_depth_is_heard_before_the_delay_ends`, for pitch and for amplitude: inside the
    longest delay the wheel's modulation is bit for bit what it is with no delay at all, and a full
    depth of the patch's own is not yet heard.
  - A control moved as fast as a hand can move it produces no step larger than the sound's own, asserted
    by `moving_a_control_quickly_makes_no_click`, which is how every other click in this component is
    measured.
  - While the mod wheel changes the LFO depth, a held note's block boundaries are no different from any
    other sample: each note carries, from block to block, the phase offset the LFO's pitch modulation
    owes for every change of that depth, so a new depth continues from where the old one had brought
    the phase. Asserted by `a_moving_mod_wheel_does_not_step_at_a_block_boundary`.
  - Changing the patch's own LFO while a note is held continues the note from where it was: a new Rate,
    Pitch depth, Pitch sens or Key sync is carried as a new wheel depth is, and the outgoing patch of a
    change's crossfade carries it too. Asserted by `turning_the_lfo_while_a_note_holds_does_not_dip`:
    the level of a held tone dips no further while each is changed by a step a block than the vibrato
    alone moves the reading. A note whose LFO and controls do not change is owed nothing, exactly,
    asserted by `a_held_note_owes_the_lfo_nothing_while_nothing_changes`.
  - A control message arriving with nothing sounding changes no sample and is remembered for the next
    note, asserted by `a_control_with_nothing_sounding_is_remembered`.
- **How it fails:** it cannot fail. A message naming a control this instrument does not use, or a value
  outside the range the message allows, is ignored.

Every test this capability names exists and passes.

| Test | Where it lives | What it settles |
|---|---|---|
| `a_moving_mod_wheel_does_not_step_at_a_block_boundary` | `crates/io/src/play/tests/performance.rs` | A moving wheel steps nothing at a block's edge |
| `turning_the_lfo_while_a_note_holds_does_not_dip` | `crates/io/src/play/tests/lfo.rs` | Rate, Pitch depth, Pitch sens and Key sync changed during a note dip the level no further than the vibrato alone |
| `a_held_note_owes_the_lfo_nothing_while_nothing_changes` | `crates/io/src/play/tests/lfo.rs` | Notes struck part-way into a block with Key sync off are owed exactly nothing while nothing changes |
| `nothing_changes_while_every_control_is_at_rest` | `crates/ui/src/run/tests/whole_banks.rs` | Every one of a bank of 32 patches drawn across every parameter's range, unchanged to the bit by controls at rest |
| `nothing_in_the_dx7_collection_changes_while_every_control_is_at_rest` | `crates/ui/src/run/tests/whole_banks.rs` | Every one of the collection's 1,312 patches, unchanged to the bit by controls at rest; needs the collection, so ignored by default |
| `the_wheel_bends_every_note_by_the_same_interval` | `crates/io/src/play/tests/performance.rs` | Three notes two octaves apart, each halved by a full bend at a range of twelve, agreeing to one part in ten thousand |
| `the_wheel_leaves_a_fixed_part_alone` | `crates/io/src/play/tests/performance.rs` | Bit for bit, at three wheel positions |
| `tuning_moves_a_fixed_part_as_well` | `crates/io/src/play/tests/performance.rs` | Measured in cents, and the opposite rule for the whole-patch shift asserted beside it |
| `a_note_held_by_the_pedal_matches_a_note_held_by_the_key` | `crates/io/src/play/tests/performance.rs` | Bit for bit across the release |
| `a_wheel_pointed_at_nothing_changes_nothing` | `crates/io/src/perform/tests.rs` | Every wheel position, on a static patch and one with LFO modulation |
| `an_unassigned_volume_destination_is_wide_open` | `crates/io/src/perform/tests.rs` | Exactly fully open at every position, and a working Volume control when something is pointed at it |
| `the_mod_wheels_lfo_depth_is_heard_before_the_delay_ends` | `crates/io/src/play/tests/performance.rs` | Inside the longest LFO delay, the wheel's pitch and amplitude modulation bit for bit as with no delay, and the patch's own full depth not yet heard |
| `a_control_with_nothing_sounding_is_remembered` | `crates/io/src/play/tests/performance.rs` | No sample produced, and the position carried into the next note |

`moving_a_control_quickly_makes_no_click` covers these controls too, and it discriminates: with the
correction that keeps an operator's phase continuous through a change of pitch taken out, a wheel
moved at full speed steps by 0.41 against 0.09 for the sound left alone; with it in place, 0.16.

`the_mod_wheel_reaches_the_sound_path` drives each of the three destinations through a message and
requires each to change the samples. A setting built and connected but reaching nothing passes every
other test above.

### CAP.IO.CUTOFF — end a released note that has fallen too quiet to hear

- **What it does:** watches each note the player has released, and when it has fallen a stated number
  of decibels below its own peak — or, if the second trigger is on, below everything sounding — ends
  it with a ramp instead of rendering it all the way down to silence.
- **Where it lives.** It is not one function but three pieces, each carrying its own marker in the
  code: tracking a note's peak, deciding whether it has finished, and the ramp's shape. They are
  called from inside `CAP.IO.PLAY`'s block filling, because a note's level and the total output are
  both known only while a block is being filled. It declares its own entry points rather than sharing
  `CAP.IO.PLAY`'s, because one list of dependencies above two capabilities satisfies both at once, so
  neither could be checked against the code.
- **Serves:** ST.PLAY.02, whose criteria 6, 7 and 8 are this capability's three promises — that nothing
  changes at rest, that the ending cannot be heard, and that fewer notes are alive at once; and
  ST.PLAY.21, note cutoff settings, whose subject is the person choosing where the trade sits.
  Internally, `CAP.IO.PLAY` uses it, because a note is ended in the middle of filling a block.
- **Takes in:** whether it is on at all; a threshold in decibels below the note's own peak; the
  hold, which limits how fast its reading of the note's level may fall, to 60 dB per hold time, so
  that a dip is not taken for a fall; the length of the ending ramp; which
  of three curves the ramp follows; whether the second trigger (Masking) is on; and its own
  threshold. A new instrument opens with the cutoff on at 25 dB below a note's own peak, and the
  second trigger on at 20 dB below everything sounding; the hold, the ramp
  and its curve open at half a second, ten milliseconds and linear.
- **Gives back:** nothing of its own. It ends notes, and what a caller sees is fewer notes alive.
- **True before it is used:** the note has been released. A note the player is still holding is never
  shortened, asserted by `a_note_still_held_is_never_shortened` against the same note with the setting
  off, bit for bit.
- **Guaranteed afterwards**, and these are the three that carry the story's criteria:
  - Turning it on changes no sample until it fires: bit for bit, up to the end of the block in which a
    note first falls below the threshold, which is the earliest the ramp can begin. Asserted by
    `turning_note_cutoff_on_changes_no_sample_before_it_fires`. This is the most important
    promise here, because the bookkeeping sits in the middle of the path that produces sound. Because a
    new instrument opens with the cutoff on, switching it off is what gives back exactly what the
    instrument produced before this capability existed. Same promise, same test.
    - That an instrument with note cutoff off produces exactly what it produced before note cutoff
      existed is what `ST.PLAY.02`'s criterion 6 asks for; an instrument at its defaults does not,
      because note cutoff opens on. No test inside this tree can compare against the instrument as
      it was before note cutoff existed: there is no build without the cutoff to compare against.
      What guards it is the sweep of a whole collection of DX7 banks against a baseline, an earlier
      sweep's report (`CAP.TOOLING.REFERENCE.SWEEP`), together with
      `Cutoff::changes_nothing()` gating every piece of the bookkeeping structurally. This is stated
      here because this list is the natural place to look for it, and it is not in it.
  - A note ended early ends without a step, at every threshold the control offers and under every
    curve — `note_cutoff_adds_no_step_at_any_threshold_or_curve`, against the click bound the
    engine publishes. The ramp is limited to no shorter than the curve needs at the threshold in force,
    so a person can choose the ramp's length but cannot choose one that clicks: a note ending without a
    step is this component's constraint and not its setting.
  - It is not inert. A lower threshold ends a note sooner, and every threshold ends it sooner than none
    — `a_lower_threshold_ends_a_note_sooner`; a patch whose carriers never fall silent is given an
    ending — `a_patch_whose_carriers_never_fall_silent_is_cut_off`; and a note buried under
    a loud one is ended by the second trigger —
    `a_note_far_below_everything_else_is_ended_by_the_second_half`.
  - The second trigger is a trigger and never a replacement —
    `masking_is_a_second_trigger_and_never_a_replacement`: alone it cannot end a note that is the only
    thing sounding, and adding it to the first takes nothing away.
  - A note is ended by a fall and not by a dip —
    `a_note_under_the_lfo_is_ended_by_a_fall_and_not_by_a_dip`, on a patch with deep LFO amplitude
    modulation.
  - Every setting, each operator's own pitch envelope and every note cutoff setting among them,
    crosses the handover from the interface as part of one whole patch value —
    `a_setting_handed_over_arrives_whole`, on a patch with every setting moved off its default — and
    a handover with nothing sent changes nothing —
    `a_handover_with_nothing_sent_changes_nothing`. The default patch has no own pitch envelopes, so
    its operators share one.
- **What no test here settles:** where the threshold should sit. What counts as too quiet to hear is a
  matter of hearing, and it is settled by listening: 25 dB below the note's own peak when the
  instrument opens. A machine can prove the ending has no step; it cannot prove nobody heard the note
  go. The rate at which the cutoff wrongly removes something audible at 25 dB was measured when that
  setting was chosen. The second trigger at 20 dB is not measured,
  and cannot be by the tool that measured the rest: that tool renders one note at a time, and a lone
  note is the very total the second trigger judges against, so it can never fire there. That is a gap
  in the evidence and not a claim that the rate is low.
- **How it fails:** it does not. There is no error path: a setting out of range is held inside it by
  the instrument, and with everything off the capability produces what the instrument produced before
  it existed.

### CAP.IO.RUN — the whole thing, running

- **What it does:** opens the audio output and the MIDI input, connects them to the renderer, runs
  until told to stop, and shuts both down.
- **Serves:** ST.PLAY.03 — starting cleanly, failing without leaving half of itself running, and
  releasing both devices are all its business. And ST.PLAY.04's fifth criterion: where the player
  names nothing, this is what chooses on their behalf and reports the two it chose. It bundles the
  capabilities above.
- **Takes in:** a device selection, a port selection, and the engine settings the renderer needs.
- **Gives back:** nothing while running; an error if either half could not be opened.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** on any exit, ordinary or by error, both the stream and the MIDI connection
  are closed and both devices released, asserted by `stopping_releases_every_device_it_opened`. A
  new setting from the interface reaches the audio thread whole, through a ring with one writer, and
  the newest setting sent wins; asserted by the handover tests in `crates/io/src/run/tests.rs`, among
  them `a_setting_handed_over_arrives_whole` and
  `settings_sent_before_any_is_taken_arrive_as_the_newest_only`; and what the audio thread plays is
  that setting, each split its own patch, asserted by
  `a_setting_set_and_flushed_is_what_the_audio_callback_plays`.
- **How it fails:** it returns the error from whichever half failed to open, having closed the other.
  It never leaves one half running.

## What it depends on

- `CAP.ENGINE.CHORUS.APPLY`, `CAP.ENGINE.REVERB.APPLY` and `CAP.ENGINE.WAVE.PREPARE`, all three
  consumed by `CAP.IO.PLAY`. The chorus and the reverb are the last two things that happen to every
  sample before it leaves the instrument, applied once over the whole block rather than once per note,
  which is the only place they can be applied once at all. Preparing a waveform turns a patch's
  settings into the form the renderer takes.
- `CAP.ENGINE.RENDER.SPREAD`, consumed by `CAP.IO.PLAY`, to turn the mono sum and the position-weighted
  sum into two channels before the chorus.
- `CAP.IO.CUTOFF` consumes nothing, and that is a statement rather than a gap. It reads numbers already
  in hand — a note's peak, the total level — and decides whether the note has finished. It calls into
  no other component.
- `CAP.ENGINE.RENDER.BLOCK` from `CMP.ENGINE.RENDER`, consumed by `CAP.IO.PLAY`, to produce the samples
  for each block. That capability takes the algorithm and the starting moment as arguments and holds no
  state of its own, so the sounding notes are this component's state, not the renderer's. That is why
  `CAP.IO.NOTES` consumes nothing: it updates a set that `CAP.IO.PLAY` then passes in.
- `CAP.ENGINE.RENDER.SETTINGS` from `CMP.ENGINE.RENDER`, consumed by `CAP.IO.RUN`, to obtain the
  available oversampling settings and the default, so the player is not asked to choose one before
  hearing anything.
- `CMP.PATCH`, for the patch itself: what a patch holds is turned into what the player renders here,
  beside the instrument's own settings. `CMP.PATCH` names no capability for a patch as such, so the
  wiring below has no row for it.

Four external components, all four declared in `crates/io/Cargo.toml`.

| Identifier | Library | Version | For |
|---|---|---|---|
| X.CPAL | `cpal` | 0.18.1 | opening an audio output and receiving the device's request for each block |
| X.MIDIR | `midir` | 0.11.0 | opening a MIDI input port and receiving messages |
| X.RTRB | `rtrb` | 0.4.0 | a ring buffer safe to use on the audio thread, so work can be handed to and from a worker, and a new setting from the interface to the audio thread, lock-free and allocation-free |
| X.AUDIO-THREAD-PRIORITY | audio_thread_priority | 0.38.0 | asking for real-time priority for the audio thread and each render thread |

The first two are the standard Rust choice for their job. Both use ALSA on Linux, and neither
performs synthesis of any kind.

`X.RTRB` was chosen over the alternatives because it is the only route that keeps the audio thread
free of both allocation and system calls without putting `unsafe` into the part of the instrument
that must never fail. The two alternatives were the standard library alone and a narrow `unsafe`
block written here.

`X.AUDIO-THREAD-PRIORITY` is Mozilla's, under the Mozilla Public License 2.0, used unmodified.
`cpal` can raise its own audio thread with the same library, through its `realtime` feature; that
feature is off, and this component raises the audio thread itself, because the feature asks for an
older version of the library, and the program would then carry two. The library's default
features are off. With them, on Linux it asks rtkit over D-Bus, and first sets the whole process's `RLIMIT_RTTIME` to
one block's duration: a thread busy for longer than that without blocking would draw `SIGXCPU`,
whose default action ends the program. Without them it sets `SCHED_FIFO` directly, needs nothing
beyond `libc`, and sets no limit.

## Wiring, in a form a program can read

```toml
component = "CMP.IO"
provides = ["CAP.IO.AUDIO.OPEN", "CAP.IO.PLAY", "CAP.IO.MIDI.LISTEN", "CAP.IO.NOTES", "CAP.IO.RUN",
"CAP.IO.DEVICES", "CAP.IO.PERFORM", "CAP.IO.CUTOFF", "CAP.IO.SEND"]

[consumes]
# The chorus and the reverb are the last two things that happen to every sample before it leaves the
# instrument, and preparing a waveform is what turns a patch's settings into something the renderer
# can use.
"CAP.IO.PLAY" = [
    "CAP.ENGINE.RENDER.BLOCK",
    "CAP.ENGINE.CHORUS.APPLY",
    "CAP.ENGINE.REVERB.APPLY",
    "CAP.ENGINE.WAVE.PREPARE",
    "CAP.ENGINE.RENDER.SPREAD",
]
"CAP.IO.RUN" = ["CAP.ENGINE.RENDER.SETTINGS"]
# CAP.IO.CUTOFF has no row, and that is a statement rather than an omission: it calls into no other
# component at all. It reads numbers already in hand and decides whether a note has finished. It has
# entry points of its own rather than sharing CAP.IO.PLAY's, because one `uses:` list above two
# capabilities satisfies both at once and neither could then be checked.
# CAP.IO.PERFORM has no row either. It works out a bend, a tuning and what the mod wheel opens of
# the patch's own LFO, and hands those to CAP.IO.PLAY; the pedal is CAP.IO.NOTES's. It never asks an
# envelope for an operator's level.

[stories]
"CAP.IO.NOTES" = ["ST.PLAY.01", "ST.TONE.01", "ST.TONE.02", "ST.PLAY.13", "ST.PLAY.14", "ST.PLAY.15",
"ST.PLAY.23"]
"CAP.IO.AUDIO.OPEN" = ["ST.PLAY.01", "ST.PLAY.03", "ST.PLAY.04"]
"CAP.IO.PLAY" = ["ST.PLAY.02", "ST.TONE.09", "ST.PLAY.06", "ST.PLAY.26"]
"CAP.IO.MIDI.LISTEN" = ["ST.PLAY.01", "ST.PLAY.03", "ST.PLAY.04"]
"CAP.IO.RUN" = ["ST.PLAY.03", "ST.PLAY.04"]
"CAP.IO.DEVICES" = ["ST.PLAY.04", "ST.PLAY.19"]
"CAP.IO.PERFORM" = ["ST.PLAY.01", "ST.PLAY.08", "ST.PLAY.09", "ST.PLAY.10", "ST.PLAY.11"]
"CAP.IO.CUTOFF" = ["ST.PLAY.02", "ST.PLAY.21"]
"CAP.IO.SEND" = ["ST.PLAY.24"]
```

**What this block does not record, and why.** Filling a block settles the sounding notes first, so
`CAP.IO.PLAY` uses `CAP.IO.NOTES`, and that is not written above. This block records what the
component consumes from *other* components; a capability using another from the same component is
internal structure, and the structural check refuses it as a dependency. The code says so in its own
`uses:` lines instead, which is where a reader looking for it will be.

## How it will be tested

**Hardware.** Two of the capabilities need real hardware, and a test that needs hardware cannot run in
the verification command. The split below is deliberate: the logic that could be wrong is tested by
machine, and what is left needs a person once.

- **CAP.IO.NOTES.** Fully by machine, and this is where the logic lives. MIDI messages are fed in as
  bytes from software; no keyboard is involved. Tests: `middle_a_is_the_reference_pitch`;
  `a_repeated_key_restarts_rather_than_doubling`; `a_note_off_for_a_silent_key_is_ignored`;
  `an_unknown_message_is_ignored`; and `a_key_press_reaches_the_next_block_whole`, which drives the
  note handler and the block filler together and asserts no block ever contains a half-applied change.
  Evidence: pass or fail under the verification command.
- **CAP.IO.PLAY.** By machine, against a fake device. The block filler is written to take a buffer
  rather than to know about devices, so the test supplies the buffer itself. Tests:
  `consecutive_blocks_join_without_a_seam`, comparing against one long render bit for bit;
  `no_buffer_grows_while_blocks_are_filled`; and `a_note_ending_has_no_step`, which produces the samples
  across a note ending and across one note being stolen for another, and asserts no jump between
  consecutive samples larger than the tolerance table's bound. A note beginning is covered by
  `a_note_starts_at_the_beginning_of_the_cycle`, which is the cheaper check, because starting at
  phase zero is what makes the start safe with oscillator key sync on, and with it off by
  `a_note_without_osc_key_sync_still_begins_without_a_click`. Two tests answer for memory:
  `no_buffer_grows_while_blocks_are_filled` shows that no buffer grows, and
  `a_block_filled_through_every_change_asks_for_no_memory` counts every allocation and release on
  the filling thread with a counting allocator, in a test binary of its own.
- **The long run and the latency.** By machine, and neither needs hardware.
  `a_long_run_does_not_grow` drives many thousands of note-on and note-off messages through the
  component and compares memory in use at the end against the start.
  `the_delay_from_message_to_sound_is_measured` records the samples between a message arriving and the
  first sample it affects, and enforces nothing until a bar is set beyond what holds by
  construction: one block and the limiter's lookahead.
- **CAP.IO.AUDIO.OPEN and CAP.IO.MIDI.LISTEN.** By machine only for their failure paths. Tests:
  `a_missing_device_is_an_error_not_a_panic`; `a_missing_port_says_what_is_available`;
  `closing_the_stream_releases_the_device`; `closing_the_connection_releases_the_port`. No test
  asserts that opening a port another program holds fails: through ALSA's sequencer it does not. The
  tests that open a real device need one and are left out of an ordinary test run (`#[ignore]`, with
  the device named); run where the device exists, they fail rather than pass when it is missing.
- **CAP.IO.RUN.** By machine for shutdown, where an audio output and a MIDI input exist
  (`stopping_releases_every_device_it_opened`), and by a person for sound: that a note is actually
  audible is the one thing no machine here can judge, and it is confirmed by playing the instrument
  from a MIDI keyboard.

## What is deliberately not here

- **Every MIDI message except the five `CAP.IO.NOTES` and `CAP.IO.PERFORM` read.** Aftertouch, the
  breath and foot controllers, and every other control change are ignored, and
  `docs/reference/dx7-performance-controls.md` names what each would reach if it were ever wanted.
- **Audio input.** Nothing this instrument does needs it.
- **Choosing the output device by preference.** This component takes the selection it is given, and
  the default is the system's default output.
- **Proof that the cable works.** That is checked by the player. If MIDI stops arriving while
  playing, suspect the cable before the software.
- **Where the note cutoff threshold should sit.** `CAP.IO.CUTOFF` states this under its own heading:
  what counts as too quiet to hear is a matter of hearing.
