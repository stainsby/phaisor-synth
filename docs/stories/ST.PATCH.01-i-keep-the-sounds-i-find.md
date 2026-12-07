# ST.PATCH.01 — Saving and loading patches

- **Role:** Sound designer
- **Status:** ready — its verification against release R6 no longer holds
  - A check of the whole story against a release is needed to restore it.
- **Earliest release that could fulfil it:** R5

## The story

As a sound designer, I want to save a patch I have built and load it back later, so that an hour
of experiment is not an hour spent twice.

Saved patches can be kept together as a bank, which can be moved between machines or kept alongside
a project. A patch that does not sound the same when loaded back has not been kept.

## How the person interacts

They build a patch — each operator's waveform, the routing between operators, each operator's
envelope — and save it under a name they choose. It goes into a file they can see, copy, and keep
alongside anything else. Later, in a new session, they load it and it sounds as it did.

They can also keep a set of patches together as one bank, so that a session's experiments move as
one file rather than as scattered files.

Loading a patch replaces the current one. Nothing is merged, and nothing of the previous patch is
silently kept.

## Acceptance criteria

1. **Given** a patch the designer has built, **when** they save it and then load it back in a new
   session, **then** the instrument produces exactly the same sound as before it was saved.
2. **Given** a saved patch, **when** the designer looks at the file it was saved in, **then** they
   can tell what it is: it is readable text naming the operators, their routing and their
   parameters, not an opaque binary only this program can interpret.
3. **Given** several saved patches, **when** the designer keeps them as one bank and loads that
   bank, **then** every patch in it is available to choose from, and choosing one loads it.
4. **Given** a patch saved by an earlier version of this instrument, **when** the designer loads it
   after the patch format has gained something a patch contains, **then** either it loads and
   whatever it does not contain takes a stated default, or the instrument says plainly that it
   cannot load it and why. It must never load silently wrong.
5. **Given** a file offered to the ordinary load route that is not a patch this instrument saved —
   damaged, truncated, or a different kind of file — **when** the designer tries to load it,
   **then** the instrument says so in plain words and keeps the patch it already had.
   - This criterion is about not being fooled, not about where a file came from. Files offered
     through DX7 import, and what import refuses, belong to `ST.PATCH.02`, which is why this
     criterion names the ordinary load route.
6. **Given** the designer is playing, **when** they load a different patch, **then** the change
   happens without a click and without leaving a note sounding.

## How this could be checked by machine

Criteria 1 to 5 can be checked by machine in full. Criterion 1 is the strongest test in the story:
save a patch, render a passage, load the patch in a separate run, render the same passage, and
compare the two renders byte for byte. Anything short of exact equality means something was lost.

Criterion 2 is checked by reading the saved file back as text and confirming that the parameters
appear in it. That is a weak check of readability; whether a person finds the file readable cannot
be judged by a machine.

Criterion 4 is checked by saving with one patch format and loading with another, which a test can
construct directly. Criterion 5 is checked by offering damaged and unrelated files and confirming
that the instrument neither stops nor changes what it was playing.

Criterion 6 needs the audio path and is checked as every other click criterion in this project is:
render across the change and look for a step.

Whether a bank is a convenient way to work cannot be checked by machine; it is checked by a person
at the instrument.
