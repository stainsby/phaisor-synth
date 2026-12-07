# ST.TONE.02 — Choosing the oversampling setting and seeing its cost

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R2

## The story

As a sound designer, I want to decide how much processing goes into suppressing aliasing, so that I
spend it where I can hear the difference.

## How the person interacts

They choose one of a small number of named oversampling settings, play the same patch at each, and
listen. They can also see what each setting costs: how much of the available time it uses to render
the audio.

The oversampling setting is in the Settings menu. The criteria below are written in terms of what
the person observes rather than how any of it works.

## Acceptance criteria

1. **Given** the instrument at rest, **when** the person looks for the oversampling settings,
   **then** there is more than one, each has a name that says what it is for rather than only a
   number, and one of them is in use unless another has been chosen.
2. **Given** the same patch played at two different oversampling settings, **when** the person
   compares them, **then** the settings produce audibly different results, or the difference is
   documented as inaudible for that patch. A setting that never changes anything anyone can hear is
   not a choice.
3. **Given** the same patch played at two different oversampling settings, **when** the time taken
   to render it is measured, **then** the cleaner setting costs more time than the rougher one, by an
   amount that can be stated rather than guessed.
4. **Given** an oversampling setting has been chosen, **when** the same patch is rendered again with
   everything else unchanged, **then** the result is identical. Choosing a setting must not introduce
   any variation of its own.
5. **Given** a note is already sounding, **when** the oversampling setting is changed while it
   sounds, **then** there is no click, gap or jump in level at the moment of the change. This is the
   unwanted case, and the one most likely to be got wrong, because the obvious way to change how
   something is rendered is to stop rendering it and start again.

## How this could be checked by machine

Criteria 1, 3 and 4 can be checked by machine in full. The settings can be enumerated; the time
taken can be measured by rendering a fixed passage and timing it, repeated enough times to be
stable; and identical output can be checked byte for byte, which is how the project checks
repeatability elsewhere.

Criterion 5 can be checked by machine, although it looks like a listening question. A click is a
discontinuity, and a discontinuity shows in the samples as a jump between one sample and the next far
larger than the signal's own rate of change. A machine can render across the moment of the change
and confirm that no such jump exists. Whether a click is inaudible is a further question a person
must answer, but whether it is there is arithmetic.

Criterion 2 cannot be checked by machine. Whether two results are audibly different is a fact about
hearing, and it is checked by listening. The option to document a difference as inaudible is
deliberate: it makes "no audible difference on this material" a legitimate outcome rather than
something to hide.

Timing measurements: any figure for what a setting costs is measured on a shared development
container, not on the dedicated machine the instrument is meant for. Every such figure is a
projection until it is measured there, and must be labelled as one.
