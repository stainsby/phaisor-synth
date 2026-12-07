# ST.PLAY.01 — Playing notes from a MIDI keyboard

- **Role:** Player
- **Status:** ready, not verified
- **Earliest release that could fulfil it:** R3

## The story

As a player, I want the instrument to sound the note I play, at the pitch I expect and while I hold
the key, so that I can play it.

Three faults would break it: nothing sounds; a note sounds at a pitch other than the key played; or
the note does not follow the key, starting with noticeable latency or continuing after the key is
released.

## How the person interacts

They connect a MIDI keyboard, start the instrument, and play. They hear notes. They are not looking
at a screen while they do it: the keyboard is what they touch and the sound is the only response.

The story assumes no screen. A player at a keyboard would not notice its absence while playing a
note.

## Acceptance criteria

1. **Given** the instrument is running and nothing is sounding, **when** the player presses one
   key, **then** a note sounds at the pitch that key names: the A above middle C sounds at 440 Hz,
   and every other key follows twelve-tone equal temperament relative to it.
2. **Given** a key is being held down, **when** the player keeps holding it, **then** the note
   keeps sounding for as long as the key is held, without fading out on its own and without
   stopping.
3. **Given** a note is sounding, **when** the player releases the key, **then** the note stops.
4. **Given** the instrument is running, **when** the player presses a key, **then** the note
   begins soon enough that it feels like a response to the key rather than a consequence of it.
   - No bound is set. The latency is measured and recorded, and nothing enforces it.
5. **Given** a key that is already sounding, **when** the player presses it again without releasing
   it first — which a keyboard can send, and which happens in real playing — **then** one note
   sounds, not two stacked, and it is not left sounding when the key is finally released.
6. **Given** several keys are pressed together, **when** the player holds them, **then** each
   sounds at its own pitch, and releasing one stops only that one.
7. **Given** the instrument is running, **when** the player plays a key at a higher or lower
   velocity, **then** the note is correspondingly louder or quieter.
8. **Given** the keyboard sends something this instrument does not use, such as a knob it does not
   respond to, **when** the player does that while playing, **then** the notes carry on undisturbed
   and nothing stops or changes unexpectedly. This is the unwanted case: an instrument that fails
   when an unrecognised control is touched cannot be played live.
9. **Given** any keyboard that sends standard MIDI note and controller messages over USB, **when**
   the player connects it and plays, **then** everything above holds, whatever its make or model;
   and a keyboard with no pitch wheel, mod wheel or pedal loses only that control.

## How this could be checked by machine

Criteria 1, 2, 3, 5, 6, 7 and 8 can be checked by machine in full. The messages a keyboard sends are
bytes, so a test can send them and inspect the output with no keyboard or person present. Pitch is
arithmetic against A440. Whether a note is still sounding, has stopped, or is sounding twice is
visible in the samples. Level against velocity is arithmetic on the samples rendered from two
messages differing only in velocity. An ignored message is checked by sending one and confirming
that nothing changed.

Criterion 9 is checked by those same tests, because they send the standard messages and nothing
else: no test, and nothing in the instrument, depends on which keyboard sent them. Two makes have
been played by hand, an Arturia and a Native Instruments; no machine here can connect a third.

Criterion 4 cannot be checked by machine as written, because it asks how something feels. Its
arithmetic part, the latency in milliseconds between a message arriving and the first sample it
affects, is measured exactly and recorded.

No acceptable latency is set, so the figure is recorded and no test depends on it. Criterion 4 is
therefore neither blocked nor checked: there is no bound, and no check by a person is pending. The
measurement is a record, not a guard; it shows the latency getting worse only if
somebody reads it. This is a known gap, stated here so that nobody counts the criterion met on an
impression.

No machine here can confirm that a physical keyboard, connected to this machine by a real cable,
produces those bytes at all. That one point is checked by a person playing the keyboard; it is not a
general exemption.
