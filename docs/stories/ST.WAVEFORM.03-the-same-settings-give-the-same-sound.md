# ST.WAVEFORM.03 — Deterministic output: the same settings give the same samples

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R1

## The story

As a sound designer, I want the same control positions to give exactly the same tone every time, so
that a saved patch comes back unchanged tomorrow.

It follows that when two patches sound different, the difference is real and not drift in the
instrument.

## How the person interacts

They set the waveform controls to particular positions and listen to the tone. Later — in another
session, after the instrument has been closed and reopened, or after moving the controls away and
back — they set the same positions again and listen once more. They are judging whether it is the
same sound or merely a similar one.

They also do the reverse: they set two visibly different combinations of positions and check whether
the instrument surprises them by producing the same tone from both.

Everything this story asserts can also be checked by setting the same values on the engine directly
and comparing the output.

## Acceptance criteria

1. **Given** a set of control positions, **when** the tone is rendered from them twice, **then** the
   two are identical, sample for sample, not merely similar.
2. **Given** a set of control positions, **when** the tone is rendered from them, and then rendered
   again after the controls have been moved elsewhere and returned to the same positions, **then**
   the result is identical to the first.
3. **Given** a set of control positions, **when** the tone is rendered from them on a fresh start of
   the instrument, **then** the result is identical to the one rendered before it was closed. Nothing
   carried over from the previous session changes it.
4. **Given** two sets of control positions that differ by the smallest amount a person can express —
   one part in a thousand of a control's travel, which is finer than any control this instrument will
   offer — **when** both tones are rendered, **then** they differ. A control with a dead spot a person
   can land in is a control they cannot trust.
   - One part in a thousand of a control's travel is deliberate. Measured instead at the finest
     resolution that exists anywhere, the next representable floating-point number, eleven of twelve
     cases respond to one such step and the twelfth, the first shape control at 0.1, needs four. That
     gap is a relative move of under 0.00000000000002%, about a million million times finer than a
     knob will ever move. The criterion asks for what matters: no dead spot a person can reach.
5. **Given** control positions at the very limits of their travel, **when** the tone is rendered,
   **then** a tone is produced: not silence, not a fault, and not a sound whose level differs from any
   other. The extremes are ordinary settings, not edge cases to avoid.

## How this could be checked by machine

All five criteria can be checked by machine, with no interface and no listener, which is why this
story's earliest release is R1.

Criteria 1 to 3 are exact comparisons: render the waveform twice and require the results to match
bit for bit. That is a stronger assertion than a tolerance, and it is the right one: the same
arithmetic on the same inputs on the same machine must give the same answer every time, and if it
does not, something depends on the order things happen in or on memory left over from before. The
tests written for release R0 already confirm that the underlying arithmetic behaves this way.

Criterion 4 is checked by rendering two waveforms from control positions differing by one step and
requiring them to differ. Criterion 5 is checked by rendering waveforms at the limits of the control
range and requiring each to be a real signal of the expected level.

## What "identical" means, for every story that uses the word

This section is stated here once rather than repeated in the seven other stories that promise
identity, because two homes for one rule is how a rule stops being true in one of them.

Identical means identical by the same route. The same settings rendered the same way, on the same
machine, give the same samples — every time, in any order, on a fresh start. That is what criteria 1
to 3 above ask for.

It does not mean identical across two different routes to the output. The instrument may send the
work to acceleration hardware, on condition that accelerated results match the plain path within a
stated tolerance. Both cannot be true of two machines that compute differently, so the
reading is this: a story's promise of identity binds one route, and the agreement between two routes
is a tolerance the specification adopting acceleration must state.

What a person loses by this: a patch saved on one machine and loaded on another that uses
acceleration may not be identical sample for sample, only within the stated tolerance. Nothing is
accelerated yet, so nothing is affected.
