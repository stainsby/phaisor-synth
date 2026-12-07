> Source template: docs/templates/specification.template.md

# CMP.UI.SETUP — the settings menu, and the devices in use

- **Identifier:** `CMP.UI.SETUP`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes. It is the cog menu, and the status bar's reading of the sample rate.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 3, 2026-11-13, a device that will not start is reported in this menu and by the Out reading, never on the status bar; additions of 2026-11-21 |
| Implemented | complete, in `crates/ui/` |
| Tested | by machine, in part — every postcondition names the test that asserts it, or says that nothing does |

**Current edition:** 3

## What it is

The cog at the top right of the window and the menu behind it, which holds the audio output and the
MIDI input, the switch that lets the computer keyboard play notes, the oversampling in force, the
scaling factor, and the note cutoff settings; and the reading of the output sample rate. The scaling
factor is `CAP.UI.LAYOUT`'s. The menu's heading carries Defaults, which resets the menu's settings
to a new instrument's.

It is a component because what is here is what this instrument classes as not a control: the devices
the instrument runs on, the rates it runs at, and when a note is cut off. A reader looking for any
of it has no reason to read how a patch is edited.

## What drives it

Called on demand by the running interface `CAP.UI.RUN` opens, when the person operates one of the
controls here. It holds no clock: redrawing is caused by change, which is `CMP.UI`'s rule for the
whole screen.

## What the person will see

The person sees the cog menu and the sample-rate reading that *What it is* above describes. What
each part shows, and when, is under its capability below; how it looks is the screen as built, as
`CMP.UI` says.

## Constraints it must hold under

Every constraint `CMP.UI` sets holds here, the first above all: sound comes first, and nothing here
runs on the audio thread or makes it wait. Where each control sits and how large it is comes from
`CAP.UI.LAYOUT`.

## Capabilities it owns

### CAP.UI.SETUP.DEVICES.CHOOSE — see and change the audio output and the MIDI input

- **What it does:** names the audio output and the MIDI input currently in use, offers the ones this
  machine has, and changes to another when the person chooses one.
- **Serves:** ST.WAVEFORM.04 criterion 5; ST.PLAY.04, on the screen as well as from the command
  line; and ST.PLAY.19 criterion 3, for the remembered output and MIDI input found again on opening.
- **Takes in:** the person's choice of an output name or a MIDI input name, each a name from the
  lists `CAP.IO.DEVICES` gives.
- **Gives back:** confirmation of what is now in use, or an error saying why the chosen device
  could not be used.
- **True before it is used:** nothing. It may be used before anything is playing.
- **Guaranteed afterwards:** the names shown are the ones the devices report, not positions in a
  list; an empty list is shown as "None found" rather than as an error, which is how every drop-down
  shows one and is `CAP.UI.CHOOSER.CHOOSE`'s to guarantee; and choosing a device that cannot be
  opened leaves the previous one in use rather than leaving the instrument with none, asserted by
  `a_device_that_will_not_open_leaves_the_old_one_working`. With no output remembered, or the
  remembered one not connected, the Out list opens where `CAP.IO.DEVICES` says to start, asserted on
  the running screen by `a_new_instrument_opens_on_an_output_that_plays`.
- **How it fails:** it reports which device could not be opened and why, and keeps the previous
  one. It never falls back silently, which is the fault ST.PLAY.04 criterion 4 forbids. It reports
  this in the menu's own line, under its heading, and where the start left nothing playing the Out
  reading says "not started" until the next redraw, since the menu may be closed (the status bar
  holds three readings only). A device chosen before and no longer
  connected is reported in the same line, and the Out reading then names the output the instrument
  started on, asserted by `the_out_reading_names_the_output_playing`. Asserted on the instrument's
  side by the tests of starting and stopping; that the page puts a failed start in this line and the
  Out reading then says "not started" is asserted by
  `a_start_that_leaves_nothing_playing_says_not_started`.
- A device is remembered under the name the player chose it by. The list shows an audio output's
  name followed by the rate it will run at, while the instrument reports the bare name, so
  remembering the bare name would mean nothing in the list matches it when the instrument opens
  again, and the first entry would be taken silently. On opening, the remembered audio output is
  matched on the whole name first and then on the device's name alone, by `CAP.IO.DEVICES`, so a
  device whose rate has changed since, or that an older file saved by its bare name, is still found;
  part of a name is not matched. That one match decides both which entry the list shows and whether
  the opening reports the device as no longer attached, so the two cannot disagree. Asserted by
  `a_device_saved_as_listed_is_found_attached_on_reopening`. The MIDI input is matched on its
  whole port name first and then on the name without its port numbers, which change when it is
  replugged, by the same capability and in the same one match.
- Where no remembered MIDI input is attached, the MIDI input list starts on a real keyboard: the
  first that is not the "Midi Through" loopback, and the loopback only where nothing else is
  attached. The instrument listens to whichever MIDI input the list shows, so a list starting on its
  first entry would listen to the loopback, which sends nothing, while a real keyboard is attached.
  The same one answer gives the starting entry, by `CAP.IO.DEVICES`'s own rule for choosing on the
  player's behalf; the page does not choose. A remembered MIDI input that has gone is still reported
  as no longer attached. Asserted by
  `with_no_keyboard_remembered_the_list_starts_on_a_real_keyboard`.
- Choosing a different audio output or MIDI input stops what is playing, so that the player need
  not press Stop before Play. Choosing does not start anything: the instrument opens on the new
  device when Play is pressed, and nothing happens where nothing is playing. `ST.PLAY.04`'s
  criteria all concern what happens when the instrument is started, and none covers choosing while
  it is already playing, so this is this instrument's own behaviour, not one of that story's
  criteria.
- The lists are read again every time one of them is opened. Read once as the window opens, they
  would not offer a keyboard plugged in afterwards, and `ST.PLAY.04`'s first criterion promises
  every MIDI input the machine offers. What was chosen is kept across the reading, matched by name
  and not by its place in the list, and a device that has gone is reported as gone rather than a
  different one being silently put in its place. This has no test. Testing it needs either
  devices that can be added and removed on demand, which the test environment cannot do, or a way
  to drive the page's own behaviour, which the tests have only for arithmetic. A screenshot stands
  in its place.

### CAP.UI.SETUP.RATES — show what the engine is actually running at

- **What it does:** shows the output sample rate, after oversampled audio has been decimated, and
  the oversampling factor as `×1`, `×2` and so on, where `×1` means none.
- **Serves:** `ST.PLAY.20`.
- **Takes in:** the rate the audio device granted, and the quality setting in force.
- **Gives back:** nothing. It draws.
- **True before it is used:** an audio output is open. Before that there is no granted rate, and
  what is shown says so rather than showing a guess.
- **Guaranteed afterwards:** the rate shown is the rate the device granted, not the rate that was
  requested, asserted by `the_rate_shown_is_the_rate_granted`. The factor shown matches the quality
  setting in force, asserted by `the_multiplier_shown_matches_the_setting`. With the factor it
  gives the page a description of what the setting is for, one of its own for each setting,
  asserted by `every_setting_says_what_it_is_for`; that is the part of criterion 1 of `ST.TONE.02`
  asking that each setting say what it is for.
- **How it fails:** it does not. With no output open it shows that no output is open.

### CAP.UI.SETUP.CUTOFF — the settings behind the cog that say when a note is cut off

- **What it does:** puts a cog at the top right of the window, and behind it a popup menu holding
  the seven controls of `CAP.IO.CUTOFF` — Note Cutoff, Threshold, Hold, Release, Release Curve,
  Masking and Masking Threshold, in that order.
- **Serves:** `ST.PLAY.21`, which is this screen's whole reason for existing: choosing how hard the
  instrument works to keep up; `ST.PLAY.02`, whose criteria 6, 7 and 8 all begin with this setting
  at rest or switched on and cannot be reached without it; and `ST.SCREEN.03`, that while this menu
  is open the screen behind it does not take a click.
- **Takes in:** the person's presses and drags, and the current position of every one of the seven
  settings, read from the instrument.
- **Gives back:** each change, handed to `CAP.IO.CUTOFF`.
- **True before it is used:** the window is open. The menu is not on screen until the cog is
  pressed, asserted by the screenshot program's own check.
- **Guaranteed afterwards:**
  - Every one of the seven controls reaches the audio thread, with both positions of each switch
    — `every_control_in_the_cog_menu_reaches_the_sound`. A switch wired to a constant passes in one
    of its positions, which is why both are driven.
  - Every number is held inside its range by the instrument and not by this page, including for
    a value that is not a number at all — `the_cog_menus_numbers_are_held_inside_their_ranges`.
  - With Note Cutoff off, every control beneath it is dimmed and unreachable. Masking sits
    beneath every control that is not its own and does nothing while Note Cutoff is off, which the
    instrument holds to as well as this screen. What a new instrument opens with is `CMP.IO`'s. The
    evidence is the page's lint rule `page/availability-decided-once`, in
    `crates/ui/eslint-rules/availability-decided-once.js`, which sweeps every module of the page and
    reports a control whose availability is decided in two places, together with the two
    screenshots below for the visual half. What a pointer reaches is asserted by
    `note_cutoff_can_be_turned_back_on`, which reads, with Note Cutoff off and on, whether a press
    at the centre of its switch and of Masking lands on them.
  - The page carries none of the numbers. The two ranges, the names of the three curves and
    where each control sits all come from the instrument —
    `the_cog_menus_numbers_are_held_inside_their_ranges`, which asserts that the instrument and not
    the page holds a value inside its range, and the same generic page checks above, which catch a
    control reading a stale copy of the settings.
  - The cog opens its menu and a toggle button visibly stays pressed, answered by screenshots
    taken when the menu was built rather than by a test, because only a picture can show either.
    `ST.PLAY.21`'s criterion 7 states the bar for this screen — started, driven and captured with
    nobody present — which is what those screenshots answer.
  - While the menu is open, a press anywhere outside it closes it and reaches nothing else, and
    a wheel movement over a control behind it moves nothing: `ST.SCREEN.03`. This holds for every
    control behind the menu, including one that keeps its own clicks to itself. Asserted by
    `a_press_behind_the_settings_popup_reaches_nothing`, which presses the algorithm button behind
    the open menu and requires that nothing is left open. The wheel half is asserted by nothing. The
    same rule covers every drop-down list, which `CMP.UI.CHOOSER` records.
  - All of the open menu is visible, cut off by no edge of the window and by nothing drawn over
    it (`ST.SCREEN.03` criterion 2). Asserted by `what_a_press_opens_can_actually_be_seen`, which
    opens the cog among the popups it measures against the window.
  - Once the menu is closed, a press anywhere behaves as if it had never been opened
    (`ST.SCREEN.03` criterion 3): the rule that stops presses acts only while a popup is open.
    Asserted by nothing: no test presses a control after the menu has closed.
  - Pressing the cog again closes the menu and changes nothing else (`ST.SCREEN.03` criterion
    4). Asserted by nothing: no test presses the cog twice and compares the screen.
- These settings come back when the instrument opens, because settings are treated
  consistently.
- **What is remembered, and where.** All seven settings go into the file `CAP.UI.REMEMBER` writes.
  This capability adds no file and no format of its own; the note cutoff is a setting of the whole
  instrument and is carried the way every other one is.
- **How it fails:** it does not. A setting named that does not exist changes nothing, and a value
  outside a range is held inside it by the instrument.

### CAP.UI.SETUP.COMPUTER.KEYS — play notes from the computer keyboard

- **What it does:** a switch, Computer keys, in the Connections group behind the cog. While it is
  on, the computer keyboard plays notes: keys are matched by position, so the row from A plays the
  white notes from C and the row above it the black notes, eighteen keys from C to the F an octave
  and a half above. Z and X shift the octave, C and V step the velocity through 1, 32, 64, 80, 100
  and 127. It opens with A on middle C, C4 as this screen names it, at velocity 100. Beside the
  switch, the menu shows which note A plays, the velocity, and the keys that change them, naming
  the key in scientific pitch notation as every key on the screen is named; asserted by
  `the_computer_keys_text_names_middle_c_as_c4`.
- **Serves:** `ST.PLAY.24`: testing patches with no MIDI controller to hand.
- **Takes in:** the switch, and key-downs and key-ups from the window.
- **Gives back:** each key-down as a note-on and each key-up as a note-off, handed to `CAP.IO.SEND`.
- **True before it is used:** the window is open. A key does nothing until something is playing.
- **Guaranteed afterwards:**
  - Nothing is played while the switch is off, and a key-up is always passed on, so a note held
    when the switch goes off still ends. Asserted by
    `the_computer_keyboard_plays_only_while_it_is_on`, which drives the command's own method on an
    instrument playing with no MIDI input.
  - A key's note is fixed when it goes down, so shifting the octave while a key is held still
    ends the note it started. Key repeat is ignored. Leaving the window, or switching off, releases
    every held key.
  - Typing into a text box does not play, and nor does a key pressed with Control, Alt or the
    system key.
  - With the switch on, a MIDI input that will not open does not stop the sound: the instrument
    starts with no MIDI input, through `CAP.IO.MIDI.LISTEN`'s no-input selection, and plays from the
    computer keyboard alone. No MIDI input is never remembered as the chosen MIDI input. Asserted by
    `a_missing_midi_input_does_not_stop_the_computer_keyboard`, which starts the instrument with a
    MIDI input name no machine has, switch off and on.
  - The switch is remembered in the file `CAP.UI.REMEMBER` writes, as `computer keyboard`,
    asserted by `everything_it_was_left_set_to_comes_back`. A file without it reads as off and
    counts nothing as lost, so the file's version is unchanged, asserted by
    `a_settings_file_without_computer_keys_reads_as_off_and_loses_nothing`.
  - The page half — which keys, the octave, the velocity, focus — has no test, because the tests
    cannot drive the page's own behaviour by machine. It can be checked by hand on the built
    instrument with no controller attached: key presses send notes that arrive at the audio path.
- **How it fails:** it does not. A note above the top of MIDI's range is not sent.

### CAP.UI.SETUP.DEFAULTS — reset the menu's settings to a new instrument's

- **What it does:** a button, Defaults, at the right-hand end of the menu's heading row. Pressed, it
  asks once, in the page's own question box: "Put the settings in this menu back to their defaults?
  The MIDI input, the audio output and the window size stay as they are.", with Cancel and Defaults. Answered Defaults,
  it resets the oversampling, the polyphony, the concert tuning, Computer keys and all seven Note
  cutoff settings to what a new instrument opens with. The MIDI input, the audio output and the
  window size are left, since they name the player's devices and screen. The menu stays open behind
  the question and after it.
- **Serves:** `ST.PLAY.27`.
- **Takes in:** the press, and the answer to the question.
- **Gives back:** the whole screen, redrawn from the instrument's answer.
- **True before it is used:** the menu is open.
- **Guaranteed afterwards:**
  - What a new instrument opens with is read from the one place a new instrument takes it from,
    the instrument's opening state; the page carries none of it. Every setting in the menu but the
    three is reset to it, and nothing outside the menu changes: Volume, the reverb, what the
    wheels do and the patch being edited are as they were. What it leaves is what the instrument
    remembers when it closes, written to and read from the file `CAP.UI.REMEMBER` keeps. Asserted on
    the instrument's side by `defaults_puts_the_settings_menu_back_and_leaves_the_rest_alone`, which
    drives the command's own method.
  - On the running screen, every setting the open menu shows reads as a new instrument's
    afterwards, and the MIDI input, the audio output and the window size read as before, with
    every other setting first moved and the window opened at a size a new instrument does not have.
    Asserted by `defaults_puts_the_settings_menu_back_but_the_equipment_and_window_size`, which
    reads what each setting in the menu shows. The window size it reads is the size the screen is
    drawn at, so whether the instrument still holds that size is the instrument-side test's to
    assert.
  - Nothing changes until the question is answered Defaults, and Cancel changes nothing: the
    question closes, the menu stays open and every setting reads as it did. Asserted by
    `defaults_in_the_settings_menu_asks_first_and_cancel_changes_nothing`, which also reads the
    question's words and its yes. An answer to the question is not a press outside the menu, so it
    neither closes the menu nor is held, as `CAP.UI.SETUP.CUTOFF` holds presses outside it while it
    is open; this is what that test's Cancel and Defaults go through.
  - The MIDI input and the audio output are only seen not to change on the running screen,
    because the measuring run cannot choose devices this machine does not have; the instrument-side
    test asserts that they are kept.
- **How it fails:** it does not. A failure to reach the instrument is reported in the menu's own
  line.

## What it depends on

- `CAP.IO.SEND`, consumed by `CAP.UI.SETUP.COMPUTER.KEYS`, to play each key.

- `CAP.IO.DEVICES`, consumed by `CAP.UI.SETUP.DEVICES.CHOOSE`, for the lists of audio outputs and
  MIDI inputs this machine has.
- `CAP.UI.CHOOSER.CHOOSE`, from `CMP.UI.CHOOSER`, consumed by `CAP.UI.SETUP.DEVICES.CHOOSE`: the
  audio output and the MIDI input are each chosen from a drop-down.
- `CAP.IO.RUN`, consumed by `CAP.UI.SETUP.DEVICES.CHOOSE`: a chosen device is put in use by
  starting the instrument again on it.
- `CAP.ENGINE.RENDER.SETTINGS`, consumed by `CAP.UI.SETUP.RATES`, for the oversampling in force.
- `CAP.UI.BUTTON.PRESS`, from `CMP.UI.BUTTON`, consumed by `CAP.UI.SETUP.RATES`: the oversampling is
  set by a run of buttons.
- `CAP.UI.DIAL.DRAW`, `CAP.UI.BUTTON.PRESS`, `CAP.UI.BUTTON.LIT` and `CAP.UI.CHOOSER.CHOOSE`,
  consumed by `CAP.UI.SETUP.CUTOFF`: the menu's four numbers are dials, its two switches and its
  curves are buttons that light, and the cog opens and closes its menu with the drop-down's own
  caret and its rule that one open list closes every other. The run of buttons that sets the scaling
  factor is built here too, as part of the menu.
- `CAP.UI.BUTTON.PRESS`, consumed by `CAP.UI.SETUP.DEFAULTS`: Defaults is a button.

`CAP.UI.REMEMBER` is not consumed here. The seven settings come back when the instrument opens
because that capability writes and reads them with every other setting of the instrument; nothing in
this component calls it.

No external dependency beyond those `CMP.UI` names.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.SETUP"
provides = [
    "CAP.UI.SETUP.DEVICES.CHOOSE",
    "CAP.UI.SETUP.RATES",
    "CAP.UI.SETUP.CUTOFF",
    "CAP.UI.SETUP.COMPUTER.KEYS",
    "CAP.UI.SETUP.DEFAULTS",
]

[consumes]
"CAP.UI.SETUP.DEVICES.CHOOSE" = ["CAP.IO.DEVICES", "CAP.IO.RUN", "CAP.UI.CHOOSER.CHOOSE"]
"CAP.UI.SETUP.RATES" = ["CAP.ENGINE.RENDER.SETTINGS", "CAP.UI.BUTTON.PRESS"]
"CAP.UI.SETUP.COMPUTER.KEYS" = ["CAP.IO.SEND"]
"CAP.UI.SETUP.DEFAULTS" = ["CAP.UI.BUTTON.PRESS"]
# All seven settings go into the file `CAP.UI.REMEMBER` writes, but that capability is called by
# the running interface when it opens and closes, not by this one, so it is not listed here.
"CAP.UI.SETUP.CUTOFF" = [
    "CAP.UI.DIAL.DRAW",
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
    "CAP.UI.CHOOSER.CHOOSE",
]

[stories]
"CAP.UI.SETUP.RATES" = ["ST.PLAY.20"]
"CAP.UI.SETUP.DEVICES.CHOOSE" = ["ST.WAVEFORM.04", "ST.PLAY.04", "ST.PLAY.19"]
# `ST.SCREEN.03`: this capability owns the settings menu, and the story is that the screen behind it
# does not take a click while it is open.
"CAP.UI.SETUP.CUTOFF" = ["ST.PLAY.02", "ST.PLAY.21", "ST.SCREEN.03"]
"CAP.UI.SETUP.COMPUTER.KEYS" = ["ST.PLAY.24"]
"CAP.UI.SETUP.DEFAULTS" = ["ST.PLAY.27"]
```

## How it will be tested

The rule `CMP.UI` sets holds here: every capability gets a test on its own and a test of it working
with what it consumes. The tests of the rates, the cog menu and Defaults are named in their own
postconditions above. The nine screen tests named here, in
`crates/tooling/tests/what_the_running_screen_shows/`, need the release build of the instrument and
a virtual display, and two of them an audio output as well, so a plain `cargo test` skips them;
*Running the tests* in `README.md` gives the command that runs them.

- **`CAP.UI.SETUP.DEVICES.CHOOSE`, with `CMP.IO`.** Two tests, because the failing path and the
  working path are different guarantees.
  - `a_device_that_will_not_open_leaves_the_old_one_working` chooses a device that cannot be
    opened and asserts the previous one is still in use.
  - `choosing_a_device_that_works_switches_to_it` chooses a second output and asserts the
    instrument follows the choice and remembers it: criterion 5 of `ST.WAVEFORM.04` and criterion 2
    of `ST.PLAY.04`. This is the guarantee the capability exists for; testing only the failure would
    check the safeguard and not the function.
  - Both start the instrument as pressing Play does, and open only ALSA's null output, which
    plays nothing and which every Linux machine with ALSA has; where it will not open they fail
    rather than pass. Opening any other output would take over the player's equipment, so the second
    choice names the null output in other words, and a switch between two real outputs, with the
    audio heard to come from the second, is checked by a person at the running instrument.

## What is deliberately not here

- What the note cutoff does to the sound, and what a new instrument opens with.
  `CAP.IO.CUTOFF`.
