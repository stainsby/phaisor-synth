# ST.PATCH.15 — Importing a DX7 bank from the instrument's screen

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R21

## The story

As a sound designer, I want to import a DX7 bank file from inside the instrument, so that I can
bring in patches without a command line.

## How the person interacts

In the bank manager the designer presses Import, chooses a DX7 bank file or a folder of them, and
chooses which bank the patches go into: an existing bank, or a new one named after the file. HOME is
not offered. While the import runs, the instrument shows how many patches have come in so far. It
then reports, in one line, how many patches came in, how many duplicates were skipped, and how many
files it could not read, naming the first five, without listing the files it read.

Names are shown as a DX7 would show them. A slot that holds only a placeholder name, such as ten
hyphens or nothing at all, is an empty slot and is not imported. A file where more than four of its
thirty-two names hold characters a DX7 could not display is not a DX7 voice bank, whatever its size,
and is reported and not imported.

## Acceptance criteria

1. **Given** a DX7 bank of thirty-two patches, **when** the designer imports it into a new bank,
   **then** the bank holds those patches, named as their author named them, and each plays as it
   does when imported from the command line.
2. **Given** a folder holding several bank files, **when** it is imported, **then** every bank under
   it is imported, and the report gives in one line how many patches came in and how many files
   could not be read, naming the first five of them and saying how many more there were.
3. **Given** a slot named with only hyphens, spaces or nothing, **when** the bank is imported,
   **then** that slot is skipped and nothing is written for it.
4. **Given** a name holding a character the DX7 displays differently from ASCII, **when** it
   is imported, **then** the name shows the character the DX7 would show.
5. **Given** a file the size of a bank where more than four of its thirty-two names hold control
   characters, **when** it is imported, **then** nothing from it is imported and the report says it
   is not a DX7 voice bank.
6. **Given** the import is pointed at HOME, **when** the designer looks for it as a destination,
   **then** it is not offered.

## How this could be checked by machine

Criteria 1, 3, 4 and 5 are tests over real bank files from the collection of 41 DX7 banks (1,312
patches), which holds examples of each case. Criteria 2 and 6 can be driven on the built instrument
on a virtual display.
