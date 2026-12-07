# ST.TONE.07 — LFO modulation of pitch and amplitude

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R10

## The story

As a sound designer, I want an LFO that modulates pitch and amplitude, so that I can give a patch
vibrato and tremolo.

## How the person interacts

Each patch has one LFO, with a rate, a delay, a pitch modulation depth, a pitch modulation
sensitivity, an amplitude modulation depth, key sync, and one of the DX7's six waveforms: triangle,
saw down, saw up, square, sine and sample-and-hold. The delay holds the modulation off at the start
of a note and then fades it in.

Each operator has its own amplitude modulation sensitivity, which sets how much of the amplitude
modulation that operator receives. Pitch modulation applies to all operators equally; modulating
one operator's pitch alone would change the timbre rather than add vibrato.

The LFO is global: one LFO for the instrument, not one per voice. Every sounding voice reads the same
LFO phase, so a chord modulates in step rather than each note drifting against the others.

With Key sync on, the LFO restarts at the first note of a phrase; with it off, the LFO runs freely.
In both cases a note added while others are held joins the LFO at its current phase and does not
restart it.

The designer holds a note and hears the modulation, then holds a chord and hears every note
modulate together.

## Acceptance criteria

1. **Given** a patch whose LFO pitch and amplitude depths are both zero, **when** any note is
   played, **then** the output is sample-identical to the same patch rendered with no LFO. This is
   the most important regression case: no patch whose LFO depths are zero may change.
2. **Given** a patch with LFO pitch modulation, **when** a note is held for ten seconds, **then** the
   pitch rises and falls repeatedly, at the rate the engine's rate table gives for the Rate setting.
   - Rate is shown on the DX7's 0 to 99 scale, not in Hz, so this criterion checks the rate against
     the table rather than against a figure a player could read from the screen. At Rate 12 the
     measured rate is 1.94 Hz.
3. **Given** a patch with an LFO delay, **when** a note is struck, **then** the note starts
   unmodulated and the modulation fades in over the delay time rather than switching on.
4. **Given** a patch in which some operators have amplitude modulation sensitivity above zero and others have zero,
   **when** a note is held, **then** the operators with depth above zero have tremolo and the others
   are unchanged.
5. **Given** each LFO waveform in turn, **when** a note is held, **then** the modulation follows that
   waveform: the square switches between two values with no ramp, and sample-and-hold holds each
   random value until the next step.
6. **Given** a patch with LFO modulation, **when** two notes are struck a moment apart and held,
   **then** both are modulated in phase, because there is one LFO and not one per voice. This rules
   out a chord whose notes drift against each other.
7. **Given** a note sounding with LFO modulation, **when** a second note is added without releasing
   the first, **then** the LFO does not restart: the new note joins at the current phase, and the
   delay does not start again.
8. **Given** a DX7 patch that uses the LFO, **when** it is loaded and a note is played, **then** the
   LFO rate and depth match the same patch played on a DX7.
9. **Given** the same patch and the same note, **when** it is played twice, **then** the two renders
   are sample-identical, LFO phase included.
10. **Withdrawn.** It asked for an A/B comparison by ear with a DX7. Criterion 8 measures the same
    against the reference renderer.

## How this could be checked by machine

Criteria 1 to 9 are checked by machine. None of them needs a screen or a listener.

- **Criterion 1:** a bit-for-bit comparison of renders of the same patch with the LFO at rest and
  with no LFO, and at widely different positions of the LFO's clock.
- **Criterion 2:** render a long note and count how often the pitch crosses its mean, which gives
  the rate directly.
- **Criteria 3, 4 and 5:** render the same note twice, differing only in the setting under test,
  and compare the modulation over the length of the note.
- **Criteria 6 and 7:** these need two overlapping notes. The comparison against the reference
  renderer (Dexed) plays one note per render, so it cannot tell a global LFO from a per-voice one.
  They are checked by driving the engine with two overlapping notes and comparing the phase of their
  modulation. No audio device is needed.
- **Criterion 8:** measured against the reference renderer, which is sensitive to both kinds of
  modulation: at full depth its render differs from an unmodulated one by 1.9 dB with pitch
  modulation and 2.0 dB with amplitude modulation.

Criterion 10 is withdrawn, so nothing checks it; criterion 8 compares the LFO with the reference
renderer by measurement.
