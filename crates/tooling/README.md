# phaisor-tooling

The measuring crate of phaisor-synth, a six-operator FM synthesiser. It holds the measurements the
engine's tests rely on (spectra, aliasing, render time), the comparison of this instrument with a
DX7 reference renderer, and the screen captures and image checks the interface's tests use. Nothing
in the instrument depends on it when it plays.

It is a library, a set of programs, and the integration tests that drive the built interface. Its
specification is [`docs/specifications/CMP.TOOLING.md`](../../docs/specifications/CMP.TOOLING.md),
with [`ANALYSIS`](../../docs/specifications/CMP.TOOLING.ANALYSIS.md),
[`REFERENCE`](../../docs/specifications/CMP.TOOLING.REFERENCE.md) and
[`DEMO`](../../docs/specifications/CMP.TOOLING.DEMO.md) beside it.

## Requirements

- **Linux.** `benchmark` reads `/etc/hostname`, the first "model name" of `/proc/cpuinfo` and
  `/proc/sys/kernel/osrelease` to record the machine with every figure, and reports what it cannot
  read as "unknown". The screen capture reads `/proc/<id>/cmdline` to find what it started, the
  memory test reads `/proc/<id>/status`, and the virtual display is found through the X server's
  socket directory, `/tmp/.X11-unix`.
- **For the screen tests and screen capture:** the release build of the interface
  (`cargo build --release -p phaisor-ui`, found under `CARGO_TARGET_DIR` where that is set), and on
  the path `Xvfb`, `xdotool`, ImageMagick's `import` and `convert`, and `kill`. Three tests need more:
  `the_out_reading_names_the_output_playing` needs ALSA's null output,
  `a_new_instrument_opens_on_an_output_that_plays` an audio output other than the null output, and
  `closing_the_window_gives_back_every_device` an audio output that opens and a MIDI input.
- **For the comparison programs:** DX7 banks (`.syx` files of 32 voices), and the reference
  renderer below.
- **For the tests over the DX7 collection:** a folder of DX7 banks, named by the environment
  variable `PHAISOR_DX7_COLLECTION`, with the factory banks `ROM1/ROM1A.syx`, `ROM1/ROM1B.syx` and
  `ROM3/ROM3B.syx` in it.

## The reference renderer

The comparison programs measure this instrument against a separate program that renders one voice
of a DX7 bank with the DX7's own arithmetic: the `msfa` engine inside Dexed, under the Apache 2.0
licence. It is not part of this project's build; its path is given to each program that calls it.
How it is built is in
[`docs/reference/dx7-reference-renderer.md`](../../docs/reference/dx7-reference-renderer.md).

It is called with seven arguments:

```
<renderer> <bank.syx> <voice 1-32> <note 0-127> <velocity 1-127> <held> <total> <out.wav>
```

`held` is when the note is released and `total` the length of the render, both in seconds from the
note's start. It writes a mono 32-bit floating-point WAV file at 44,100 Hz and exits with status 0;
any other status, or no file, is a failure the programs report.

## Programs

Each answers `--help` with its usage. A mistyped option or value is refused with a message and
status 2, never taken as a default; a failure of the work gives status 1. Run the measuring
programs in a release build: `cargo run --release -p phaisor-tooling --bin <program> -- <arguments>`.

| Program | What it does | Needs |
|---|---|---|
| `aliasing-table` | Prints the aliasing table: the unrelated energy at every oversampling setting, for a fixed set of test notes and modulation indices | nothing |
| `benchmark` | Times the renderer against the time each block lasts, and the cost of the interface, feedback and per-operator pitch envelopes | Linux, for the machine's description |
| `folding-vs-quality` | For each designed waveform at every oversampling setting, the energy off the harmonics and the worst harmonic's departure from its designed level | nothing |
| `reproduce-check` | Plays each designed waveform through the instrument's own signal path and compares the harmonics produced with those designed | nothing |
| `sweep-corpus` | Measures every voice of every bank given against the reference renderer, ranks the voices furthest apart, and with `--against` refuses a sweep that has moved further from the reference than an earlier report | the reference renderer, banks |
| `closeness-check` | Checks the closeness figure against plain measurements of the same renders: level, brightness and noisiness | the reference renderer, banks |
| `compare-with-reference` | Compares one voice's spectral centroid, partials and crest factor with a reference render of the same note | a reference render, a bank |
| `compare-spectra` | Compares one voice with reference renders at several notes, window by window and band by band | reference renders, a bank |
| `compare-character` | Compares the timbre and envelope shape of WAV files against a first, reference file | WAV files |
| `spectral-trace` | Traces the character comparison window by window along one note, and whether the departures recur at a steady rate | the reference renderer, a bank |
| `calibrate-feedback` | Finds the feedback, or the modulation amount, whose render matches the reference renderer's at each DX7 step | reference renders |
| `side-by-side` | Writes WAV files that play this instrument and the reference renderer one after the other at the same peak level, for listening | the reference renderer, a bank |
| `which-sound-sounded` | Identifies which of several saved sounds played each note of a recording of the running instrument | a 16-bit or floating-point WAV recording at 44,100 Hz |

## Tests

`cargo test -p phaisor-tooling` runs every test that needs nothing beyond the source. The rest are
marked ignored, say what they need, and fail without it. Run them where it is present:

```
cargo build --release -p phaisor-ui
cargo test -p phaisor-tooling --lib --test what_the_running_screen_shows --test interface_closing --test the_list_of_sounds_keeps_its_place -- --ignored --show-output
cargo test -p phaisor-tooling --test interface_cost -- --ignored --test-threads=1 --show-output
cargo test -p phaisor-tooling -- --ignored the_dx7_collection --show-output
```

The first two lines run the screen tests; the third takes timed measurements, alone because a
timing taken while other tests run is not reliable; the last runs the tests over the DX7
collection. `the_instrument_holds_its_memory_while_it_idles` watches the running instrument for
ninety seconds and is run by name.
