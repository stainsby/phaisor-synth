# ST.TONE.05 — Operator feedback

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R6

## The story

As a sound designer, I want an operator to feed its output back into itself, so that it can sweep
smoothly from a pure waveform to a rich, sawtooth-like tone.

The brightness follows the envelope: bright at the attack, relaxing towards a pure tone as the note
decays. Modulation between two operators does not give that. As one operator's modulation of another
deepens, its sidebands do not rise together — some grow while others momentarily vanish — which is
audible as a restless, swirling character on any slow sweep. Feedback brightens evenly, as opening
the filter on a subtractive synthesiser does. Every one of the DX7's 32 algorithms includes a
feedback path.

## How the person interacts

Each operator has a feedback control alongside its other controls: how much of its own output feeds
back into itself. At zero the operator behaves exactly as it does without feedback. Raising it
brightens the operator's tone smoothly towards a sawtooth-like character. Because the operator's
envelope already shapes its level over the note, the feedback follows the same envelope: a struck
note opens bright and settles as it decays, without the player doing anything.

## Acceptance criteria

1. **Given** an operator sounding alone with its feedback at zero, **when** its output is compared
   with the same operator with no feedback at all, **then** the two are identical, not merely close.
2. **Given** an operator sounding alone, **when** the feedback is raised in small steps, **then** the
   measured richness of the tone (how much of its energy sits above its lowest harmonic) rises with
   each step, with no step where it jumps or falls back.
3. **Given** an operator with feedback and an envelope that decays to a lower sustain level, **when**
   one note is examined over its duration, **then** the tone is measurably richer just after the
   attack than once it has settled: the brightness follows the note without any control being moved.
4. **Given** a feedback setting within the region where the tone stays settled, **when** a note is
   held, **then** the tone stays a stable pitched tone: it does not dissolve into noise or growl. The
   control's range deliberately reaches past that region, because where settling ends depends on the
   waveform — richer shapes fold sooner — and because the DX7's own feedback has exactly this
   character at the top of its range. A person who pushes past it has asked for what it gives, as the
   roughest oversampling setting is a choice of character in `ST.TONE.01`. What is promised beyond
   the settled region is only what the engine guarantees everywhere: the same settings give the same
   samples, every time.

## How this could be checked by machine

All four criteria can be checked by machine, on the samples themselves, and each already has a test
named in `docs/specifications/CMP.ENGINE.OP.md` beside the capability that serves this story.

Criterion 1 is the strictest and the cheapest: with feedback at zero the samples must be bit for bit
what the same operator produces with no feedback at all, so it is an equality check and not a
tolerance. Criterion 2 is a comparison of brightness between neighbouring settings, measured as the
aliasing tables measure it, and it asserts a direction — each step brighter than the one below —
rather than any particular figure. Criterion 3 is a comparison of two parts of one rendered note,
which needs no ear because it asks only that the quieter sustained part is not identical to the loud
part.

Criterion 4 asserts what the engine guarantees everywhere — the same settings give the same samples
— across the settled region, and deliberately does not assert that the control's whole range stays
settled: the control reaches past that region by design, as a choice of character. So the
machine check is repeatability, not stability, and stability beyond the settled
region is not promised by this story.

Whether the sound is one a sound designer wants cannot be checked by machine. That is checked by
listening, and no test here stands in for it.

## What this story does not ask for, and one thing that is only deferred

Nothing here asks for the noisy character the DX7 reaches when its feedback is pushed to the top of
its range on certain patches.

That character is deferred, not declined. It may be reachable, perhaps with more than one pass.

The measured size of the gap is in `docs/reference/dx7-comparison.md`: about two and a half octaves
of brightness at the DX7's top two feedback settings. Why this instrument's feedback differs from
the DX7's at those settings is explained in
`docs/overview/what-feedback-is-and-why-it-is-different.md`.

Taking it up would be a story of its own.
