# ST.PATCH.10 — Imported DX7 patches sound as they did on the DX7

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R8

## The story

As a sound designer, I want a patch imported from a DX7 to sound as it did there, so that my
existing library is a starting point, not near misses.

## How the person interacts

The designer imports a DX7 patch and plays it, listening for whether it is the patch they remember:
the attack, the brightness, how it develops as a note is held.

They are not shown a closeness figure and do not want one. They want the patch to be right; the
figure lets this project tell whether it is, across a whole library, without a person listening to
every patch.

## Acceptance criteria

1. **Given** a DX7 patch, **when** it is imported and a note is played, **then** what is heard is the
   sound a DX7 makes, to a closeness this project measures and records.
2. **Given** the same patch, **when** it is rendered twice, **then** the two renders are identical
   bit for bit. A patch that is close on average and different each time is not close.
3. **Given** a change is made anywhere in the instrument, **when** the whole library is compared
   against the baseline in force, **then** no patch has moved further from its original. The baseline
   is the report of an earlier whole-library sweep (`CAP.TOOLING.REFERENCE.SWEEP`).
4. **Given** a patch the instrument cannot reproduce, **when** it is imported, **then** the designer
   is told what about it could not be brought over, rather than being given a near miss without
   comment. This is the unwanted case.
5. **Given** two patches that a listener would call equally close to their originals, **when** each
   is measured, **then** the two figures are alike; where they are not, the measure is wrong, not the
   patches.
   - Not yet established. Until it is, criterion 1's "to a closeness this project measures" rests on
     a figure not yet compared with what a listener hears. Establishing it is measurement work.

## How this could be checked by machine

Criteria 1, 2 and 3 are checked by machine, by the comparison against the reference renderer that
`docs/reference/dx7-reference-renderer.md` describes. Criterion 4 is checked from the importer's
report of what it did not honour, the report `ST.PATCH.02`'s third criterion reads. Criterion 5 is
measurement work: the closeness figure is checked against measured renders rather than against a
listener.

## What this story does not ask for

- **Editing an imported patch**, which is `ST.PATCH.03`.
- **Any particular closeness figure.** What counts as close enough is a figure set by listening.
  This story asks that the closeness be measured and recorded, not
  that it reach any value.
- **Anything the DX7 did not have.** A parameter this instrument has and the DX7 lacks is out of
  scope here.
