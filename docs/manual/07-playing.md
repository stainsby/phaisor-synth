# 7. Playing

Apart from Vel sens, which is saved with the patch, everything in this chapter belongs to the whole
instrument. It is not saved with a patch, so loading a patch leaves it where you set it, and the
instrument keeps it from one session to the next.

## Play and stop

**Play**, in the Performance group, opens the audio output and the MIDI input and starts the
instrument. While the instrument is running it is a **Stop** button; press it to stop, which
releases both. See [The first start](01-installing-and-starting.md#the-first-start).

## Output

**Volume** is the master volume, from `−∞ dB` to +18.1 dB. The default is +0.0 dB, which the mark
on its ring shows and where a double-click on the selected ring returns it. Type a level in decibels,
or `−∞ dB` or `-inf` for silence. Its inner ring is a fine adjustment.

At or below the mark, six notes held at velocity 127 on any HOME patch stay within full scale.
Above it, a chord at high velocity can reach full scale. Nothing clips at any setting: a
brick-wall peak limiter on the output, after the reverb, holds the peaks at full scale. It looks
1.5 ms ahead and adds that much latency. Below full scale it changes nothing; once it has acted,
the level comes back to normal over a few hundred milliseconds.

## Effects

The signal passes through the chorus and then the reverb. With **Reverb level** off, **Chorus** off
and **Spread** off, the effects leave the signal unchanged, and both channels carry the same signal.

| Control | Range | Default | What it does |
|---|---|---|---|
| **Reverb level** | off to 0.0 dB | off | Level of the reverb's output, in decibels below its maximum. |
| **Room size** | 0.00 to 1.00 | 0.50 | Sets the feedback gain of the reverb's comb filters, and so its decay time. Dimmed while Reverb level is off. |
| **Width** | mono to 100% | 50% | Reverb stereo width. At mono both channels carry the same reverb; at 100% each channel's reverb comes from its own, independent network. Dimmed while Reverb level is off. |
| **Chorus** | **Off**, **I**, **II** | Off | Each channel has its own delay line, around 3.2 ms, swept by a triangle wave, the two channels in opposite directions. I sweeps it by ±0.9 ms at 0.5 Hz; II by ±1.8 ms at 0.83 Hz. Both make the output stereo. |
| **Spread** | off to 100% | 33% | Pans each note by key, linearly from A0 at the left to C8 at the right. At 100% A0 is hard left and C8 hard right. At 33% they are a third of the way from the centre to each side, with the far channel 6 dB below the near one. |

## Pitch bend

- **Pitch bend** turns the pitch wheel on or off. With it off, the wheel has no effect, and
  **Range** and **Step** are greyed and keep their settings. It is on by default.
- **Range**, from 0 to 12, is the bend range in semitones each way, read as `2 st` and so on. The
  default is 2. Pitch bend does not change the frequency of fixed-frequency operators.
- **Step**, from 0 to 12, is 0 for a continuous bend. Above 0 the bend is quantised in steps, and a
  stepped bend spans an octave each way whatever Range says. The step is 12 divided by the number
  of whole Steps that fit in an octave: 1 to 4 and 6 give steps of that size, 5 gives steps of 6
  semitones, and 7 to 12 give one octave step.

## The mod wheel

The three buttons under **Mod wheel** choose what the wheel does. Each is a separate switch, and any
combination can be on. They are icons; hover over one to see what it is.

- **LFO Pitch** ("LFO Pitch — vibrato"): the wheel sets the depth of the patch's LFO pitch
  modulation.
- **LFO Level** ("LFO Level — tremolo"): the wheel sets the depth of the patch's LFO amplitude
  modulation.
- **Volume** ("Volume — wheel down is silence"): the wheel sets the instrument's output level
  directly, not through the LFO. With the wheel at the bottom the instrument is silent.

The names of the destinations that are on are shown under the buttons, joined by `+`, or "off" when
none is. LFO Pitch is on by default.

**Mod depth**, from 0 to 99, scales the wheel's effect on those destinations. The default is 99. At 0
the wheel has no effect at any position.

The two LFO destinations apply the patch's own LFO, at a depth the wheel sets, rather than adding
modulation of their own, so they depend on the patch:

- **LFO Pitch** has no effect on a patch whose **Pitch sens** is 0.
- **LFO Level** has no effect on a patch where no operator has an **LFO depth** above 0.

When a destination has no effect on the loaded patch, its button is greyed and its tooltip says
why, for example "Inactive: this patch's Pitch sens is 0." It can still be switched on or off,
because another patch may use it.

The wheel's LFO modulation applies from the start of a note, whatever the patch's LFO **Delay**.
Where the patch has its own LFO depth too, the larger of the two is used.

## The sustain pedal

The sustain pedal holds notes after their keys are released, until the pedal comes up. A note held
by the pedal that is played again restarts its envelopes from the beginning.

## Glide

The five **Glide** icon buttons choose how the pitch moves from one note to the next. The name of
the one chosen is shown under them, and each button's tooltip gives its name.

| Button | What it does |
|---|---|
| **Off** | Every note starts at its own pitch. Glide is off by default. |
| **Portamento** | Every note's pitch glides from the pitch of the previous note, whether or not the previous key is still down. |
| **Legato portamento** | A note glides only when its key goes down before the previous key comes up. |
| **Glissando** | Every note's pitch moves in semitone steps from the previous note's pitch to its own. |
| **Legato glissando** | As Glissando, but only when the keys overlap. |

**Glide time** is the time a glide takes per octave, from `instant` to `3 s/oct` in thirty
steps, read as `100 ms/oct` and so on; a wider interval takes longer. A number typed in is
milliseconds, or seconds with `s`, and the nearest step at or below it is taken. It is dimmed while
Glide is off. Choosing a glide mode while Glide is off and the time is instant sets the time to
100 ms/oct.

## Velocity

Each operator's velocity sensitivity is set with its **Vel sens**, in the Keyboard scaling group.
See [Vel sens](05-operator-controls.md#vel-sens).

## Splitting the keyboard

The keyboard can be split so that the left hand plays one patch and the right hand another. Each side
has its own patch list in the Patches panel: **Upper** at the top and **Lower** below.

The **Split** slider between the two lists sets the split point. Every key below it is assigned to
the Lower patch, and every key at or above it to the Upper patch. The reading beside **Split** names
the point:

- **Upper only**, at the left end: the whole keyboard is assigned to the Upper patch. This is the
  default.
- **C1**, **C2**, **F2**, **C3**, **F3**, **C4**, **F4**, **C5**, **F5**, **C6**, **F6** and **C7**:
  the keyboard is split at that key.
- **Lower only**, at the right end: the whole keyboard is assigned to the Lower patch.

Every key name on the screen counts middle C as **C4**: the Split reading, the **Break** dial and the
computer keys text alike. A split at **C4** is at middle C.

Moving the slider to an end turns the other side's patch off. If that patch has unsaved changes, the
instrument asks first: "This turns the upper patch off. Discard its unsaved changes?", or the same of
the lower patch.

The list of a side assigned no keys is greyed. If you move the split while holding a note, that
note continues on the side it started on; the next note is assigned by the new split.

### Editing either side

The Patch panel edits one side at a time, and that side's heading, **Upper** or **Lower**, is drawn
in amber. Choosing a patch in a list loads it and brings the Patch panel to that side. To edit the
other side again without loading anything, press the patch name in that side's heading; the name's
tooltip says so. A side assigned no keys cannot be
selected for editing this way. Both sides keep their own edits while you switch between them.

## The computer keyboard

To play without a MIDI keyboard, open **Settings** and press **Computer keys**. Then:

- **A**, **S**, **D**, **F**, **G**, **H**, **J**, **K**, **L**, **;** and **'** are the white keys
  from C.
- **W**, **E**, **T**, **Y**, **U**, **O** and **P** are the black keys.
- **Z** and **X** shift the keys down and up an octave; the A key's note ranges from C-1 to C8.
- **C** and **V** step the velocity down and up through 1, 32, 64, 80, 100 and 127.

The keys are identified by their position, not by the character they print, so the layout is the
same on any national keyboard. The text beside **Computer keys** shows which note the A key sends
and the velocity; by default it reads "A is C4, velocity 100." Keys held with Ctrl or Alt send no
note, and nor does typing into a text box. When the window loses keyboard focus or is hidden, every
note held from the computer keyboard is released.
