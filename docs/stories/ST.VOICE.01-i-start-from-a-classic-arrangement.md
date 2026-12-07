# ST.VOICE.01 — Starting from one of the 32 DX7 algorithms

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R7

## The story

As a sound designer, I want to pick one of the DX7's algorithms and hear it, so that I start from a
recognisable sound rather than silence.

The DX7's 32 algorithms, and the sources they were transcribed from, are in
`docs/reference/dx7-algorithms.md`. Every one of them includes operator feedback, so this story
depends on `ST.TONE.05`.

## How the person interacts

They open the instrument and choose an algorithm from a list of the 32. The list shows each one so
that they can be told apart: at least a number, and a diagram of the routing. They press a key and
hear it. They then edit the operators as they already can, and the sound follows.

Choosing an algorithm replaces the routing — which operators modulate which, and which operator
carries the feedback — and leaves the waveforms and envelopes the sound designer has set alone. They
are not asked to confirm, and no connection they made is silently kept: an algorithm half-applied
would not sound like itself, which is the point of choosing one.

## Acceptance criteria

1. **Given** the instrument is running, **when** the sound designer chooses any one of the 32
   algorithms and plays a note, **then** a note sounds.
2. **Given** any two different algorithms with every other parameter the same, **when** the sound
   designer plays the same note on each, **then** the two differ audibly.
3. **Given** an algorithm has been chosen, **when** the sound designer looks at the screen, **then**
   the diagram shown matches the algorithm chosen: modulators are drawn as modulating the operators
   they feed, and carriers are drawn as heard directly.
4. **Given** any algorithm, **when** the sound designer plays the loudest note they can with every
   operator at full output level, **then** the output does not clip. This is the unwanted case:
   algorithms differ in how many carriers they have, and one that overloads on a hard-played note is
   not usable as a starting point.
5. **Given** an algorithm is chosen and a note is sounding, **when** the sound designer chooses a
   different algorithm, **then** the change happens without a click and without the sounding note
   being left hanging.
6. **Given** the 32 algorithms as this instrument has them, **when** they are compared with the
   DX7's, **then** they match.
7. **Given** the sound designer has built the routing themselves, **when** they then choose a
   ready-made algorithm, **then** the routing they built is replaced entirely by the algorithm's own,
   with no connection of theirs silently kept, while the waveforms and envelopes they set are left as
   they are.

## How this could be checked by machine

Criteria 1, 2, 4 and 5 can be checked by machine in full. That a note sounds is a check that the
rendered samples are not silent. That two algorithms differ is a comparison of the rendered samples,
and its meaningful form is a measurable difference in spectral balance rather than merely "not
identical", because two algorithms could differ in a way nobody could hear. Overload is a check that
no sample exceeds full scale. A change while sounding is a render with the change part-way through,
examined for a step.

Criterion 3 needs the diagram to be readable as data, as `ST.TONE.04` needs its graph to be, and for
the same reason: a diagram can draw something other than what is played.

Criterion 6 is a comparison against a document rather than against the running instrument, so it is
checked once, by reading, and then held by a test that pins the 32 routings as fixed data. It cannot
be checked by ear at all, which is why it is written as a comparison against the DX7 rather than as
something the sound designer notices.
