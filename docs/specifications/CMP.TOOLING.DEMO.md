> Source template: docs/templates/specification.template.md

# CMP.TOOLING.DEMO — audio files, screenshots, and judging an image

- **Identifier:** `CMP.TOOLING.DEMO`
- **Parent:** `CMP.TOOLING`
- **Sub-components:** none
- **User-facing:** no. It presents nothing to a player of the instrument. The audio files it writes
  are played by whoever ran the program that wrote them, and its screenshots are judged by machine.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-12-05, `CAP.TOOLING.DEMO.INSPECT` covers only which parts of an image are one flat colour, the one judgement of an image the product itself makes |
| Implemented | complete, in `crates/tooling/` |
| Tested | complete |

**Current edition:** 3

## What it is

The part of `CMP.TOOLING` that produces and checks files a person or a test looks at rather than
measures. It writes samples as an audio file any player opens, takes a screenshot of a running
program's window on a virtual display, and finds the parts of an image that are one flat colour,
so that whether the interface drew can be checked by machine.

It is a component because a reader looking for how a screenshot of the screen is taken and judged,
or how an audio file is written, has no reason to read how a spectrum is computed or how this
instrument is compared with the reference instrument. The three capabilities here are one subject:
files a person plays or looks at, and the checks that they are sound.

## What drives it

It is called on demand, as `CMP.TOOLING` sets out for all its parts.
`CAP.TOOLING.DEMO.SOUNDFILE` is called by the programs that write audio for a listener.
`CAP.TOOLING.DEMO.CAPTURE` is called by the screen tests, and takes seconds.
`CAP.TOOLING.DEMO.INSPECT` differs in cost but not in kind: it is called by tests, on files
something else already produced.

## What the person will see

Nothing drawn while a program runs. This component opens no window of its own. What a person sees
of it is an audio file to play.

One thing it does draw, on a display nobody watches. The machinery that takes screenshots of the
interface starts the instrument on a virtual display with nobody present. What a test judges is the
screenshot, not the window.

## Constraints it must hold under

Every constraint under `CMP.TOOLING`'s *Constraints it must hold under* binds this component. Two
bear hardest here:

- Everything it produces must be reproducible byte for byte. Here that means writing the same
  samples twice must give identical files.
- Nothing it produces may leave this machine.

## Capabilities it owns

### CAP.TOOLING.DEMO.SOUNDFILE — samples as a file a person can play

- **What it does:** writes a stretch of samples to an audio file in a format any music player
  opens.
- **Serves:** internal. It writes the audio a comparison program produces for a listener.
- **Takes in:** a stretch of samples, each between −1 and 1; the sample rate; and where to write.
- **Gives back:** nothing, or a plain statement of why the file could not be written.
- **True before it is used:** the samples are all real numbers within range; the sample rate is
  above zero; the place to write is somewhere this process may write.
- **Guaranteed afterwards:**
  - The file plays. It is an uncompressed audio file with a standard header, which every player
    on this machine already opens. No library is adopted for this: the header is a few dozen bytes
    of fixed layout, and taking on an outside component to write it would cost more in review than
    it saves in code.
  - Writing the same samples twice gives an identical file, byte for byte, asserted by
    `the_same_samples_give_an_identical_file`. Nothing about when or where it was written appears
    inside it.
  - The samples the file carries are not the samples the measurement uses. The file holds a
    version quantised to what a music player expects, and that quantisation adds a small amount of
    noise of its own. Every measurement in `CMP.TOOLING` reads the engine's own numbers directly and
    never the file, so the file's own imperfection can neither flatter nor spoil a result. Stated
    here because a reader would otherwise reasonably assume the two were the same.
- **How it fails:** the file system may refuse the write, through lack of space or of permission. It
  says which, and writes nothing. A recording longer than a WAV file's 32-bit lengths can describe,
  or a sample rate its header cannot hold, is refused before anything is written, asserted by
  `a_recording_too_long_for_the_format_is_refused`. A folder that does not exist yet is created,
  not refused, asserted by `a_writer_makes_the_folder_it_writes_into`.

### CAP.TOOLING.DEMO.CAPTURE — a running window as an image

- **What it does:** produces an image file by capturing a window of a running program on a virtual
  display.
- **Serves:** internal. It exists so that `CAP.TOOLING.DEMO.INSPECT` has something to judge; no
  story asks for it directly.
- **Takes in:** a command that starts a program; the width and height to produce, each at least 1.
- **Gives back:** an image file, or a plain statement of why one could not be made.
- **True before it is used:** a virtual display can be started. Nothing else.
- **Guaranteed afterwards:**
  - Nothing is left running. The virtual display and the program are stopped whether the capture
    succeeded or failed, asserted by `capturing_leaves_nothing_running`.
  - Each capture runs on a virtual display of its own, requested of the X server from display
    100 upward, so two runs at once never share one; a number whose socket file already exists is
    passed over, so a capture never takes a display that belongs to someone else. The second is
    asserted by `a_display_whose_socket_file_exists_is_passed_over`.
  - The instrument is captured once its page has reported that drawing is finished at the size
    its window has (`CAP.UI.RUN`'s `--drawn`), not after a guessed wait. Exercised by
    `every_control_has_something_drawn_in_the_photograph`; nothing asserts the failure below on its
    own.
- **How it fails:** it reports which step failed — starting the display, starting the program, the
  window appearing, the page finishing drawing, or capturing it — and stops, having stopped anything
  it started. A page that did not report that drawing was finished within the time allowed, or
  reported that it stopped waiting for the instrument's answers, is a failure, never a capture of
  a partly drawn screen. A capture that produced no file is a failure, never an empty image,
  because an empty image is indistinguishable from a picture of nothing.
- It takes seconds, and that decides where it may be used. A capture takes about 9 seconds
  against a 150-second budget for the project's whole verification command. So it is used sparingly:
  the test suite runs one capture, the screenshot in the screen tests, inside that budget.
  `CAP.TOOLING.DEMO.INSPECT` below is what the test suite otherwise runs.

### CAP.TOOLING.DEMO.INSPECT — find the parts of an image that are one flat colour

- **What it does:** says which of several rectangles of an image are one flat colour, which is what
  a part of the screen that failed to draw is.
- **Serves:** internal. It checks that the interface drew, which is `CMP.UI`'s guarantee, not this
  component's. This project's testing rules require such a check to read pixels: a check that reads
  pixels is worth more than one that reads numbers the interface reports about itself, because the
  second kind can agree with itself and a picture cannot.
- **Takes in:** one image file; the rectangles to read; and how many pixels in from each edge to
  read them.
- **Gives back:** which of the rectangles are one flat colour.
- **True before it is used:** the image file exists and can be read.
- **Guaranteed afterwards:**
  - Which of several rectangles of an image hold one flat colour is found, each read a few
    pixels in from its edges so that a border round an empty box does not count as something drawn
    in it: a control that drew is never one flat colour, and a part of the screen that failed to
    draw is exactly one. A rectangle outside the image is reported as flat rather than passed.
    Asserted by `a_flat_region_is_found_and_a_drawn_one_is_not`. A colour image, as a screenshot
    of the running instrument is, is read with every channel compared:
    `a_flat_region_is_found_in_a_colour_image_too`.
- **How it fails:** an image that cannot be read, or a file that is not an image, is an error naming
  the file, asserted for a file not there and one not an image by
  `an_image_that_cannot_be_searched_is_an_error_naming_the_file`. An answer is never withheld on a
  readable image.
- It takes milliseconds, which is why this half runs in the test suite while its companion above
  does not.

## What it depends on

- `CAP.UI.RUN`, from `CMP.UI`, for `CAP.TOOLING.DEMO.CAPTURE`: a capture starts the built
  interface and waits for what its `--drawn` option writes. This is a dependency on the built
  program, not a build-time one, because a capture runs the program rather than linking it.
- Nothing else. In particular no library is adopted for writing an audio file or reading an image:
  both are short pieces of fixed formatting, specific to this component, and the project's rule is
  to reuse what fits rather than to take on a dependency for its own sake. If either needs more than
  that, the need is put to the maintainer rather than the code growing without notice.

## Wiring, in a form a program can read

```toml
component = "CMP.TOOLING.DEMO"
provides = [
    "CAP.TOOLING.DEMO.SOUNDFILE",
    "CAP.TOOLING.DEMO.CAPTURE",
    "CAP.TOOLING.DEMO.INSPECT",
]

[consumes]
# A capture starts the built interface and waits for its `--drawn` report. **Starting another
# component's built program counts as a dependency**: the capture stops working the moment the
# interface changes what it reports, which is what a dependency means. **What is deliberately not
# claimed is a build-time dependency**, because a capture runs the built program rather than
# linking it.
"CAP.TOOLING.DEMO.CAPTURE" = ["CAP.UI.RUN"]

# Every capability here presents or checks. Each makes another component's delivery audible or
# visible, or checks it, and claiming a story for it would be claiming credit for that component's
# contract.
[stories]
"CAP.TOOLING.DEMO.SOUNDFILE" = ["internal"]
"CAP.TOOLING.DEMO.CAPTURE" = ["internal"]
"CAP.TOOLING.DEMO.INSPECT" = ["internal"]
```

## How it will be tested

The rules `CMP.TOOLING` sets for testing all its parts apply here, including where the numbers the
guarantees above depend on are kept. `capturing_leaves_nothing_running` needs Xvfb and xdotool, and
`every_control_has_something_drawn_in_the_photograph` needs those, ImageMagick and the release build
of the instrument, so a plain `cargo test` skips both; *Running the tests* in `README.md` gives the
command that runs them.

| Test | What it establishes |
|---|---|
| `the_same_samples_give_an_identical_file` | An audio file is byte-identical across runs |
| `capturing_leaves_nothing_running` | A capture that fails stops everything it started |
| `a_flat_region_is_found_and_a_drawn_one_is_not` | A part of an image that failed to draw is found, and one that drew is not |

The rest of each capability's tests are named in its guarantees above.

## What is deliberately not here

- **Reading an audio file back.** Nothing needs it: measurement reads the engine's numbers directly,
  and the file exists only for a person to play. Adding a reader would create a second path to the
  same numbers and an opportunity for the two to disagree.
- **Rendering a page or a vector picture through a browser.** Nothing in the product needs one; the
  screen tests capture the running instrument itself.
- **Drawing a waveform or a spectrum as a picture.** Nothing in the product needs one: every check
  reads the numbers, and the screen draws its own waveforms.
- **The measurements a file or a screenshot might show.** They are `CMP.TOOLING.ANALYSIS`'s and
  `CMP.TOOLING.REFERENCE`'s.
