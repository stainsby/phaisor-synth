> Source template: docs/templates/specification.template.md

# CMP.DOCS — the stories and the documentation kept with the source

- **Identifier:** `CMP.DOCS`
- **Parent:** `CMP.PHAISOR`
- **Sub-components:** none
- **User-facing:** yes, through the user manual, which a player reads beside the instrument. The
  rest of what this component holds is read by the people building the instrument.

## Edition and its progress

| Stage | Status | When |
|---|---|---|
| Specified | complete | edition 1, 2026-11-14 |
| Human review | not started; this text records what was built for `ST.LEARN.01` | |
| Implemented | complete, in `docs/manual/` | 2026-11-13 |
| Tested | by machine, in part — every postcondition names the test that asserts it, or says that nothing does | 2026-11-14 |

**Current edition:** 1

## What it is

The documents kept with the instrument's source: the stories, the specifications, the overview and
the reference material, and the user manual in `docs/manual/`, which is the one a player reads.
How the project's own documents are organised is set by the project's rules for documents; this
specification states only what the manual promises its reader, because the manual is the part of
this component a person outside the project uses.

## What drives it

Nothing runs. The manual is a set of Markdown pages read by a person, in a viewer of their choice,
beside the running instrument.

## What the person will see

A contents page, `docs/manual/README.md`, with a short introduction, the list of chapters and a
quick start; and one page for each chapter, each linking to the others where a subject continues
there. Nothing in the instrument opens it, and it is not installed with the program.

## Constraints it must hold under

- The manual describes the instrument as it is now. A change to the screen that changes what the
  manual says is not complete until the manual says it.
- It uses the screen's words, as `CAP.UI.WORDS` states them, and the ordinary terms of
  synthesisers and audio software.
- It is written for a musician who knows synthesisers, including FM, and is new to this
  instrument. It does not teach synthesis from the beginning.

## Capabilities it owns

### CAP.DOCS.MANUAL — the user manual

- **What it does:** explains every part of the instrument in synth terms, in one manual: a quick
  start, then a chapter for each part of the instrument.
- **Serves:** `ST.LEARN.01` — I learn every part of the instrument from one manual.
- **Takes in:** nothing.
- **Gives back:** the pages in `docs/manual/`.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - The contents page lists a quick start and a chapter for each part of the instrument:
    installing and starting; audio, MIDI and the Settings menu; the screen and its controls;
    operators and the algorithm; each operator's controls; the pitch envelope and the LFO; playing;
    patches and banks; where the player's files are kept; and troubleshooting. Every link in the
    contents and in the chapters opens the page and heading it names. `ST.LEARN.01` criterion 1.
    That the contents page holds a quick start and links every chapter, and that every link
    resolves to its page and heading, is asserted by
    `every_link_in_the_manual_opens_the_page_and_heading_it_names`; which parts the chapters cover,
    by nothing.
  - Every control and reading in the panels, the Settings menu, the bank manager and the status
    bar is described under the name the screen gives it, a label the manual quotes is written
    exactly as the screen shows it, and nothing the manual describes is missing from the screen.
    A dialog's own answer buttons, such as Cancel, need not each be described. `ST.LEARN.01`
    criteria 2 to 4. Asserted by nothing: it is a person's reading of the manual beside the
    running screen.
  - It uses the ordinary terms of synthesisers and audio software, such as patch, operator,
    carrier, modulator, algorithm, envelope, LFO, velocity and voices, and none of the working
    names or reference codes the project uses internally. `ST.LEARN.01`
    criterion 5. That no component, capability or story identifier, and no work-item number of the
    form `T-` and four digits, appears is asserted by `the_manual_uses_no_reference_codes`; whether
    a word is an ordinary one is a person's judgement.
  - The troubleshooting chapter covers each problem `ST.LEARN.01` criterion 6 names, with steps
    a player can carry out: no sound, a keyboard that does nothing, a device that will not open,
    sound that breaks up, harsh tones on high notes, a mod wheel that does nothing, a greyed-out
    control, lost changes, and a program that will not start. Asserted by nothing.
  - A musician who knows FM and has never used the instrument can follow the quick start alone,
    hear a HOME patch from their keyboard, and make, shape and save a patch of their own.
    `ST.LEARN.01` criterion 7. Judged by a person following it.
- **How it fails:** a page that says something the screen does not do is a defect in the manual,
  and is corrected to the screen, as the project's rules for documents require where a document and
  the built screen disagree.

## What it depends on

- `CAP.UI.WORDS`, from `CMP.UI`, consumed by `CAP.DOCS.MANUAL`: the manual calls every control what
  the screen calls it.

**No external dependency.**

## Wiring, in a form a program can read

```toml
component = "CMP.DOCS"
provides = [
    "CAP.DOCS.MANUAL",
]

[consumes]
"CAP.DOCS.MANUAL" = ["CAP.UI.WORDS"]

[stories]
"CAP.DOCS.MANUAL" = ["ST.LEARN.01"]
```

## How it will be tested

`CMP.DOCS` has no crate, so the manual's two machine checks are in the interface's crate, beside
the screen the manual describes: `crates/ui/tests/the_manual.rs`.

`CAP.DOCS.MANUAL` is implemented by the pages in `docs/manual/`, and no file carries an
`implements:` line for it. A marker is a line in a code comment, as the project's coding conventions
define it; a page of the manual is not code, and an identifier on one is what
`the_manual_uses_no_reference_codes` fails on. `crates/ui/tests/the_manual.rs` checks the pages and
does not implement them, so it carries no marker either. For the same reason no `uses:` line says
that the manual consumes `CAP.UI.WORDS`; this specification and its wiring are where that is
stated.

- `every_link_in_the_manual_opens_the_page_and_heading_it_names` reads every page, follows every
  link that is not to the web, and fails naming each one whose page or heading is not there.
  Headings are matched by the anchor a Markdown viewer makes from them. It also fails where the
  contents page has no quick start or does not link a chapter.
- `the_manual_uses_no_reference_codes` fails naming each component, capability or story
  identifier, and each work-item number of the form `T-` and four digits, it finds.
- What no test here can confirm is that the manual is right about the instrument: that each
  control is described under its screen name and does what the manual says. That is checked by a
  person reading the manual beside the running screen.

## What is deliberately not here

- **How the stories, specifications and other project documents are written and organised.** The
  templates in `docs/templates/` and the project's rules for documents.
- **The words on the screen.** `CAP.UI.WORDS`; the manual follows them.
- **The manual installed with the program, or opened from inside it.** Neither exists, and
  `ST.LEARN.01` does not ask for either.
