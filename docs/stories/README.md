# Stories

What someone wants to do with this instrument, and how they would know it worked. One story per
file, written from `docs/templates/story.template.md`.

Stories state intent. They say nothing about how the software is built, and they never name a
component or a capability: the link runs the other way, from a specification to the story it
fulfils, so that stories survive the software being rebuilt underneath them.

A story's own file is the record of its status. The table below copies each story's title, role,
status and earliest release from the header of its file, so that a story's status is written in
exactly one place. Releases are numbered as in `docs/overview/build-order.md`.

## The people

Every story names one of these roles, exactly as written here. "User" and "the system" are not
roles; a role has to be specific enough that a real person would recognise themselves in it.

| Role | Who they are |
|---|---|
| **Sound designer** | Someone building a patch from nothing, at a screen, not performing. They change a tone and listen to what happens. They care whether a control does something useful across its whole travel, whether two settings that sound the same really are the same, and whether anything jumps or clicks when it should not. They are patient and they will find the setting that breaks. |
| **Player** | Someone playing the instrument from a keyboard, in a room, in real time. They care that a note sounds when a key goes down, that it responds to velocity, and that the sound holds steady while they play. Mostly they are not looking at the screen, and a story that assumes they are says so and explains what they are looking at. Some player tasks are at the screen: choosing a MIDI input and an audio output, seeing what the instrument is running at, and setting note cutoff are all things a player looks at. |

A third role, someone using the instrument inside a DAW, is deliberately not defined. The charter
puts plugin formats and DAW integration out of scope, so no story may be written for that role.

## The stories

| Story | Title | Role | Status | Earliest release |
|---|---|---|---|---|
| [ST.WAVEFORM.01](ST.WAVEFORM.01-loudness-does-not-jump.md) | Constant level while the waveform is reshaped | Sound designer | ready | R4 |
| [ST.WAVEFORM.02](ST.WAVEFORM.02-controls-do-not-waste-travel.md) | An even response across each control's travel | Sound designer | ready | R4 |
| [ST.WAVEFORM.03](ST.WAVEFORM.03-the-same-settings-give-the-same-sound.md) | Deterministic output: the same settings give the same samples | Sound designer | ready | R1 |
| [ST.WAVEFORM.04](ST.WAVEFORM.04-i-can-see-the-shape-i-am-making.md) | A waveform display that follows the controls | Sound designer | ready | R4 |
| [ST.WAVEFORM.05](ST.WAVEFORM.05-the-values-worth-finding-are-marked.md) | Tick marks at the values worth finding | Sound designer | ready | R4 |
| [ST.TONE.01](ST.TONE.01-bright-does-not-mean-dirty.md) | Brightness without audible aliasing | Sound designer | ready | R2 |
| [ST.TONE.02](ST.TONE.02-i-can-choose-what-the-cleanliness-costs.md) | Choosing the oversampling setting and seeing its cost | Sound designer | ready | R2 |
| [ST.TONE.03](ST.TONE.03-a-note-grows-and-fades.md) | An amplitude envelope instead of an on-off gate | Player | ready, not verified | R5 |
| [ST.TONE.04](ST.TONE.04-i-shape-how-a-note-grows-and-fades.md) | Editing each operator's envelope | Sound designer | ready | R5 |
| [ST.TONE.05](ST.TONE.05-a-tone-folds-back-on-itself.md) | Operator feedback | Sound designer | ready | R6 |
| [ST.TONE.06](ST.TONE.06-a-note-fades-the-way-a-real-one-does.md) | Exponential envelope decay | Sound designer | ready | R9 |
| [ST.TONE.07](ST.TONE.07-a-sound-can-move-on-its-own.md) | LFO modulation of pitch and amplitude | Sound designer | ready | R10 |
| [ST.TONE.08](ST.TONE.08-a-sound-can-swoop-into-its-note.md) | Pitch envelope | Sound designer | ready | R10 |
| [ST.TONE.09](ST.TONE.09-every-note-sounds-the-same-or-each-one-is-its-own.md) | Oscillator key sync: identical notes or free-running operators | Sound designer | ready | R12 |
| [ST.TONE.10](ST.TONE.10-i-set-two-parts-a-hearable-beat-apart.md) | Detuning two operators for a repeatable beat | Sound designer | withdrawn — it specifies what the mathematics already does | R19 |
| [ST.VOICE.01](ST.VOICE.01-i-start-from-a-classic-arrangement.md) | Starting from one of the 32 DX7 algorithms | Sound designer | ready | R7 |
| [ST.VOICE.02](ST.VOICE.02-i-wire-the-parts-myself.md) | Custom operator routing | Sound designer | ready | R5 |
| [ST.VOICE.03](ST.VOICE.03-i-shape-several-parts-of-a-sound-together.md) | Editing several operators at once | Sound designer | ready | R11 |
| [ST.PATCH.01](ST.PATCH.01-i-keep-the-sounds-i-find.md) | Saving and loading patches | Sound designer | ready — its verification against release R6 no longer holds | R5 |
| [ST.PATCH.02](ST.PATCH.02-i-play-the-sounds-i-already-own.md) | Importing and playing DX7 banks | Sound designer | fulfilled — verified against release R8 | R8 |
| [ST.PATCH.03](ST.PATCH.03-i-can-change-everything-an-imported-sound-uses.md) | Editing every DX7 parameter an imported patch uses | Sound designer | ready | R12 |
| [ST.PATCH.04](ST.PATCH.04-i-start-a-new-sound-from-nothing.md) | Starting a new patch from an init patch | Sound designer | ready | R17 |
| [ST.PATCH.05](ST.PATCH.05-i-can-see-when-what-i-am-editing-is-not-a-saved-sound.md) | An edited patch is marked as edited | Sound designer | ready | R17 |
| [ST.PATCH.06](ST.PATCH.06-i-am-warned-before-i-lose-my-edits.md) | A warning before unsaved edits are discarded | Sound designer | ready | R17 |
| [ST.PATCH.07](ST.PATCH.07-i-choose-a-sound-for-each-side-and-see-both.md) | A patch list for each split, both in view | Player | ready | R19 |
| [ST.PATCH.08](ST.PATCH.08-i-edit-either-side-without-losing-the-other.md) | Editing either split without losing the other's edits | Sound designer | ready | R19 |
| [ST.PATCH.09](ST.PATCH.09-it-reopens-on-the-half-of-the-keyboard-i-was-editing.md) | Reopening on the split being edited | Sound designer | ready | R19 |
| [ST.PATCH.10](ST.PATCH.10-a-sound-i-import-actually-sounds-like-the-original.md) | Imported DX7 patches sound as they did on the DX7 | Sound designer | ready | R8 |
| [ST.PATCH.11](ST.PATCH.11-my-sounds-are-kept-in-banks.md) | Patches kept in named banks | Sound designer | ready | R21 |
| [ST.PATCH.12](ST.PATCH.12-a-good-set-of-sounds-is-always-there.md) | HOME, a read-only bank of presets | Player | ready | R22 (the bank itself from R21) |
| [ST.PATCH.13](ST.PATCH.13-i-organise-sounds-between-banks.md) | Organising patches between banks | Sound designer | ready | R21 |
| [ST.PATCH.14](ST.PATCH.14-i-find-a-sound-by-typing-part-of-its-name.md) | Searching a bank by patch name | Sound designer | ready | R21 |
| [ST.PATCH.15](ST.PATCH.15-i-import-a-dx7-bank-from-the-instrument.md) | Importing a DX7 bank from the instrument's screen | Sound designer | ready | R21 |
| [ST.PATCH.16](ST.PATCH.16-i-hear-what-a-sound-is-for.md) | A demo piece for each patch | Player | withdrawn — the Demo button was removed | not scheduled |
| [ST.PATCH.17](ST.PATCH.17-i-rename-or-delete-the-patch-i-am-working-on.md) | Renaming or deleting the current patch beside Save | Sound designer | ready | R22 |
| [ST.PLAY.01](ST.PLAY.01-a-key-i-press-makes-a-sound.md) | Playing notes from a MIDI keyboard | Player | ready, not verified | R3 |
| [ST.PLAY.02](ST.PLAY.02-playing-does-not-stutter.md) | Uninterrupted audio while playing | Player | ready, not verified | R18 |
| [ST.PLAY.03](ST.PLAY.03-it-lets-go-of-my-equipment.md) | Sharing audio and MIDI devices with other programs | Player | ready, not verified | R3 |
| [ST.PLAY.04](ST.PLAY.04-i-choose-what-it-plays-through.md) | Choosing the MIDI input and the audio output | Player | ready, not verified | R3 |
| [ST.PLAY.05](ST.PLAY.05-my-knobs-change-the-sound-as-i-play.md) | Controller knobs and faders edit the patch while playing | Player | withdrawn — the charter no longer asks for it | not scheduled |
| [ST.PLAY.06](ST.PLAY.06-it-is-as-loud-as-everything-else.md) | Master volume, and a level that matches other instruments | Player | ready | R10 |
| [ST.PLAY.07](ST.PLAY.07-what-i-play-sounds-like-it-is-in-a-room.md) | Reverb | Player | ready | R10 |
| [ST.PLAY.08](ST.PLAY.08-i-bend-a-note-with-the-wheel.md) | Pitch bend | Player | ready — wording not reviewed | R14 |
| [ST.PLAY.09](ST.PLAY.09-the-mod-wheel-changes-the-sound-under-my-left-hand.md) | Mod wheel | Player | ready — wording not reviewed | R14 |
| [ST.PLAY.10](ST.PLAY.10-the-pedal-holds-the-notes-i-have-let-go.md) | Sustain pedal | Player | ready — wording not reviewed | R14 |
| [ST.PLAY.11](ST.PLAY.11-i-tune-it-to-everything-else-in-the-room.md) | Master tuning | Player | ready — wording not reviewed | R14 |
| [ST.PLAY.12](ST.PLAY.12-i-choose-how-many-notes-it-plays-at-once.md) | Polyphony | Player | ready — wording not reviewed | R15 |
| [ST.PLAY.13](ST.PLAY.13-a-note-slides-into-the-next-one.md) | Portamento | Player | ready — wording not reviewed | R15 |
| [ST.PLAY.14](ST.PLAY.14-a-note-runs-up-the-notes-in-between.md) | Glissando | Player | ready — wording not reviewed | R15 |
| [ST.PLAY.15](ST.PLAY.15-two-sounds-one-keyboard.md) | Keyboard split | Player | ready — wording not reviewed | R15 |
| [ST.PLAY.16](ST.PLAY.16-i-change-sounds-from-the-keyboard.md) | Showing and changing the patch on the keyboard's display | Player | ready — wording not reviewed | R16 |
| [ST.PLAY.17](ST.PLAY.17-i-can-see-where-my-wheels-are.md) | Pitch wheel and mod wheel position readouts | Player | withdrawn — the status bar shows In, Out and Sample rate only | R15 |
| [ST.PLAY.18](ST.PLAY.18-what-i-play-has-width-and-movement.md) | Chorus | Player | ready | R17 |
| [ST.PLAY.19](ST.PLAY.19-it-opens-where-i-left-it.md) | Restoring the last session on start-up | Player | ready | R17 |
| [ST.PLAY.20](ST.PLAY.20-i-can-see-what-the-instrument-is-running-at.md) | Readouts of the actual sample rate and the oversampling factor | Player | ready | R4 |
| [ST.PLAY.21](ST.PLAY.21-i-set-how-hard-it-tries-to-keep-up.md) | Note cutoff settings | Player | ready | R18 |
| [ST.PLAY.22](ST.PLAY.22-i-can-see-that-a-wheel-will-do-nothing.md) | Wheel destinations the loaded patch ignores are greyed out | Player | ready | R19 |
| [ST.PLAY.23](ST.PLAY.23-pushing-the-split-to-one-end-gives-the-whole-keyboard-to-one-sound.md) | A split point at either end gives the whole keyboard to one patch | Player | ready | R19 |
| [ST.PLAY.24](ST.PLAY.24-i-play-from-the-computer-keyboard-when-no-controller-is-to-hand.md) | Playing notes from the computer keyboard | Sound designer | ready | R19 |
| [ST.PLAY.25](ST.PLAY.25-i-start-the-instrument-like-any-other-program.md) | Installing and starting the instrument as a desktop application | Player | ready | R20 |
| [ST.PLAY.26](ST.PLAY.26-with-the-chorus-off-it-still-sounds-like-a-room.md) | Stereo spread and stereo reverb without the chorus | Player | ready | R22 |
| [ST.PLAY.27](ST.PLAY.27-i-put-the-settings-menu-back-to-its-defaults.md) | Resetting the Settings menu to its defaults | Player | ready | R22 |
| [ST.SCREEN.01](ST.SCREEN.01-everything-sits-on-the-same-grid.md) | Every control on one tile grid, in named groups | Sound designer | ready | R19 |
| [ST.SCREEN.02](ST.SCREEN.02-i-make-the-whole-instrument-bigger-or-smaller.md) | Scaling the whole interface with one factor | Sound designer | ready | R19 |
| [ST.SCREEN.03](ST.SCREEN.03-the-settings-menu-takes-my-clicks-and-the-screen-behind-it-does-not.md) | The open Settings menu blocks clicks to the screen behind it | Sound designer | ready | R19 |
| [ST.SCREEN.04](ST.SCREEN.04-every-setting-reads-as-a-number-i-can-write-down.md) | Every parameter shows a value that can be written down | Sound designer | ready | R19 |
| [ST.SCREEN.05](ST.SCREEN.05-the-screen-uses-the-words-other-synthesisers-use.md) | Standard synthesiser terms on the screen | Sound designer | ready | R22 |
| [ST.LEARN.01](ST.LEARN.01-i-learn-every-part-of-the-instrument-from-one-manual.md) | A user manual covering the whole instrument | Player | ready | R22 |

## What a status means

- **draft** — written, and not yet reviewed.
- **ready** — complete, reviewed, and available for a specification to cite.
- **ready — wording not reviewed** — what it asks for is settled, and it is cited and built against
  like any ready story, but its wording and criteria have not been reviewed line by line.
- **ready, not verified** — ready, and checked against a release without every criterion being
  shown to hold: a criterion could not be carried out where the check was made, for example with no
  audio interface or MIDI keyboard connected, or the instrument does not yet meet one.
- **fulfilled** — every acceptance criterion has been shown to hold on a named release, by an
  automated test that passes or by a person at the running instrument. A story is marked fulfilled
  only by a check of the whole story against one release, so the mark does not survive the story
  being rewritten or the instrument ceasing to do what the story asks.
- **withdrawn** — no longer wanted. The file stays, so that nobody rediscovers the idea and builds
  it believing it was merely overlooked.

## Two rules that govern every story here

### A draft story may be built against, and may not stay draft

A story is written first and still reviewed, but work does not wait for the review. A story built
against while it is a draft is reviewed with that work or soon after it, and does not stay draft
because nobody got round to it.

### "Identical" means identical by the same route

Eight of these stories promise output identical sample for sample, while the instrument may use
acceleration hardware whose results need only match the plain path within a stated tolerance. The
reading that reconciles them is stated once, in `ST.WAVEFORM.03`, and applies to all of them. It is
not repeated in each story, because two homes for one rule is how a rule stops being true in one of
them.

## The areas

`ST.WAVEFORM` is the waveform of a single operator. `ST.TONE` is how a patch behaves over the course
of a note. `ST.VOICE` is how a patch is built from several operators working together. `ST.PATCH` is
saving, loading and choosing patches. `ST.PLAY` is playing from a keyboard. `ST.SCREEN` is the screen
itself: its layout and the words on it. `ST.LEARN` is learning the instrument from its documentation.

The areas are free-form under the project's identifier scheme; what matters is that a reader can
tell from the identifier what kind of want a story is.
