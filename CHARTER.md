# Charter

What phaisor-synth must achieve, what success looks like, and what it covers. It sits above the user
stories and the specifications.

## Vision and Goals

- Build a playable software synthesiser: a good phase-modulation synthesiser that also plays Yamaha
  DX7 patches faithfully. It is a synthesiser first and a DX7 second, and where the two conflict the
  better instrument wins. DX7 fidelity remains a goal and is measured against the DX7's own engine,
  but the DX7 is one thing the instrument does, not its definition. Features the DX7 never had, such
  as keyboard splits, portamento, a polyphony setting and effects, belong here on their own merits.
- Go beyond the limits of the DX7's 1983 hardware, beginning with operators that are not restricted
  to sine waves.
- Deliver it as a Linux desktop application.
- Make it playable live, and usable for making music, from a USB MIDI controller keyboard: its keys
  and its performance controls.
- Load and play DX7 patches, working towards every parameter a patch carries, most important first.
- Make the project enjoyable. Enjoyment is the point of the work, not a by-product.

## Success

1. **It is fun.** The maintainer's own judgement, stated regularly on a fixed scale, and whether the
   maintainer wants to return to the project. This is the primary measure. If the work of running the
   project starts to outweigh the enjoyment, that is a defect to be fixed, never absorbed silently to
   look productive.
2. **The mathematics is right.** The properties the design depends on hold to stated numerical
   tolerances, checked by deterministic automated tests: waveforms are DC-free and have unit RMS
   amplitude, morphing between waveforms is exactly constant-power, and the distance a control moves
   corresponds exactly to the distance the waveform moves.
3. **It sounds clean, and it sounds good.** Clean is measured: aliasing is measured at each
   oversampling setting and reported in dB. Good is judged by the maintainer's ear. Whatever listening
   has not yet covered is stated as untested, never as a pass.
4. **It plays in real time on its intended host.** The production host is assumed to be a Linux
   machine with a real-time kernel, on which the instrument has near-exclusive use of the CPU.
   Real-time performance there is required. On the shared development container it is neither
   required nor expected. Every performance measurement records the machine, CPU and kernel it was
   taken on, so that results stay comparable as hosts change and the value of dedicated hardware is
   settled by data. A polyphony target is set only after profiling has produced real
   figures. Where a host has acceleration hardware, the instrument should be able to use it, and
   the gain is measured, not assumed. The production host is not fixed: a small dedicated machine and
   an ordinary desktop with a GPU are both possible, and the instrument should suit both.
5. **It is complete as an instrument, and it can be tested by machine.** Six operators in any
   acyclic routing; an envelope generator per operator; a routing editor; saving a patch and loading
   it back unchanged (a patch saved in an earlier format that cannot be read faithfully is refused
   with a message rather than loaded differently); banks of patches; direct control of each
   operator's waveform; a polyphony setting; portamento; a keyboard split with a patch on each
   side; master effects; and playing from any standard USB MIDI controller keyboard, with notes,
   pitch bend, the modulation wheel and a sustain pedal. A standard keyboard is one that sends
   ordinary MIDI note and controller messages; nothing is built for particular models, and a
   keyboard without some of those controls loses only what it lacks. Everything can be done from
   the screen: every parameter a patch carries is shown, as a value or a named choice, and set
   there, on a layout where a control is found by its position.
6. **Nothing is lost.** Nothing unsaved is discarded without asking, and closing and reopening the
   program returns the player to where they were.

## Scope

### In scope

- The synthesis engine.
- Measuring what host machine the instrument needs. Recommending hardware is in scope; acquiring it
  is not.
- Linux as the platform.
- The interface, including playing from the computer keyboard.
- Saving, loading and organising patches, and importing DX7 patches.
- Master effects.
- The tools, tests and documents that build and check the instrument.
- An optimised release build, with a launch script and a Debian package that installs it on a Linux
  desktop.
- A user manual for players.
- A free public release of the source code, the package and the user manual.

### Out of scope

- Plugin formats (VST3, AU, CLAP) and DAW integration.
- Commercial release: pricing, licensing for sale, marketing, distribution and user support.
- Acquiring hardware to host the software.
