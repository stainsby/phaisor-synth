# ST.PATCH.12 — HOME, a read-only bank of presets

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R22 (the bank itself from R21)

## The story

As a player, I want a bank of good, playable patches that cannot be spoiled, so that the instrument
shows what it can do from the first note.

## How the person interacts

There is always a bank called HOME. It holds the maintainer's own presets for this instrument, made
on it, exactly as the maintainer saved them: Bass, Distorted Piano, Electric Piano, Flute, Horn,
Koto, Marimba, Organ, Piano, Pipe Organ, Strings, Syn Clav, Tubular Bells and Warm Lead.

HOME cannot be changed. A patch from it can be edited and then saved into another bank. If the HOME
folder is deleted or damaged, the instrument writes it out again when it next opens, and when the
bank selector is opened. Nothing put into HOME by hand is lost, and nothing is asked: a patch put
there moves into MY SOUNDS, and a HOME file edited by hand is copied into MY SOUNDS before HOME is
restored.

## Acceptance criteria

1. **Given** the instrument is opened, **when** the player opens the bank selector, **then** HOME is
   offered and holds the patches listed above.
2. **Given** a patch in HOME, **when** the player tries to save over it, **then** the instrument
   refuses, says HOME is read-only, and offers to save the patch to another bank. Deleting or moving
   a HOME patch is not offered at all.
3. **Given** the HOME folder has been deleted or one of its files altered, **when** the instrument
   is opened or the bank selector is opened, **then** HOME holds its patches again, each exactly as
   shipped, and nothing put into it by hand is lost. A patch put into HOME by hand moves into MY
   SOUNDS; a HOME file edited by hand is copied into MY SOUNDS before HOME is restored. Each gains a
   number where MY SOUNDS already has its name, as a loose patch does, and nothing is asked.
4. **Given** the list above, **when** HOME's patches are read, **then** each holds the maintainer's
   settings exactly as saved; the program may rename a file's keys when the file format changes.
5. **Given** each HOME patch, **when** the maintainer has listened to it, **then** the maintainer
   has accepted it as worth demonstrating the instrument with. This criterion is judged by ear. The
   patches are the maintainer's own presets, supplied as ready.

## How this could be checked by machine

Criteria 1 to 4 are tests against the bank and the directory. Criterion 5 cannot be checked by
machine. It is settled by listening, patch by patch.
