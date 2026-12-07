# ST.PATCH.16 — A demo piece for each patch

- **Role:** Player
- **Status:** withdrawn — the Demo button was removed
  - The instrument has no Demo button and plays no demo pieces.
  - The text below is kept so that a reader can see what was withdrawn.
- **Earliest release that could fulfil it:** not scheduled

## The story

As a player, I want to hear a short piece played on a patch, so that I know what it can do before
I play it myself.

## How the person interacts

When the chosen patch has a demo, a Demo button shows in the patch panel, under Banks, beside the
search box. When it has none, there is no button. Pressing Demo plays a short riff on that patch,
about ten seconds long, a little longer for a slow piece. The piece is played with expression:
phrasing, expressive timing, varied velocity, and the sustain pedal, mod wheel and pitch bend where
the instrument would use them. Pressing the button again stops the piece, and so does choosing
another patch. Whatever was playing, no note is left sounding.

Each piece is a MIDI file kept with its patch, so it can be played elsewhere too. Pieces are taken
from known music in the public domain, or from permissively licensed music whose licence is
recorded, wherever such a piece suits the patch. Only where none does is a piece written for this
project.

Every HOME patch has a demo.

## Acceptance criteria

1. **Given** a patch with a demo, **when** it is chosen, **then** the Demo button shows, and
   **given** a patch without one, **then** no button shows.
2. **Given** the Demo button, **when** the player presses it, **then** the piece plays on that patch
   from start to end.
3. **Given** a piece playing, **when** the player presses Demo again or chooses another patch,
   **then** it stops at once and no note is left sounding.
4. **Given** a piece's MIDI file, **when** its notes are read, **then** velocities vary within each
   phrase and note timing departs from the strict grid. A piece played at one velocity on the beat
   fails this criterion.
5. **Given** each piece, **when** the maintainer has listened to it, **then** the maintainer has
   accepted it as showing the patch well. This is judged by listening.
6. **Given** a piece that is not written for this project, **when** its record is read, **then** it
   names its source and its licence or public-domain status.

## How this could be checked by machine

Criteria 1 to 3 can be driven on the built instrument on a virtual display, with the notes reaching
the audio engine read back. Criterion 4 is a test over the MIDI files. Criterion 6 is a check of each
piece's record. Criterion 5 is settled by listening, as the HOME patches are.
