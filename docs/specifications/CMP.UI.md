> Source template: docs/templates/specification.template.md

# CMP.UI — the waveform editor on screen

- **Identifier:** `CMP.UI`
- **Parent:** `CMP.PHAISOR`
- **Sub-components:** eight.
  - **The three controls:** `CMP.UI.DIAL`, `CMP.UI.BUTTON` and `CMP.UI.CHOOSER`. What a control is
    belongs to them; what any particular control sets belongs to the capability that owns that
    setting.
  - **The five areas of the screen:** `CMP.UI.OPERATOR`, one operator's panel; `CMP.UI.ALGORITHM`,
    the operators present and how they are routed; `CMP.UI.LIBRARY`, the saved patches;
    `CMP.UI.PERFORMANCE`, the settings of the whole instrument, for its sound and for playing it;
    `CMP.UI.SETUP`, the settings menu and the devices in use.
  - **What stays here:** `CAP.UI.LAYOUT`, `CAP.UI.BAND`, `CAP.UI.MARKS`, `CAP.UI.RUN`,
    `CAP.UI.REMEMBER` and `CAP.UI.WORDS`.
- **User-facing:** yes, and more directly than anything else in this project. It is the only
  component a person operates rather than hears or reads about.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 34, 2026-11-29, the factor `--scale` sets is saved when the window closes and kept for later starts, which the help paragraph under `CAP.UI.RUN` records; edition 33, 2026-11-21, `CAP.UI.WORDS`, recording what was built for `ST.SCREEN.05`; edition 32, 2026-11-14, `--help` and `-h` print the usage and exit without opening anything; edition 27, with the additions of 2026-11-21 |
| Implemented | complete. The whole screen is on the grid, fits its window without scrolling, and scales as one; the settings popup is on the same grid and the scaling factor can be set from it |
| Tested | by machine, in part — every test named here is built; the guarantees asserted by nothing say so where they stand |

**Current edition:** 34

## What it is

The part of the instrument a person looks at and operates: the five areas of the screen and the
three kinds of control listed below. What each area shows and sets is in its own specification.

It is a Tauri application: a native window whose contents are drawn with web technology. That
choice is settled and is not reopened here.

### How it is divided

Five sub-components are areas of the screen and three are controls. An area owns the settings it
shows and the guarantees about them; a control owns what it is and how it behaves, wherever it is
used. Each area has its own specification.

- `CMP.UI.OPERATOR` — the operator being edited: its waveform, its frequency, its envelope, and its
  keyboard level scaling.
- `CMP.UI.ALGORITHM` — the operators present, how they are routed, and which are selected.
- `CMP.UI.LIBRARY` — the saved patches, and the patch on each side of the split.
- `CMP.UI.PERFORMANCE` — the settings of the whole instrument, for its sound and for playing it.
- `CMP.UI.SETUP` — the cog menu, and the devices the instrument runs on.
- `CMP.UI.DIAL`, `CMP.UI.BUTTON` and `CMP.UI.CHOOSER` — the three kinds of control.

This component keeps what every area shares and what spans all of them: the grid
(`CAP.UI.LAYOUT`), the arithmetic behind every gesture (`CAP.UI.BAND`), the marks on a band
(`CAP.UI.MARKS`), the running interface (`CAP.UI.RUN`), what the instrument was left set to
(`CAP.UI.REMEMBER`) and the words the screen uses (`CAP.UI.WORDS`). A rule set here holds for every
sub-component.

### What each panel holds

Every control whose setting is saved in a patch is in one rectangular panel. Which panel a control
belongs in is therefore checkable, not a matter of taste.

- The Patch panel holds every setting a saved patch carries and nothing else. What that is comes
  from `Patch` in `crates/patch/src/lib.rs`, not from how the screen is arranged. This makes
  `ST.SCREEN.01`'s third criterion checkable by machine, and
  `the_patch_panel_holds_what_a_patch_saves` is the test that checks it.
- The Instrument panel holds the settings that belong to the whole instrument rather than to one
  patch; which they are is `CMP.UI.PERFORMANCE`'s.
- The two sidebars hold the patches; the lists and the split between them are
  `CMP.UI.LIBRARY`'s.
- The cog menu holds what is not a control. Its items are not treated as controls and need
  little individual design. What it holds is `CMP.UI.SETUP`'s.
- The status bar holds three readings and nothing else: `In:`, `Out:` and `Sample rate:`. Nothing
  else may ever be added to it: no messages, confirmations, reports or errors, and no message area.
  A problem is shown where the action was taken: a patch that will not load, in that list's
  heading in place of the name chosen; a problem with banks or an import, in
  the bank manager's own line; a device that will not start, in the setup menu, with the Out reading
  saying "not started" until the next redraw; a name not given, in the naming box. An action that
  cannot be taken is greyed out rather than refused in words. An action that worked says nothing:
  the screen shows what it did. A problem shown is cleared by the next action. A settings file that
  cannot be used is reported in the setup menu, and on standard error, and the instrument opens with
  its defaults (`CAP.UI.REMEMBER`). Asserted by `the_status_bar_holds_three_readings` and
  `the_page_has_no_message_area`, in `crates/ui/tests/the_pages_markup_and_styles.rs`, which read
  the page's markup, and on the running screen by
  `a_settings_file_it_cannot_use_is_said_in_the_setup_menu`, in
  `crates/tooling/tests/what_the_running_screen_shows/settings_menu.rs`, which reads the status
  bar's whole text with a problem on the screen.

Everything this component promises below, bar one criterion, is checkable without a person present.
Appearance is judged by eye.

## What drives it

Self-driven, on the window system's own event loop. Nothing in this project calls it. It runs
because a person started it, redraws when the person moves a control or the window changes, and is
otherwise idle. It is the topmost component: it pulls from the engine and from `CMP.IO`, and nothing
pulls from it.

It does not redraw on a timer. A redraw sixty times a second whether or not anything changed spends
processor time that the audio thread needs. Redrawing is caused by change.

## What the person will see

The screen as built is the reference for how the interface looks; the stories and these
specifications say what it must do, and guard it. Nothing checks the screen from an image, and that
is a known blind spot; appearance is judged by eye. What follows is what the screen is, not where
each control sits; positions and sizes are `CAP.UI.LAYOUT`'s.

The theme is dark, and the labels are the terms a keyboard player already knows. The panels are
`Algorithm`, `Patches`, `Patch`, `Waveform` and `Envelope`; the six operators are shown as `Op 1` to
`Op 6`; the envelope's eight controls are Rate 1 to Rate 4 and Level 1 to Level 4.

The background is Pantone 19-3947 TPG Orient Blue, `#555283`, sampled at four points of Pantone's
own colour chip, all identical.

What each area shows is in its own specification, beside the capabilities that promise it.

No picture of the screen settles how the instrument feels to use: whether dragging a connection is
comfortable, whether the envelope controls are in a sensible order, whether the panels are the right
sizes. Those need the instrument itself, and are judged by a person using it.

## Constraints it must hold under

- Sound comes first, and the interface may never take priority over it. The interface must not
  slow audio production appreciably, and must never pre-empt it. It is a constraint on the whole
  component rather than a property of one capability, so it sits here.

  In concrete terms, each point checkable:

  - Nothing the interface does runs on the audio thread. Audio is produced on the audio system's
    own thread under a deadline. Drawing, layout and pointer handling all happen on the interface
    thread and never on that one.
  - The interface never makes the audio thread wait. No lock is shared between the two. The
    interface publishes the four control values and the audio thread reads them without blocking;
    if a read and a write coincide, the audio thread uses the previous values for that block rather
    than waiting for the new ones. A block rendered from slightly old settings is inaudible; a block
    rendered late is not.
  - The interface does not raise its own priority, and does not lower the audio thread's.
    Whatever priority the audio library requests from the operating system, it keeps.
  - Redrawing is caused by change, never by a timer, as stated under *What drives it* above. It
    is repeated here because it is half of why the interface is cheap.
  - The bar is measured, not asserted. `the_interface_does_not_delay_the_sound` runs the
    instrument with the interface open and a control being moved continuously, and asserts that no
    audio block misses its deadline and that the proportion of each block's time spent rendering
    does not rise measurably against the same measurement with the interface closed. The bound is a
    number the tolerance table owns, with the measurement behind it, taken with
    `CAP.TOOLING.BENCHMARK`.
  - If the bar cannot be met, the interface gives way, not the sound. Drawing is reduced or
    dropped; the audio is never degraded to keep the picture smooth.

- What that priority costs the interface is measured, and the acceptable bound is the maintainer's
  to set. Giving the audio thread the better claim on the processor can make a control feel slow
  under the hand.

  - The measurement is the time from an interaction arriving to the interface having finished
    redrawing because of it. Taken by `CAP.TOOLING.BENCHMARK`, reported with the machine it was
    taken on, and taken under load, with audio playing and several notes sounding, because a figure
    taken on an idle machine would flatter exactly the case at issue.
  - `the_time_to_lay_out_a_control_is_recorded` records the figure and enforces nothing until
    a bound exists. It has the same form as `the_delay_from_message_to_sound_is_measured` for
    latency: a recorder first, and an enforcer only once the maintainer has set the number.
    Aliasing has such a bar, enforced by `folding_stays_below_the_bar_inside_the_clean_range`.
  - No bound is set yet. What a person notices as lag is a fact about that person, not about the
    code, so the bound is the maintainer's to set from the measured figures, and this project does
    not propose one before there is something to judge. The latency bound of `ST.PLAY.01`
    criterion 4 is unset for the same reason.
  - Once the bound exists, exceeding it is a defect in the interface and never a reason to lower
    the audio's priority. The order of the two is settled above and this measurement does not
    reopen it; it can only say that drawing must get cheaper.
- It must run with nobody present. The automated test starts it on a virtual display, drives it,
  takes a screenshot and checks the screenshot.
- Anything starting it for a test must clear `WAYLAND_DISPLAY` and force the X11 backend, or it
  silently attaches to the host's session and draws nothing on the virtual display.
- Producing a screenshot costs seconds; checking one costs milliseconds. A render takes about 9
  seconds against the verification command's 90-second budget for everything, so the test suite
  takes one screenshot, in `every_control_has_something_drawn_in_the_photograph`, and every other
  picture is made by a program run deliberately, as `CAP.TOOLING.DEMO.CAPTURE` sets out. Measured
  once on one machine, not as a series.
- No outside component beyond Tauri and what the project already uses. If drawing needed a
  charting library, that would be a new outside component, adopted only by the maintainer's
  decision. None is needed: a waveform is a line through computed points, drawn without a library.

## Capabilities it owns

The capabilities of the eight sub-components are in their own specifications.

### CAP.UI.BAND — how any control is worked

- **What it does:** turns what the person does with the mouse into a new value for one band of one
  control. It is the single behaviour behind all eleven controls, so that no two of them can come to
  feel different.
- **Serves:** ST.WAVEFORM.04 criterion 4 — that the whole of a control's travel does something —
  and `ST.SCREEN.04` criterion 2, that a value read off the screen and typed back in gives exactly
  the setting it was read from.
- **Takes in:** the gesture (a drag by so many pixels, a wheel notch, a double-click, or a typed
  number), whether Shift was held, and the band's current value.
- **Gives back:** the band's new value, held inside the band's own range.
- **True before it is used:** the value in force is within the band's range.
- **Guaranteed afterwards**, each part asserted by a named test:
  - A drag moves by how far the mouse moved up or down, not by where it is. A full sweep of a
    band is the number of pixels in the tolerance table, whatever size the band is drawn —
    `a_band_sweeps_in_the_same_distance_however_large_it_is_drawn`. This is why a dial is no worse
    than a slider here, and why a band's size is a drawing decision rather than a guarantee.
  - Holding Shift makes every gesture finer by the factor in the tolerance table —
    `shift_makes_a_movement_finer_by_the_stated_factor`.
  - A wheel notch moves one step on a band that steps, and a fixed fraction of the sweep on one
    that does not — `a_wheel_notch_moves_one_step`.
  - On the screen, a notch without Shift moves a dial's reading by at least one place of what it
    displays, and no further, on either ring, so a dial that the instrument holds to whole places,
    or whose reading displays whole units, moves under the wheel. Where the reading is the
    instrument's own text rather than computed from the position, a ring that holds whole numbers
    over ten or more values steps by whole numbers, and any other ring keeps the plain notch, which
    never throws a dial along its travel. With Shift the finer notch is kept. Asserted by
    `one_notch_of_the_wheel_moves_every_dial`, which
    turns every ring of every dial on the screen one notch and bounds how far the outer ring goes,
    and `a_notch_moves_the_reading_one_place_and_no_further`, which drives the page's rule directly,
    Shift included.
  - Double-clicking a band returns it to its default value — `double_click_goes_home`.
  - A typed number is taken exactly, subject only to the band's range —
    `a_typed_value_is_taken_exactly`.
  - A value never leaves its band's range, whatever the person does — `a_band_holds_its_range`.
- **How it fails:** it does not. A gesture that would take a value past an end produces the value
  at that end, except on a band that wraps, where it continues from the other end.

### CAP.UI.MARKS — showing where the values worth finding are

- **What it does:** says where a band carries a mark, and how strong that mark is. It changes no
  value and takes no gesture.
- **Serves:** `ST.WAVEFORM.05`: marks in place of values that stick.
- **Takes in:** which band of which control.
- **Gives back:** the places along that band that carry a mark, each with its strength.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** every place given back lies within the band, and no two marks fall
  closer together than the spacing in the tolerance table, so that marks stay legible however the
  lists grow — `marks_are_inside_the_band_and_never_crowd`. A mark changes nothing about what a
  gesture does: passing one has no effect on the value, which is the difference between a mark and a
  value that sticks — `marks_do_not_move_a_value`.
- **How it fails:** it does not. A band with nothing worth marking gives back an empty list, which
  is an answer rather than an omission.

### CAP.UI.LAYOUT — the grid every control sits on, and the one factor that sizes it

- **What it does:** says where every control goes and how large it is, from one scaling factor. It
  is the only capability in this component that draws no control of its own.

It is a capability rather than a paragraph of guidance because the guarantees below are checkable by
machine, and a rule that lives only in prose is easily broken by each change to the screen without
anything noticing.

- **Serves:** `ST.SCREEN.01` and `ST.SCREEN.02`.
- Every test named below is built. Two of the guarantees are asserted by nothing at all — the
  group rules and titles, and the redraw at a new factor — and each says so where it appears; so
  does the half of one that is confirmed by hand, in full screen.
- **Takes in:** a scaling factor, from the command line when the instrument starts or from the cog
  menu while it is running. Nothing else.
- **Gives back:** the size of a tile, the padding inside it, and the size of the window, all in
  pixels, for every other capability to place itself by. No other capability computes a size of its
  own, which makes the grid a fact about the screen rather than a convention each capability keeps
  separately.

The grid is three numbers and nothing else. One tile is 96 pixels square at a scaling factor of 1,
with 6 pixels of padding inside it, and the factor multiplies both. The window is 16 tiles across —
four for the left sidebar, eight for the patch, four for the right — plus 80 pixels of padding,
which scales, and 8 pixels of border, which does not. Neither the tile nor the padding is a measured
number: both are set by eye, and change only when a person decides the layout should be different.

A control occupies a whole number of tiles. A dial is one tile; a graph is three tiles across and
one deep; the pitch control is two by two. A button is a whole number of half-tiles in each
direction, sized from the button rather than from the tile it sits in, except the Algorithm group's
eight actions, whose single column is `CMP.UI.ALGORITHM`'s. How a button
is drawn and how a run of buttons behaves is `CAP.UI.BUTTON.PRESS`'s: its inset, an icon-only
button's size, where the gap between two buttons comes from, and what happens to a word that will
not fit.

Tiles fill a row left to right and wrap to the next, as inline blocks do. They are laid out as a
grid with a declared number of columns, not as a wrapping run. A wrapping run wraps correctly for
tiles of one size but cannot place a larger one: the four waveform controls come out as a ragged L
beside the two-by-two pitch control, because the tiles after it flow around its corner.

A part-filled row is centred, and so is a group with an odd number of tiles; a quarter-tile offset
is acceptable, because the rule is about dimensions rather than positions. The exception is where
centring would take a run of half-tile buttons off the grid, which happens with an odd number of
them: staying on the grid takes precedence over centring, so such a group starts at its cell's edge
and its name goes with it.

The group box is invisible, not removed, and this is the first thing to know before changing the
layout. Every group's width is a whole number of tiles plus two pixels, and those two pixels are its
two borders; removing them moves every control inside the group by two pixels and puts the whole
screen off the grid.

Padding scales with the factor and a border does not. A layout that adds them as one scaled number
is correct at a factor of 1 and wrong at every other factor, and the failure is not subtle: the last
column of a panel wraps and the panel runs off the bottom of the window. The error takes several
forms — a group's padding counted inside its own tiles, a group's border counted inside its own
width, a panel measured including its border, and a button run measured against a tile's content box
rather than its outer edge — and shows in a screenshot rather than in the markup.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - The window is a fixed size and refuses to be resized — `the_window_refuses_to_be_resized`,
    which asks the running window whether it can be resized and fails if it says yes. It does not
    drag an edge, because the virtual display this project tests on runs no window manager and there
    is no edge to drag; asking the window stands in for the drag. It is
    not a reading of the setting: `crates/ui/tauri.conf.json` carries `"resizable": false`, and this
    test asks the window on the screen, because a setting that says a window is fixed and a window
    that is fixed are two different facts. In full screen every control stays reachable and
    nothing is cut off (`ST.SCREEN.02` criterion 1's second half): confirmed by hand, as the story
    records, and asserted by no test.
  - A run of n tiles measures exactly n tile-widths, the tile's padding being inside it, so
    nothing is ever added between tiles or subtracted from a run — `every_tile_sits_on_the_grid`.
  - Every element's position and size is a whole number of half-tiles in each direction —
    the same test.
  - Every control sits in a tile, except the two patch lists and the split slider, which
    `ST.SCREEN.01` criterion 1 excludes from the tiles by name.
    `nothing_is_crowded_against_its_neighbour` exempts the slider by name and names any other
    control it finds outside a tile.
  - The Patch panel holds every setting a saved patch carries and nothing else (`ST.SCREEN.01`
    criterion 3) — `the_patch_panel_holds_what_a_patch_saves`; why that is checkable is under
    *What each panel holds*.
  - No two neighbouring contents are closer than twice the tile padding —
    `nothing_is_crowded_against_its_neighbour`.
  - Every dimension scales together — window, tiles, padding and lettering — so that the screen
    at one factor is the screen at another, magnified: `the_whole_screen_scales_together`. The
    border is scaled explicitly and separately, because a border is not padding and does not scale
    by itself; this is stated as a guarantee because it is the error described above.
  - Text stays inside its button — `no_word_leaves_its_button`. Where it will not fit, the
    button hides the overflow, so the failure is a clipped word rather than a word lying across its
    neighbour.
  - A group that cannot fit its contents across its panel wraps them to the next row, whole,
    rather than clipping or shrinking them — `a_group_too_wide_for_its_panel_wraps_whole`. Nothing
    on the screen is too wide, so the measuring run takes one column away from the Performance
    group (`narrow:` in its list of presses, which changes only the two classes a group's width is
    written with), and the test reads that every tile kept its size, lies inside the group and the
    panel, and that the group reached the next row down. With the wrapping rule removed it fails.
    The story singles out this criterion as deciding whether the layout is a layout at all: a layout
    that works only when everything happens to fit is not a layout.
  - One control on the whole screen is in the selected state at a time — `CAP.UI.DIAL.CHOOSE`'s,
    not written here. It is what a dial does when a ring is pressed, not a property of the grid.
    Its test is `only_one_control_is_selected_at_a_time`, which is built and passes.
  - Each group carries its name on the rule across its top, set in from the left corner, and is
    separated from the next by two rules — one across the top and one down the right, each stopping
    short of the corners — with the last group across a panel carrying the top rule only.
    Asserted by nothing. `ST.SCREEN.01`'s sixth criterion asks for it and no Rust function anywhere
    asserts a group rule, border or title. Only a person's eye checks it.
  - Changing the scaling factor from the cog menu redraws the whole screen at the new size,
    without restarting the instrument — `ST.SCREEN.02`'s third criterion. Asserted by nothing. The
    behaviour is built, in `set_scaling` in `crates/ui/src/run/layout.rs`, which resizes the window and
    lets the page redraw. The half of that criterion about a sounding note not being interrupted is
    not established either way: it has not been checked with an audio device open.
  - The instrument opens at a factor of 1 where nothing has been remembered, and comes back at
    whatever it was last left set to — `ST.SCREEN.02`'s fourth and sixth criteria. Asserted by
    `the_screen_opens_at_a_factor_of_one` and the command-line tests in
    `crates/ui/src/run/start/tests.rs` for the first, and by
    `everything_it_was_left_set_to_comes_back` for the second, whose fixture compares the whole
    remembered value including the scaling factor.
- The tile, the padding and the window's size are structural numbers and are stated above,
  because they say what this layout is rather than how well it performs: they are set by looking
  at the screen, and no measurement would ever move one. The tolerance the scaling
  comparison allows is not structural, and lives in the test that owns it, with the date it was
  measured.
- **How it fails:** a scaling factor that is zero, negative, enormous or not a number is refused,
  and the instrument opens at the nearest usable factor, saying what it did —
  `a_silly_scaling_factor_is_refused`. It never opens a window with no content, and never one larger
  than the screen it is on. A fault while drawing one part of the screen leaves every other part
  drawn, outlines the part that failed, gives the reason in its hover text, and reports it on the
  console — `one_part_failing_leaves_the_others_drawn`.

### CAP.UI.RUN — the whole interface, running

- **What it does:** opens the window, connects the capabilities above and those of the five areas
  of the screen named at the head of this document to the engine and to `CMP.IO`, runs until the
  person closes it, and shuts down releasing every device.
- **Serves:** composition, and `ST.PLAY.25` for answering `--help`. It bundles the capabilities
  above and those of the five areas, and adds no guarantee of its own beyond starting and stopping
  cleanly and answering `--help`.
- **Takes in:** its command-line arguments — `--scale`, read by `CAP.UI.LAYOUT`; `--help` or `-h`;
  and the three measuring options below — and the settings it was left with (`CAP.UI.REMEMBER`),
  which name the audio output and the MIDI keyboard.
- **Gives back:** a running interface, or an error saying what could not be started.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** closing the window releases the audio output and the MIDI keyboard, on
  the same terms `CAP.IO.RUN` guarantees, asserted by `closing_the_window_gives_back_every_device`;
  and a failure to start leaves nothing running, rather than half an instrument.
- A right-click opens no menu, except in a text box (not the Split slider), where the web view's
  own Cut, Copy and Paste stay. Asserted by
  `a_right_click_opens_no_menu_but_in_a_text_box`.
- **How it fails:** it names what could not be started and stops, having released anything it had
  already taken.
- **Help.** `--help` or `-h`, anywhere among the arguments, prints
  `Usage: phaisor-synth [--scale <factor>]` and one line saying that `--scale` sets the window size,
  over the range `CAP.UI.LAYOUT` accepts, and that the factor is saved when the window closes and
  kept for later starts, on standard output, and exits with
  status 0 before anything else is done: no window is opened, no audio or MIDI device is touched,
  and no file is read or written. `--measure`, `--pressing` and `--drawn` are not listed. Asserted
  by `asking_for_help_prints_the_usage_and_opens_nothing`, which runs the program with no display
  reachable.
- **The measuring run, by which a program checks the screen.** `--measure <path>` makes the page,
  once it has settled, write one row per thing measured to that path, each with its kind, its name,
  what it sits in, and its position and size. The kinds are `panel`, `group`, `tile`, `button`,
  `dial`, `slider` and `sound` (a row of a patch list); `selected`, a selected dial or connection;
  `lit`, a button that is on; `greyed`, a button that is greyed out; `chosen`, a run of choice
  buttons with the name it shows for the choice; `revealed`, anything a press opens over the screen;
  `asked`, the box and words of a question the instrument puts; `list`, a patch list's own box;
  `said`, the words a place shows (a question's, the save box's, its yes and its line saying what is
  wrong, each list's heading, the In, Out and Sample rate readings, the setup menu's line and the
  bank manager's line); `hover`, a list heading's hover text and each choice button's; `colour`, the
  colours each of the Algorithm group's actions is lettered and edged in; `theme`, the theme's own
  colours to compare them with; `typed`, what a text box holds; `keys`, the computer keyboard's held
  keys and its help line; `reaches`, whether a pointer at the centre of each switch in the open
  settings popup lands on it, and whether it is on;
  `faded`, a dial drawn faded because it does nothing at present; `right-click`, whether the page
  refused a right-click on a dial and in the upper search box; `wiring`, the connections the routing
  picture draws, the carriers it shows and the operator being edited; `lands`, for each
  operator's box and each of its two marks, how many of fifteen points across it a pointer would
  land on inside that operator; `wire`, how wide each connection's line and the band that takes its
  press are drawn on the screen; `setting`, what each setting in the open settings popup reads (each
  dial's readings, the lit button of each run, each switch on or off, and what each drop-down
  shows), with the words of the question before something unsaved is lost or before Defaults, and of
  its yes, among the `said` rows; and `window`, whether the window can
  be resized.
  `--pressing <steps>` first takes the screen through a comma-separated list of steps, each
  waiting for the instrument's answer: a
  control pressed by its identifier, `each-ring-in-turn`, `wheel-every-dial:<ring>:<share>:<shares>`
  (one notch over that ring of every dial in that share of them, one at a time, up, or down on both
  rings of a dial at its top, each written before and after as a `wheeled` row with the ring's place
  along its travel), `turn:<dial>:<ring>:<notches>`, `scroll:<list>:<rows>`, `pick:<list>:<sound>`,
  `bank:<upper|lower>:<bank>` (a bank shown in one side's list, through its selector's command),
  `choose:<drop-down>:<option>` (an option chosen by its words), `split:<place>` (the split slider
  moved to a place named as the screen names it), `keys:<box|page>:<letters>` (letters typed as key
  events, into a box or onto the page, with no key released), `press:<name>` (a button pressed by
  the name a measuring run knows it by), `import:<path>` (the file or folder chosen in the Import
  box's system dialogue, through what the dialogue's answer calls), `wire:<from>:<to>`,
  `drag:<from>:<part>:<to>:<part>` and `tap:<operator>:<part>[:<pixels>]` (a press on the middle of
  an operator's `box`, its `speaker` or its `feedback` mark, moved onto a part of another and
  released, or released where it was or that many pixels across, each pointer event sent to what
  lies under its point), `type:<dial>:<ring>:<what>`, and `narrow:<group>`.
  The wait is for the answers, not a fixed time: after each step, until every command it sent the
  instrument has been answered, within a limit, and the result drawn. A step written
  `at-once:<step>` is pressed without waiting for the one before, as by a hand faster than the
  instrument. A run stops at the first step whose answers have not come
  within the limit, and says which: the measurement carries an `unanswered` row naming the step, so
  a check reading it fails rather than judging a state the steps never reached. A run stops in the
  same way at the first step it cannot take, one whose name no step has, a control not on the
  screen, or a bank the instrument will not show: the measurement carries a `failed` row naming the
  step and what was missing. Every step but `narrow:` is something a person does, reaching the same
  state the same presses would. `narrow:` is not: it takes a column away from a group, so that the
  wrapping `ST.SCREEN.01` criterion 4 asks for can be seen, because no state of the screen reaches
  it. `--drawn <path>` makes the page write one line to that path once everything the screen asked
  the instrument has been answered and the result drawn: the window's inner width and height, or
  `unanswered` and the step it stopped at, or `failed` and the step it could not take; and the line
  again after each change of the window's size. It is how a program taking screenshots of the
  instrument knows there is something to capture. Without these options nothing is pressed and
  nothing is written. Asserted through every test in
  `crates/tooling/tests/what_the_running_screen_shows/`, which is built on it, and for `--drawn`
  through every screenshot `CAP.TOOLING.DEMO.CAPTURE` takes. That a run stopped short is not read
  as a measurement is asserted by `a_run_that_stopped_short_is_not_read`, in
  `crates/tooling/tests/what_the_running_screen_shows/readings.rs`.

### CAP.UI.REMEMBER — what the instrument was left set to

- **What it does:** writes the instrument's settings and the patch being edited when it closes, and
  reads them when it opens.
- **Serves:** `ST.PLAY.19`; and, for how a split comes back, `ST.PATCH.07`, `ST.PATCH.09` and
  `ST.PLAY.15`.
- **A deleted file.** A patch whose file has been deleted comes back, reads as unnamed, and counts
  as having unsaved changes. A person who deletes a saved patch's file
  while the instrument is closed gets the patch back when it opens, since it exists nowhere else,
  reading as unnamed because nothing on disk matches it. Reading as saved instead would discard it
  without a question the moment another patch is chosen from the list. The instrument does not warn
  at start-up: the patch is kept and only its name is lost, and the warning `ST.PATCH.06` already
  provides fires at the moment something would be lost. Held by
  `a_patch_whose_file_has_gone_comes_back_with_something_to_lose`.
  - The one case this gets wrong is harmless: a person whose patch being edited is bit for bit
    the patch the instrument opens with is warned about losing nothing.
- **Note cutoff.** The note cutoff's seven settings are carried here too. A setting of the whole
  instrument is carried by this capability because that is what it is for; a second rule for one
  group of them would duplicate it. A file that does not carry them still reads, taking the opening
  values for the seven names it lacks and losing nothing it carries, asserted by `a_settings_file_without_the_cutoff_settings_still_reads`. A hand-edited value is held inside its range, through the same range-holding the screen's own values
  go through, and the file says on its first line that it can be repaired by hand: asserted by
  `a_hand_edited_cutoff_is_held_inside_its_ranges`. `everything_it_was_left_set_to_comes_back` sets
  all seven away from their opening values, so that one not carried across cannot hide behind a
  matching default.
- **Where it is kept:** the standard Linux folders of the XDG Base Directory specification. The
  settings, `settings.yaml`, are in the configuration folder,
  `$XDG_CONFIG_HOME/phaisor-synth/` (by default `~/.config/phaisor-synth/`). The patch being edited
  on the lower split, `current-lower.phaisor`, and the upper split's patch, `current-upper.phaisor`,
  are in the state folder, `$XDG_STATE_HOME/phaisor-synth/` (by default
  `~/.local/state/phaisor-synth/`). The saved patches are `CMP.PATCH`'s, in the data folder. A
  variable that is empty or names a relative path is ignored, as the XDG specification says.
  Asserted by `a_setting_saved_into_two_folders_comes_back_from_them`,
  `the_files_have_their_names_in_the_standard_folders` and the three tests of `Places` in
  `crates/patch/src/places/tests.rs`.
- **Takes in:** what the instrument is set to, and a directory.
- **Gives back:** what it was left set to, and what of it could not be read.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** nothing here may stop the instrument opening or closing; every value
  that cannot be read is left at what the instrument opens with; and the positions of the pitch
  bend and mod wheels are never written.
- A split comes back as it was left (`ST.PATCH.07` criterion 5, `ST.PATCH.09`, `ST.PLAY.15`
  criterion 9). The split point comes back at every position including both ends, asserted by
  `every_split_point_survives_a_save_and_a_load`; each side comes back with its
  own patch and name, asserted by
  `reopening_gives_the_upper_side_its_own_patch_rather_than_the_one_below` and
  `both_sides_come_back_named_and_not_only_the_upper_one`; and the side being edited is written and
  read back, asserted by `everything_it_was_left_set_to_comes_back`. That the panels then open on
  that side is asserted by nothing: no test reopens the instrument and asks which side is shown.
- **How it fails:** it does not raise. A failure to write is reported on standard error and the
  instrument closes anyway. A settings file that cannot be used at all, because it cannot be read,
  is not YAML, does not say its version or is in another version, is said in the setup menu's own
  line as the instrument opens, with the file on the hover text's second line, and on standard
  error, and nothing of it is taken up (`ST.PLAY.19` criterion 7). Asserted by
  `a_settings_file_it_cannot_use_is_kept_for_the_settings_menu_to_say` and, on the running screen,
  by `a_settings_file_it_cannot_use_is_said_in_the_setup_menu`. Values that cannot be read from a
  file that can be used are counted on standard error only.

**What it promises**, asserted by `everything_it_was_left_set_to_comes_back`,
`the_first_time_it_opens_as_it_always_did`,
`a_settings_file_in_a_format_this_version_does_not_read_is_left_alone`,
`a_damaged_file_loses_only_what_was_damaged`, `an_awkward_device_name_does_not_break_the_file`,
`an_unsaved_patch_comes_back_and_is_still_unsaved`,
`the_interface_comes_back_set_the_way_it_was_left` and
`a_settings_file_it_cannot_use_is_kept_for_the_settings_menu_to_say`.

This text records what was built, in
`crates/ui/src/settings.rs`, `crates/ui/src/run/remembering.rs`, `crates/ui/src/run/start.rs` and
the page in `crates/ui/ui/`.

### CAP.UI.WORDS — the words the screen uses

- **What it does:** names everything on the screen with the term other synthesisers and audio
  programs use for it: the panel headings, the labels on dials and buttons, the readings, the hover
  text, and the questions and messages that appear where an action was taken. It is a rule over
  every area of the screen, as `CAP.UI.LAYOUT` is; each area's own specification states the words
  of the settings it owns.
- **Serves:** `ST.SCREEN.05` — the screen uses the words other synthesisers use.
- **Takes in:** nothing. It is the text the page and the instrument's messages hold.
- **Gives back:** the screen's words.
- **True before it is used:** nothing.
- **Guaranteed afterwards**, criterion by criterion of `ST.SCREEN.05`:
  - A saved set of settings is a patch throughout: the Patch panel, the Patches lists, "Patch
    name" in the save box, "No patches" for an empty bank, "Delete patches" in the bank manager, and
    "Imported 24 patches into …" when an import finishes. Criterion 1. "No patches" is asserted by
    `a_search_shows_every_name_containing_it_and_nothing_else`, and the import's line by
    `importing_a_folder_into_a_new_bank_reports_it_in_one_line`; the panel heading, the lists'
    heading, "Patch name" and "Delete patches" by nothing.
  - An operator's frequency is set by Ratio or Fixed, a fixed-frequency operator's dial is
    labelled Frequency and its hover text gives hertz, the keyboard level scaling curves read −Lin,
    −Exp, +Exp and +Lin, and the hover text of a carrier's box in the Algorithm area reads, for
    example, "Op 1, carrier". Criterion 2. Ratio, Fixed and the four curves on each side are read
    off the running screen by `the_patch_panel_holds_what_a_patch_saves`; Frequency, its hover text
    and the operator's hover text by nothing.
  - The LFO's six waveforms are Triangle, Saw down, Saw up, Square, Sine and S&H. Criterion 3.
    Asserted on the running screen by `the_patch_panel_holds_what_a_patch_saves`.
  - Polyphony reads in voices, such as "1 voice" and "16 voices", and Oversampling offers ×1
    to ×16, its hover text "Oversampling off" for ×1 and "2× oversampling" and so on for the
    others, each followed by a colon and what that setting is for (`ST.TONE.02` criterion 1).
    Criterion 4. The words are the instrument's, in the constants it gives the page. Each
    Oversampling button's hover text is read off the running screen by
    `each_oversampling_buttons_hover_text_says_what_it_is_for`, and its words are asserted by
    `each_oversampling_setting_is_sent_with_hover_text_saying_what_it_is_for`; Polyphony's words
    and the buttons' labels, ×1 to ×16, by nothing.
  - A control that currently does nothing is greyed out, and its hover text ends with "Inactive:"
    and the one reason, such as "Room size (decay time). Inactive: Reverb level is off."
    Criterion 5. The hover text is asserted by nothing; that an operator's LFO depth is greyed out
    on every redraw while the LFO's Level is 0, and not once it is raised, by
    `lfo_depth_is_faded_after_every_redraw_while_the_lfo_level_is_nought`.
  - A question before something is lost is put as other programs put it, with Cancel beside the
    button that goes ahead: "This patch has unsaved changes. Discard them?" with Cancel and
    Discard; a deletion in the bank manager saying what will go and "This cannot be undone.", with
    Cancel and Delete; and "A patch called Distorted Piano is already in MY SOUNDS. Replace it?",
    with Cancel and Replace. Replacing a patch and deleting a bank always ask, an empty bank
    included. Criterion 6. The Replace and Delete questions' words are
    asserted by `every_question_says_what_would_go`, and on the running screen by
    `saving_over_a_patch_asks_before_replacing_it` and
    `deleting_a_bank_asks_even_when_it_holds_nothing`; the Cancel and Discard buttons by
    `nothing_unsaved_is_thrown_away_without_asking`, and the Discard question's words by nothing.
    Each question's behaviour is `CMP.UI.LIBRARY`'s.
  - A save from HOME, or of a new patch while HOME is shown, reads "HOME is read-only. Save
    to:", and the Bank drop-down opens on MY SOUNDS; HOME is never offered. Criterion 7. That the
    line is shown and the drop-down opens on MY SOUNDS is asserted on the running screen by
    `the_save_box_opens_on_the_patchs_name_and_bank`; the line's words by nothing.
  - A device message names an audio output or a MIDI input, says what failed and says what to
    check, under Connections where the device was chosen, such as "No MIDI input found. Check the
    keyboard is connected and switched on." Criterion 8. The words are `CMP.IO`'s faults; that each
    says what to check is asserted by `every_fault_says_what_to_do_about_it`.
  - Volume at the bottom of its travel reads −∞ dB, and typing −∞ dB or -inf sets it there.
    Criterion 9. Asserted by `the_volumes_bottom_reading_typed_back_is_silence`.
  - The desktop's menu entry describes the instrument as a six-operator FM synthesiser and is
    found by searching for synth, FM and DX7. Criterion 10. The entry is `CAP.PACKAGING.DEB`'s; that
    a desktop's search finds it is checked by hand, on a desktop, as `CMP.PACKAGING` says.
  - The four waveform shape dials keep their names, α, β, γ and δ, and their longer hover text,
    since no other synthesiser has them.
- What no machine can check is whether a word is the one other synthesisers use. That is a
  person's judgement, reading the screen.
- **How it fails:** a word that differs from the one stated here is a defect in the page or the
  message that shows it.

This text records what was built for `ST.SCREEN.05`.

## What it depends on

- `CAP.IO.RUN`, consumed by `CAP.UI.RUN`, to start and stop the audio and the MIDI keyboard.
- `CAP.PATCH.SAVE` and `CAP.PATCH.LOAD`, consumed by `CAP.UI.REMEMBER`, to write the patch being
  edited when the instrument closes and read it back when it opens.
- Every capability of the five areas of the screen, consumed by `CAP.UI.RUN`, which bundles
  them. Each is named in the wiring below.
- `CAP.UI.BUTTON.PRESS` and `CAP.UI.BUTTON.LIT`, from `CMP.UI.BUTTON`, consumed by `CAP.UI.RUN`:
  the button that starts and stops the instrument is lit while it is sounding.
- External, one: Tauri 2.12.5, the framework that provides the native window and draws its
  contents with web technology. It is this project's interface technology; the version is the one
  `Cargo.lock` holds.
- External, two: `X.GEIST` 1.7.2, the typeface the whole interface is set in, bundled at
  `crates/ui/ui/fonts/Geist-Variable.woff2` and loaded by the running page. Adopted under the SIL
  Open Font License 1.1, which costs nothing.
  - It is bundled rather than taken from the machine because `system-ui` differs from one machine
    to the next: the machine the screen tests run on carries only the DejaVu family, so a screen
    measured or captured there in the system font would be in a font nobody using the instrument
    would see.
  - Its publisher offers no checksum, so the pin is the hash measured at download. That detects
    a later alteration and does not verify the first download, which departs from the project's
    rule that a download is checked against a checksum its producer publishes.

## Wiring, in a form a program can read

```toml
component = "CMP.UI"
provides = [
    "CAP.UI.BAND",
    "CAP.UI.MARKS",
    "CAP.UI.RUN",
    "CAP.UI.REMEMBER",
    # The grid every other capability places itself on, and the single factor that sizes all of it.
    # It consumes nothing: it is arithmetic over three numbers.
    "CAP.UI.LAYOUT",
    # The words every area of the screen uses. It consumes nothing: it is the text the page and the
    # instrument's messages hold.
    "CAP.UI.WORDS",
]

[consumes]
"CAP.UI.RUN" = [
    "CAP.IO.RUN",
    # The composition: it bundles every capability of the five areas of the screen.
    "CAP.UI.OPERATOR.SHOW",
    "CAP.UI.OPERATOR.CONTROLS",
    "CAP.UI.OPERATOR.PITCH",
    "CAP.UI.OPERATOR.ENVELOPE",
    "CAP.UI.OPERATOR.KEYBOARD",
    "CAP.UI.ALGORITHM.OPERATORS",
    "CAP.UI.ALGORITHM.WIRE",
    "CAP.UI.LIBRARY.PATCHES",
    "CAP.UI.PERFORMANCE.INSTRUMENT",
    "CAP.UI.PERFORMANCE.SETTINGS",
    "CAP.UI.SETUP.DEVICES.CHOOSE",
    "CAP.UI.SETUP.RATES",
    "CAP.UI.SETUP.CUTOFF",
    "CAP.UI.SETUP.COMPUTER.KEYS",
    "CAP.UI.SETUP.DEFAULTS",
    # The start and stop button, lit while the instrument is sounding.
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.BUTTON.LIT",
]
"CAP.UI.REMEMBER" = ["CAP.PATCH.SAVE", "CAP.PATCH.LOAD"]

[stories]
"CAP.UI.BAND" = ["ST.WAVEFORM.04", "ST.SCREEN.04"]
"CAP.UI.MARKS" = ["ST.WAVEFORM.05"]
"CAP.UI.RUN" = ["composition", "ST.PLAY.25"]
"CAP.UI.REMEMBER" = ["ST.PLAY.19", "ST.PATCH.07", "ST.PATCH.09", "ST.PLAY.15"]
"CAP.UI.LAYOUT" = ["ST.SCREEN.01", "ST.SCREEN.02"]
"CAP.UI.WORDS" = ["ST.SCREEN.05"]
```

## How it will be tested

Every capability gets a test on its own and a test of it working with what it consumes. The split
that keeps the verification command inside its budget: producing a screenshot is work for a program
run deliberately, at about 9 seconds; checking one is test work, at milliseconds.

- **`CAP.UI.LAYOUT`, on its own.** Four of the five here are built and the one that is not says so
  beside itself. Every one of them reads the position and size the running page reports for each of
  its elements and does arithmetic on the numbers. None of them compares images: an image comparison
  would fail on a different typeface or a differently drawn edge and would say nothing about whether
  anything sits on the grid.
  - `the_window_refuses_to_be_resized` asks the running window whether it can be resized and
    asserts it says no. It tests the window, not the setting that claims to forbid resizing. It does
    not drag an edge, which nothing here can do.
  - `every_tile_sits_on_the_grid` walks every element and asserts each position and size is a whole
    number of half-tiles, and that a run of n tiles measures exactly n tile-widths.
  - `nothing_is_crowded_against_its_neighbour` asserts that every control sits at least the tile
    padding inside its tile, and measures the gap between each pair of neighbouring controls in one
    group, on the opening screen and with the settings popup open, asserting none is under twice
    the tile padding.
  - `no_word_leaves_its_button` compares each button's text width against the button's own width.
  - `the_patch_panel_holds_what_a_patch_saves` compares the controls inside the Patch panel against
    the settings a saved patch carries, taken from the code that reads and writes a patch file
    rather than from a list written by hand. Built. What a patch carries is read out of a patch the
    test writes with the same code the instrument saves with, so a setting added to a patch appears
    the moment it is saved; the mapping between a saved setting and the control that reaches it is
    written down, names a control by its group as well as its own name, and fails in three
    directions: a saved setting with no row, a row naming a control that is not drawn, and a control
    that no row claims.
  - `a_silly_scaling_factor_is_refused` starts the instrument at zero, at a negative number, at an
    enormous one and at something that is not a number, and asserts a usable window each time. Not
    built as an end-to-end test; what a refused factor does is covered by `scaling`'s own tests.
    That the page reports a refused factor in the setup menu, and that the report is still there
    once the instrument has opened, is asserted by
    `a_refused_scaling_factor_stays_said_in_the_setup_menu`.
- **`CAP.UI.LAYOUT`, at two sizes.** `the_whole_screen_scales_together` starts the instrument at a
  factor of 1 and at 2, reads every element's position and size at each, and asserts the second set
  is the first doubled within the tolerance the test owns. The tolerance exists because text is laid
  out in whole pixels and a doubled layout will not agree to the last unit everywhere; it is the
  test's number and does not appear in this document.
- **`CAP.UI.BAND`, on its own.** Six tests, one per guarantee, all of them arithmetic on values
  rather than anything needing a screen:
  `a_band_sweeps_in_the_same_distance_however_large_it_is_drawn` drags the same pixel distance on
  bands drawn at three different radii and asserts the value changes identically;
  `shift_makes_a_movement_finer_by_the_stated_factor`; `a_wheel_notch_moves_one_step`;
  `double_click_goes_home`; `a_typed_value_is_taken_exactly`; and `a_band_holds_its_range`, which
  includes values that are not numbers.
- **`CAP.UI.MARKS`, on its own.** `marks_are_inside_the_band_and_never_crowd` checks every mark of
  every band lies within it and that no two are closer than the stated spacing.
  `marks_do_not_move_a_value` drives a band across every mark and asserts no value is changed by
  passing one, which is the difference between a mark and a value that sticks.
- **`CAP.UI.RUN`, end to end.** `closing_the_window_gives_back_every_device` starts the interface
  on a virtual display, closes it, and asserts both devices open again afterwards.
- **`CAP.UI.RUN`, with the player it connects the screen to.**
  `each_split_plays_its_own_patch_with_every_instrument_setting` puts a patch with every setting
  moved on one side of the split and the opening patch on the other, moves every instrument setting
  away from where a new instrument opens it, and asserts that what the player is given from each
  side is that side's whole patch, with those settings.
  `every_setting_of_a_patch_and_of_the_instrument_reaches_the_player` moves every setting a patch
  carries, and every instrument setting, and asserts that each reaches what the player is given. A
  setting added to a patch does not compile in either test until it is checked.
- **`CAP.UI.RUN`, asked for help.** `asking_for_help_prints_the_usage_and_opens_nothing` runs the
  program with `--help`, with `-h`, and with `--help` after `--scale 2`, each with an empty
  environment and an empty home folder, and asserts exit status 0, the usage exactly, nothing on
  standard error and nothing written. With no display in its environment, a run that tried to open
  the window would fail, so a run that passes opened none.
- **`CAP.UI.RUN`, what a redraw costs when many patches are saved.**
  `building_the_screen_does_not_open_every_saved_patch` builds the screen with a stated large number
  of patches saved and counts the files opened: each exactly once on the first redraw, none on a
  redraw that changes no patch. Building the patch list by loading every saved patch in the person's
  home into a full instrument setting and discarding each costs about a third of a second per press
  at 1,295 saved patches and about twelve seconds at 45,145; the screen is rebuilt after every
  command, so that cost falls on each of the 42 acting commands rather than once at start-up, and a
  working instrument appears to have hung. This test cannot say that the window answers a person
  that quickly, because it starts no window.
- **The screenshots of the running interface.** The current screen is captured and judged inside
  the verification command by `every_control_has_something_drawn_in_the_photograph`.

- **`CAP.UI.WORDS`.** Each test is named in the guarantee it asserts, and each word no test asserts
  says so there. The tests read the running screen, drive the page's rules under Node, or read the
  instrument's own messages; none compares an image.

The tests of the five areas of the screen are in their own specifications.

## What is deliberately not here

- **What a dial, a button or a drop-down is, and what each area of the screen sets.** These are the
  eight sub-components named at the head of this document. This document keeps the grid they all
  sit on, the gesture arithmetic and the marks every control shares, and the running and
  remembering of the whole instrument, which is the template's rule: a component with
  sub-components specifies only what it directly owns.
  - **What stays here.** `CAP.UI.BAND` and `CAP.UI.MARKS`: both are arithmetic and both serve
    controls that are not dials, including the typed readings and the split slider.
    `CAP.UI.LAYOUT` stays whole, with the grid, the tile and the group.
- **A spectrum, and any display of the signal over time.** What is drawn is the current waveform,
  each envelope, and the keyboard level scaling curve; nothing that accumulates over time.
- **A redraw on a timer.** Rejected under *What drives it* above, because it spends processor time
  the audio thread needs.
