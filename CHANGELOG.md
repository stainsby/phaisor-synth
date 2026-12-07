# Changelog

All notable changes to phaisor-synth are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/). Each package's own version adds the number of commits
and the commit it was built from, so that every build installs over the one before.

## [Unreleased]

### Fixed

- The message for a MIDI input that cannot be opened names it when the MIDI system will not start
  or no MIDI inputs are present, as it already did when the input was missing.

## [0.2.0] — the first public release

The first release published, as source and as a Debian package. It holds everything listed under
"Before the public release", below, and the changes listed here, made after those stages.

### Added

- Stereo output without the chorus: keyboard spread across the stereo field and a stereo reverb.
- Invert and Reverse on each operator's waveform.
- Level and the four envelope levels shown in decibels.
- HOME, the read-only bank, holds fourteen presets made for this instrument.
- The user manual, in `docs/manual/`.
- An output peak limiter after the reverb, with a 1.5 ms lookahead and a 150 ms release, so that
  loud chords and full reverb stay within full scale. Below full scale it changes nothing but the
  1.5 ms of latency.
- Keyboard and screen-reader access: every control has a role and an accessible name, dials and
  lists step with the arrow keys, and dialogs are announced as dialogs.
- Rename and Delete beside Save, for the patch being edited. Delete asks first, then loads the first
  patch in the bank, or HOME's Piano if the bank is left empty. New is green, Save and Rename blue
  and Delete red.
- Defaults in the Settings menu: after asking, it puts Oversampling, Polyphony, Concert tuning,
  Computer keys and every Note cutoff setting back to a new instrument's, and leaves In, Out and
  Window size as they are.
- With several operators selected, Vel sens, LFO depth and each keyboard scaling control give every
  selected operator that one setting, and each operator keeps its own other settings.
- Third-party licence notices for everything the program is built from, in `THIRD-PARTY-NOTICES`.

### Changed

- Saving, renaming, moving and deleting patches is flushed to disk, so a power cut leaves every
  patch under its old name or its new one, never under neither.
- The render threads ask for real-time priority when they start, and run at ordinary priority if
  the system refuses it. One core is always left free of rendering, so a machine of eight cores or
  fewer keeps a core for the interface and the rest of the desktop under a heavy load.
- A settings file the instrument cannot use is reported in the setup menu when it opens, with the
  file's path in the hover text, and the instrument starts with its defaults.
- Each Oversampling button's hover text says what its setting is for, for example "4×
  oversampling: clean enough for most playing, at a cost most machines will not notice".
- Moving the mod wheel no longer crackles.
- The status bar shows the input, the output and the sample rate, and nothing else.
- DX7 import remembers its folder, skips duplicates and shows a running count.
- The envelope graph holds still while notes play.
- Patch files use plain names in the standard Linux folders.
- Faster bank listing.
- All Ops applies to both envelopes, and to keyboard level scaling together with Vel sens.
- The screen uses the terms other synthesisers use.
- Volume opens at its unity mark, 0.0 dB.
- The carriers' sum is divided by their total Level, counted in carriers at full Level and never by
  less than one, so no setting of the carriers' Levels, keyboard level scaling's raise aside, makes a
  patch louder than one carrier at full Level. A DX7 patch whose carriers' Levels total more than
  one carrier at full Level is quieter, against the other patches, than it is on the DX7, by a
  factor of that total: 836 of the 1,312 patches in a collection of 41 DX7 banks, by a median of
  3.1 dB and at most 10.3 dB.
- An operator from New, Add op or Reset op starts at full Level, 0.0 dB, the top of its dial.

### Fixed

- While an LFO delay fades the vibrato in, the pitch no longer overshoots the depth reached; before,
  a square LFO at Delay 90 ran to 888 cents where its depth allowed 541.
- A square, sawtooth or sample-and-hold LFO no longer clicks when it modulates level.
- Turning the LFO during a note carries it on from where it was.
- A patch file with an operator ratio that is not positive, or a level past the loudest the dial
  reaches, is refused on loading with the reason, rather than loaded silent or clamped.
- A dial shows its hover text when the pointer rests on the dial itself, and a greyed dial says why
  it is greyed.
- A change of oversampling reaches every sounding note from the next block. Before, notes rendered
  on the render threads kept the old setting.
- A glide shorter than one sample starts the note on its own pitch, not off its key.
- Note cutoff judges a transposed note by the pitch it sounds, not the key played.
- Turning the split off while a note is held on the upper side no longer crossfades that note
  through the lower patch, and a patch change on one side no longer disturbs a crossfade running on
  the other.
- Deleting a bank no longer removes a sub-folder or a file that is not a patch: such a bank is not
  deleted, and the bank manager names what is in the way. A bank that cannot be read is shown as
  unreadable rather than as empty.

## Before the public release

The instrument was built from August to December 2026, in these stages. They are
releases R0 to R21 in [docs/overview/build-order.md](docs/overview/build-order.md), which lists
each one.

- **Foundations.** The waveform layer and its four mathematical properties as tests; a single
  operator rendered with selectable oversampling and its aliasing measured at each setting; audio
  output and MIDI input.
- **The operator.** The four-control waveform interface; all six operators, their envelopes, the
  routing editor, and saving and loading patches.
- **Feedback.** An operator phase-modulated by its own output, solved at each sample as an implicit
  equation so that any sample can still be computed on its own, with a continuous feedback amount.
- **The DX7.** The thirty-two DX7 algorithms with their feedback paths; DX7 patch import, with a
  comparison rig that renders the same patch on this engine and on a reference DX7 emulation and
  compares the spectra over time; the envelope reparameterised to the DX7's four levels and four
  rates; and every remaining DX7 parameter read and made editable: transpose, keyboard level
  scaling, the LFO, the pitch envelope, oscillator key sync, velocity sensitivity and detune.
- **Editing.** Several operators edited at once, with a shared waveform or envelope.
- **Playing.** Pitch bend, the mod wheel, the sustain pedal and master tuning; polyphony from one
  to 128 notes, portamento, glissando and a keyboard split; the computer keyboard as a keyboard when
  no controller is connected.
- **A working environment.** A chorus before the reverb; New, a mark on an edited patch, and a
  warning before edits are lost; the last session restored at start-up; device lists rescanned when
  opened; note cutoff, which stops a released note once it falls below audibility, with its gate
  controls on a settings menu.
- **The interface on a grid.** Every control on a grid of identical tiles, in labelled groups, the
  whole interface scaled by one factor.
- **A finished program.** An optimised build with a launch script, and a Debian package.
- **Patch banks.** Named banks, a read-only HOME bank, a bank manager, DX7 import from within the
  instrument, and search in the patch lists.

Not yet built: the patch name on a controller's own display, and patch selection from the
controller's own buttons.
