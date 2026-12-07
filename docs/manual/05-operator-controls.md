# 5. Operator controls

The **Waveform**, **Envelope** and **Keyboard scaling** groups show the operator being edited, the
one outlined in the Algorithm group. Click another operator's box to edit it. Every setting in this
chapter belongs to one operator, apart from the **All Ops** switches of the Envelope and Keyboard
scaling groups, which link the operators.

## Waveform

The graph at the top of the group draws one cycle of the operator's waveform as currently set.
Beside it is the operator's **Detune** dial; below are the **Ratio** and **Fixed** buttons, the
**Pitch** dial, the four shape dials, and **Level**, **Modulation**, **Feedback**, **Invert** and
**Reverse**.

### The four shape dials

| Dial | Range | A new operator | What it does |
|---|---|---|---|
| **α** | 0° to 90° | 0° | How far the waveform departs from the waveform closest to a sine at the current δ. At 0° it is that waveform, which at δ 1.00 is the near-sine: 99.998% of its energy is in the fundamental, and its other harmonics together are about 48 dB below it. At 90° the waveform has no energy at the fundamental. |
| **β** | 0° to 360° | 180° | The direction in which the waveform departs from the one closest to a sine. It is an angle, so its ring has no ends: 0° and 360° are the same. |
| **γ** | 0° to 180° | 90° | The second angle of that direction. |
| **δ** | 0.00 to 1.00 | 1.00 | Where the waveform's two polynomial pieces join, from the start of the cycle (0.00) to its middle (1.00). |

β and γ have no effect while α is at either end of its range. Every waveform the four dials make is
continuous in value, slope and curvature throughout the cycle. The graph shows the waveform as each
dial is turned.

### Invert and Reverse

- **Invert** inverts the waveform's polarity. It gives the waveforms that lie beyond α's 90°, up to
  the inverted form of the waveform at α 0°.
- **Reverse** reverses the waveform in time, which moves the join to its mirror position in the
  second half of the cycle, the half δ does not reach.

Both change only the phases of the waveform's harmonics, not their levels. On a modulator they can
change the spectrum of the operators it modulates, itself included through Feedback. Reverse can also
change a carrier's spectrum while the carrier is itself modulated. Otherwise a carrier sounds the
same, except where its harmonics sum with another carrier's at the same frequencies. Turning a
switch off again restores exactly the patch you had.

### Pitch

The **Ratio** and **Fixed** buttons above the large dial choose how the operator's frequency is set.

**Ratio**: the frequency is a multiple of the frequency of the note played. The **Pitch** dial has
three rings, each with its reading under the dial, left to right:

- **Coarse**, such as `x1`: whole numbers from 1 to 32; 1/2, 1/3, 1/4, 1/5, 1/6 and 1/8; and 2/3,
  3/4, 4/3, 3/2, 5/4, 5/3, 5/2, 7/4, 7/2 and 9/2. Fractions are written as decimals to at most three
  places, such as `x0.5`, `x1.5` and `x0.667` for 2/3. A ratio typed in sets the nearest of them.
- **Fine**, such as `1.00000`: a multiplier from 1.00000 to 1.99900.
- **Detune**, such as `0.00 c`: ±25 cents, the same at every key.

The operator's frequency is the note's frequency times the three multiplied together. `x1`,
`1.00000` and `0.00 c` give exactly the frequency of the note played.

**Fixed**: the operator runs at one frequency, whatever note is played, from 1 Hz to about
9,772 Hz. Pressing Fixed sets 440 Hz, and the dial is then labelled **Frequency**, with one ring.
Its travel is logarithmic in frequency: equal movements of the ring give equal intervals. Pressing
**Ratio** brings back the ratio the three rings held.

### Detune

**Detune**, from −7 to +7, is the DX7's detune. On a ratio operator the shift in cents is smaller
on higher notes. Two carriers at the same ratio, detuned in opposite directions, beat.

On a fixed-frequency operator only +1 to +7 have an effect, raising its frequency by about 1 cent a
step, by the same interval at every frequency. At 0 and below the dial is dimmed, and its
tooltip says "On a fixed-frequency operator, only positive detune has an effect."

### Level, Modulation and Feedback

Each is the value at velocity 127; **Vel sens** only reduces it at lower velocities. The envelope,
keyboard level scaling and LFO amplitude modulation scale all three.

| Dial | Range | A new operator | What it does |
|---|---|---|---|
| **Level** | off to 0.0 dB | 0.0 dB | Output level. Dimmed unless the operator is a carrier. |
| **Modulation** | 0.0000 to 8.0000 | 1.1892 | RMS phase deviation the operator causes in each operator it modulates, in cycles of the modulated operator. The peak deviation is this times the modulator waveform's peak-to-RMS ratio, about 1.41 for the near-sine. Dimmed unless the operator modulates another. |
| **Feedback** | 0.0000 to 1.3000 | 0.0000 | The amount of the operator's own output fed back to modulate its phase, in the same units as Modulation. Higher settings add more harmonics; above about 0.5 the output becomes noise-like, and at lower settings on waveforms with stronger harmonics. Dimmed unless the operator is a carrier or a modulator. |

**Level** has a fader law: half its travel is about −18 dB, a quarter about −36 dB, and the bottom
tenth of its travel falls to off. It reads in steps of 0.1 dB. You can type a level in decibels,
with or without `dB`, or type `off`.

0.0 dB is the DX7's full output level plus the 5.3 dB the DX7 adds at velocity 127 with velocity
sensitivity 7. So an imported DX7 operator at full output level reads −5.3 dB at Vel sens 0, about
0.75 dB higher for each step of Vel sens, and 0.0 dB at Vel sens 7, and gives the same output level
as on the DX7 at every velocity.

Every waveform has the same RMS level, so changing an operator's waveform does not change a
carrier's RMS output level or a modulator's RMS phase deviation.

## Envelope

The Envelope group sets how the operator's output level changes during a note. On a carrier that is
the amplitude envelope; on a modulator it is how its modulation, and so the timbre, changes.

The graph draws the envelope against time, from 1 ms to 10 s on a logarithmic scale, with the
moment the key is released marked **key up**. It shows the envelope as set and is not animated
during notes.

There are eight controls: **Rate 1** to **Rate 4**, from 0 to 99, and **Level 1** to **Level 4**,
from 0.0 dB down to off.

1. A note starts silent. While the key is down the envelope travels to **Level 1** at **Rate 1**,
   then to **Level 2** at **Rate 2**, then to **Level 3** at **Rate 3**, and stays at Level 3.
2. When the key comes up, it travels from wherever it has reached to **Level 4** at **Rate 4**.

Higher rates are faster. A **Level 4** of off means the operator's output falls to silence after
release. The segments have the DX7's curves: every decay is linear in decibels.

The four levels are in decibels, like the operator's **Level**, and move in the DX7's envelope level
steps, about 1.5 dB apart near the top, so an imported DX7 patch's envelope levels are reproduced
exactly. A wheel notch moves a level one step. You can type a level in decibels, with or without
`dB`, or type `off`; the nearest step is set.

A new operator's envelope is Rate 1 83, Rate 2 38, Rate 3 99, Rate 4 70, and Level 1 0.0 dB, Level 2
and Level 3 −3.0 dB, Level 4 off.

### Rate scaling

**Rate scaling**, from 0 to 7, beside the graph, makes the envelope run faster on higher notes. At 0
the envelope's rates are the same on every key. The graph shows the envelope without rate scaling.

### All Ops

The **All Ops** switch in the corner of the envelope graph links the operators' envelopes. It is off
in a new patch.

- **On**: every operator takes the envelope of the operator being edited, Rate scaling included.
  From then on a change to one operator's envelope is made to all of them, and an operator added or
  reset takes the shared envelope.
- **Off**: each operator's envelope is set on its own again. Turning it off changes no envelope.

The switch is saved with the patch.

## Keyboard scaling

Keyboard scaling is keyboard level scaling: it raises or lowers the operator's output level on
either side of a break point. The graph draws the operator's level across the keyboard, with a tick
at every C from C1 to C8 and the break point marked.

- **Break** is the break point, from F0 to G#8. Keys are named with middle C as C4, as everywhere
  on the screen. An imported break point is placed where the DX7's scaling actually begins, which
  is four semitones below the key the DX7's display names: a break point a DX7 shows as C3 reads
  here as G#3. You can type a key name, such as `C4` or `F#3`, into its reading.
- **Depth below** and **Depth above**, from 0 to 99, are how much the level changes towards the
  bottom and the top of the keyboard. At 0 the level on that side is not changed.
- **The curve buttons**, in two rows of four: the upper row for keys below the break point, the
  lower row for keys above it. Left to right they are **−Lin**, **−Exp**, **+Exp** and **+Lin**: −
  lowers the operator's level away from the break point and + raises it; Lin changes the level in
  equal steps, one for every three keys, as on the DX7, and Exp changes it little near the break
  point and more further away. Hover over a button to see its name, such as "−Exp, above the
  break point".

These are the DX7's curve names, so each curve on a DX7 patch chart corresponds directly to a
button.

The two + curves cannot raise an operator above the DX7's full output level plus what the DX7's
velocity sensitivity at the operator's Vel sens adds at velocity 127: a Level of −5.3 dB at Vel
sens 0, about 0.75 dB higher for each step of Vel sens, and 0.0 dB at Vel sens 7. An operator
already at that limit is not raised at all. A new operator, at 0.0 dB and Vel sens 2, is above its
limit of about −3.8 dB, so the + curves have no effect on it until its Level is lowered. Nothing
on the screen says when this is so.

### All Ops

The **All Ops** switch in the corner of the keyboard scaling graph links the operators' keyboard
scaling and Vel sens. It is off in a new patch.

- **On**: every operator takes the break point, depths, curves and Vel sens of the operator being
  edited. From then on a change to one operator's is made to all of them, and an operator added or
  reset takes them too.
- **Off**: each operator's are set on its own again. Turning it off changes no setting.

The switch is saved with the patch.

### LFO depth

**LFO depth**, from 0 to 3, is the operator's amplitude modulation sensitivity: how much of the
LFO's amplitude modulation is applied to it. The LFO's **Level** dial sets the amplitude modulation
depth. A new operator has LFO depth 3. The dial is dimmed while the LFO's Level is 0. See
[The LFO](06-pitch-envelope-and-lfo.md#the-lfo).

### Vel sens

**Vel sens**, from 0 to 7, is velocity sensitivity. At velocity 127 the operator's Level,
Modulation and Feedback are as set, whatever Vel sens is; the lower the velocity, the more they are
reduced, and the higher the setting, the larger the reduction. At 0 velocity has no effect on the
operator. On a modulator it changes the timbre, because lower velocities reduce its modulation. A
new operator has Vel sens 2.

Changing Vel sens does not change the operator's Level. It does change how far the + curves can
raise it; see [Keyboard scaling](#keyboard-scaling).
