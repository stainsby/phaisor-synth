# Contributing to phaisor-synth

Contributions are welcome: fixes, tests, measurements and new features. This file sets out the
conventions the code and the documents follow. Where a specification or a code comment refers to
the project's coding conventions or its rules for documents, it means what is written here.

## Terms

A contribution you submit for inclusion is licensed as the project is, under MIT or Apache-2.0 at
the user's option (Apache-2.0 alone for the nine files listed in
[packaging/copyright](packaging/copyright)), with no additional terms and no agreement to sign.
See *Licence* in [README.md](README.md).

## Before you start

For anything larger than a small fix, open an issue first and say what you want to change and why.
A change to what the instrument does starts from a user story in `docs/stories/` and the
specification of the component it touches in `docs/specifications/`; the code follows them. A new
external dependency is proposed in an issue before it is added.

## The checks a change passes

The specifications refer to the project's one verification command. It is these three checks, run
from the top folder of the source:

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
npm --prefix crates/ui run check
```

followed by every command under *Running the tests* in [README.md](README.md), in the order given
there. A change is not finished until all of them pass.

- Warnings are errors. Clippy's pedantic lints are enabled for the whole workspace, in `Cargo.toml`.
- On a warm build the whole command takes under 150 seconds. A change that pushes it past that is
  made faster before it is merged, because a slow check stops being run.
- A timed test, whose result depends on how busy the machine is, runs alone at the end and never
  alongside the other tests. Moving it there changes nothing about what it asserts.
- Continuous integration runs the formatting check, Clippy, the documentation build, the page's
  check and the ordinary tests on every push and pull request. The screen tests, the timed tests
  and the tests over a DX7 bank collection need a display, a quiet machine or a collection that a
  CI runner lacks, so run them yourself before offering a change that could affect them.

## Identifiers

Every document and source file refers to the parts of the instrument by the same identifiers.

| Form | Names | Example |
|---|---|---|
| `CMP.…` | A component: a structural part of the instrument | `CMP.ENGINE.WAVE` |
| `CAP.…` | A capability: one behaviour a component provides. It begins with that component's identifier | `CAP.ENGINE.WAVE.EVALUATE` |
| `X.…` | Something external the project uses but does not write | `X.NALGEBRA` |
| `ST.<area>.NN` | A user story | `ST.WAVEFORM.01` |

Identifiers are stable. Specifications, tests and code point at the same strings, so renaming one is
a deliberate change made everywhere at once, never a tidy-up.

## Components and crates

- The source is one Cargo workspace, with one crate per top-level component under `crates/`:
  `engine` for `CMP.ENGINE`, `io` for `CMP.IO`, `patch` for `CMP.PATCH`, `tooling` for
  `CMP.TOOLING` and `ui`, the Tauri application, for `CMP.UI`. `crates/test-support` holds what
  the tests of several crates share. `CMP.PACKAGING` and `CMP.DOCS` have no crate.
- A child component is a module inside its parent crate, not a crate of its own. It becomes a
  separate crate only if a measurement shows that it should. A component that departs from this,
  such as a control of the interface whose behaviour lives in the page's JavaScript, says so in its
  specification.
- Tests sit beside the code they test, and tests that span components are in each crate's own
  `tests` directory.
- The toolchain is pinned in `rust-toolchain.toml`.

## How code says what it is for

Every public entry point that delivers a capability names it, and the capabilities it uses, in its
documentation comment:

```rust
/// implements: CAP.ENGINE.WAVE.EVALUATE
/// uses: CAP.ENGINE.WAVE.BASIS
```

Supporting types, such as one carrying a pitch or a sample rate, carry no marker: they exist so that
a capability can be delivered and are not one themselves. The marker takes the comment form of the
file's language, so the page's JavaScript and the packaging script carry it too. The lines are found
by plain-text search.

## Specifications

Each component has one specification in `docs/specifications/`, copied from
`docs/templates/specification.template.md`, whose instructions apply. Above all:

- It states what is true now, in the present tense. An earlier edition is in the file's git
  history, not in the document.
- Every guarantee names the test that verifies it, or says that nothing does.
- The guarantee is stated in words and the number lives in the test. Each component keeps its
  tolerances in one named table in its test code, each entry with the measurement it came from and
  its date. A specification carries only two kinds of number: worked examples, marked as
  illustration with their source, and structural constants such as six operators, thirty-two
  algorithms and the oversampling factors.
- Tightening a bound, or recording a new measurement that still meets the guarantee, is ordinary
  work. Loosening or removing one weakens a test: it is done only with the measurement that forced
  it, and the maintainer reviews it before it is merged.
- It ends with a TOML wiring block listing the capabilities the component provides, those it
  consumes, and the stories each serves. A capability that serves no story says `internal` rather
  than leaving the list empty. Taken together, the blocks form a graph with no loops, in which every
  capability consumed is provided by some component.
- It says in one line what drives the component: called on demand by a named consumer, or running
  on its own clock.

## Stories and status

- `docs/stories/` holds one story per file, copied from `docs/templates/story.template.md`, written
  from the point of view of whoever wants the behaviour, and without reference to how it is built.
- `docs/stories/README.md` holds every story's status, copied from the story's own file, and says
  what each status means. `docs/overview/build-order.md` is the release history: what each release
  added. Other documents cite these two files rather than repeating what they say.

## Tests

- Where a document says two things are identical, the test asserts bit-for-bit equality. A
  tolerance there is a deviation, and the test says why in its own text.
- A test drives what the running program drives: the command, the message handler, the entry
  point. It never tests a helper the program does not call.
- A check that reads pixels is worth more than one that reads numbers the interface reports about
  itself. What nothing checks is stated rather than implied.
- A new check is seen to fail on the fault it was written for before it is trusted.
- Tests are deterministic: fixed inputs, and a fixed seed wherever a random sequence is used.
- Where a document or a comment says something is small, negligible or close enough, it names the
  measurement that established it, or says "reasoned, not measured".

## Documents

- `docs/overview/` describes the instrument as a whole and holds the release history;
  `docs/specifications/` and `docs/stories/` are described above; `docs/manual/` is the user manual;
  `docs/reference/` is background material, cited rather than obeyed; `docs/templates/` holds the
  forms specifications and stories are written from.
- Write for a reader who knows synthesis, audio and software engineering, in the terms those fields
  use. Name the thing rather than describing it: "reverb on the summed output", not "a room placed
  around the whole instrument".
- Where a document and the built screen disagree about the screen, the document is corrected to
  the screen.
- The manual uses the words the screen uses, and no identifiers.

## Dependencies and versions

- Use current versions, preferring the current long-term-support release where there is one, and
  pin them: `Cargo.lock`, `rust-toolchain.toml` and `crates/ui/package-lock.json`. Libraries bound
  to the operating system, such as WebKitGTK, GTK and ALSA, are taken as the distribution ships
  them.
- For numerical work the order of preference is a maintained Rust crate, then a C or C++ library
  called from Rust, and only then code written here. General numerical code written here is
  proposed in an issue first.
