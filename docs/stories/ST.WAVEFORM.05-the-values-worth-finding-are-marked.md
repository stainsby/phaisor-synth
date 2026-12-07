# ST.WAVEFORM.05 — Tick marks at the values worth finding

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R4

## The story

As a sound designer, I want the values worth finding marked on a control, so that I can land on one
deliberately instead of hunting for it.

The marks are not confined to the waveform controls, though the story sits in that area.

## How the person interacts

They look at a control on the screen. Along its travel are small marks at the values worth finding:
for a frequency ratio control, the integer ratios; for a control with a short list of useful
settings, those settings. They drag the control as they always would. Nothing about the drag changes
near a mark: the control does not slow, stick or snap. The mark is something to aim at, not something
that grabs.

## Acceptance criteria

1. **Given** a control that has values worth finding, **when** the person looks at it, **then** every
   mark shown lies within that control's own travel, and none is drawn outside it.
2. **Given** a control whose list of worthwhile values is long, **when** the person looks at it,
   **then** no two marks are drawn closer together than the spacing that keeps them legible, so that
   a crowded control shows fewer marks rather than an unreadable smear.
3. **Given** a control with a mark part way along it, **when** the person drags across that mark,
   **then** the value follows the hand exactly as it would with no mark there: the mark neither pulls
   the value towards itself nor resists leaving it.
4. **Given** a control with nothing worth marking, **when** the person looks at it, **then** it shows
   no marks and behaves normally. An empty answer is an answer, not a fault.
5. **Given** the marks are on screen, **when** the person uses them to find a value they wanted,
   **then** they find it faster than they would by watching the number alone
   — **blocked on: a person trying it at the instrument.** Nothing measures "faster to find", and
   this story does not pretend otherwise.

## How this could be checked by machine

Criteria 1 to 4 can be, and are. A machine can ask the instrument where the marks fall for any
control and check that each lies inside the travel and that no two are closer than the legibility
spacing; and it can drive a drag across a mark and compare the values with the same drag on a
control with no mark. None of that needs a person or a screen.

Criterion 5 cannot be; it is checked by a person at the instrument. Whether a mark actually helps
somebody find a value is a fact about a person using the instrument. It is written out in full
rather than left off, because a criterion that is absent looks satisfied.
