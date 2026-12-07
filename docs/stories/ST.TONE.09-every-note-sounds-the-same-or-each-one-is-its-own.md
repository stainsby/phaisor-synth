# ST.TONE.09 — Oscillator key sync: identical notes or free-running operators

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R12

## The story

As a sound designer, I want to choose between a patch whose notes are identical and one whose notes
each differ slightly, so that I can have precision or life.

A bell that rings identically every time is the first; an electric piano that breathes a little is
the second.

This is a choice, not a preference for one over the other. A patch built from several operators
beating against each other depends on where those operators are in their cycles at note-on. Reset
them all to the same phase every time and the patch is exact and repeatable. Let them run free
between notes and each note-on catches them at a different phase, so two identical key presses give
two slightly different results. Neither is better. A tuned percussion patch wants the first; a
struck or plucked patch often wants the second, because a real one never repeats exactly.

## How the person interacts

They open a patch, find one setting among the patch-wide settings, and switch it between its two
states. Then they play the same key several times and listen.

With it on, every key press sounds the same as the last, however long they wait between presses.
With it off, pressing the same key at different times gives audibly different results — most
obviously on a patch whose operators are close in frequency, where the beating between them lands
differently each time.

They can also hear it without playing at all: rendering the same note twice from a patch saved with
the setting off gives two different results, and with it on gives the same one twice.

The setting travels with the patch. It is saved with it, it survives being loaded back, and a patch
imported from a DX7 arrives with whatever that patch asked for.

## Acceptance criteria

1. **Given** a patch with the setting on, **when** the same key is struck twice with any amount of
   time between the two, **then** the two results are identical, sample for sample, not merely
   similar.
2. **Given** a patch with the setting off whose operators are not all at the same frequency, **when**
   the same key is struck twice with time between them, **then** the two results differ.
3. **Given** a patch with the setting off, **when** two notes are struck at the same moment, **then**
   the setting makes no difference to either of them: with nothing having run in between, there is
   nothing for the operators to have run on to.
4. **Given** a patch saved with either state of the setting, **when** it is saved and loaded back,
   **then** the setting comes back as it was.
5. **Given** a patch file that does not name this setting, **when** it is loaded, **then** it reads
   as having the setting on, and sounds exactly as the same patch with the setting on, identical
   sample for sample.
6. **Given** a patch imported from a DX7, **when** it is loaded, **then** the setting reads what that
   patch asked for rather than a default.
7. **Given** a patch with the setting off, **when** a note is struck, **then** it still begins
   without a click or a jump, as a note with the setting on does. Letting the operators run free must
   not cost the smooth start every note already has.

## How this could be checked by machine

All seven can be checked without a person. Criteria 1, 2 and 3 are renders compared with each other:
the same note rendered twice from the same patch, with time between them, and the two compared
sample for sample. Criterion 1 asserts equality, and criteria 2 and 3 assert difference and equality
respectively, so no tolerance is involved in any of them and no second instrument is needed.
Criteria 4, 5 and 6 are a save, a load and an import, each compared with what went in. Criterion 7
is the click measurement this project already applies to the start of every note.

Nothing here needs the reference renderer, which matters because the DX7 has this setting and the
reference renderer does not implement it. Every criterion above is a claim about this instrument
agreeing with itself.
