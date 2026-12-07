# What the DX7 had besides its voice parameters

A list of the DX7's controls other than the parameters of a voice. Nothing here is written from
memory. Every entry cites its source.

## The distinction this document exists to draw

`docs/reference/dx7-parameter-coverage.md` counts 155 parameters, and every one of them belongs to a
single voice: the patch itself, as it is stored in a file. That is why the count is 155: it is the
length of one voice in the DX7's own bulk-dump format.

The DX7 also had settings that are not part of a voice at all. They govern how it responds to the
player's hands and feet while the patch stays the same, and none of them is stored in a voice. There
are fourteen of them in the DX7's own numbering, the function parameters, plus a further group that
exists only on the front panel.

"155 of 155 parameters reachable on screen" therefore does not mean "everything the DX7 had". It
means every parameter of one patch.

What this instrument reads of them: `Message::read` in `crates/io/src/notes.rs` reads note-on with
velocity, note-off, pitch bend, the mod wheel and the sustain pedal, and drops every other message,
including the foot controller, breath controller and aftertouch named below. *What this instrument
does about each* below lists what is built.

## Sources

1. **`Documentation/sysex-format.txt`, section E**, in the reference renderer's own source at the
   commit this project pins. It is the same file the voice byte map in
   `docs/reference/dx7-parameter-coverage.md` was read from, and it carries the function parameters
   as well as the voice.
2. **The reference renderer's own code**, `msfa/controllers.h` and `msfa/dx7note.cc`, for what each
   setting does to the sound, rather than what it is called.
3. **The DX7's operation manual**, for the front-panel controls that have no sysex number:
   [the function-mode summary](https://www.chipple.net/dx7/english/function.mode.html) and
   [the specifications page](https://www.manualslib.com/manual/196296/Yamaha-Dx7.html?page=68).

Where the renderer and the DX7 differ, this document says so. The renderer is a plug-in and adds
features the DX7 did not have; those are listed separately at the end, so that nothing of the
renderer's is mistaken for the DX7's.

## The fourteen settings the DX7 numbers

Read from source 1. Their numbers are the DX7's own, continuing past the voice's 155.

| No. | Setting | Range | What it does, from source 2 |
|---|---|---|---|
| 64 | Mono/poly mode | 0-1, 0 = poly | Monophonic or polyphonic |
| 65 | Pitch bend range | 0-12 | The bend range in semitones each way; 12 is an octave, so a two-octave span in all. Derived from the code rather than read: `porta.cpp` makes one semitone `(1<<24)/12`, and at range 12 a full wheel gives exactly `1<<24` |
| 66 | Pitch bend step | 0-12 | 0 bends continuously; otherwise the bend is quantised in steps of `step` semitones, and the range at 65 is ignored: a stepped bend always spans an octave each way. `12/step` is the number of steps, not their size, as `msfa/dx7note.cc` shows in three lines: `stp = 12 / step; pb = pb * stp / 8191; pb = (pb * (8191 / stp)) << 11`. Only six of the thirteen settings behave differently, `stp` being integer division: 1, 2, 3, 4, then 5 and 6 alike, then 7 to 12 alike |
| 67 | Portamento mode | 0-1 | Retain or follow. In mono mode, fingered or full-time |
| 68 | Portamento glissando | 0-1 | Whether portamento moves in semitone steps rather than continuously |
| 69 | Portamento time | 0-99 | The portamento time; 0 is instant |
| 70 | Mod wheel range | 0-99 | How much of the wheel's travel reaches its destinations |
| 71 | Mod wheel assign | 0-7 | Three bits: pitch, amplitude, EG bias |
| 72 | Foot control range | 0-99 | As for the mod wheel |
| 73 | Foot control assign | 0-7 | As for the mod wheel |
| 74 | Breath control range | 0-99 | As for the mod wheel |
| 75 | Breath control assign | 0-7 | As for the mod wheel |
| 76 | Aftertouch range | 0-99 | As for the mod wheel |
| 77 | Aftertouch assign | 0-7 | As for the mod wheel |

## What the four modulation sources do

Read from `msfa/dx7note.cc` rather than from any description. The behaviour differs from what the
names suggest.

The four sources are one mechanism with four inputs. The mod wheel, the foot controller, the breath
controller and aftertouch each have a range and the same three assignment bits. Each source
contributes `its position x its range / 100` to whichever of the three destinations it is assigned
to, and each destination takes the largest contribution rather than the sum, so two sources assigned
to the same destination do not add.

The three destinations:

- **Pitch.** It does not shift the pitch directly. It opens the voice's own LFO pitch modulation
  depth: the amount is multiplied by the LFO's value and the voice's pitch modulation sensitivity,
  and the larger of that and the voice's own pitch modulation depth is used. A mod wheel assigned to
  pitch therefore does nothing on a voice whose pitch modulation sensitivity is 0, however far it is
  pushed. This is the classic vibrato-on-the-wheel behaviour, and it is a modulation depth rather
  than a bend.
- **Amplitude.** The same arrangement for LFO amplitude modulation: the larger of the controller's
  contribution and the voice's own amplitude modulation depth. Tremolo on the wheel.
- **EG bias.** This one is direct. It attenuates the whole envelope output rather than acting through
  the LFO, so it works as a level control. When no source is assigned to EG bias, the DX7 holds it
  fully open (`controllers.h` sets it to 127 in that case), which is what makes an unassigned
  instrument sound normal rather than silent.

Pitch bend is separate from all four and is a genuine pitch shift, added to the note's pitch
alongside master tune before anything else acts on it.

## The front-panel settings with no number of their own

Read from source 3. They are real settings of the DX7 that no sysex message addresses, which is why
they are absent from the table above; that absence could easily be read as the DX7 not having them.

- **Master tune.** "Pitch is variable over a 150 cent range." The renderer carries it as
  `Controllers::masterTune` and adds it into the note's pitch, so it is a working part of the audio
  path rather than a front-panel convenience.
- **The volume slider**, which is an analogue control on the audio output rather than a setting.
- Edit recall, voice initialise, cartridge format, cartridge save and load, and battery check.
  These are operations rather than settings, and only the cartridge pair has any meaning here; this
  project's saved patches and bank import already cover it.

Function settings were not saved. Source 3: they "cannot be saved to memory after the DX is turned
off." That is worth knowing before deciding whether this instrument should save its equivalents. The
DX7's behaviour is not an argument either way, but saving them should be a decision rather than an
inheritance.

## The physical controls, from the specifications page

- 61 keys, C1 to C6, velocity and pressure sensitive. The pressure is channel aftertouch, not
  polyphonic aftertouch.
- **16-voice polyphony**, switchable to monophonic.
- A pitch wheel and a mod wheel.
- **Two foot-switch jacks:** sustain and portamento.
- **Two foot-controller jacks:** volume and modulation. The foot volume pedal is a second foot input
  and is not the foot controller of settings 72 and 73, which is the modulation one.
- **A breath controller jack** for the BC-1.
- **MIDI in, out and thru.**

The sustain pedal is not one of the fourteen and is not a setting. It is a switch, and the renderer
handles it as MIDI controller 64: notes held while it is down are not released until it comes up.
This instrument reads it (`Message::Sustain` in `crates/io/src/notes.rs`) for `ST.PLAY.10`.

## What this instrument does about each today

`Message::read` in `crates/io/src/notes.rs` matches note-on (`0x90`), note-off (`0x80`), pitch bend
(`0xE0`), and control change (`0xB0`) for the mod wheel (controller 1) and the sustain pedal
(controller 64), and returns `Ignored` for everything else. No parameter of a saved patch
corresponds to any of the settings above.

- **Built:** pitch bend with its range; the mod wheel, with its range and its three destinations,
  the third being the Volume destination that corresponds to EG bias (`ModAssign` in
  `crates/io/src/perform.rs`); the sustain pedal; master tune (`Tune` in the same file); polyphony
  from one voice upwards; and portamento, with its time, when it applies, and glissando (`Glide` in
  `crates/io/src/notes/glide.rs`).
- **Not built:** the foot controller, the breath controller and aftertouch.

## Rough cost, as an assessment rather than a plan

Sizes are estimates and have no measurement behind them. The estimates rested on two facts: a
Komplete Kontrol M32 had been connected and read live, with velocity and control changes among the
messages seen; and the engine already had the LFO's pitch and amplitude
modulation depths and their per-operator sensitivities, so a modulation source assigned to pitch or
amplitude is a new input to existing arithmetic. EG bias was the exception: nothing in the engine
then attenuated the whole envelope output from outside the voice.

| What | Cost | Why that size |
|---|---|---|
| Pitch bend, with its range and step | Half a day | A new MIDI message, a new instrument setting, one addition in the pitch path. The step behaviour is a quantiser and is the fiddly half |
| Mod wheel, foot controller, breath controller, aftertouch — pitch and amplitude | One day for the four together | One mechanism with four inputs; building one input and then three more is nearly the same work as building one. Reaches destinations the engine already has |
| The same four, EG bias | Half a day on top | The only genuinely new arithmetic: an attenuation of the whole envelope output |
| Master tune | Two hours | One number added into the pitch path beside the transpose already there |
| Sustain pedal | Two hours | A switch that defers note-off; the note handling in `CMP.IO` already owns note lifetime |
| Mono/poly and portamento | One to two days | Portamento needs a note to glide from, which means the note handling learns what was sounding before. The largest single item here |

The four modulation sources are the best value on this list: the mod wheel is one of them, nearly
every controller keyboard has one, and the destinations exist. Portamento is the one real piece of
work.

## What the reference renderer adds that the instrument did not have

Listed so that nothing of the renderer's is mistaken for the DX7's, a mistake this project has
already made once, about a break point.

- **MPE**: per-note pitch bend, with its own range. `Controllers::mpeEnabled`.
- **Microtuning**: arbitrary scales through `libMTSClient`, and a tuning state that reinterprets
  pitch bend in scale space.
- **Per-operator on/off switches**: `Controllers::opSwitch`, six characters. A studio convenience,
  not a voice parameter.
- **Arbitrary MIDI control-change mapping** to any voice parameter.

None of these is in the 155, none is in the fourteen, and none is inherited by this project by
virtue of measuring against that renderer.

## What follows for this instrument

Recorded here because each point changes what is worth building.

- Aftertouch has not been tested with a controller that sends it. Whatever is built for it can be
  tested by machine, but not yet played.
- Pitch bend, the mod wheel and the sustain pedal are built (release R14 in
  `docs/overview/build-order.md`).
- A foot pedal that is a switch is not the foot controller of settings 72 and 73. The DX7 had two
  kinds of foot input, listed separately in its specifications above: two foot-switch jacks, sustain
  and portamento, which are on or off; and two foot-controller jacks, volume and modulation, which
  are continuous. A switch pedal can drive sustain or portamento; it cannot drive the modulation
  destinations, which need a position rather than a state.

## The DX7 had no keyboard split

The DX7 had no keyboard split: no way to put two patches on different parts of the keyboard. Nothing
above contradicts that: the fourteen function parameters contain no split point, and the
specifications page describes one keyboard playing one voice.

This instrument has a keyboard split anyway, as bitimbral operation across two keyboard zones.
`ST.PLAY.15` asks for the feature on this instrument's own account, because this is a synthesiser
first and a DX7 second (`CHARTER.md`). There is nothing on the DX7 to measure it against.
