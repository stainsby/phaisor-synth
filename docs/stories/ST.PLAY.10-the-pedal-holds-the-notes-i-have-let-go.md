# ST.PLAY.10 — Sustain pedal

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R14

## The story

As a player, I want the sustain pedal to hold notes on after I lift my fingers, so that I can move
to the next chord without the sound stopping.

It behaves as a piano's damper pedal does.

## How the person interacts

The player presses the pedal and plays a chord. They lift their fingers and the chord goes on
sounding. They play the next chord and both are heard together. They lift the pedal and everything
that was being held releases, decaying as a released note decays rather than cutting off.

A note played while the pedal is already down is held too, so a phrase played entirely with the
pedal down accumulates until the pedal is lifted. Pressing a key that the pedal is already holding
retriggers that note, as a piano does and as a player expects when repeating a note in a held chord.

## Acceptance criteria

1. **Given** the pedal is down and a key is released, **when** the player listens, **then** the note
   goes on sounding exactly as it would if the key were still held: not a faster fade, not a quieter
   one.
2. **Given** several notes are being held by the pedal, **when** the pedal is lifted, **then** every
   one of them enters its release at that moment, and each decays as its own patch's envelope
   describes rather than being cut off.
3. **Given** the pedal is down and the player presses a key that the pedal is already holding,
   **when** it sounds, **then** the note restarts from its beginning rather than sounding twice or
   being ignored.
4. **Given** the pedal is down and the player holds a key and then releases the pedal while the key
   is still down, **when** they listen, **then** the note goes on sounding, because the key is still
   down. This is the unwanted case: lifting the pedal must release what the pedal is holding and
   nothing else.
5. **Given** the pedal is used to hold more notes than the instrument can sound at once, **when** the
   limit is reached, **then** the instrument steals a voice the same way it does for keys held down,
   and nothing clicks.
6. **Given** a pedal that sends a continuous value rather than only fully down and fully up, **when**
   it is pressed part way, **then** the instrument treats it as down or up by a stated rule rather
   than behaving unpredictably. Half-pedalling is not asked for; predictable handling of a
   half-pressed pedal is.
7. **Given** the instrument is started with the pedal already held down, **when** the player plays,
   **then** the instrument behaves as though the pedal is up until it sees the pedal move, and does
   not hold notes indefinitely on a state it never saw begin.

## How this could be checked by machine

Every criterion here can be checked without a person and without a pedal connected. A sustain pedal
is a standard MIDI control change message, so it is fed in from software like any other.

Criteria 1 to 5 and 7 are comparisons of rendered samples and of which notes the instrument reports
as sounding: hold a note with the key and hold the same note with the pedal, and the two must render
identical samples. Criterion 6 is a rule the specification states and a test pins.

Nothing here needs a listening test. A pedal either holds a note or it does not, and both are
visible in the samples.

## What this story does not ask for

It does not ask for half-pedalling, where the amount of damping follows how far the pedal is
pressed; that is a piano behaviour with no counterpart in this instrument's design and is a separate
story if it is ever wanted. It does not ask for the other two pedals a piano has. It does not ask for
the pedal's state to be saved with a patch.
