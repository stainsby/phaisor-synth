# Release history

The order in which the instrument was built, and what each release added.

Before its first public release the instrument was built in a sequence of numbered releases, R0 to
R21 apart from R16, which is not yet built. None of them was published. The first public release,
version 0.2.0, is R22. The *Finished* column gives the day each release was finished, and for
R22 the day it was published; several releases built during August were finished together on
2026-08-28, so the dates do not all follow the order of the releases. `CHANGELOG.md` lists what
changed in each published version. Other documents name a release by its number; the *Earliest
release* column of `docs/stories/README.md` gives, for each story, the first release that could
fulfil it.

## The releases

| Release | Finished | What it added |
|---|---|---|
| R0 | 2026-08-08 | Foundations: three feasibility questions answered, the Rust project skeleton, and the first tests running |
| R1 | 2026-08-08 | The waveform layer at its smallest size, with its four mathematical properties as passing tests |
| R2 | 2026-08-09 | A single operator rendered with selectable oversampling, and the aliasing level measured at each setting |
| R3 | 2026-08-10 | Audio output and MIDI input: notes played from the M32 keyboard and heard |
| R4 | 2026-08-28 | The four-control waveform interface, and the first automated test that launches it, operates it and checks a screenshot |
| R5 | 2026-08-28 | All six operators, envelopes, the routing editor, and saving and loading patches |
| R6 | 2026-08-28 | Feedback: an operator phase-modulated by its own output, solved per sample as an implicit equation so that any sample can still be computed on its own, with a continuous feedback amount. The DX7's eight feedback settings are not marked on the dial |
| R7 | 2026-08-16 | The thirty-two DX7 algorithms, rebuilt from `docs/reference/dx7-algorithms.md` with their feedback paths in place |
| R8 | 2026-08-17 | DX7 patch import (the sysex format Dexed reads) and the comparison rig: the same patch rendered by this engine and by Dexed, spectra compared over time |
| R9 | 2026-08-28 | The envelope reparameterised to the DX7's four levels and four rates, with the segment shapes the DX7 uses |
| R10 | 2026-08-28 | The DX7 parameters an imported patch still ignored (transpose, keyboard level scaling, the LFO and the pitch envelope) and a master volume for the whole instrument |
| R11 | 2026-08-28 | Editing several operators of a patch at once: selecting more than one, and giving the selection a shared waveform or a shared envelope |
| R12 | 2026-08-28 | Every DX7 parameter an imported patch uses made editable on screen: key velocity sensitivity, transpose, operator detune, and keyboard level scaling per operator |
| R13 | 2026-08-28 | Oscillator key sync, the last DX7 parameter the instrument did not read at all, and the four parameters it honoured only in part |
| R14 | 2026-08-28 | The performance controls a player expects on a keyboard: pitch bend, the mod wheel, the sustain pedal, and master tuning. Two departures from the DX7: the mod wheel's destinations are global settings, and an operator at a fixed frequency is not pitch-bent. Mod wheel vibrato applies at once, without waiting for the LFO delay, as on the DX7 |
| R15 | 2026-08-28 | Polyphony, how one note connects to the next, and two patches on one keyboard: polyphony selectable from one to 128, portamento, glissando, and a keyboard split. The keyboard split is unfinished, and its design is still open |
| R17 | 2026-08-28 | The instrument as a working environment: a chorus before the reverb, a New button, an edited patch marked as differing from its saved version, a warning before edits are lost, the last session restored at start-up, and the audio and MIDI device lists rescanned when they are opened |
| R18 | 2026-08-29 | Note cutoff, so that rendering keeps up with playing: a released note whose level has fallen below audibility is stopped early rather than rendered down to silence, judged against its own peak or against everything sounding, with gate controls (threshold, hold, release and release curve) on a settings menu behind a cog at the top right |
| R19 | 2026-11-03 | The interface on a grid: every control occupying a whole number of identical tiles, in a named group, in a panel labelled with the kind of setting it holds; the whole interface scaled by one factor; the settings behind the cog on the same grid; and notes played from the computer keyboard when no controller is connected (`ST.PLAY.24`) |
| R20 | 2026-11-06 | A finished program: an optimised build in `dist/` with a launch script, and a .deb package; a written note on what an AppImage would need |
| R21 | 2026-11-06 | Patch banks: patches kept in named banks, a read-only HOME bank, a bank manager window, DX7 import from within the instrument, and search in the patch lists |
| R22 | 2026-12-07 | Version 0.2.0, the first public release: HOME's patches made by the maintainer, replacing the earlier ones, and everything built since R21: stereo output without the chorus, Invert and Reverse on each waveform, mod wheel movement without crackle, the status bar holding In, Out and Sample rate only, Level and the four envelope levels shown in dB, import that remembers its folder, skips duplicates and shows a running count, the envelope graph holding still during playing, plain file names in the standard Linux folders, a package version per build, faster bank listing, All Ops on both envelopes, the interface's wording, and the user manual. `CHANGELOG.md` has the full list |

## Not yet built

- **R16, communication back to the controller:** the patch name on the keyboard's own display, and
  patch selection from the keyboard's own controls. Not started. It waits on a recording of what
  the Arturia's DAW-mode controls send with the keyboard connected, so that it is built from what
  that port sends rather than from a guess.

## Known to be wanted, and not in the sequence above

Work the project may take on later. Nothing here is committed.

- **Performance optimisation, including the host's GPU.** Use of the host's RTX 4080 in a
  device-dependent way, so as to take advantage of processors such as the Ryzen Max+. It has a
  written argument, `what-it-would-take-to-go-faster.md`, and no code; its scope is not settled, so
  it has no release. It is also the one item that reaches the charter, which sets no polyphony
  target until profiling has produced real figures.
- **Redundancy in the waveform controls.** The waveform controls cover every distinct timbre four
  times. Reversing a waveform in time and inverting it both leave the sound unchanged to the ear, so
  three-quarters of the controls' range produces duplicates. Narrowing it is a reformulation of the
  four parameters rather than a fault to fix, and it is wanted on ergonomic grounds.
- **Aliasing.** High notes with deep modulation alias at every oversampling setting. `ST.TONE.01`
  records this with three possible remedies.

## Where this order came from, and how it differs

The order is based on section 9 of `docs/reference/neo-dx7-design-v0.2.md`, the design document
that predates this project, with two deliberate changes.

The parameter-learning network is dropped: a network that would analyse a sound and estimate the
patch settings that produce it. No work goes into it.

Audio output comes earlier. The design document put the interface and the feel of the controls
ahead of the renderer. Here audio output moves to R3, ahead of the interface, for two reasons. The
charter's governing measure of success is that the project is enjoyable, and an instrument that
makes sound early contributes much to that. The audio output path was also the project's largest
untested assumption, and a failed assumption costs least when it is found early. Tuning the
controls by ear then happens at R4, with real audio behind it rather than in isolation.
