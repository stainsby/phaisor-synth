# ST.VOICE.03 — Editing several operators at once

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R11

## The story

As a sound designer, I want to edit several operators of a patch at once, so that I can get them
roughly into line without setting each one by hand.

Editing them together means giving them the same waveform, or the same envelope.

## How the person interacts

They have a patch with several operators and want two or more of them to share a waveform or an
envelope. They select one operator, then add others to the selection. Every selected operator shows
as selected.

Selecting alone changes nothing about the sound. The operator controls go on showing the first
operator selected, and nothing is heard differently until a control is changed.

The first control they then move decides what is shared. Change any waveform parameter and every
selected operator takes the first operator's whole waveform, with that change applied. Change any
envelope parameter and every selected operator takes the first operator's whole envelope, in the
same way. Changing a waveform parameter does not touch any operator's envelope, and changing an
envelope parameter does not touch any operator's waveform.

Velocity sensitivity is shared one setting at a time: changing it gives every selected operator that
one setting and leaves their envelopes alone.

Amplitude modulation sensitivity and keyboard level scaling are shared one setting at a time in the
same way. Changing amplitude modulation sensitivity gives every selected operator that setting.
Changing one keyboard level scaling parameter — the break point, or the depth or curve on either side
of it — gives every selected operator that one setting, and each keeps its own other keyboard scaling
settings: the five do separate jobs, and an operator's own depths and curves are not lost because its
break point was moved with the others.

What stays each operator's own is deliberate rather than an omission: its output level, its
modulation amount, its feedback, and its frequency. Those make two operators sharing a waveform sound
like two operators rather than one, so sharing them would defeat the purpose.

Resetting an operator to its defaults and removing an operator both act on every selected operator.
Copying acts on one operator only, and is not offered while more than one is selected.

## Acceptance criteria

1. **Given** a patch with three operators and only the first selected, **when** the sound designer
   adds the second and third to the selection, **then** all three show as selected, and the sound the
   instrument plays is unchanged in every respect.
2. **Given** three operators selected with different waveforms, **when** the sound designer moves one
   waveform control, **then** all three sound with the first operator's waveform as changed by that
   movement, and their envelopes, output levels, modulation amounts and frequencies are each what they
   were.
3. **Given** three operators selected with different envelopes, **when** the sound designer moves one
   envelope control, **then** all three have the same envelope, and their waveforms are each what they
   were.
4. **Given** three operators selected and the waveform already shared, **when** the sound designer
   moves an envelope control, **then** the envelope becomes shared as well and the shared waveform is
   not disturbed. This is the unwanted case: the second edit must not undo the first.
5. **Given** several operators selected, **when** the sound designer resets them, **then** every
   selected operator is back at its default settings and no other operator is touched.
6. **Given** several operators selected, **when** the sound designer removes them from the patch,
   **then** every selected operator is gone, along with every connection into or out of each of them.
7. **Given** every operator of the patch is selected, **when** the sound designer removes them,
   **then** the patch is not left with no operators at all: one remains, at its default settings, so
   that pressing a key still makes a sound.
   - A removal that would leave none adds an operator back rather than being refused.
8. **Given** more than one operator is selected, **when** the sound designer looks for the means of
   copying an operator, **then** it is not offered, because copying more than one operator at a time
   has no stated meaning.
9. **Given** several operators selected and a key sounding, **when** the sound designer moves a
   waveform or envelope control, **then** the sound does not click, jump in level, or stop.
10. **Given** three operators selected with different velocity sensitivities, **when** the sound
    designer changes velocity sensitivity, **then** all three take the new setting and their
    envelopes are each what they were.
11. **Given** three operators selected with different amplitude modulation sensitivities, **when**
    the sound designer changes amplitude modulation sensitivity, **then** all three take the new
    setting, and the operators not selected keep theirs.
12. **Given** three operators selected with different keyboard level scaling, **when** the sound
    designer moves one keyboard scaling control — the break point, or the depth or curve on either
    side — **then** all three take that one setting, each keeps its own other keyboard scaling
    settings, and the operators not selected keep theirs.
13. **Given** a patch whose operators have different keyboard level scaling and velocity
    sensitivity, **when** the sound designer turns on the Keyboard scaling group's All Ops switch,
    **then** every operator takes the keyboard scaling and velocity sensitivity of the operator being
    edited, and from then on a change to one operator's is made to every operator's, as the Envelope
    group's switch does for envelopes.

## How this could be checked by machine

Criteria 1 to 8 can be checked by machine in full, and criteria 2, 3 and 4 matter most, because they
are the only ones written in terms of what is heard.

Criterion 1 is the strongest form available: the sound the instrument would play is compared before
and after selecting, bit for bit, so "selecting changes nothing" is asserted rather than assumed.

Criteria 2, 3 and 4 are checked by rendering a note from each operator before and after and comparing
the rendered samples: for the waveform, that the operators' waveforms become identical; for the
envelope, that their shapes over time do; and in both cases that the settings the story says stay
per operator are unchanged. A test that only read the settings back would not answer criterion 4,
which is about one edit not undoing another.

Criteria 5 to 8 are checked by driving the running interface unattended and reading back how many
operators are present, which are selected, and whether the means of copying is offered.

Criterion 9 is a render with a control moved part-way through, examined for a step.

Criteria 10 to 12 are checked by selecting three of six operators, each holding settings different
from the others', moving the control, and reading every operator's settings back.

Criterion 13 is checked the same way, with the switch turned on and then a control moved on an
operator other than the one being edited.

## What this story does not ask for

It does not offer any way to share output level, modulation amount, frequency or feedback across
operators. Those are named above as staying per operator, and that is a choice rather than a limit:
sharing them would make several operators sound as one, which is not what this is for.

It does not decide how operators are added to the selection, whether by holding a key on the computer
keyboard while clicking or by some other means. That is a matter for the screen drawing, not for what
the person is trying to achieve.
