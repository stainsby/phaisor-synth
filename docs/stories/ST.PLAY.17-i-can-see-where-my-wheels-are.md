# ST.PLAY.17 — Pitch wheel and mod wheel position readouts

- **Role:** Player
- **Status:** withdrawn — the status bar shows In, Out and Sample rate only
- **Earliest release that could fulfil it:** R15

## The story

As a player, I want to see where the pitch wheel and the mod wheel are sitting, so that I can tell
whether my own hand caused something.

The two wheels are one story because they serve one goal. The player is not asking about the pitch
wheel and separately about the mod wheel; they are asking where their left hand has left the
instrument.

A control a player can see and touch needs no readout: the control itself shows where it is. These
two do not always have one. Some keyboards carry them as touch strips that stay wherever they were
last touched rather than springing back, and a strip has nothing to look at. Every other global
setting that survives a patch change — master volume, reverb, tuning — is shown on the screen. These
two are the only ones that are not, and the only ones that move without anyone touching the screen.

## How the person interacts

The player moves the pitch wheel or the mod wheel while the instrument is playing, and a readout at
the bottom of the window follows their hand. They let the pitch wheel go, and it reads as centred
again. They move the mod wheel and leave it, load a different patch, and the readout still shows the
mod wheel where they left it, which is correct and is the information that was missing.

The pitch wheel reads in semitones and the mod wheel as a fraction of its travel. A player thinks of
a bend as an interval, and how far the wheel bends depends on a setting they can change, so a
fraction of the wheel's travel would not tell them what they are about to hear. The mod wheel has no
interval to read, because what it reaches depends on its destinations, so its position in its own
travel is the only meaningful reading.

Nothing is set from these readouts. They show where the wheels are; they do not move them. A player
who wants the mod wheel down puts it down.

## Acceptance criteria

1. **Given** the instrument is playing and neither wheel has been touched, **when** the player looks
   at the bottom of the window, **then** the pitch wheel reads as no bend at all and the mod wheel
   reads as zero.
2. **Given** the instrument is playing, **when** the player moves the pitch wheel to one end of its
   travel and then the other, **then** the readout follows it in semitones, signed, with a fraction,
   and reaches the full pitch bend range the instrument is set to in each direction.
3. **Given** the instrument is playing, **when** the player moves the mod wheel from the bottom of
   its travel to the top, **then** the readout follows it from zero to its whole travel.
4. **Given** the mod wheel has been left part way up, **when** the player loads a different patch,
   **then** the readout still shows the mod wheel where it was left. This is the unwanted case: the
   wheel is meant to stay where it is, and the fault is that nothing shows it.
5. **Given** the pitch bend is set to step rather than glide, **when** the player moves the pitch
   wheel, **then** the readout shows what the instrument is actually doing rather than where the
   wheel is sitting, because in that setting the bend follows neither the wheel's travel nor the
   pitch bend range.
6. **Given** the instrument is not playing, **when** the player looks, **then** the readouts say
   plainly that nothing is being read rather than showing a stale or invented value.
7. **Given** the instrument is playing and the player is doing nothing at all, **when** several
   minutes pass, **then** updating these readouts has not made the audio stutter, and has not pushed
   anything else off the screen.

## How this could be checked by machine

Criteria 1 to 6 can be checked without a person. Each is a readout produced from a stated wheel
position, and a wheel position is a message the instrument can be sent without any hardware, which is
how everything else the wheels do is already checked. What each readout should say for a given
position is arithmetic, so a test can assert the words themselves.

Criterion 7's first half is measured as this project already measures what the screen costs the
audio: the time a block takes while the screen is being read, against an undisturbed one. Its second
half needs a screenshot, which this project takes unattended and can compare with the screen as it
was before.
