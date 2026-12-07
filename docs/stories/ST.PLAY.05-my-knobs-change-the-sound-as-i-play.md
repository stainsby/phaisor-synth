# ST.PLAY.05 — Controller knobs and faders edit the patch while playing

- **Role:** Player
- **Status:** withdrawn — the charter no longer asks for it
  - If a controller's knobs and faders are wanted again, a new story is written from the charter
    then in force rather than reviving this one.
- **Earliest release that could fulfil it:** not scheduled

## The story

As a player, I want the knobs and faders on my MIDI controller to change the patch while I play, so
that I shape a note without stopping.

This story does not cover the pitch wheel or the mod wheel. Those are standard performance controls
with stories of their own: `ST.PLAY.08` and `ST.PLAY.09`.

## How the person interacts

The player has a patch they built at the screen, or one they loaded from their saved patches. They
put the screen aside and play. On the controller in front of them are knobs and faders. They turn
one and hear the patch change immediately, while notes are still sounding: the same change they
would have got by dragging the matching control on the screen, without looking at it.

Which knob controls what is not settled by this story and is the first thing the specification has
to decide. Two arrangements are reasonable and only one can be chosen: a fixed mapping the player
learns, or MIDI learn. That choice is not made here, and until it is made this story says only
that turning a knob must change the patch and that the player must be able to find out which knob
does what.

The screen is not the subject of this story. Whether the on-screen control moves to follow the knob
is a reasonable thing to want and is deliberately not asked for here.

## Acceptance criteria

1. **Given** the instrument is running and a patch is loaded, **when** the player turns a knob on
   their controller, **then** the patch changes audibly, and the change follows the knob rather than
   arriving after it has stopped moving.
2. **Given** several notes are sounding, **when** the player turns a knob, **then** the change
   applies to the notes already sounding as well as to notes played afterwards, and nothing clicks,
   stutters or drops out while the knob is moving.
3. **Given** the player has turned a knob to a new position, **when** they play a further note,
   **then** that note sounds as the new position describes, not as the old one.
4. **Given** the player wants to know what a knob does, **when** they look for that anywhere the
   instrument tells them, **then** they can find out: the mapping is discoverable and not something
   they must learn by trial.
5. **Given** the controller sends something the instrument has no use for — an unassigned knob, the
   pitch wheel, a MIDI clock message — **when** it arrives while the player is playing, **then** the
   instrument ignores it and nothing about the sound changes. This is the unwanted case, and it
   decides whether the instrument is usable with a controller whose extra controls send messages
   nobody asked for.
6. **Given** the player turns a knob as fast as it will go, **when** the messages arrive faster than
   the audio is rendered, **then** the sound still changes smoothly and no note is interrupted: the
   instrument keeps up or falls behind gracefully, and never stops rendering to catch up.
7. **Given** a knob is turned to one end of its travel, **when** the player keeps turning, **then**
   the value stops at the end of its range rather than wrapping round or going past it.
8. **Given** the player is deciding whether this feels like an instrument, **when** they turn a knob
   while playing, **then** the latency from turning to hearing is short enough that it does not feel
   like operating a machine. — **blocked on:** the latency at which control stops feeling immediate
   under the hand, found by a person turning a knob on the controller while playing. A figure
   recalled from elsewhere is not an answer.

## How this could be checked by machine

Criteria 1, 2, 3, 5, 6 and 7 can be checked without a person, and without the controller connected.
This project holds MIDI to the same bar as everything else that does not need a physical cable:
messages are fed in from software and the resulting behaviour is checked automatically. Knob
messages are standard MIDI control change messages, so a test can feed a run of them in and compare
the samples rendered with what the same settings produce when set directly. That is the strongest
form of criteria 1 and 3, because it shows that the knob and the screen reach the same place.
Criterion 2's click is measured as every other click in this project is: the largest step from one
sample to the next, against the step the signal takes while nothing is moving.

Criterion 4 cannot be checked by machine in the sense that matters. Whether a mapping is
discoverable is a fact about a person looking for it. A machine can confirm that the instrument
displays a mapping somewhere; it cannot confirm that a player finds it. That part is checked by a
person.

Criterion 8 cannot be checked at all until the bound is set, and the figure it needs is
measured rather than guessed. Until then a test records the latency and enforces nothing.

## What this story does not ask for

It does not ask for the on-screen controls to move when a knob does. It does not ask for the mapping
to be saved with a patch. It does not ask for the pitch wheel, aftertouch, or the sustain pedal; each
is reasonable to want and none is claimed here.

The charter names no controller model: any standard USB MIDI controller keyboard qualifies.
