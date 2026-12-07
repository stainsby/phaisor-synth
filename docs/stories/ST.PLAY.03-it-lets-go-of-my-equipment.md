# ST.PLAY.03 — Sharing audio and MIDI devices with other programs

- **Role:** Player
- **Status:** ready, not verified
- **Earliest release that could fulfil it:** R3

## The story

As a player, I want the instrument to share my audio and MIDI devices rather than hold them, so
that I can fix a problem or use them elsewhere.

Sharing means two things. The instrument says plainly when it cannot open the audio output or the
MIDI input, instead of producing silence with no explanation. And it releases both as soon as it is
closed, instead of leaving a device locked until the computer is restarted. The instrument runs on
hardware that is shared, removable and occasionally faulty.

## How the person interacts

They start the instrument with devices that may or may not be connected, may be switched off, or may
already be in use by another program. They read what it says. When they are finished they close it,
and then use the same audio output and the same MIDI keyboard in another program.

## Acceptance criteria

1. **Given** the audio output the instrument was asked for is not available, **when** the player
   starts it, **then** it says which output it tried and why it could not use it, and it does not
   start silently as though it had worked.
2. **Given** another program is already reading the MIDI keyboard, **when** the player starts the
   instrument, **then** it works anyway: both programs receive what the keyboard sends, and the
   player is not asked to close anything first.
   - The MIDI input is not exclusive. Only one program may hold a raw MIDI device at a time, but the
     route this instrument uses shares ports, so there is no error to report here.
3. **Given** the audio output opened but the MIDI input did not, **when** the instrument reports the
   failure, **then** it has left neither running. A partly started instrument that holds the audio
   output while doing nothing is worse than one that did not start.
4. **Given** the instrument has been running and sounding, **when** the player closes it, **then**
   both the audio output and the MIDI input are free immediately, and another program can use either
   without the computer being restarted.
5. **Given** the instrument stops because something went wrong rather than because the player
   closed it, **when** it stops, **then** it still releases both. This is the unwanted case, and the
   one usually missed, because clean-up is usually written on the path where everything worked.
6. **Given** the player's devices were not connected when they started, **when** they connect them
   and start again, **then** it works, with nothing left over from the failed attempt.

## How this could be checked by machine

Every criterion can be checked by machine, and none needs the hardware present. A test can ask for a
device that does not exist, hold a MIDI port open from a second client and then try to open it, or
start with one of the two devices unavailable. Each criterion checks that the result is a stated
error and not a crash or silence, and that nothing is left held afterwards.

Criterion 2 is checked by opening the same port twice from one test and requiring both to succeed.

Whether a device is still held after closing is checked by opening it again from the same test. If
the second open succeeds, the device was released. That is a direct check on criterion 4 and needs
no knowledge of how release is implemented.

Whether an error message's wording would help the player cannot be checked by machine. It is checked
by a person: the player reads the messages and says whether they would know what to do.
