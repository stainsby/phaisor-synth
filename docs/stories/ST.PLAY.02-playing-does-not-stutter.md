# ST.PLAY.02 — Uninterrupted audio while playing

- **Role:** Player
- **Status:** ready, not verified
- **Earliest release that could fulfil it:** R18

## The story

As a player, I want the audio to stay unbroken for as long as I play, so that I can trust the
instrument in front of an audience.

The faults are unmistakable: a click, a gap, a crackle, or a note that drops out for an instant.

## How the person interacts

They play continuously for several minutes — held chords, fast passages, keys going down and coming
up constantly — and listen for anything that is not the sound they are making. They also leave it
running and sounding while they do something else on the same computer.

Criteria 6, 7 and 8 depend on note cutoff, a setting in the Settings menu that stops rendering a
released note once its level falls below a threshold. Setting it is the subject of `ST.PLAY.21`,
because playing with eyes off the screen and adjusting settings on it are separate activities.
Everything this story asks for holds whether note cutoff is on or off.

## Acceptance criteria

1. **Given** a note is sounding, **when** it is left to sound for several minutes with nothing
   touched, **then** the audio is continuous: no click, no gap, no crackle, and no drift in pitch or
   level that was not asked for.
2. **Given** the player is playing normally, **when** keys go down and come up repeatedly over
   several minutes, **then** no note-on or note-off produces a click or a dropout of its own. This is
   the boundary case: the moments when something changes are when an audio engine fails.
3. **Given** a note is sounding, **when** the player presses a key at any moment — including the
   instant a block is being rendered — **then** the output contains either the state before that
   key press or the state after it, and never a mixture of the two.
4. **Given** the instrument is running, **when** other ordinary work happens on the same computer at
   the same time, **then** the audio is unaffected.
5. **Withdrawn.** It asked that the memory the instrument uses after a long run be no higher than at
   the start.
   - The memory growth it caught is real: about 8 MB an hour with nothing playing, without levelling
     off.
   - The cause is outside this project's code: the growth is the same whether the update the screen
     polls for does its work or returns constants. It is a known minor defect, of low priority.
   - The withdrawal removes a criterion the instrument cannot meet for a reason outside it. It does
     not claim the growth is gone.

6. **Given** note cutoff is off, **when** the player plays anything at all, **then** the instrument
   produces exactly what it produced before note cutoff existed, bit for bit, for every patch anybody
   has saved. This is the regression case, the same one the reverb and the chorus each had to meet.
   - Note cutoff is on by default, with its threshold at 25 dB and masking on at 20 dB, so the
     default and the off setting are not the same; this criterion applies to the off setting, where
     the guarantee still holds.
   - An instrument at its defaults therefore no longer produces what it produced before note cutoff
     existed. These defaults were chosen by listening to the feature and from its measured figures.
7. **Given** note cutoff is on, **when** a released note has fallen too quiet to hear, **then** it
   stops being rendered, and the player hears no click, no thump and no difference in the note.
   - The click is measured; the difference is judged by ear. The criterion holds both, because note
     cutoff may remove only what nobody can hear.
   - Too quiet to hear is 25 dB below the note's own peak.
8. **Given** note cutoff is on, **when** the player plays a fast trill on a patch with a long
   release, **then** the tail of the trill sounds as it does with note cutoff off, and on a computer
   near its limit the trill stays clean where with note cutoff off it would crackle. This is what
   note cutoff is for; without this criterion it could be built, be inaudible, and gain nothing.

## How this could be checked by machine

Criteria 1, 2 and 3 can be checked by machine. Criterion 3 looks as if it needs a person and does
not: a test can drive note handling and rendering together, deliberately interleaving a key press
with the rendering of a block, and then confirm that the rendered block holds one consistent state
throughout. That is an exact check on the fault the criterion exists to catch, and it needs no
hardware.

Criteria 1 and 2 reduce to arithmetic once a click is defined. A click is a jump between one sample
and the next far larger than the signal's own rate of change; a gap is a run of silence where a note
is sounding. Both are found by rendering and examining the samples, a method this project already
uses elsewhere for the same purpose.

Criterion 4 cannot be checked reliably by machine here. It depends on the machine, on what else is
running, and on how the operating system is configured; a result measured on a shared development
container says nothing about the machine the instrument is meant for. It is checked by a person
playing on that machine, and any figure produced on this container is labelled a projection.

Criteria 6 and 8 can be checked by machine, and criterion 7 only in part. Criterion 6 is a bit-for-bit
comparison of the kind this project already makes across a whole library of saved patches.
Criterion 8 is measured rather than heard: a trill is played with note cutoff on and off, and the
number of voices still rendering and the time each block takes are compared. Fewer voices and less
time is what keeps a busy computer from crackling; whether the tail sounds the same is criterion 7's
listening test. Criterion 7 splits: that the ending has no step is the same click arithmetic
criteria 1 and 2 use, and is asserted at every threshold the control offers and under every release
curve; that the player hears no difference is checked by listening.
Note cutoff rests on a judgement about what is too quiet to hear, and no measurement this project
can take settles that.

A machine can show that the samples were rendered correctly; it cannot show that the player heard
them. Everything above checks the samples this project renders. Whether they reach the loudspeaker
unbroken depends on the operating system's audio path as well, which is outside this project and is
checked by a person listening.
