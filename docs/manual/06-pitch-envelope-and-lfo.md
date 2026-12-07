# 6. The pitch envelope and the LFO

Both are part of the patch and saved with it.

## The pitch envelope

The **Pitch envelope** group, at the bottom left of the Patch panel, changes the pitch during a note,
for example a rise or fall at the start, a fall after release, or a slow drift. The graph draws the
pitch against time, from 1 ms to 10 s, with the middle line meaning no shift.

It has eight dials, from 0 to 99: **Rate 1** to **Rate 4** above, and **Level 1** to **Level 4**
below.

- **Level 1** to **Level 4** are pitches. **50 is no shift**; above 50 is higher and below is lower,
  from four octaves down at 0 to just under four octaves up at 99. Near 50 each step is 1/32 of an
  octave; the steps grow towards the ends.
- **Rate 1** to **Rate 4** are how fast the pitch moves to each level. Higher is faster.

A note starts at **Level 4**, moves to **Level 1**, then **Level 2**, then **Level 3**, and stays
there while the key is held. When the key comes up it moves from wherever it has reached back to
**Level 4**. Each segment changes the pitch at a constant rate in octaves per second and ends at its
level.

With all four levels at 50, as in a new patch, the pitch envelope has no effect.

### All Ops

The **All Ops** switch in the corner of the pitch envelope graph is on in a new patch.

- **On**: all the operators share one pitch envelope, as on the DX7. It does not change the
  frequency of fixed-frequency operators.
- **Off**: each operator has its own pitch envelope, and the eight dials set the envelope of the
  operator being edited. Turning the switch off does not change the sound until you change one of
  the envelopes. An operator's own pitch envelope changes its frequency even if it is a
  fixed-frequency operator.
- **Turning it back on** gives every operator the pitch envelope of the operator being edited.

Separate pitch envelopes let a modulator's frequency sweep while the carrier's stays constant, so
the timbre changes during the attack while the pitch of the note does not. Several different pitch
envelopes that change the pitch take more processor time than one shared one.

### Transpose

**Transpose**, beside the graph, shifts the whole patch by ±24 semitones, read as `0 st` and so on.
It does not change the frequency of fixed-frequency operators. It is saved with the patch.

## The LFO

The **LFO** group is under the Waveform group. There is one LFO for the whole instrument, not one per
voice: every note of a phrase (see [Key sync](#key-sync)) uses the same LFO phase, so the notes of
a chord are modulated in phase. Its settings are saved with the patch. With the keyboard split,
each side's voices take the LFO's rate, waveform, delay, key sync and depths from their own patch.
On both sides the delay starts, and with Key sync on the LFO restarts, at the first note of a
phrase on either side.

| Control | Range | A new patch | What it does |
|---|---|---|---|
| **Rate** | 0 to 99 | 0 | LFO rate, from about 0.06 Hz at 0 to about 50 Hz at 99. |
| **Delay** | 0 to 99 | 0 | LFO delay: the modulation is held off, then fades in, reaching full depth after up to about 3.3 s at 99. At 0 there is no delay. |
| **Pitch** | 0 to 99 | 0 | Pitch modulation depth. Dimmed while **Pitch sens** is 0. |
| **Pitch sens** | 0 to 7 | 7 | Pitch modulation sensitivity: how much of that depth is applied to the patch's pitch. Dimmed while **Pitch** is 0. |
| **Level** | 0 to 99 | 0 | Amplitude modulation depth. It applies only to operators whose **LFO depth**, in the Keyboard scaling group, is above 0, and is dimmed while none is. |

The six buttons choose the LFO waveform: **Triangle**, **Saw down** and **Saw up** on the top row,
**Square**, **Sine** and **S&H** (sample and hold) on the bottom row. They are icons; hover over one
to see its name. A new patch uses Triangle.

### Key sync

The first note of a phrase is a note played while no other key is down and the sustain pedal holds
no note. Notes in their release do not count.

- **Key sync on**: the LFO restarts at the first note of a phrase. A note added while others are
  held uses the LFO at its current phase.
- **Key sync off**: the LFO runs freely.

Either way, the **Delay** starts at the first note of a phrase, and a note added while others are
held does not delay the LFO again. Key sync is off in a new patch.

The DX7 restarts the LFO at every note when its key sync is on, and restarts the delay at every note
whatever key sync is set to. In an imported DX7 patch that uses either, a chord played one note at a
time is modulated slightly differently here.

The mod wheel can add the LFO's pitch or amplitude modulation, which then applies from the start of
a note whatever the Delay; see [The mod wheel](07-playing.md#the-mod-wheel).
