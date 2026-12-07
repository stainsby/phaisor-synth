# ST.PLAY.15 — Keyboard split

- **Role:** Player
- **Status:** ready — wording not reviewed
- **Earliest release that could fulfil it:** R15

## The story

As a player, I want the keyboard split into two parts with a different patch on each, so that I can
play a bass line and a lead at once.

It needs no second instrument.

The DX7 cannot do this. It has no keyboard zones: its fourteen performance parameters contain no
split point, and its specifications describe one keyboard playing one voice. There is nothing to
measure this against.

It is by far the largest of the playing stories. The others change how one patch is played; this
one means the instrument holds two patches at once, which affects how a patch is chosen, displayed
and saved, and how voices are allocated.

## How the person interacts

The player picks a key as the split point. Every key below it plays one patch and every key at or
above it plays another. They choose each patch the way they choose a single patch.

They can turn the split off, and then the whole keyboard plays one patch.

Each split has its own transpose, so the left hand can be an octave down without the right hand
moving. Without that a split is much less useful: the common case is a bass an octave or two below
the keys played.

How the two splits share the available voices is something the player sees rather than guesses. If
sixteen voices are available and the left hand is holding six, the right hand has ten. Whether the
player can reserve a number of voices for each split is not settled by this story.

## Acceptance criteria

1. **Given** the split is off, **when** the player plays anything anywhere on the keyboard, **then**
   the instrument produces exactly what it produced before the split existed, bit for bit, for every
   patch anybody has saved. This is the regression case, and it matters most here, because this
   story reaches further into the instrument than any other.
2. **Given** the split is on at a stated key, **when** the player presses a key below it, **then**
   the lower patch is heard and the upper patch is not; and **when** they press a key at or above
   it, **then** the upper patch is heard and the lower is not.
3. **Given** the split is on, **when** the player holds a key on each split at once, **then** both
   sound together, each as it would sound alone.
4. **Given** the split is on and each split has its own transpose, **when** the player plays the
   same written note on each split, **then** each sounds at its own transposed pitch.
5. **Given** the split is on, **when** the player moves the split point while notes are sounding,
   **then** the sounding notes are not interrupted, and the next key pressed obeys the new split
   point. This case decides whether the control is usable while playing.
6. **Given** the split point is at the very bottom or the very top of the keyboard, **when** the
   player plays, **then** one split has the whole keyboard and the other has none, and nothing
   fails. This is the boundary case.
7. **Given** the same patch is chosen for both splits, **when** the player plays across the split
   point, **then** there is no audible seam: a note either side of the split point sounds as it
   would with the split off. This is the unwanted case; it catches a split that alters the sound.
8. **Given** the player holds more notes than the instrument can sound, **when** the limit is
   reached, **then** the instrument steals a voice by the same rule it uses without a split, and
   nothing clicks.
9. **Given** the player has set up a split they want to keep, **when** they come back to the
   instrument, **then** it is there. A split is a global setting and not a kind of saved patch: the
   instrument remembers the split point, the patch on each split and which split is being edited,
   while a saved patch is still one patch.

## How this could be checked by machine

Criteria 1 to 8 can be checked without a person. Each is a comparison of rendered samples: play the
same notes with the split on and off, or on each split, and compare with what one patch alone
renders. Criteria 1 and 7 are bit-for-bit comparisons, because they say two things must be identical
rather than close; criterion 1 in particular should be swept across the whole library rather than
sampled.

Criterion 8's click is measured as every other click in this project is: the largest step from one
sample to the next, against the step the signal takes while nothing is moving.

Criterion 9 is the same comparison every other remembered setting uses: set the split point, a
patch on each split and the split being edited, close and reopen, and read all three back.

Nothing here needs a listening test. A split either puts the right patch on the right key or it
does not, and the samples show which.

## What this story does not ask for

It does not ask for more than two splits. It does not ask for the two to overlap so that one range
plays both patches at once; that is layering, it is reasonable to want, and it is a separate story.
It does not ask for the two splits to differ in anything except their patch and their transpose. It
does not ask for the split point to be set by playing a key rather than by choosing one on screen,
though that is the better gesture and is worth a specification's attention.

It does not claim to follow the DX7, which has nothing like it.
