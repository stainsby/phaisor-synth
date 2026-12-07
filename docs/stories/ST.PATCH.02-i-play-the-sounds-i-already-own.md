# ST.PATCH.02 — Importing and playing DX7 banks

- **Role:** Sound designer
- **Status:** fulfilled — verified against release R8
  - All eight criteria; criterion 8 checked by listening.
- **Earliest release that could fulfil it:** R8

## The story

As a sound designer, I want to import DX7 bank files and play their patches, so that I can start
from thirty years of DX7 patches.

The import also shows how close this instrument comes to the DX7. That needs the instrument to say
which parameters of a patch it honoured and which it did not, or a designer cannot tell a faithful
patch from a coincidence.

## How the person interacts

They have a DX7 bank file holding thirty-two patches. They import it and see the thirty-two names.
They choose one, and the instrument is set up to play it: the operators, the algorithm, the
frequency ratios and the output levels are what the file says.

They play it. They can then change anything about it, exactly as if they had built it themselves,
and save the result as one of this instrument's own patches.

Because this instrument is not a DX7, some of what a file asks for cannot be honoured. The
instrument reports, in plain words and for the patch loaded, what it did not honour — not in
general terms, and not silently.

DX7 patches are usually shared as folders of banks, nested however whoever gathered them chose.
The designer can therefore import a folder instead of a file, and every bank under it is imported.

Importing from the instrument's own screen is the subject of `ST.PATCH.15`.

## Acceptance criteria

1. **Given** a DX7 bank file, **when** the sound designer opens it, **then** they see the names of
   the thirty-two patches it holds, as their author named them.
2. **Given** a patch chosen from that bank, **when** the sound designer plays a note, **then** the
   operators, the algorithm, each operator's frequency relative to the note, and each operator's
   output level are all as the file specifies.
3. **Given** a patch chosen from that bank, **when** the sound designer reads what the instrument
   reports about the import, **then** it names every parameter of that patch it could not honour,
   and says for each whether it was ignored or approximated. This rules out a patch that loads
   without comment and plays wrong.
4. **Given** an imported patch, **when** the sound designer changes any of its parameters and saves
   it, **then** it becomes an ordinary patch of this instrument, indistinguishable in every later use
   from one built by hand.
5. **Given** a file that is damaged, truncated, or not a bank at all, **when** the sound designer
   tries to open it, **then** the instrument says so in plain words and keeps the patch it already
   had.
6. **Given** the same bank and the same patch, **when** the sound designer imports it on two
   separate occasions, **then** the resulting sound is identical both times.
7. **Given** a patch whose author used a DX7 feature this instrument does not have at all, **when**
   the sound designer imports it, **then** the instrument loads it anyway and says plainly which
   features it could not honour, rather than refusing the patch or playing it silently wrong.
   - The report must be complete: a feature not honoured and not reported fails this criterion as
     a silently wrong note would. It is judged from the importer's own report of what was not
     honoured.
8. **Given** a patch imported from a bank, **when** the sound designer compares it by ear with the
   same patch played on a DX7, **then** it is recognisably the same patch.
   - Checked by listening: `E.PIANO 1`, `BRASS 1` and `MARIMBA`, rendered by this instrument and by
     the reference renderer, compared back to back at matched loudness.
   - No measurement stands in for this criterion. The measured comparisons show that the algorithm
     and the brightness match; they cannot show that a listener hears the same patch.

## How this could be checked by machine

Criteria 1 to 7 can be checked by machine in full.

Criterion 2 is checked by importing a bank and comparing the resulting parameters against the bytes
of the file, which needs no audio. It catches the two faults most likely in an importer: a byte read
one position out, such as the algorithm, and an output-level mapping that does not match the DX7's.

Criterion 3 is checked by importing patches chosen for the features they use and confirming that the
report names them. It needs a list to check against: what the instrument reads, approximates and
ignores is catalogued in `docs/reference/dx7-parameter-coverage.md`, and only a test that reads the
catalogue and confirms that the code agrees with it keeps this criterion true as the instrument
grows.

Criterion 6 is a byte-for-byte comparison of two renders, as elsewhere in this project.

Criterion 8 cannot be checked by machine and is checked by listening. The measured comparison
in `docs/reference/dx7-comparison.md` is the nearest machine check, and it leaves to the listener
whether the differences it measures matter.
