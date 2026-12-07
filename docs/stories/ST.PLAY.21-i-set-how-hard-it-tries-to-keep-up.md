# ST.PLAY.21 — Note cutoff settings

- **Role:** Player
- **Status:** ready
- **Earliest release that could fulfil it:** R18

## The story

As a player, I want to set how readily the instrument stops rendering released notes, so that I can
trade a difference I cannot hear for more polyphony.

Note cutoff stops rendering a released note once its level has fallen a set threshold below its own
peak. The trade must be exactly reversible, if the player does not like it.

If the setting buys nothing, the instrument renders the same number of voices with it on as with it
off. If it costs something, the player hears the difference. Either would show the story
unfulfilled.

## How the person interacts

They open the Settings menu behind the cog at the top right of the window, away from the controls
they use while playing. Note cutoff is already on, with its threshold at 25 dB below a note's own
peak and masking on at 20 dB, which are its defaults. A released note is therefore
stopped once it has fallen far enough, rather than being rendered all the way down to silence, from
the first note they play.

Because these are the defaults, an untouched instrument no longer produces what it produced before
note cutoff existed. Turning note cutoff off gives that back, which is `ST.PLAY.02`'s criterion 6.

They set the threshold on a dial that runs from barely anything to unmistakable: at one end the
change is inaudible and buys a little, at the other it is plainly audible and buys a great deal. The
player finds the point they like by working outwards from where it opens or inwards from the end
they can hear.

Three further settings shape how the note is stopped rather than when: Hold, how long the level must
stay below the threshold before the note stops; Release, how quickly what is left fades; and Release
curve, the shape of that fade. A player who does not care about these leaves them where they are.

Below these is Masking, which the player can switch on separately and which has its own level.
Instead of measuring a note against its own peak, it measures the note against everything else
sounding at the time, so that a note buried under a chord stops sooner than one heard alone. The
Masking level dial sets how far below everything else a note has to fall, and reads in the same
units as the threshold. Neither does anything unless note cutoff itself is on.

There are seven settings in this group — Note cutoff, Threshold, Hold, Release, Release curve,
Masking and Masking level — and this story describes all seven.

They change any of these while playing and hear the result at once, without stopping or reloading
anything.

## Acceptance criteria

1. **Given** an instrument nobody has ever set, **when** the player opens the Settings menu,
   **then** note cutoff is on, its threshold reads 25 dB below the note's own peak, masking is on and
   the masking level reads 20 dB, and each of those is the specified default.
   - The guarantee that the instrument produces what it always produced now applies to note cutoff
     switched off, which is `ST.PLAY.02`'s criterion 6: bit for bit the same.
2. **Given** the Settings menu is open, **when** the player turns note cutoff off and on again,
   **then** the controls beneath it become unavailable and available with it, and what they set
   takes effect on the audio at once. What note cutoff gains is `ST.PLAY.02`'s criterion 8 and is
   not restated here.
3. **Given** note cutoff is on, **when** the player moves the threshold dial from one end of its
   travel to the other, **then** every position along it produces a different result, and at the
   most aggressive end note cutoff is plainly audible, so that the control has an end the player can
   hear and work inwards from, rather than a travel that all sounds the same. This is the boundary
   case: a control whose extremes are indistinguishable is a control nobody can set.
4. **Given** a note is sounding, **when** the player moves any of these settings, **then** no click,
   gap or jump appears in that note. Settings that can only be changed in silence are not settings a
   player can use.
5. **Given** note cutoff is off, **when** the player switches masking on by itself, **then** nothing
   about the audio changes. Masking refines note cutoff and has no meaning without it.
6. **Given** the player has set these settings the way they want them, **when** they close the
   instrument and open it again, **then** the settings are as they left them, exactly as every other
   global setting is.
   - A global setting is remembered because that is what global settings do here; a second rule for
     one group of them would be a second copy of the same idea.
7. **Given** nobody is present, **when** an automated test starts the instrument, opens this group of
   settings, drives each control and captures what the window displays as an image, **then** that
   image can be checked against what each control should be showing. This project treats an
   interface nobody can check this way as unfinished, and this criterion states that bar for this
   screen so that there is something to hold it to.

## How this could be checked by machine

Criteria 1, 2, 4, 5 and 7 can be checked by machine, and they are most of the story. Criterion 1 is a
reading of the seven settings at start-up. Criterion 2 is a check that each control reaches the audio
path, in both positions of each switch, since a switch wired to a constant passes one of them. The two
audio-level checks are `ST.PLAY.02`'s and are described there: the bit-for-bit comparison across a
library of saved patches, and the count of voices alive while a fixed passage is played. Criterion 4
is the same click arithmetic the rest of this area uses: a jump between one sample and the next far
larger than the signal's own rate of change. Criterion 5 is another bit-for-bit comparison, of the
audio with masking on against the audio with everything off. Criterion 7 is the interface capture
this project already runs on a virtual display, unattended.

Criterion 3 splits, and the half that matters most needs a person. That every position on the dial
produces a different result is measurable: render the same note at each and compare. That the
aggressive end is plainly audible and the gentle end is not is a judgement about hearing, and no
measurement this project can take settles it. It is checked by listening, with where the player
wants the dial to sit.

Criterion 6 is a close and a reopen of the running instrument, checking that all seven settings
come back.
