# ST.WAVEFORM.04 — A waveform display that follows the controls

- **Role:** Sound designer
- **Status:** ready
- **Earliest release that could fulfil it:** R4

## The story

As a sound designer, I want to see the waveform drawn on screen as I change it, so that I can work
by eye as well as by ear.

## How the person interacts

They open the instrument and see the current waveform drawn. Four controls sit beside it. They take
hold of one and move it, and the drawing changes as they move. They stop, look, and decide whether
that is the shape they wanted. If a note is sounding they also hear the change, and the picture and
the sound agree.

## Acceptance criteria

1. **Given** the instrument is open, **when** the sound designer looks at it, **then** a drawing of
   the current waveform is on screen, showing at least one full cycle of it.
2. **Given** the drawing is on screen, **when** the sound designer moves any one of the four
   controls, **then** the drawing changes to match the new waveform, and it does so while they are
   moving rather than only after they let go.
3. **Given** any position of the four controls, **when** the drawing is compared with the samples
   the engine renders for those same positions, **then** they are the same shape: the picture is
   drawn from what the engine actually computes and not from a separate approximation of it.
4. **Given** a control is moved from one end of its travel to the other, **when** the sound designer
   watches the drawing, **then** the drawing changes over the whole of that travel and is never
   still for part of it. This is `ST.WAVEFORM.02`'s dead-region criterion, seen rather than
   measured.
5. **Given** the instrument is open, **when** the sound designer looks for which audio output and
   which MIDI input it is using, **then** both are named on screen and both can be changed there.
   This is `ST.PLAY.04` at the screen instead of the command line.
6. **Given** the instrument has just opened and nothing has been touched, **when** the sound
   designer looks at it, **then** the four controls show the values actually in force, so that the
   picture, the controls and the sound all agree before anything is moved.
7. **Given** notes are sounding and the machine is busy rendering them, **when** the sound designer
   moves a control, **then** the drawing keeps up well enough that the control does not feel slow
   under the hand.
   - No bound is set. The latency is measured and recorded, and nothing enforces it. The instrument
     gives the audio thread the better claim on the processor, which is what makes a lag possible
     at all.
   - This has the same form as criterion 4 of `ST.PLAY.01`, and the two are treated the same way.

## How this could be checked by machine

Criteria 1, 3, 4 and 6 can be checked without a person, and this project's testing rules ask for it:
a check that reads pixels is worth more than one that reads numbers the page reports about itself.
The route exists — start the instrument on a virtual display, drive it, take a screenshot, and check
the screenshot — and a picture is judged by three checks: that it carries ink rather than being
blank, that its edges are clean so nothing is clipped, and that two pictures of the same thing
match.

Criterion 3 needs care. Comparing a drawing with samples means comparing the picture with a picture
drawn from the engine's own output, not judging them by eye.

Criterion 5 — the devices named and changeable on screen — can be checked by machine where the
machine has two of something. Starting the instrument, changing to a second named output and
confirming that the audio follows is automatic; a machine with only one output cannot exercise it,
and the test reports itself as skipped rather than as a pass.

Criterion 7 is measured by machine and judged by nobody. The time from an interaction to the drawing
having caught up is measured by `CAP.TOOLING.BENCHMARK`, under load, on a named machine. No bound is
set.

Criterion 7 is therefore measured and recorded, not enforced, and `ST.PLAY.01`'s criterion 4 is
treated the same way. It is a screen behaviour, and nothing reads an image of the screen for it, so
it is checked by no bound and by no person.

Criterion 2 needs a person or a moving capture, because "while they are moving" is about what happens
between two states rather than about either state. It is the criterion here most likely to be left
to a person watching the screen.

## What this story does not ask for

It does not ask for the operator routing editor, which is `ST.VOICE.02`. It does not ask for presets,
for undo, or for the drawing to show anything but the current waveform: no spectrum, no envelope over
time. Each is reasonable to want and none is claimed here.
