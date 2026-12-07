> Source template: docs/templates/specification.template.md

# CMP.UI.LIBRARY — the saved patches

- **Identifier:** `CMP.UI.LIBRARY`
- **Parent:** `CMP.UI`
- **Sub-components:** none
- **User-facing:** yes. It is the two patch lists in the sidebars, and the commands beside them.

## Edition and its progress

| Stage | Status |
|---|---|
| Specified | complete |
| Human review | accepted: edition 11, 2026-11-14, HOME loses nothing put into it by hand, and an import names the first five files it could not read and counts the rest; edition 10, the same day, the save box offers the patch's name and its bank, replacing a patch and deleting any bank always ask first, and no bank is ever replaced wholesale; additions of 2026-11-21 |
| Implemented | complete, in `crates/ui/src/patches.rs`, the commands in `crates/ui/src/run/splits.rs`, `library.rs`, `lists.rs`, `banks.rs` and `importing.rs`, and the page in `crates/ui/ui/` |
| Tested | by machine, in part — every postcondition names the test that asserts it, or says that nothing does |

**Current edition:** 11

## What it is

The patch lists and the commands beside them: save the patch being edited under a name, load one
back, start a new one, open a collection, and choose a patch for each side of the split. What a
saved patch is, and how a file is written and read, is `CMP.PATCH`'s; this component is how a
person reaches it.

It is a component because saving, loading and choosing a patch is one subject, and the one a person
meets every time they open the instrument. A reader looking for it has no reason to read how an
operator is routed.

## What drives it

Called on demand by the running interface `CAP.UI.RUN` opens, when the person operates one of the
controls here. It holds no clock: redrawing is caused by change, which is `CMP.UI`'s rule for the
whole screen.

## What the person will see

The Patches panel opens on HOME, the bank of patches made for this instrument, where nothing else
has been remembered.

**The panel, from top to bottom.** On each of the UPPER and LOWER lines, the bank selector: a
drop-down naming the bank shown, opened like the MIDI input and audio output drop-downs. Beside the
upper selector, the Banks button, which opens the bank manager. It sits there rather than on the
panel's title line because a button on the title line would make that line a whole tile tall and
take more height from the lists than is allowed. Under it, a search box spanning the list's width,
and then the list. All of it sits on the screen's grid, in the space the
lists take, which costs each list two rows of height.

The save box opens over the instrument when Save is pressed: the patch's name, under it the
bank to save into, and Cancel and Save. Opened by the Algorithm group's Rename, it holds the name
alone, with Cancel and Rename. A question before a patch is replaced,
or before a bank or patches are deleted, is drawn to the same shape and sits above it.

The bank manager opens over the instrument as the settings behind the cog do, and the screen
behind it takes no clicks (`ST.SCREEN.03`'s rule). It holds two bank columns side by side, each with
its own bank drop-down and list, and between them the actions Copy →, Move →, ← Copy, ← Move. Under
each column: New bank, Rename, Delete bank, Delete patches, and on the right, Import. A line at the
bottom reports what the last action did. A column showing HOME offers only Copy out of it.

## Constraints it must hold under

Every constraint `CMP.UI` sets holds here, the first above all: sound comes first, and nothing here
runs on the audio thread or makes it wait. Where each control sits and how large it is comes from
`CAP.UI.LAYOUT`.

## Capabilities it owns

### CAP.UI.LIBRARY.PATCHES — save the patch, load it back, open a collection

- **What it does:** lists the saved patches, and gives a person the means to save the current one
  under a name, load one back, and open a collection.
- **Serves:** `ST.PATCH.01` — I keep the patches I find; `ST.PATCH.04`, `ST.PATCH.05` and
  `ST.PATCH.06` — starting a new patch from nothing, seeing when what is being edited is not a saved
  patch, and being warned before edits are lost; `ST.PATCH.07` and `ST.PATCH.08` — choosing a patch
  for each side of the split with both lists in front of you, and editing either side without
  losing the other's work; `ST.PATCH.09`, the side the instrument opens on; `ST.PATCH.11` — my
  patches are kept in banks, and `ST.PATCH.12`'s refusal to save over HOME; and `ST.PATCH.17` — I
  rename or delete the patch I am working on, where I work on it. Each story's status is
  `docs/stories/README.md`'s and is deliberately not repeated here.
- **Takes in:** what the person chooses, and the current instrument setting.
- **Gives back:** the loaded setting, or a message saying what could not be read.
- **True before it is used:** nothing.
- **Guaranteed afterwards:** loading replaces the whole setting — every operator's waveform, the
  routing and every envelope — with nothing kept from what was there before, asserted by
  `loading_replaces_the_whole_setting`. A refusal leaves the instrument exactly as it was and says
  so, asserted by `a_patch_that_will_not_load_replaces_nothing`. Loading while notes sound
  does not click and leaves no note sounding, asserted by `loading_while_playing_does_not_click`.
  - Choosing a patch in either list says nothing when it loads; the list already shows the name
    of the patch chosen in it. Asserted by
    `choosing_a_patch_says_nothing_on_the_message_line`, which also asserts that a patch that will
    not load still says so. Where it says so is that list's heading, in place of the name chosen,
    until the next action (there is no message line). It names the patch as its list shows it and
    says why in a player's words, such as "Bell Pad (2) is not a valid patch file."; the file's path
    is in the hover text only. Asserted by
    `a_patch_that_will_not_load_is_named_plainly_with_its_path_after` and, on the screen,
    `a_patch_that_will_not_load_is_named_plainly_in_its_heading`.
  - Saving, renaming, deleting a bank, and copying, moving or removing patches say nothing when
    they work; the lists and the bank manager's columns show what was done. Only a problem is
    shown: in the list's heading for a save, and in the bank manager's own line for the rest.
    Asserted by `a_new_patch_is_saved_into_the_bank_shown`,
    `a_copied_patch_plays_exactly_as_the_original`,
    `a_patch_in_hand_that_moves_keeps_playing_and_shows_its_new_bank`,
    `deleting_a_bank_needs_the_count_the_person_was_shown` and
    `a_new_bank_appears_in_every_selector`.
  - Choosing a patch from the list loads the patch in that row, not another sharing its name,
    and not nothing, asserted by `every_patch_in_the_list_loads_the_patch_in_its_own_row`. A row
    shows a name and is addressed by its file, and the two are different strings: a patch carries
    the author's name inside it, padding and all, while its file is named by the rule that makes a
    name safe, which collapses a run of spaces. A patch's own name also repeats across patches, so
    it cannot say which patch is meant even where it addresses a file at all.
  - The patch being edited is remembered by its file for the same reason. Its shown name and its
    file name are different strings for every imported patch, so remembering it by name could mark
    as loaded a row nobody chose.
  - Every saved patch is in the list and can be scrolled to and chosen, however many there are;
    the list draws only the rows in view, on a space as tall as the whole library, so its length
    costs nothing to draw. `ST.PATCH.01` criterion 3. Asserted by nothing.
  - Nothing unsaved is discarded without asking, and nothing is asked where there is nothing to
    lose: `ST.PATCH.06`. Asserted by
    `nothing_unsaved_is_thrown_away_without_asking`, which reads the running screen: it changes a
    patch, starts a new one, and asserts the question is on the screen; then starts a new one with
    nothing changed and asserts it is not. Both halves matter and the second more: a question asked
    when nothing is at stake teaches the player to dismiss it, and then the one that matters is
    dismissed with it.
  - Discarding on close discards. Where closing asks about unsaved changes and the answer is to
    discard them, both sides go back to their patches as saved before the instrument records what is
    being edited, so it reopens without the changes. Asserted by
    `discarding_on_close_brings_both_sides_back_as_saved`.
  - A split has a patch on each side, chosen from its own list, and both lists are always on the
    screen: `ST.PATCH.07`. Where the split point is at one end, the side that plays no keys shows
    its list as unavailable rather than hiding it. Which side the panels below are editing is
    marked.
    - Each list shows the name of the patch chosen in it, in the amber of the status bar, set
      apart from the list's own name (`Upper`, `Lower`) rather than run on from it, with `(edited)`
      after it where that side holds a change. `ST.PATCH.07` criterion 4. That the reading is the
      chosen patch's name is asserted for both sides by
      `both_sides_come_back_named_and_not_only_the_upper_one`, which chooses a patch on each side
      and reads what each list shows, before and after a close and a reopen. That it sits clear of
      the list's own name on the screen is asserted by nothing: the screen measurement does not
      report it.
    - Whether a side's keys sound at all is the only thing that makes its list unavailable, and
      the split point alone decides it. Asserted by
      `a_list_is_offered_whenever_its_side_sounds_any_key`.
    - Each list holds the saved patches and nothing else, and each side always holds a patch.
      There is no `— none —` row, because the split slider's right-hand
      end already gives one patch across the whole keyboard. Asserted by
      `the_upper_sides_chooser_holds_saved_patches_and_nothing_else` and by
      `the_far_side_always_holds_a_patch_of_its_own`.
      - At the slider's left end the upper split plays its own patch. Asserted by
        `the_left_end_plays_the_upper_sides_own_patch`.
      This guarantee keeps the upper split recoverable. A side holding no patch of its own is a
      state only that side's list could leave, and a list made unavailable by that state could
      never leave it. With no such row there is no such state.
  - Choosing a patch leaves the list where it was. The patch pressed is still under the pointer
    afterwards, and so is every other patch on the screen, however far down the list a person has
    scrolled, wherever in the box the patch sits and whatever scaling factor the screen is drawn
    at. Asserted by `choosing_a_sound_does_not_move_the_list_it_was_chosen_from`, which presses a
    patch in the middle of the box, and by
    `choosing_a_sound_at_the_top_of_the_box_does_not_move_the_list`, which presses the top two at a
    factor where a row is not a whole number of pixels tall. Both read the running screen. A list
    still scrolls to the patch being edited when that patch cannot be seen, which is what it is for,
    and a list that is already showing it does not move at all.
    - A row's position is worked out from a measured row and not from a written-down height, and
      the row it is measured from carries everything a real row carries. A strip measured without a
      row's own padding puts every position in the list four scaled pixels out per row, so that the
      top of a scrolled box behaves differently from the middle of it.
  - Where nothing has been remembered the instrument opens on the upper side: `ST.PATCH.09`
    criterion 2.
  - Either side can be edited and neither loses the other's work: `ST.PATCH.08`. Both sides may
    hold unsaved changes at once; a side holding one reads its patch's name followed by `(edited)`,
    and pressing that reading returns to that side. Asserted by
    `either_side_can_be_edited_and_neither_loses_the_other_s_work` and by
    `choosing_on_one_list_after_editing_the_other_puts_nothing_at_stake`.
    - Each side's patch has its own file. If only the lower side's were written at closing, with
      the upper remembered by the name of its file, an unsaved edit on the upper split would exist
      nowhere once the instrument closed.
- Each list shows one bank (`ST.PATCH.11`). The bank selector above it chooses which, asserted
  by `choosing_a_bank_shows_that_banks_patches_and_no_others`. Saving saves into the bank chosen in
  the save box; asked with no bank, the instrument saves into the bank shown, asserted by
  `a_new_patch_is_saved_into_the_bank_shown`. HOME is refused and is never offered (`ST.PATCH.12`
  criterion 2), asserted by `saving_while_home_is_shown_is_refused_and_goes_into_the_bank_offered`.
  The list of the side being edited moves to the bank saved into, so the patch saved is in front of
  the person. Each side remembers its bank and patch across a close and a reopen (`ST.PATCH.11`
  criterion 5), asserted by `each_side_comes_back_on_its_bank_and_patch`. Where nothing is
  remembered, both sides open on HOME, asserted by
  `both_sides_open_on_home_where_nothing_is_remembered`. The bank list is requested again each time
  a selector is opened, so a bank copied in by hand appears without a restart, asserted by
  `opening_a_selector_offers_a_copied_folder_and_puts_home_right`, and a patch put into HOME by hand
  is then in MY SOUNDS, asserted by `opening_a_selector_moves_a_patch_put_into_home_into_my_sounds`.
  - The save box opens on the patch's own name, without `(edited)`, and always has a Bank
    drop-down, opening on the bank the patch came from, so an edited
    patch can go into another bank in one save: a patch whose heading reads
    `Distorted Piano (edited)` offers `Distorted Piano`. The name is the one its row shows where its
    list shows its bank, and otherwise its file's name. A patch never saved opens with no name, on
    the bank its list shows. HOME is never offered: where the patch came from HOME, or is new
    while its list shows HOME, the box says "HOME is read-only. Save to:" and opens on MY SOUNDS,
    which saving creates where it does not exist; where the bank it came from is gone, it opens on
    MY SOUNDS too. Asserted on the instrument's side by
    `the_save_box_offers_the_patchs_own_name_and_bank_without_edited`, the drop-down's rule by
    `the_save_box_opens_on_the_patchs_own_bank_and_never_on_home`, and on the running screen, the
    drop-down drawn, by `the_save_box_opens_on_the_patchs_name_and_bank` and, for a patch from MY
    SOUNDS, `saving_over_a_patch_asks_before_replacing_it`.
  - Replacing a patch always asks first, saving back over the patch being edited included. Where a
    patch in the bank chosen already has the file the name would be
    written to, the screen asks "A patch called Distorted Piano is already in MY SOUNDS. Replace
    it?", with Cancel and Replace, naming the patch that would go by its own name. Whether a patch
    is in the way is decided on that file, through `CAP.PATCH.NAME`'s rule, so a name differing from
    it only in characters made safe on the way to a file, such as a run of spaces or a slash, is
    caught. Cancel goes back to the save box with the name and the bank kept, and Escape is Cancel.
    Replace saves over it, and the list's heading then names the patch without `(edited)`. Without
    Replace nothing is written: `CAP.PATCH.SAVE` refuses, and where nothing asked first the list's
    heading says "A patch called Distorted Piano is already in MY SOUNDS. Nothing was saved."
    Asserted on the instrument's side by
    `saving_over_a_patch_writes_nothing_until_replacing_is_asked_for`, the question's wording by
    `every_question_says_what_would_go`, and the question and both answers on the running screen by
    `saving_over_a_patch_asks_before_replacing_it`.
    - Where the other side of the split holds the patch replaced, it reads as edited and keeps
      playing what it has: what it plays is no longer what the file holds, and it is not reloaded
      underneath the player, just as the patch being edited is not when its file moves or is removed
      (`ST.PATCH.13` criterion 7). Asserted from either side by
      `the_other_side_reads_as_edited_once_the_patch_it_holds_is_replaced`.
  - Nothing on the screen replaces or deletes a patch or a bank without asking. Saving asks
    before replacing, above; the bank manager's Delete patches and Delete bank ask
    (`CAP.UI.LIBRARY.BANKS`); copying and moving number a patch arriving where its name is taken;
    importing never asks the importer to replace, so a duplicate is skipped and a taken name
    numbered; creating and renaming a bank refuse a name another bank has. Asserted for
    every route the bank manager offers by
    `nothing_the_bank_manager_does_replaces_a_patch_or_a_bank`. HOME's own upkeep loses nothing
    either, and asks nothing: a patch put into HOME by hand is moved into MY SOUNDS, and a HOME
    file edited by hand is moved there before HOME is restored, as `CAP.PATCH.HOME` states and
    `ST.PATCH.12` criterion 3 decides; the instrument itself never writes into HOME. The Algorithm
    group's Delete asks too, and its Rename refuses a name another patch has, below.
  - The patch being edited is renamed or deleted from the Algorithm group (`ST.PATCH.17`). Rename
    and Delete act on
    the saved patch of the side being edited, in the bank it came from, through `CAP.PATCH.ARRANGE`,
    and are greyed out for a patch from HOME and for one never saved, which the instrument
    decides and refuses itself as well, in words: asserted on the instrument's side by
    `neither_rename_nor_delete_is_offered_for_home_or_a_patch_never_saved` and on the running screen
    by `rename_and_delete_are_greyed_for_home_and_a_patch_never_saved`.
    - Rename opens the save box's name field on the patch's own name, without `(edited)`, with no
      bank to choose and a button reading Rename. The patch's file and the name it carries take
      the new name in its bank, made safe as a saved name is, and its list and heading follow; the
      unsaved edits stay, and the file keeps what was saved. A name another patch in the bank has
      is refused in the box, in words, and nothing is replaced: "A patch called Taken is already
      in Leads. Nothing was renamed.", decided on the file the name would be written to as for a
      save, and the box stays open on the name typed. Asserted on the instrument's side by
      `renaming_the_patch_in_hand_renames_its_file_and_refuses_a_name_taken`, and on the running
      screen by `renaming_the_patch_opens_its_name_and_refuses_one_taken`. A rename writes the
      patch under its new name before the old file is removed, and keeps the old file where another
      instance of the instrument saved over it meanwhile (`CAP.PATCH.ARRANGE`). Where the rename
      changes only the name inside, the file keeping its name, and another instance saved under
      that name while the old file was off it, the patch comes back under the next name beside that
      save; each side holding it follows it there, and the box adds "This patch is now Old (2):
      another was saved as Old meanwhile."
      Asserted by `a_refused_rename_follows_the_patch_to_the_name_it_came_back_under`. The box opens
      with nothing said in it, for Save as for Rename, whatever the last opening said: asserted by
      `the_save_box_opens_with_nothing_said_after_a_refused_rename`.
    - Delete asks first, naming the patch and its bank: "Delete patch Distorted Piano from
      Leads? This cannot be undone.", with Cancel and Delete, in the question box that asks before
      edits are lost. Where the patch has unsaved changes, the question says they go with it:
      "Delete patch Distorted Piano from Leads, with its unsaved changes? This cannot be undone."
      Cancel changes nothing. Delete removes the patch's file and nothing else, and the first patch
      in the bank, in the list's order, is then selected and loaded, as saved; where the bank is
      then empty, HOME's Piano is selected and loaded, and the list shows HOME (`ST.PATCH.17`
      criterion 6). The side being edited does not keep the deleted
      patch, edited or not. The other side, where it holds the same patch unchanged, loads the same
      patch in its place; where it has unsaved changes, it keeps its sound as an unsaved patch,
      reading as unnamed, because nothing unsaved is discarded without asking and the question
      asked only about the side being edited. The panels stay on the side they were showing. Where
      the patch chosen in its place will not load, the list's heading says why and the side keeps
      the deleted patch as an unsaved patch. Asserted on the instrument's side by
      `deleting_the_patch_in_hand_removes_only_its_file_and_loads_the_first_in_its_bank` and
      `deleting_the_patch_in_hand_keeps_the_other_split_s_unsaved_changes`, the question's words
      by `every_question_says_what_would_go`, and on the running screen, the question with and
      without unsaved changes, Cancel and Delete, by
      `deleting_the_patch_asks_first_and_a_no_changes_nothing` and
      `a_yes_deletes_the_patch_and_selects_the_first_in_its_bank`.
    - Both say nothing when they work, as saving does; a refusal is shown in the save box for
      Rename and in the list's heading for Delete.
  - No two rows of one list read alike. A row whose name another row in the same list also
    shows is shown by its file's name instead, which carries the number a patch gains when it
    arrives where its name is taken (`ST.PATCH.13`: "the arriving one gains a number"). A name no
    other row shares is shown as the patch carries it. The bank manager's columns show the same.
    Names are compared as the page shows them, a run of spaces read as one, so `BASS 1` and a DX7's
    `BASS    1` are told apart too. Asserted by
    `two_patches_of_one_name_in_a_bank_show_as_different_rows` and
    `two_names_differing_only_in_spaces_show_as_different_rows`.
- **How it fails:** it does not. Anything unreadable is reported by `CMP.PATCH` and shown as its
  message says; the interface adds no wording of its own, except for a patch already there, which
  `CMP.PATCH` names by its file and the screen names as the patch and its bank.

### CAP.UI.LIBRARY.SEARCH — find a patch by part of its name

- **What it does:** shortens a list to the patches in the bank shown whose names contain what is
  typed in that list's search box, ignoring case.
- **Serves:** `ST.PATCH.14` — I find a patch by typing part of its name.
- **Takes in:** what is typed, and the names in the bank shown.
- **Gives back:** the matching rows, in the bank's order.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - The match is on the name shown, anywhere in it, ignoring case. `ST.PATCH.14` criterion 1.
  - An empty box shows the whole bank, and a box with no match says "No matches".
    Criteria 2 and 3. These two are asserted by
    `a_search_shows_every_name_containing_it_and_nothing_else`.
  - Typing in the box plays nothing from the computer keyboard, as for every text box.
    Criterion 4. Asserted by `typing_in_a_search_box_plays_nothing`, which reads the running screen.
  - Each list has its own box; searching one does not filter the other. Criterion 5. Asserted by
    nothing. Changing the bank shown keeps what is typed and applies it to the new bank, asserted by
    `changing_the_bank_keeps_the_search`, which reads the running screen.
  - Choosing a row loads the patch in that row, as from the whole list. Asserted by nothing with
    a search applied; without one, by `every_patch_in_the_list_loads_the_patch_in_its_own_row`.
- **How it fails:** it does not.

### CAP.UI.LIBRARY.BANKS — the bank manager

- **What it does:** shows two banks side by side and lets the person create, rename and delete
  banks, copy, move and remove patches between them, and import DX7 banks into one.
- **Serves:** `ST.PATCH.13` — I organise patches between banks; `ST.PATCH.15` — I import a DX7 bank
  from inside the instrument.
- **Takes in:** what the person chooses.
- **Gives back:** the banks as they now are, and a line saying what the last action did.
- **True before it is used:** nothing.
- **Guaranteed afterwards:**
  - Every action is `CMP.PATCH`'s: banks through `CAP.PATCH.BANKS`, patches through
    `CAP.PATCH.ARRANGE`, imports through `CAP.PATCH.ADOPT`. This adds no rule of its own about what
    may happen to a bank. None of them replaces a bank wholesale, or a patch in it, as
    `CAP.PATCH.BANKS` states: asserted through every route offered here by
    `nothing_the_bank_manager_does_replaces_a_patch_or_a_bank`.
  - An action not allowed is not offered. A column showing HOME offers Copy out of it and
    nothing else, and HOME is not offered as an import's destination. `ST.PATCH.13` criterion 5,
    `ST.PATCH.15` criterion 6. Asserted by `a_column_showing_home_offers_only_copy_out`, and on the
    instrument's side by `home_is_not_a_destination_and_a_refused_import_leaves_nothing`.
  - Deleting a bank always asks first, naming how many patches go with it, or saying it holds
    none: "Delete bank MY SOUNDS and its 3 patches? This cannot be
    undone." or "Delete bank EMPTY? It holds no patches. This cannot be undone.", with Cancel and
    Delete. The count is the instrument's, requested when Delete bank is pressed, so the question is
    true even before the bank manager's own list has arrived. `ST.PATCH.13` criterion 6. The
    question is asserted on the running screen, with Delete bank pressed the moment the bank manager
    opens, by `the_bank_manager_asks_before_anything_goes`, and for an empty bank by
    `deleting_a_bank_asks_even_when_it_holds_nothing`; its wording by
    `every_question_says_what_would_go`; that a bank whose count has changed is not deleted, by
    `deleting_a_bank_needs_the_count_the_person_was_shown`.
    - A bank holding anything other than patches, such as a folder or a file of another kind, is
      not deleted, and Delete bank says what is in the way on the bank manager's own line instead
      of asking, such as "The bank Old holds the folder Archive and the file notes.txt, which are
      not patches, so it was not deleted."; a bank whose folder cannot be read is shown as
      unreadable, not as empty, and Delete bank says so in the same place. Asserted in the page by
      `delete_bank_on_a_bank_the_instrument_would_not_delete_says_why_and_asks_nothing`, and on
      the instrument's side by
      `a_bank_holding_more_than_patches_says_what_is_in_the_way_and_is_not_deleted` and
      `a_bank_that_cannot_be_read_is_listed_as_unreadable_not_as_empty`.
  - Deleting patches asks first. `ST.PATCH.13` criterion 4. Asserted by
    `the_bank_manager_asks_before_anything_goes`.
  - Import asks for a file or a directory through the system's file dialogue, then for the
    destination: an existing bank, or a new one named after what was chosen. While it runs, the
    number of patches brought in so far is shown in the bank manager's own line and rises as it
    goes, and the window stays responsive. The report is then one line, with no list of files:
    "Imported 1,240 patches into My Imports; 3,310 duplicates skipped.",
    counts grouped in thousands; then, where there were any, how many patches could not be read,
    and how many files could not be read, naming the first five in the order the import met them
    and counting the rest: "…; 6 files could not be read: bad 1.syx, bad 2.syx, bad 3.syx, bad
    4.syx, bad 5.syx and 1 more." A duplicate is `CAP.PATCH.ADOPT`'s: the same patch as one already
    written or already in the bank, whatever it is called. An import from here never
    replaces: it never asks `CAP.PATCH.ADOPT` to, so what the bank holds stays and a taken name is
    numbered. `ST.PATCH.15` criteria 1 to 3. The report and the new bank are asserted by
    `importing_a_folder_into_a_new_bank_reports_it_in_one_line`, the duplicates by
    `an_import_reports_the_repeats_it_skipped`, the first five named and the rest counted by
    `the_first_five_unreadable_files_are_named_and_the_rest_counted`, exactly five all named and
    none counted by `five_unreadable_files_are_all_named_and_none_counted`, the grouping by
    `a_large_count_is_grouped_in_thousands`, and the rising count by `CMP.PATCH`'s
    `the_number_of_sounds_written_so_far_is_told_after_each_bank`; the file dialogue and the count
    on the running screen by nothing. The whole report is shown where it is said, wrapping where it
    is longer than the bank manager's line, rather than cut short with the rest only in the hover
    text: asserted on the running screen, with a folder whose report runs past one line imported
    through the bank manager, by `the_import_report_shows_in_full_where_it_is_said`.
  - The Import dialogue opens where the last one left off, so
    importing many folders does not mean finding their parent each time. After a folder is chosen,
    the next dialogue opens in that folder's parent, with the folder among its neighbours; after a
    file is chosen, in the file's folder. The file and folder dialogues share the one place, held
    for as long as the program runs and not after. The first dialogue, and any whose place no longer
    exists, opens in the home folder. A cancelled dialogue changes nothing. The rule is asserted by
    `the_import_dialogue_opens_where_the_last_one_left_off`; that the dialogue honours it, by
    nothing.
  - The patch being edited, when moved or when its bank is renamed, keeps playing, and its patch
    list shows its new bank. `ST.PATCH.13` criterion 7. Asserted by
    `a_patch_in_hand_that_moves_keeps_playing_and_shows_its_new_bank`.
  - Selecting several patches works as in a file manager: a click selects one, Ctrl adds or
    removes one, Shift selects a range. Asserted by `selecting_patches_works_as_in_a_file_manager`.
- **How it fails:** a refusal from `CMP.PATCH` is shown on the report line in its own words.

## What it depends on

- `CAP.PATCH.SAVE`, `CAP.PATCH.LOAD`, `CAP.PATCH.COLLECT` and `CAP.PATCH.NAME`, consumed by
  `CAP.UI.LIBRARY.PATCHES`, to write a patch, read one back, open a collection, and make a name safe
  to use as a file's; and `CAP.PATCH.ARRANGE`, to rename or delete the patch being edited from the
  Algorithm group.
- `CAP.UI.BUTTON.PRESS`, from `CMP.UI.BUTTON`, consumed by `CAP.UI.LIBRARY.PATCHES`: a new patch
  and saving are two buttons.
- `CAP.PATCH.BANKS` and `CAP.PATCH.HOME`, consumed by `CAP.UI.LIBRARY.PATCHES` and
  `CAP.UI.LIBRARY.BANKS`; `CAP.PATCH.ARRANGE`, `CAP.PATCH.ADOPT` and `CAP.PATCH.COLLECT` (to list a
  bank's patches), consumed by `CAP.UI.LIBRARY.BANKS`; `CAP.UI.CHOOSER.CHOOSE`, for the bank
  selectors.
- The system's file dialogue, for choosing what to import, through Tauri's dialog plug-in,
  `tauri-plugin-dialog` 2.8.4, which is part of the Tauri framework `CMP.UI` names.

No external dependency beyond those `CMP.UI` names.

## Wiring, in a form a program can read

```toml
component = "CMP.UI.LIBRARY"
provides = [
    "CAP.UI.LIBRARY.PATCHES",
    "CAP.UI.LIBRARY.SEARCH",
    "CAP.UI.LIBRARY.BANKS",
]

[consumes]
"CAP.UI.LIBRARY.PATCHES" = [
    "CAP.PATCH.SAVE",
    "CAP.PATCH.LOAD",
    "CAP.PATCH.COLLECT",
    "CAP.PATCH.NAME",
    "CAP.UI.BUTTON.PRESS",
    "CAP.PATCH.BANKS",
    "CAP.PATCH.HOME",
    "CAP.UI.CHOOSER.CHOOSE",
    # Renaming and deleting the patch being edited from the Algorithm group.
    "CAP.PATCH.ARRANGE",
]
"CAP.UI.LIBRARY.SEARCH" = []
"CAP.UI.LIBRARY.BANKS" = [
    "CAP.PATCH.BANKS",
    "CAP.PATCH.COLLECT",
    "CAP.PATCH.HOME",
    "CAP.PATCH.ARRANGE",
    "CAP.PATCH.ADOPT",
    "CAP.UI.BUTTON.PRESS",
    "CAP.UI.CHOOSER.CHOOSE",
]

[stories]
"CAP.UI.LIBRARY.PATCHES" = [
    "ST.PATCH.01", "ST.PATCH.04", "ST.PATCH.05", "ST.PATCH.06",
    "ST.PATCH.07", "ST.PATCH.08", "ST.PATCH.09", "ST.PATCH.11", "ST.PATCH.12",
    "ST.PATCH.17",
]
"CAP.UI.LIBRARY.SEARCH" = ["ST.PATCH.14"]
"CAP.UI.LIBRARY.BANKS" = ["ST.PATCH.13", "ST.PATCH.15"]
```

## How it will be tested

The rule `CMP.UI` sets holds here: every capability gets a test on its own and a test of it working
with what it consumes. Each is named in the postcondition it asserts, above.

- **`CAP.UI.LIBRARY.PATCHES`, choosing from the list.**
  `every_patch_in_the_list_loads_the_patch_in_its_own_row` builds a home holding a patch whose name
  carries padding inside it and two patches sharing one shown name, clicks every row, and asserts
  each brings back the patch in that row. The fault it guards against: the file of the shown name
  does not exist.
- **`CAP.UI.LIBRARY.SEARCH`, `CAP.UI.LIBRARY.BANKS`, and the bank handling of
  `CAP.UI.LIBRARY.PATCHES`.** Each test is named in the guarantee it asserts. The rules the page
  decides are driven under Node in `crates/ui/tests/finding_a_patch.rs`; the page's wiring is read
  off the running screen in `crates/tooling/tests/what_the_running_screen_shows/library.rs`; the
  instrument's side is in the tests beside those commands: `crates/ui/src/run/library/tests.rs`,
  `lists/tests.rs`, `banks/tests.rs` and `importing/tests.rs`.

## What is deliberately not here

- **What a patch holds, and how its file is read and written.** `CMP.PATCH`.
- **Where the keyboard is split.** `CAP.UI.PERFORMANCE.SETTINGS`.
- **What the instrument was left set to when it closed**, including the patch being edited.
  `CAP.UI.REMEMBER`.
- **A demonstration piece for a patch.** The instrument has none; `ST.PATCH.16`, which asked for
  one, is withdrawn.
