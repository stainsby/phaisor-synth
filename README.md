# phaisor-synth

phaisor-synth is a six-operator FM synthesiser for Linux. It has the DX7's architecture of six
operators connected by an algorithm, and it imports DX7 voice banks. Each operator's waveform is
shaped by four controls, from a near-sine to other smooth waveforms. You play it from a MIDI
keyboard or from the computer keyboard.

[![Demo video on YouTube: Phaisor Synth, basic sounds](https://img.youtube.com/vi/4UTvv4TaAfU/maxresdefault.jpg)](https://www.youtube.com/watch?v=4UTvv4TaAfU)

Demo video on YouTube: [Phaisor Synth – Basic Sounds](https://www.youtube.com/watch?v=4UTvv4TaAfU).

- **Free and open source: MIT or Apache-2.0, with nine files Apache-2.0 only (see Licence).**
- **Native on Linux: Debian and Ubuntu.**
- **Imports and plays DX7 patches.**
- **Shaped operator waveforms, not only sines.**
- **Free routing, with feedback on every operator.**
- **Split keyboard and 128-note polyphony.**
- **Stereo, with chorus, reverb and up to ×16 oversampling.**
- **Patch banks of any size, with search.**

![The main screen, with the HOME patch Electric Piano loaded](docs/manual/images/the-screen-panels.png)

## What it does differently from a DX7

These are the main differences. [Differences from the DX7](docs/manual/11-differences-from-the-dx7.md),
in the user guide, lists every one, including what the DX7 has that this instrument lacks.

- **Waveforms.** Each DX7 operator's oscillator generates only a sine wave. Here each operator's
  waveform is a parametric Hermite polynomial, shaped by four dials, α, β, γ and δ, with Invert and
  Reverse; a new operator's waveform is a near-sine. Why: an operator whose waveform has harmonics
  of its own gives richer spectra, often with fewer operators than the DX7 needs for the same
  timbre. Every waveform is continuous in value, slope and curvature, so its harmonics fall away
  quickly and add little aliasing. The computation also has considerably better numerical accuracy
  than the DX7's.
- **Routing.** The DX7 offers thirty-two fixed algorithms and always uses all six operators. Here
  any operator can modulate any other, provided the connections form no loop, any operator can be
  a carrier, and a patch uses one to six operators; the DX7's thirty-two algorithms are presets.
  Why: routings the thirty-two do not include become possible, such as an operator that is both a
  carrier and a modulator, and a patch uses no more operators than its timbre needs.
- **Feedback.** The DX7 allows feedback on only one operator, the one its algorithm names. Here
  every operator has its own Feedback. Why: feedback adds harmonics to an operator's output, and
  here any operator, or several, can have it without choosing an algorithm for it.
- **Level and Modulation.** On the DX7 one parameter, output level, sets both a carrier's amplitude
  and a modulator's modulation index. Here they are two controls, Level and Modulation, and
  Modulation reaches about three times the DX7's largest modulation index. Why: an operator that is
  both a carrier and a modulator can have its output level and its modulation set independently, and
  the larger range reaches brighter spectra.
- **Pitch.** Coarse ratios include fractions such as 2/3 and 7/4, fine ratio and fixed frequency
  are continuous, and a ±25-cent detune is added to the DX7's Detune. Why: fractional ratios give
  spectra the DX7's ratios cannot, such as sub-harmonic and inharmonic ones; the cents detune is the
  same interval at every key, so a detuned pair beats faster on higher notes, in proportion to the
  pitch, where the DX7's Detune keeps the beat rate nearer constant.
- **Per-operator settings and linked editing.** The DX7 has one pitch envelope for all operators;
  here the Pitch envelope group's All Ops switch chooses between one pitch envelope shared by all
  operators and one per operator. The Envelope and Keyboard scaling groups have All Ops switches
  that apply one operator's settings to every operator, and several operators can be selected and
  edited at once. Why: a modulator's pitch can sweep while the carrier's stays constant, so the
  timbre changes during the attack without the note's pitch changing; and a setting shared by every
  operator is set once, not six times.
- **Velocity.** On the DX7, an operator's level at velocity 127 rises with its velocity
  sensitivity. Here Level, Modulation and Feedback are always the values at velocity 127, and Vel
  sens only reduces them at lower velocities. Why: changing Vel sens does not change how loud the
  hardest notes are, so velocity response and level are set independently.
- **Voices.** The DX7 has 16 voices and one patch at a time. Here the keyboard can be split with a
  patch on each side, polyphony runs from 1 to 128, and note cutoff stops a released note once its
  level has fallen a set amount below its own peak or below the whole output. Why: two patches can be
  played at once, long releases are not cut short by a voice limit, and note cutoff saves the
  processing time inaudible release tails would take.
- **Sound.** The DX7 has no oversampling, no effects and a mono output. Here oversampling runs from
  ×1 to ×16, and there are chorus, reverb and Spread, which pans each note by key. Why: oversampling
  reduces aliasing on high notes of patches with strong upper harmonics, and ×1 keeps it where
  wanted; the effects make a stereo output without external processing.
- **Patches.** The DX7 stores 32 voices in internal memory, and more on cartridges. Here patches
  are files in named banks of any size, with a bank manager and import of DX7 32-voice SysEx banks
  (`.syx`), one file or a whole folder at once, skipping duplicates. Why: storage is not limited to
  32 voices, patches are found by name and search, and existing DX7 libraries load directly.

An imported DX7 patch sounds close to the same patch on a DX7, with four approximations:

- With LFO key sync on, the LFO restarts at the first note of a phrase; the DX7 restarts it at every
  note.
- The LFO delay restarts at the first note of a phrase; the DX7 restarts it at every note.
- The fastest envelope rates run slightly more slowly: no segment is shorter than about 3 ms, so
  that no segment produces a click.
- DX7 feedback settings 5 to 7, where the feedback loop is chaotic, reproduce the DX7's spectrum
  approximately but not its samples; the DX7 does not reproduce its own samples at these settings
  either.

Other differences are audible too: the near-sine waveform, the scaling of the summed carriers in a
patch whose carriers' Levels add up to more than one carrier at full Level, note cutoff and Spread.
[Differences from the DX7](docs/manual/11-differences-from-the-dx7.md) covers them.

Over MIDI, on any channel, the instrument responds to notes and their velocity, pitch bend, the mod
wheel and the sustain pedal. It ignores everything else, including aftertouch, program changes, and
breath and foot controllers.

## What you need

- A 64-bit PC whose processor has the AVX2 and FMA instructions. Most Intel and AMD processors made
  since about 2015 have them; some low-cost Intel Pentium, Celeron and Atom models do not. Without
  them the program stops at once with an "illegal instruction" error.
- Debian 13, Ubuntu 24.04, or a later release of either.
- An audio output that ALSA can open.
- A MIDI keyboard, or the computer keyboard.

## Installing

The instrument is a Debian package, `phaisor-synth_<version>_amd64.deb`. Download it from the
[Releases](https://github.com/stainsby/phaisor-synth/releases) page, or make it with the build
described under [Building from source](#building-from-source). Install it with:

```
sudo apt install ./phaisor-synth_<version>_amd64.deb
```

`apt` also installs any library the program needs that is missing, such as WebKitGTK, GTK and the
ALSA library. The package puts the program at `/usr/bin/phaisor-synth` and adds **phaisor-synth** to
the desktop's application menu. A newer package installs over an older one with the same command.
`sudo apt remove phaisor-synth` removes the program and leaves your patches and settings in place.

## Starting

Start **phaisor-synth** from the application menu, or run `phaisor-synth` in a terminal. The
instrument makes no sound until you press Play.

1. Press the **Settings** button in the Instrument panel. Under **Out**, choose your audio
   interface. On a first start the list shows the system's default output, or, where the list does
   not hold that, the first output that is not ALSA's null device. Under **In**, choose your MIDI
   keyboard.
2. Press **Play**, beside the Settings button.
3. Choose a patch from the **HOME** bank in the **Upper** list on the right, and play. Without a
   MIDI keyboard, press **Computer keys** in Settings and play from the computer keyboard.

At each later start the instrument restores the patches and settings it was closed with, and
starts on the same audio output and MIDI keyboard if they are still connected.
`phaisor-synth --scale 1.5` sets the window size, at any factor from 0.5 to 4, and the factor is
kept for later starts; `phaisor-synth --help` prints the options.

## The user guide

The user guide, [docs/manual/README.md](docs/manual/README.md), explains every part of the
instrument: audio and MIDI, every control on the screen, playing, patches and banks, where your files
are kept, and troubleshooting.

## Building from source

The build makes a Debian package with `dpkg-deb`, so it runs on Debian, Ubuntu or a system derived
from them.

1. Install the build tools and development libraries:

   ```
   sudo apt install build-essential pkg-config jq libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libasound2-dev libdbus-1-dev
   ```

2. Install Rust with rustup, from [rustup.rs](https://rustup.rs). The Rust version is pinned in
   `rust-toolchain.toml`, and rustup installs it on the first build.

3. From the top folder of the source, run `packaging/build-dist.sh`. The first build downloads the
   Rust libraries and takes some minutes. It writes three files to `dist/`: the program,
   `phaisor-synth`; `run.sh`, which starts it without installing; and the package.

On x86-64 the program is built for processors with AVX2 and FMA, which `.cargo/config.toml` sets. To
build for an older processor, lower the level there to `x86-64-v2`, or remove the setting.
[packaging/README.md](packaging/README.md) has more about the build.

## Running the tests

The tests also need Node.js, ImageMagick, Xvfb and xdotool:
`sudo apt install nodejs imagemagick xvfb xdotool`. Node.js runs the tests of the interface's
JavaScript; the screen tests start the instrument on a virtual display with Xvfb, drive it with
xdotool and photograph it with ImageMagick. From the top folder of the source, run in order:

```
cargo build --release -p phaisor-ui
cargo test --workspace -- --show-output
cargo test -p phaisor-tooling --lib --test what_the_running_screen_shows --test interface_closing --test the_list_of_sounds_keeps_its_place -- --ignored --show-output
cargo test -p phaisor-tooling --test interface_cost -- --ignored --test-threads=1 --show-output
cargo test -p phaisor-io --lib what_the_chorus_costs -- --ignored --test-threads=1 --show-output
```

The first builds the program the screen tests start. The third runs the screen tests, which are
ignored in a plain `cargo test` because they need that build, Xvfb, xdotool, ImageMagick and audio
devices, and which fail without them; `crates/tooling/README.md` lists what each needs. The last
two measure the processing time of the interface and of the chorus, and run alone because a timing
taken while other tests run is not reliable. `--show-output` prints what each test reports.

Run the tests as an ordinary user, not as root. Some set a folder or a file to a permission mode
that refuses reading or writing, to check what the program does when it is refused, and a
permission mode refuses root nothing. Run as root, those in the patch crate, the measuring crate
and the interface fail and say why.

The interface's page is checked by Prettier for its layout, by ESLint, with typescript-eslint's
rules on promises, and by TypeScript's type checker. They need Node.js 20.19 or later and are not
part of the program. Install them once, at the versions `crates/ui/package-lock.json` pins, and run
the check; `run format` lays the page out as the check requires:

```
npm ci --prefix crates/ui --ignore-scripts
npm --prefix crates/ui run check
npm --prefix crates/ui run format
```

Some tests import DX7 voice banks. They read every `.syx` file in the folder the environment
variable `PHAISOR_DX7_COLLECTION` names, and three factory banks in it by name: `ROM1/ROM1A.syx`,
`ROM1/ROM1B.syx` and `ROM3/ROM3B.syx`. This project does not supply the collection. The tests of it
in the patch crate, the interface and the measuring crate are ignored by default and fail where it
is absent; with the collection in place, run them with:

```
PHAISOR_DX7_COLLECTION=<folder> cargo test -p phaisor-patch -p phaisor-ui -p phaisor-tooling -- --ignored the_dx7_collection --show-output
```

How the engine computes each sample is in
[docs/overview/how-a-sample-is-made.md](docs/overview/how-a-sample-is-made.md). Each part of the
program has a specification in [docs/specifications/](docs/specifications/), and the requirements
are written as user stories in [docs/stories/](docs/stories/).

## Contributing

Contributions are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) sets out the conventions the code and
the documents follow and the checks a change must pass; for anything larger than a small fix, open
an issue first. A contribution is accepted under the project's licence, below, with no agreement to
sign. What the project sets out to achieve is in [CHARTER.md](CHARTER.md), and what changed in each
release is in [CHANGELOG.md](CHANGELOG.md).

## Licence

phaisor-synth is licensed under either of

- the Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- the MIT licence ([LICENSE-MIT](LICENSE-MIT)),

at your option.

The exception is nine files in `phaisor-engine`, `phaisor-patch` and `phaisor-io` that reproduce
tables and rules from msfa, credited below. msfa is licensed under the Apache License 2.0 alone, so
those files are too; [packaging/copyright](packaging/copyright) lists them.

Unless you explicitly state otherwise, any contribution you intentionally submit for inclusion in
this work, as defined in the Apache License 2.0, is licensed as above, without any additional terms
or conditions.

The Geist typeface built into the program is licensed under the SIL Open Font License 1.1:
[crates/ui/ui/fonts/Geist-LICENSE.txt](crates/ui/ui/fonts/Geist-LICENSE.txt).

Tables and rules of the DX7's synthesis are reproduced from msfa, the synthesis engine of Google's
Music Synthesizer for Android, as kept in [Dexed](https://github.com/asb2m10/dexed). msfa is
copyright 2012-2013 Google Inc. and 2016-2025 Pascal Gauthier, and is used under the Apache License
2.0; its notices are in [THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES).

The crates the program is built from are listed, with their licences and copyright notices, in
[THIRD-PARTY-NOTICES](THIRD-PARTY-NOTICES).
