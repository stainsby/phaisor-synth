# ST.PLAY.09 — Mod wheel

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R14

## The story

As a player, I want the mod wheel to change the patch while I hold a note, so that I can add
movement with my left hand.

What the wheel reaches is set out below, from `docs/reference/dx7-performance-controls.md`. It is
more than the LFO alone.

This is not `ST.PLAY.05`, which is withdrawn and asked for arbitrary knobs to edit patch parameters.
This is one wheel, in the place every keyboard puts it, doing what every synthesiser makes it do.

## How the person interacts

The player holds a note with the mod wheel at its minimum. They push the wheel up with their left
hand while still holding the key, and the patch changes, more the further the wheel goes, and the
change follows the wheel rather than arriving after it stops. Pulling the wheel back down removes the
change.

The mod wheel's destinations are a global setting, made once in the Instrument panel and not saved
with a patch, as on the DX7, where no voice carries them. There are three destinations, and the
wheel can be assigned to any, all or none of them:

- **Pitch.** LFO pitch modulation: vibrato on the wheel, which is what most players expect first.
- **Amplitude.** LFO amplitude modulation: tremolo on the wheel.
- **Volume.** The patch's overall level, set directly rather than through the LFO, which lets
  the wheel act as a volume swell into a phrase.

Pitch and amplitude raise the depth of the patch's own LFO modulation rather than adding modulation
of their own. A patch with no LFO pitch modulation gets none from the wheel however far it is pushed.
That is what makes the wheel mean the same thing on every patch instead of something different on
each.

The mod wheel range, how much of a destination the wheel's full travel reaches, is also a global
setting. A player who wants the whole travel to do a little, or a quarter of it to do a great deal,
sets it once for the instrument.

## Acceptance criteria

1. **Given** the mod wheel is assigned to pitch, **when** the player raises the wheel while holding
   a note, **then** the note has vibrato, deeper the higher the wheel goes, and it does not
   retrigger, click or drop out.
2. **Given** the mod wheel is assigned to amplitude, **when** the player raises the wheel, **then**
   the note has tremolo in the same way.
3. **Given** the mod wheel is assigned to volume, **when** the player raises the wheel, **then** the
   note swells, whether or not the patch has any LFO modulation at all.
4. **Given** the wheel is at the bottom of its travel, **when** the player listens, **then** the
   patch sounds exactly as it did before this story existed, bit for bit, for every patch anybody
   has saved. This is the regression case.
5. **Given** a patch with no LFO pitch modulation written into it, and the mod wheel assigned to
   pitch, **when** the player pushes the wheel fully up, **then** nothing about the sound changes.
   This is the unwanted case, and it stops the wheel meaning something different on every patch.
6. **Given** the mod wheel has no destination assigned, **when** the player moves the wheel through
   its whole travel, **then** nothing changes, and the patch is as loud as it would be with no wheel
   on the keyboard.
   - The second half is the trap: volume, which reduces level, must sit fully open when nothing is
     assigned to it, not closed.
7. **Given** the mod wheel range is set to reach only part of a destination, **when** the player
   pushes the wheel fully up, **then** the change is that part of what the full range would give.
8. **Given** several notes are sounding, **when** the wheel moves, **then** the change reaches every
   sounding note, not only notes played afterwards.
9. **Given** the wheel is moved as fast as a hand can move it, **when** the messages arrive faster
   than blocks are rendered, **then** the audio stays continuous and the largest step between one
   sample and the next is no larger than the step the signal takes while nothing is moving.
10. **Given** the player wants to know whether a patch responds to the mod wheel at all, **when**
    they look at the instrument, **then** they can tell without playing it.
    - `ST.PLAY.22` says how the screen shows it: near the wheels' settings, each wheel destination
      the loaded patch does not respond to is greyed out.
    - A wheel that silently does nothing on most patches is the complaint this criterion exists to
      prevent, and criterion 5 guarantees that situation will arise.

## How this could be checked by machine

Criteria 1 to 9 can be checked without a person and without the keyboard connected, by the same
route as every other MIDI behaviour in this project: messages fed in from software, samples compared.
Criterion 4 is the strongest of them: a bit-for-bit comparison with renders made before the mod
wheel existed, across the whole collection of 41 DX7 banks (1,312 patches) rather than a sample of
it. A comparison over one patch would miss a change that affects only the patches using a particular
parameter.

Criteria 5 and 6 need patches constructed for them rather than taken from the collection, because
they are about what happens when the wheel reaches nothing.

Criterion 10 can be checked as `ST.PLAY.22`'s criteria are: the running instrument is given a patch,
draws itself once, and records which wheel destinations are greyed out.

## Where this comes from

`docs/reference/dx7-performance-controls.md`, parameters 70 and 71, and its section on what the four
modulation sources do, which was read from the DX7's code rather than from a description of it. Two
details there decide criteria 5 and 6: that pitch and amplitude raise the patch's own LFO modulation
depth rather than adding their own, and that volume sits fully open when nothing is assigned to it.

The same document records three further controls that work by the same mechanism — foot controller,
breath controller and aftertouch — each with its own range and the same three destinations. They are
deliberately not claimed here, because this story is about the mod wheel. The document
estimates that building all four together costs little more than building one; that is a fact for
whoever specifies this, not a reason to widen the story.

## What this story does not ask for

It does not ask for the foot controller, the breath controller or aftertouch. It does not ask for
the wheel to reach anything beyond the three destinations above: not brightness, not the algorithm.
It does not ask for the wheel's position to be saved with a patch. It does not revive `ST.PLAY.05`.
