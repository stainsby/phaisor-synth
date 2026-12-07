# 11. Differences from the DX7

This chapter lists every way phaisor-synth differs from a Yamaha DX7 with firmware 1.8, topic by
topic, including how each difference affects an imported DX7 patch, and ends with what the DX7 has
that this instrument lacks.

## Sound generation

- **Waveforms.** Each DX7 operator's oscillator generates a sine wave. Here each operator's waveform
  is a parametric Hermite polynomial, shaped by α, β, γ and δ with Invert and
  Reverse. Every waveform has the same RMS level. A new operator's waveform, which imported
  operators also take, is a near-sine: 99.998% of its energy is in the fundamental, and its other
  harmonics together are about 48 dB below it.
- **Evaluation.** The DX7 computes each operator from logarithmic sine and exponential tables in
  fixed point. Here each waveform value is computed directly from the polynomial in 64-bit floating
  point, with no tables.
- **Sample rate.** The DX7 runs at 49,096 Hz. Here the engine runs at the audio interface's sample
  rate times the oversampling factor. Feedback loops are computed at 49,096 steps per second
  whatever that rate, so feedback gives the same result at every sample rate and oversampling
  setting.
- **Oversampling.** The DX7 has none, and aliases at high modulation indexes. Here oversampling runs
  from ×1 to ×16; the default is ×4. At ×1 components above half the interface's sample rate fold back,
  where on the DX7 the limit is half of 49,096 Hz.
- **Output.** The DX7's digital-to-analogue converter and analogue output stage alter its output
  signal; neither is modelled here.
- **Several carriers.** The DX7 sums its carriers without scaling, so six carriers at full level
  reach up to six times the amplitude of one. Here, when the carriers' Levels add up to more than
  one carrier at full Level, the sum is divided by that total, so the summed carriers never exceed
  the amplitude of one carrier at full Level.

## Operators and routing

- **Algorithms.** The DX7 has thirty-two fixed algorithms. Here any operator can modulate any other,
  provided no loop forms, and any operator can be a carrier and a modulator at once. The DX7's
  thirty-two algorithms are available as presets.
- **Number of operators.** The DX7 always uses six. Here a patch has one to six, added with Add op
  and Clone op and removed with Remove op. An imported patch has all six.
- **Chain length.** The DX7's longest chain is four operators. Here it can be six.
- **Feedback.** The DX7 has one feedback loop per algorithm, on the operator the algorithm names,
  with one setting from 0 to 7. Here every operator has its own Feedback, from 0 to 1.3 in steps of
  0.0001, and several operators can have feedback at once. A feedback loop through two or more
  operators occurs only in the presets for DX7 algorithms 4 and 6, which have one.
- **Feedback and output level.** On the DX7 the amount of feedback rises and falls with the
  operator's output level. Here Feedback is its own setting: changing Level or Modulation leaves it
  as it is.
- **Level and Modulation.** On the DX7 one parameter, output level, 0 to 99, sets both a carrier's
  amplitude and a modulator's modulation index. Here they are two controls: Level, in dB, for a
  carrier, and Modulation, the RMS phase deviation in cycles, from 0 to 8, about three times the
  DX7's largest modulation index.
- **Level units.** The DX7's output level runs from 0 to 99. Here Level is a fader from off to
  0.0 dB in 0.1 dB steps; 0.0 dB is the DX7's output level 99 at velocity 127 with velocity
  sensitivity 7.

## Envelopes

- **Levels in dB.** The DX7's envelope levels run from 0 to 99. Here they read in dB and move in the
  DX7's own steps, so imported levels are reproduced exactly.
- **The fastest rates.** The DX7's fastest settings finish within about 1.5 ms. Here no segment is
  shorter than about 3 ms, so the fastest attacks are slightly slower and no segment produces a
  click.
- **All Ops.** The DX7 edits each operator's envelope separately. Here the Envelope group's All Ops
  switch links every operator's envelope, Rate scaling included.

## Pitch

- **Coarse.** The DX7 offers 0.5 and 1 to 31. Here coarse offers 1 to 32, the fractions 1/2, 1/3,
  1/4, 1/5, 1/6 and 1/8, and 2/3, 3/4, 4/3, 3/2, 5/4, 5/3, 5/2, 7/4, 7/2 and 9/2.
- **Fine.** The DX7 multiplies by 1.00 to 1.99 in steps of 0.01. Here fine runs continuously from
  1.00000 to 1.99900.
- **Detune.** The DX7 has Detune from −7 to +7, whose shift in cents decreases as the note rises.
  Here a detune of ±25 cents, the same at every key, is added to it.
- **Fixed frequency.** The DX7 has four decades of 100 steps, about 40 cents apart. Here fixed
  frequency is continuous from 1 Hz to about 9,772 Hz.
- **Pitch envelope per operator.** The DX7 has one pitch envelope for all operators. Here, with the
  Pitch envelope group's All Ops switch off, each operator has its own, and an operator's own pitch
  envelope changes its frequency even when it is set to a fixed frequency.
- **Pitch bend on fixed frequencies.** Pitch bend does not change the frequency of a fixed-frequency
  operator here.
- **Key names.** The DX7 calls middle C "C3". Here it is C4 everywhere.
- **Concert tuning.** The DX7's master tune covers about 150 cents. Here Concert tuning covers the
  same span, 421.3 Hz to 459.5 Hz, in one-cent steps, read and typed in hertz.

## LFO

- **Key sync.** In poly mode the DX7 restarts its LFO at every note-on when key sync is on. Here it
  restarts only at the first note of a phrase, so a note added to a held chord does not restart it.
  See [Key sync](06-pitch-envelope-and-lfo.md#key-sync) for what a phrase is.
- **Delay.** The DX7 restarts the LFO delay at every note-on. Here it starts only at the first note
  of a phrase.
- **With the keyboard split,** each side's voices take the LFO's rate, waveform, delay, key sync
  and depths from their own patch. On both sides the delay starts, and with Key sync on the LFO
  restarts, at the first note of a phrase on either side.

## Keyboard scaling and velocity

- **Velocity.** On the DX7 velocity sensitivity raises an operator above its output level at high
  velocities, by up to 5.3 dB, as well as lowering it at low ones. Here Level, Modulation and
  Feedback are the values at velocity 127, and Vel sens only reduces them at lower velocities. An
  imported operator's Level, Modulation and Feedback are raised by what the DX7 adds at velocity
  127, so they match the DX7's at every velocity.
- **Velocity resolution.** The DX7 reads velocity in 32 steps. Here it is read in 64.
- **Break point.** The DX7 shows its break point by key name. Here an imported break point is
  placed where the DX7's scaling begins, four semitones below the key the DX7 names, and reads in
  this instrument's key names, so a DX7's C3 reads G#3.
- **All Ops.** The Keyboard scaling group's All Ops switch links every operator's keyboard scaling
  and Vel sens. The DX7 has no equivalent.

## Performance controls

- **Mod wheel destinations.** The DX7 sends the wheel to LFO pitch, LFO amplitude and EG bias. Here
  the destinations are LFO Pitch, LFO Level and Volume. EG bias on the DX7 lowers the level only of
  operators whose amplitude modulation sensitivity is above 0, so its effect depends on the patch,
  and it has none on a patch without such operators; Volume here lowers the level of the whole
  output.
- **Glide.** The DX7 has portamento with Retain and Follow modes in poly, Fingered and Full time in
  mono, and glissando as a switch, applied while its portamento footswitch is held. Here Glide has
  five modes, Off, Portamento, Legato portamento, Glissando and Legato glissando, at any polyphony,
  with thirty Glide time settings from instant to 3 s per octave.
- **Pitch bend.** Range and Step work as the DX7's pitch bend range and step. Here a Pitch bend
  switch turns the wheel off and keeps the settings, and the wheel is read at its full 14-bit
  resolution; the DX7 reads 7 bits.
- **Volume.** The DX7 has a volume slider and responds to MIDI volume. Here Volume is a dial from −∞
  to +18.1 dB and is not controlled over MIDI.

## Voices and the split

- **Polyphony.** The DX7 has 16 voices. Here Polyphony runs from 1 to 128; the default is 16.
- **Releasing notes.** On the DX7 a note in its release occupies a voice, so when all 16 voices are
  in use a new note cuts a release short. Here Polyphony counts only notes whose key is down or that
  the sustain pedal holds; notes in their release sound in addition and do not count against it.
- **Mono.** In the DX7's mono mode a legato note does not restart the envelopes, and releasing a key
  returns the pitch to a key still held. Here, at Polyphony 1, every note restarts the envelopes,
  and releasing a key does not return to a key still held.
- **Note cutoff.** On the DX7 a released note continues to the end of its release. Here note
  cutoff, on by default, ends a released note once its level falls 25 dB below its own peak, or
  20 dB below the level of the whole output, so long release tails end sooner.
- **Split.** The DX7 has one patch active at a time. Here the keyboard can be split, with a patch
  on each side.

## Effects

- **Effects.** The DX7 has no effects and a mono output. Here there are chorus, reverb, and Spread,
  which pans each note according to its key. Spread defaults to 33%, so the output of a newly installed
  instrument is not mono.

## Patches, banks and import

- **Storage.** The DX7 stores 32 voices in internal memory, and more on cartridges. Here patches are
  files in named banks of any number and size. HOME is a read-only bank of fourteen patches supplied
  with the instrument, not the DX7's factory voices; MY SOUNDS is your own bank.
- **Names.** The DX7 allows 10 characters. Here names have no length limit.
- **Import.** The DX7 receives single voices and 32-voice banks over MIDI. Here 32-voice bank files
  are imported from disk, one file or a folder at once, with duplicates skipped. Single-voice files
  are not accepted, and nothing is sent or exported.
- **Saving.** The DX7 stores a voice to a numbered memory location. Here Save asks for a name and a
  bank and asks before replacing a patch, with Rename, Delete, an "(edited)" mark, and a question
  before unsaved changes are discarded.
- **Choosing.** The DX7 has 32 voice buttons. Here there are two patch lists, each with a bank
  selector and a search box.

## The screen and editing

- **The panel.** The DX7 shows one parameter at a time on a two-line display. Here every setting of
  the operator being edited is on screen at once, with graphs of the waveform, envelope, keyboard
  scaling, pitch envelope and routing.
- **Several operators at once.** Shift-click or Ctrl-click selects several operators, and a change to
  the waveform, envelope, keyboard scaling, LFO depth, Vel sens or own pitch envelope of the
  operator being edited is made to all of them; Level, Modulation, Feedback and the frequency
  settings stay each operator's own. See
  [Editing several operators at once](04-algorithm-and-operators.md#editing-several-operators-at-once).
- **New patch.** The DX7's voice initialise gives six operators, algorithm 1 and operator 1 alone at
  full level. Here New gives a patch with one operator, a carrier; its settings are in the "A new
  operator" columns of [Operator controls](05-operator-controls.md) and the "A new patch" column of
  [Pitch envelope and LFO](06-pitch-envelope-and-lfo.md).
- **Names of DX7 parameters here:**

  | DX7 | Here |
  |---|---|
  | Output level | Level and Modulation |
  | Amplitude modulation sensitivity | LFO depth |
  | Pitch modulation sensitivity | Pitch sens |
  | LFO pitch modulation depth | Pitch, in the LFO group |
  | LFO amplitude modulation depth | Level, in the LFO group |
  | Oscillator key sync | Retrigger |
  | Key velocity sensitivity | Vel sens |
  | Left and right scale depth | Depth below and Depth above |
  | Break point | Break |

## MIDI

- **Channel.** The DX7 receives on one chosen channel. Here messages on every channel are received.
- **What is received.** Here only notes with their velocity, pitch bend, the mod wheel and the
  sustain pedal are received. The DX7 also receives program change, aftertouch, breath and foot
  controllers, data entry, volume, the portamento switch, all-notes-off and SysEx.
- **Output.** The DX7 has MIDI out and thru. Here there is no MIDI output.

## What the DX7 has that this instrument lacks

- Breath controller, foot controller and aftertouch, each with its own range and destinations; a foot
  volume pedal; a portamento footswitch.
- A true mono mode, and Retain and Follow portamento.
- Operator on/off switches, EG copy, Compare and Edit recall.
- Cartridges and memory protect.
- Single-voice import, export, MIDI dumps, program change, a MIDI channel setting, and MIDI out.
- A built-in keyboard, wheels, sliders and display.
