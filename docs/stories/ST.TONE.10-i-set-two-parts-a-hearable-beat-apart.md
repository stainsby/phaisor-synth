# ST.TONE.10 — Detuning two operators for a repeatable beat

- **Role:** Sound designer
- **Status:** withdrawn — it specifies what the mathematics already does
  - Two operators at slightly different frequencies beat against each other because that is what
    two nearby frequencies do. Nothing was built to make it happen and nothing could be built to stop
    it, so there is no want here to serve.
  - Criterion 3 asked that the screen show a detune a designer can write down and set again. That is
    a property of the control, and the control's specification already promises it.
  - The text below is kept so that a reader can see what was withdrawn.
- **Earliest release that could fulfil it:** R19

## The story

As a sound designer, I want to detune two operators against each other to make a beat, so that I
can hear it, write it down and set it again.

## How the person interacts

The designer has two operators sounding together at the same frequency, which beat against each
other when one is detuned slightly. They move one operator's detune and listen: no beat when the two
are in unison, a slow beat as they separate, faster as the gap widens.

They look at the readout to see where they are, and they expect the same readout to give the same
beat every time. They also expect the readout to mean the same thing across the keyboard, or at
least to say plainly that it does not: a beat set at one key that changes rate at another is
different from a fixed offset in hertz, and a designer needs to know which they have.

## Acceptance criteria

1. **Given** two operators at the same frequency, **when** one operator's detune is moved off
   centre, **then** a beat is heard, and it gets faster as the detune is moved further.
2. **Given** any detune setting, **when** the same patch is rendered twice, **then** the two renders
   are identical bit for bit. The beat is a setting, not a drift.
3. **Given** a detune is set, **when** the screen is read, **then** it shows a readout a designer
   can write down and set again, not a position on a control.
4. **Given** the detune is at its centre, **when** the two operators sound together, **then** no beat
   is heard at all. This is the boundary case: a centre that does not mean unison makes every other
   setting unreadable.
5. **Given** a detune is set, **when** the same two keys are played three octaves apart, **then**
   whatever the readout means about the beat rate at one key is what it means at the other, or the
   screen says plainly which it is. — **blocked on: whether the detune is a fixed interval or a fixed
   offset in hertz.**

## How this could be checked by machine

Criteria 2, 3 and 4 can be, by rendering and by reading the running screen, both of which are in
use. Criterion 1 needs a machine to detect a beat, which is a measurement this project can make: the
amplitude of the summed signal rises and falls at the difference between the two frequencies, and
counting that rate is arithmetic over samples rather than a judgement. It is not built. Criterion 5
cannot be written into a test until the decision it names is taken, and is marked so rather than
softened into something testable and wrong.

## What this story does not ask for

- **Which control the detune lives on**, what it is called, or whether it belongs inside the
  frequency ratio control or beside it. This story leaves that question open.
- **Anything about the DX7's own detune parameter**, which is a separate parameter with its own
  rules and is described with the patch format.
