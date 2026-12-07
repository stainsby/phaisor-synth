# ST.LEARN.01 — A user manual covering the whole instrument

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R22

## The story

As a player, I want one manual that explains every part of the instrument in synth terms, so that I
can learn it without asking anybody or guessing.

## How the person interacts

The player opens the manual's contents page and reads from the start, or goes straight to the
chapter they need. The manual is written for a musician who knows synthesisers, including FM, and is
new to this instrument. It begins with a quick start: choose the audio output and the MIDI input,
press Play, play a patch from HOME, then build and save a patch of their own. After that there is one
chapter for each part of the instrument: installing and starting; audio, MIDI and the Settings menu;
the screen and how its dials, buttons and lists work; operators and the algorithm; each operator's
controls; the pitch envelope and the LFO; playing, which covers volume, the effects, the wheels, the
sustain pedal, glide, the split and the computer keyboard; patches and banks; where the player's
files are kept; and troubleshooting.

While learning, the player has the screen open beside the manual. Every control the manual names is
called what the screen calls it. The manual describes the instrument as it is now: nothing it
describes is missing from the screen, and nothing a player can reach on the screen is missing from
it.

The manual is a set of pages kept with the instrument's source. It is not yet installed with the
program, and nothing in the instrument opens it.

## Acceptance criteria

1. **Given** the manual's contents page, **when** the player reads it, **then** it lists a quick
   start and a chapter for each part named above, and every link in the contents and in the chapters
   opens the page and heading it names.
2. **Given** any control or reading in the instrument's panels, its Settings menu, its bank manager
   or its status bar, **when** the player looks for its name in the manual, **then** they find what it
   does, under that name. A dialog's own buttons, such as Cancel, need not each be described.
3. **Given** a label, reading or message the manual quotes, **when** the player compares it with the
   screen, **then** it is written exactly as the screen shows it.
4. **Given** a control the manual describes, **when** the player looks for it on the screen, **then**
   it is there. The manual never sends the player looking for something the screen does not have.
5. **Given** the manual, **when** it is read, **then** it uses the standard terms of synthesisers and
   audio software, such as patch, operator, carrier, modulator, algorithm, envelope, LFO, velocity and
   voices, and none of the project's internal names or reference codes.
6. **Given** a problem the player meets (no sound, a MIDI keyboard that does nothing, a device that
   will not open, audio dropouts, aliasing on high notes, a mod wheel that does nothing, a dimmed
   control, lost edits, or a program that will not start), **when** they look in the troubleshooting
   chapter, **then** the problem is there, with what to check in steps they can carry out themselves.
7. **Given** a musician who knows FM synthesis and has never used this instrument, **when** they
   follow the quick start with nothing else to help them, **then** they hear a HOME patch played from
   their keyboard, and make, shape and save a patch of their own. A person following the quick start
   judges this.

## How this could be checked by machine

Criterion 1 can be checked by a script that follows every link. Criteria 2, 3 and 4 can be checked in
part by comparing the names the running screen shows, read by the existing route that drives and
reads the screen, with the manual's text in both directions; a script finds each name, and a person
decides whether what is written about it is right. Criterion 5 is in part a search for reference
codes; whether a word is a standard term is a person's judgement. Criteria 6 and 7 need a person, and
criterion 7 needs one who is new to the instrument. They are checked by a person at the instrument.

## What this story does not ask for

- The manual installed with the program, or opened from inside it. Neither exists, and each would be
  a separate story.
- Teaching synthesis from the beginning. The manual is for a player who already knows synthesisers,
  including FM.
- The words on the screen itself. `ST.SCREEN.05` covers those, and the manual follows them.
