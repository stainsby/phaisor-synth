//! The readings every check here is made from, taken once for the whole program.
//!
//! One virtual display, and one instrument per reading, all run concurrently. Each reading opens
//! the instrument at a scaling factor, carries out a sequence of presses, writes what is on the
//! screen and exits. [`WAYS`] lists the readings, and [`Drawn`] holds what they read, in a field
//! named for each; both are written by [`readings!`] from one list.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use phaisor_tooling::capture::{VirtualDisplay, instrument_command};

use crate::screen::{self, Kind, Measured, PATIENCE};
use crate::seeding;

/// The virtual screen's size.
///
/// Big enough for the window at a factor of two, 3,248 by 1,960: the interface is measured at two
/// factors and the larger has to fit, or what is measured is a window the display truncated rather
/// than the one the instrument drew.
const SCREEN: &str = "3400x2200x24";

/// A scaling factor past the largest the instrument opens at, so it is refused.
const REFUSED_FACTOR: f64 = 9.0;

/// The window size the Defaults readings open at. Not a new instrument's, so a check can see that
/// Defaults leaves it where it was.
const DEFAULTS_AT: f64 = 1.5;

/// The steps to Defaults: the settings popup opened, every setting in it but the three Defaults
/// leaves moved away from a new instrument's value, by presses and wheel turns a player makes, and
/// Defaults pressed. Note cutoff is turned off last, as a player would, since the group's other
/// controls are greyed out once it is off. Polyphony is typed rather than turned: a wheel notch
/// moves a plain dial by a hundredth of its range, which is less than one of its thirteen steps,
/// so the wheel does not move it.
macro_rules! every_setting_moved_then_defaults {
    () => {
        "cog,quality-0,type:polyphony:0:8,turn:perform-0:0:3,computer-keys,\
         turn:Threshold:0:3,turn:Hold:0:-3,turn:Release:0:3,press:S-curve,\
         turn:Masking level:0:3,cutoff-mask,cutoff-on,settings-defaults"
    };
}

/// The question Defaults puts, standing; then answered Cancel; then answered Defaults.
const DEFAULTS_ASKED: &str = every_setting_moved_then_defaults!();
const DEFAULTS_CANCELLED: &str = concat!(every_setting_moved_then_defaults!(), ",asking-no");
const DEFAULTS_TAKEN: &str = concat!(every_setting_moved_then_defaults!(), ",asking-yes");

/// Where a step names the folder the bank manager imports, which is made for each run.
const FOLDER: &str = "{folder}";

/// What a reading's instrument opens on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opening {
    /// An empty settings directory, so the instrument opens as new.
    New,
    /// A settings file remembering ALSA's null output, for the reason
    /// `seeding::remembering_the_null_output` gives; the empty settings directory where this
    /// machine lists no null output.
    TheNullOutput,
    /// A settings file remembering the null output and a MIDI input that is gone. Not taken where
    /// this machine lists no null output.
    AGoneKeyboard,
    /// An empty settings directory, with ALSA pointed at a configuration file that does not exist,
    /// so no audio output can be found or opened and a start leaves nothing playing, on any machine
    /// and without touching a real device.
    NoSoundDevice,
    /// A settings file in a format this version does not read.
    SettingsItCannotUse,
}

/// One reading: the field of [`Drawn`] it fills, the factor it opens at, the steps it presses, and
/// what it opens on.
///
/// Most of what the screen promises is true of the screen as it opens, and a reading with no steps
/// measures that. Some of it is only true after something has happened, and pressing is how a
/// player reaches those states too.
#[derive(Debug)]
struct Way {
    reading: &'static str,
    factor: f64,
    pressing: &'static str,
    opening: Opening,
}

/// A reading that opens as a new instrument. [`readings!`] names the field it fills.
const fn way(factor: f64, pressing: &'static str) -> Way {
    Way {
        reading: "",
        factor,
        pressing,
        opening: Opening::New,
    }
}

impl Way {
    /// The same reading, opening on something else.
    const fn opening(self, opening: Opening) -> Way {
        Way { opening, ..self }
    }
}

/// [`Drawn`] and [`WAYS`], written from one list, so that the readings and the fields they fill
/// cannot disagree.
///
/// Each entry is a field of [`Drawn`] and the readings that fill it, one or more: a reading is
/// listed under the field it fills, and a field with no reading does not compile. Readings listed
/// under one field are joined in the order they are listed. A field of type `Vec<Measured>` must be
/// filled on every machine; one of type `Option<Vec<Measured>>` is `None` where this machine cannot
/// take its reading. The fields under `also` are filled from elsewhere, and given to
/// [`Drawn::gathered`] by name.
macro_rules! readings {
    (
        readings: {
            $(
                $(#[doc = $doc:literal])*
                $field:ident: $type:ty = [$($way:expr),+ $(,)?],
            )+
        }
        also: {
            $(
                $(#[doc = $also_doc:literal])*
                $also:ident: $also_type:ty,
            )+
        }
    ) => {
        /// Every reading the checks here are made from: the screen as it opens at two scaling
        /// factors, and the screen after each of the sequences of presses [`WAYS`] lists.
        ///
        /// The number of readings is not written here, since it would go stale whenever a reading
        /// was added: the list in [`readings!`]'s one use is the count.
        pub struct Drawn {
            $($(#[doc = $doc])* pub $field: $type,)+
            $($(#[doc = $also_doc])* pub $also: $also_type,)+
        }

        /// Every reading, in the order they are started.
        ///
        /// All are taken at once. They are separate windows on one display writing separate files,
        /// and nothing any of them does depends on another, so measuring them one after another
        /// would spend time for nothing. One display for the whole program, so that no two tests
        /// start displays that could interfere.
        const WAYS: &[Way] = &[$($(Way { reading: stringify!($field), ..$way },)+)+];

        impl Drawn {
            /// Each reading's field from the rows of the readings listed under it, and the rest as
            /// given.
            fn gathered(read: &mut Read, $($also: $also_type),+) -> Self {
                Self {
                    $($field: Taken::taken(read, stringify!($field)),)+
                    $($also,)+
                }
            }
        }
    };
}

readings! {
    readings: {
        /// The screen as it opens, at a factor of one.
        small: Vec<Measured> = [way(1.0, "")],
        /// The same at a factor of two.
        large: Vec<Measured> = [way(2.0, "")],
        /// After starting a new patch with nothing changed.
        new_patch_untouched: Vec<Measured> = [way(1.0, "new-patch")],
        /// After changing the patch and then starting a new one.
        new_patch_edited: Vec<Measured> = [way(1.0, "osc-key-sync,new-patch")],
        /// The same, at a factor of two. The question the instrument puts is on the screen in both.
        // The same question again at a factor of two, which lets a check ask whether what a question
        // puts on the screen scales like the rest of it. See
        // `everything_a_question_puts_up_scales_too`.
        new_patch_edited_large: Vec<Measured> = [way(2.0, "osc-key-sync,new-patch")],
        /// After pressing the algorithm picker, which opens a grid of the thirty-two algorithm diagrams
        /// over the screen.
        // Two presses that open something over the screen, the one kind of thing on this screen whose
        // own box is not what a player sees. See `what_a_press_opens_can_actually_be_seen`.
        presets_open: Vec<Measured> = [way(1.0, "presets")],
        /// After pressing the cog, which opens the settings popup over the screen.
        cog_open: Vec<Measured> = [way(1.0, "cog")],
        /// After pressing the upper bank's drop-down, which opens its list of banks.
        // A drop-down open, and the two boxes the bank manager opens over itself, which no other
        // reading leaves standing. With the readings that leave a question or the save box open, these
        // put every control the screen has in front of the check that each names itself. See
        // `the_markup_gives_every_control_a_role_and_a_name`.
        bank_list_open: Vec<Measured> = [way(1.0, "press:Upper bank")],
        /// After opening the bank manager and pressing the right-hand New bank, which opens the box
        /// that asks for the new bank's name.
        bank_naming_open: Vec<Measured> = [way(1.0, "banks-open,press:New bank right")],
        /// After opening the bank manager and pressing Import, which opens the import box.
        import_open: Vec<Measured> = [way(1.0, "banks-open,press:Import")],
        /// After pressing the cog and then the algorithm picker behind its popup.
        // A press behind an open popup, which must close the popup and reach nothing. See
        // `a_press_behind_the_settings_popup_reaches_nothing`.
        cog_then_presets: Vec<Measured> = [way(1.0, "cog,presets")],
        /// After pressing the cog and then the Note cutoff switch, which turns it off.
        // Note cutoff turned off in the open settings popup, after which its own switch must still
        // respond to a press. See `note_cutoff_can_be_turned_back_on`.
        cutoff_turned_off: Vec<Measured> = [way(1.0, "cog,cutoff-on")],
        /// After the LFO's Level is turned up ten notches.
        // The LFO's Level turned up, after which LFO depth must not be faded. See
        // `lfo_depth_is_faded_after_every_redraw_while_the_lfo_level_is_nought`.
        lfo_level_raised: Vec<Measured> = [way(1.0, "turn:lfo-4:0:10")],
        /// After one notch of the mouse wheel over every ring of every dial, each read before and
        /// after: four readings, each covering one ring and half the dials, run concurrently and
        /// joined.
        // One notch of the mouse wheel over every dial, in four readings joined into one. See
        // `one_notch_of_the_wheel_moves_every_dial`.
        every_dial_wheeled: Vec<Measured> = [
            way(1.0, "wheel-every-dial:0:0:2"),
            way(1.0, "wheel-every-dial:0:1:2"),
            way(1.0, "wheel-every-dial:1:0:2"),
            way(1.0, "wheel-every-dial:1:1:2"),
        ],
        /// After Up, or Down for a dial at the top, pressed once in the reading box of every ring of
        /// every dial that has one, in three readings shared out as the wheel's are and joined.
        // Up, or Down where the dial is at the top, pressed in the reading box of every dial, shared
        // out as the wheel's readings are so that each dial starts where the wheel found it. See
        // `arrow_keys_step_every_dial_as_the_wheel_does`. No dial in the second share has a reading
        // box on its second ring, so that share is pressed on the first ring only; a dial that brings
        // one into it fails that test as a box no key was pressed in.
        every_dial_arrowed: Vec<Measured> = [
            way(1.0, "arrow-every-dial:0:0:2"),
            way(1.0, "arrow-every-dial:0:1:2"),
            way(1.0, "arrow-every-dial:1:0:2"),
        ],
        /// After Up pressed once in the reading boxes of operator one's Modulation and of Volume.
        // Up, Page Up and Shift+Up, each pressed once in the reading boxes of two dials of a new
        // instrument. See `page_up_moves_further_than_up_and_shift_no_further`.
        arrowed_up: Vec<Measured> = [
            way(1.0, "arrow:Modulation:0:ArrowUp,arrow:master-volume:0:ArrowUp"),
        ],
        /// The same with Page Up.
        arrowed_page_up: Vec<Measured> = [
            way(1.0, "arrow:Modulation:0:PageUp,arrow:master-volume:0:PageUp"),
        ],
        /// The same with Shift+Up.
        arrowed_shift_up: Vec<Measured> = [
            way(1.0, "arrow:Modulation:0:ArrowUp:shift,arrow:master-volume:0:ArrowUp:shift"),
        ],
        /// After choosing every ring of every dial on the screen, one after another.
        // Every ring of every dial, chosen one after another. The screen promises that one control on
        // the whole of it is selected at a time; walking all of them and then reading back how many
        // are lit is what asserts it. See `only_one_control_is_selected_at_a_time`.
        every_ring_chosen: Vec<Measured> = [way(1.0, "each-ring-in-turn")],
        /// After taking one column away from the Performance group, so it holds more than fits across.
        // One group made too narrow for what it holds, which nothing on the screen otherwise is. See
        // `a_group_too_wide_for_its_panel_wraps_whole`.
        narrowed: Vec<Measured> = [way(1.0, "narrow:Performance")],
        /// After choosing the LFO's sine, the third portamento mode, and assigning the mod wheel to
        /// Volume as well.
        // Three rows of icon buttons changed from their opening choice, so that the label naming the
        // choice is seen to follow the lit button rather than to say what was lit when the screen was
        // built. See `every_icon_choice_shows_its_name`.
        choices_changed: Vec<Measured> = [way(1.0, "lfo-shape-4,glide-mode-2,mod-destination-2")],
        /// After turning the computer keyboard on and typing note and octave keys into a search box.
        // Typing in a search box, typing on the page, changing bank under a search, and the two
        // questions before something is deleted, all decided in the page (`ST.PATCH.13`,
        // `ST.PATCH.14`). See `typing_in_a_search_box_plays_nothing`,
        // `changing_the_bank_keeps_the_search` and `the_bank_manager_asks_before_anything_goes`.
        typed_in_search: Vec<Measured> = [way(1.0, "computer-keys,keys:upper-search:zasd")],
        /// The same keys typed with no text box focused, which play notes: this shows the reading can
        /// see a note played.
        typed_on_the_page: Vec<Measured> = [way(1.0, "computer-keys,keys:page:zasd")],
        /// After typing in the upper search box and then showing another bank in that list.
        searched_then_changed_bank: Vec<Measured> = [
            way(1.0, "keys:upper-search:pad,bank:upper:MY SOUNDS"),
        ],
        /// After opening the bank manager and pressing Delete bank under a bank holding patches.
        // Delete bank is pressed the moment the bank manager opens, before its bank list can have
        // arrived, when the question could otherwise say a bank holding three patches holds none.
        deleting_a_bank: Vec<Measured> = [way(1.0, "banks-open,at-once:press:Delete bank right")],
        /// After opening the bank manager, selecting one patch and pressing Delete patches.
        removing_a_patch: Vec<Measured> = [
            way(1.0, "banks-open,pick:right-patches:WARM PAD,press:Delete patches right"),
        ],
        /// After choosing HOME's Piano in the upper list.
        // A patch from HOME chosen, and one from MY SOUNDS. See
        // `rename_and_delete_are_greyed_for_home_and_a_patch_never_saved` and
        // `the_patch_actions_are_green_blue_and_red`.
        chose_from_home: Vec<Measured> = [way(1.0, "pick:upper-list:Piano")],
        /// After choosing a seeded patch, DEEP, in MY SOUNDS in the upper list.
        chose_from_my_sounds: Vec<Measured> = [
            way(1.0, "bank:upper:MY SOUNDS,pick:upper-list:DEEP"),
        ],
        /// After editing DEEP in MY SOUNDS, pressing Save and then the box's Save under its own name.
        // Saving an edited patch back under its own name, the question it puts, and both answers, and
        // the save box for a patch from HOME. See `saving_over_a_patch_asks_before_replacing_it` and
        // `the_save_box_opens_on_the_patchs_name_and_bank`. Replace writes DEEP in the bank the other
        // runs read; each of them presses Retrigger on what it loads, so it is edited whichever DEEP it
        // finds, and none reads what DEEP plays.
        replace_asked: Vec<Measured> = [
            way(1.0, "bank:upper:MY SOUNDS,pick:upper-list:DEEP,osc-key-sync,save,naming-yes"),
        ],
        /// The same, then Cancel on the question.
        replace_cancelled: Vec<Measured> = [
            way(
                1.0,
                "bank:upper:MY SOUNDS,pick:upper-list:DEEP,osc-key-sync,save,naming-yes,asking-no",
            ),
        ],
        /// The same, then Replace.
        replaced: Vec<Measured> = [
            way(
                1.0,
                "bank:upper:MY SOUNDS,pick:upper-list:DEEP,osc-key-sync,save,naming-yes,asking-yes",
            ),
        ],
        /// After editing HOME's Piano and pressing Save.
        saving_a_home_patch: Vec<Measured> = [way(1.0, "pick:upper-list:Piano,osc-key-sync,save")],
        /// After opening the bank manager, showing the empty bank on the right and pressing its Delete
        /// bank.
        // Deleting a bank asks whether or not it holds patches. See
        // `deleting_a_bank_asks_even_when_it_holds_nothing`.
        deleting_an_empty_bank: Vec<Measured> = [
            way(1.0, "banks-open,choose:right-bank:EMPTY,press:Delete bank right"),
        ],
        /// After opening the bank manager and making a bank with the right-hand New bank, under a
        /// name the instrument stores cleaned.
        // New bank under a name holding a character a file name made safe does not keep, so the
        // bank is stored under another name than the one typed. See
        // `new_bank_shows_the_bank_it_made`.
        bank_made_under_a_cleaned_name: Vec<Measured> = [
            way(
                1.0,
                "banks-open,press:New bank right,keys:bank-naming-name:Brass & Strings,\
                 bank-naming-yes",
            ),
        ],
        /// After choosing the damaged patch in the upper list.
        // A patch that will not load, chosen. See
        // `a_patch_that_will_not_load_is_named_plainly_in_its_heading`.
        chose_a_damaged_patch: Vec<Measured> = [
            way(1.0, "bank:upper:DAMAGED,pick:upper-list:Bell Pad (2)"),
        ],
        /// Opened at a scaling factor the instrument refuses, with the settings popup open.
        // A factor the instrument refuses, with the settings popup open, where the refusal is stated.
        // See `a_refused_scaling_factor_stays_said_in_the_setup_menu`.
        opened_at_a_refused_factor: Vec<Measured> = [way(REFUSED_FACTOR, "cog")],
        /// After importing, through the bank manager, a directory with many files that cannot be read.
        // A directory with many files that cannot be read, imported through the bank manager, so its
        // report runs past one line. See `the_import_report_shows_in_full_where_it_is_said`.
        imported_a_messy_folder: Vec<Measured> = [
            way(1.0, "banks-open,press:Import,import:{folder},import-yes"),
        ],
        /// After adding two operators and connecting the three by dragging from each part of a box.
        // Three operators connected by dragging with the pointer, from and onto each part of a box: its
        // speaker, its feedback mark and its middle; and two marks pressed and released without moving.
        // See `an_operator_is_wired_by_a_drag_from_anywhere_on_its_box`.
        wired_by_dragging: Vec<Measured> = [
            way(
                1.0,
                "op-add,op-add,drag:2:speaker:1:speaker,drag:3:feedback:2:box,drag:3:box:1:feedback",
            ),
        ],
        /// After adding an operator, pressing its speaker and then the first operator's feedback mark.
        marks_tapped: Vec<Measured> = [way(1.0, "op-add,tap:2:speaker:3,tap:1:feedback")],
        /// Opened at a window size other than a new instrument's, with every other setting in the
        /// settings popup moved and Defaults pressed: the question standing.
        // Every setting in the settings popup moved, then Defaults pressed: the question it puts, and
        // both answers. See `defaults_in_the_settings_menu_asks_first_and_cancel_changes_nothing` and
        // `defaults_puts_the_settings_menu_back_but_the_equipment_and_window_size`. These three open
        // remembering the null output, for the reason `seeding::remembering_the_null_output` gives.
        defaults_asked: Vec<Measured> = [
            way(DEFAULTS_AT, DEFAULTS_ASKED).opening(Opening::TheNullOutput),
        ],
        /// The same, then Cancel.
        defaults_cancelled: Vec<Measured> = [
            way(DEFAULTS_AT, DEFAULTS_CANCELLED).opening(Opening::TheNullOutput),
        ],
        /// The same, then Defaults on the question.
        defaults_taken: Vec<Measured> = [
            way(DEFAULTS_AT, DEFAULTS_TAKEN).opening(Opening::TheNullOutput),
        ],
        /// After choosing KEPT in the spare bank and pressing the Algorithm group's Delete: the
        /// question standing.
        // The Algorithm group's Delete and Rename on the spare bank: the question Delete puts and both
        // answers, the box Rename opens, a rename, and a rename onto a name taken. See
        // `deleting_the_patch_asks_first_and_a_no_changes_nothing`,
        // `a_yes_deletes_the_patch_and_selects_the_first_in_its_bank` and
        // `renaming_the_patch_opens_its_name_and_refuses_one_taken`. GONE is edited before it is
        // deleted, so that the patch loaded in its place is seen to come as saved, not edited.
        delete_asked: Vec<Measured> = [
            way(1.0, "bank:upper:SPARE,pick:upper-list:KEPT,delete-patch"),
        ],
        /// The same, then Cancel.
        delete_declined: Vec<Measured> = [
            way(1.0, "bank:upper:SPARE,pick:upper-list:KEPT,delete-patch,asking-no"),
        ],
        /// After choosing KEPT, editing it and pressing Delete: the question standing.
        // KEPT edited, then Delete: the question says its unsaved changes go with it.
        delete_asked_edited: Vec<Measured> = [
            way(1.0, "bank:upper:SPARE,pick:upper-list:KEPT,osc-key-sync,delete-patch"),
        ],
        /// After choosing GONE, editing it, pressing Delete and the question's Delete.
        deleted: Vec<Measured> = [
            way(1.0, "bank:upper:SPARE,pick:upper-list:GONE,osc-key-sync,delete-patch,asking-yes"),
        ],
        /// After choosing KEPT and pressing the Algorithm group's Rename: the box open.
        rename_opened: Vec<Measured> = [
            way(1.0, "bank:upper:SPARE,pick:upper-list:KEPT,rename-patch"),
        ],
        /// After choosing OLD, pressing Rename, typing "ER" after the name and pressing the box's
        /// Rename.
        renamed: Vec<Measured> = [
            way(
                1.0,
                "bank:upper:SPARE,pick:upper-list:OLD,rename-patch,keys:naming-what:ER,naming-yes",
            ),
        ],
        /// After choosing CLASH, pressing Rename, typing "ED" after it and pressing the box's Rename:
        /// CLASHED is already in the bank.
        rename_refused: Vec<Measured> = [
            way(
                1.0,
                "bank:upper:SPARE,pick:upper-list:CLASH,rename-patch,keys:naming-what:ED,naming-yes",
            ),
        ],
        /// The same, then the box's Cancel and Save.
        // The same refusal, then Cancel and the box opened again, by Save and by Rename: what the
        // refusal said must not appear on the next opening. See
        // `the_save_box_opens_with_nothing_said_after_a_refused_rename`.
        refused_then_save: Vec<Measured> = [
            way(
                1.0,
                "bank:upper:SPARE,pick:upper-list:CLASH,rename-patch,keys:naming-what:ED,naming-yes,\
                 naming-no,save",
            ),
        ],
        /// The same, then the box's Cancel and Rename again.
        refused_then_rename: Vec<Measured> = [
            way(
                1.0,
                "bank:upper:SPARE,pick:upper-list:CLASH,rename-patch,keys:naming-what:ED,naming-yes,\
                 naming-no,rename-patch",
            ),
        ],
        /// After opening the settings popup and typing 442 into Concert tuning.
        // A frequency typed into Concert tuning, which reads in hertz. See
        // `concert_tuning_takes_a_typed_frequency_in_hertz`.
        tuning_typed: Vec<Measured> = [way(1.0, "cog,type:perform-0:0:442")],
        /// After opening the settings popup and typing "-30" into Threshold and "-35 dB" into Masking
        /// level.
        // The two note cutoff thresholds typed as they read, with the minus sign. See
        // `a_threshold_typed_as_it_reads_is_the_threshold_it_reads`.
        thresholds_typed: Vec<Measured> = [
            way(1.0, "cog,type:Threshold:0:-30,type:Masking level:0:-35 dB"),
        ],
        /// After typing 0.667 into the Pitch control's coarse ring, which puts it on 2/3.
        // A coarse ratio that is not a whole number of thousandths, 2/3, typed into the Pitch control.
        // See `a_fractional_coarse_ratio_reads_whole`.
        coarse_typed: Vec<Measured> = [way(1.0, "type:Pitch:0:0.667")],
        /// After moving the split to Lower only, where the upper patch plays no key.
        // The split at its right-hand end, where the upper patch plays no key, and at C4 with the lower
        // patch's name pressed. See `a_patch_name_offers_a_press_only_where_it_works`.
        split_lower_only: Vec<Measured> = [way(1.0, "split:Lower only")],
        /// After moving the split to C4 and pressing the lower patch's name.
        split_then_lower_pressed: Vec<Measured> = [way(1.0, "split:C4,lower-name")],
        /// Opened remembering the null output and a MIDI input that is gone, with the settings popup
        /// open; `None` where this machine lists no null output.
        // Opened remembering a MIDI input that is gone, with the settings popup open so its own line is
        // on the screen. See `the_out_reading_names_the_output_playing`.
        opened_with_the_keyboard_gone: Option<Vec<Measured>> = [
            way(1.0, "cog").opening(Opening::AGoneKeyboard),
        ],
        /// After pressing Play with no audio device the instrument can reach.
        // Opened with no audio device it can reach, pressing Play, so the start leaves nothing playing.
        // See `a_start_that_leaves_nothing_playing_says_not_started`.
        started_with_no_sound_device: Vec<Measured> = [
            way(1.0, "transport").opening(Opening::NoSoundDevice),
        ],
        /// Opened on a settings file in a format this version does not read, with the settings
        /// popup open.
        // Opened on a settings file it cannot use, with the settings popup open so its own line is
        // on the screen. See `a_settings_file_it_cannot_use_is_said_in_the_setup_menu`.
        opened_on_settings_it_cannot_use: Vec<Measured> = [
            way(1.0, "cog").opening(Opening::SettingsItCannotUse),
        ],
    }
    also: {
        /// The spare bank's files, by name, with their bytes, once every reading has ended.
        spare_after: BTreeMap<String, Vec<u8>>,
        /// The starting patch every seeded patch is a copy of, as text.
        starting: String,
        /// The audio outputs this machine lists, asked before any reading began.
        outputs_listed: Vec<String>,
    }
}

/// The readings, for a check to judge; a test fails here where they could not be taken.
///
/// Every test that reads them is ignored unless asked for, since each needs the release build of
/// the interface and `Xvfb`. Asked for, a test fails where either is missing, as it does where a
/// reading failed or timed out: a test that runs either asserts or fails, and never passes having
/// checked nothing.
pub fn readings() -> &'static Drawn {
    what_it_drew()
        .as_ref()
        .unwrap_or_else(|why| panic!("the screen could not be read. {why}"))
}

/// Everything the interface drew, or why it could not be read.
///
/// Measured once for the whole program, however many checks read it. Starting a display and the
/// instrument for each check would cost most of a minute for nothing, and the tests in one program
/// run concurrently by default, so several each starting a virtual display could interfere.
fn what_it_drew() -> &'static Result<Drawn, String> {
    static DRAWN: OnceLock<Result<Drawn, String>> = OnceLock::new();
    DRAWN.get_or_init(measure_every_way)
}

/// Starts the display once and the instrument once for each reading, and gathers every
/// measurement, or says which readings failed and why.
///
/// It returns what went wrong rather than panicking, because a panic inside the `OnceLock` would
/// leave it empty and every test would take all the readings again.
fn measure_every_way() -> Result<Drawn, String> {
    let program = screen::the_built_interface()?;
    let work = Workplace::prepare()?;
    let outputs_listed = phaisor_io::audio::outputs();
    let runs = work.runs();
    let display = VirtualDisplay::start(SCREEN).map_err(|fault| fault.to_string())?;
    let readings = measure_all(&program, &work.into, &runs, display.name());
    drop(display);
    let spare_after = the_spare_bank(&work.into)?;
    let starting = std::fs::read_to_string(seeding::STARTING)
        .map_err(|why| format!("the starting sound: {why}"))?;
    let _ = std::fs::remove_dir_all(&work.into);

    let mut read = Read::gathered(&runs, readings)?;
    let drawn = Drawn::gathered(&mut read, spare_after, starting, outputs_listed);
    read.all_used()?;
    Ok(drawn)
}

/// The directories the readings work in, made and seeded before any instrument opens.
struct Workplace {
    /// Where every measurement is written. The instruments' home directory is `home` inside it.
    into: PathBuf,
    /// An empty settings directory.
    settings: PathBuf,
    /// Settings remembering the null output, where this machine lists it.
    remembering_the_null_output: Option<PathBuf>,
    /// Settings remembering the null output and a MIDI input that is gone, where this machine lists
    /// the null output.
    remembering_a_gone_keyboard: Option<PathBuf>,
    /// An empty settings directory for the reading with no sound device.
    no_sound_device: PathBuf,
    /// Settings in a format this version does not read.
    settings_it_cannot_use: PathBuf,
    /// The folder the bank manager imports.
    to_import: PathBuf,
}

impl Workplace {
    /// Makes the directories, seeds the patch directory and writes the settings files.
    fn prepare() -> Result<Self, String> {
        let (into, settings) = seeding::somewhere_to_work()?;
        seeding::seed_a_bank(&into);
        let to_import = seeding::a_folder_to_import(&into);
        let remembering_a_gone_keyboard = seeding::remembering_a_gone_keyboard(&into);
        let remembering_the_null_output = seeding::remembering_the_null_output(&into);
        let settings_it_cannot_use = seeding::settings_it_cannot_use(&into);
        let no_sound_device = settings.with_file_name("settings-no-sound");
        std::fs::create_dir_all(&no_sound_device).map_err(|why| {
            format!("the settings directory with no sound device could not be made: {why}")
        })?;
        Ok(Self {
            into,
            settings,
            remembering_the_null_output,
            remembering_a_gone_keyboard,
            no_sound_device,
            settings_it_cannot_use,
            to_import,
        })
    }

    /// Every reading this machine can take, with the steps it presses and the settings directory it
    /// opens on. The one reading that needs the null output is left out where there is none.
    fn runs(&self) -> Vec<Run> {
        let folder = self.to_import.display().to_string();
        WAYS.iter()
            .filter_map(|way| {
                let settings = match way.opening {
                    Opening::New => self.settings.clone(),
                    Opening::TheNullOutput => self
                        .remembering_the_null_output
                        .clone()
                        .unwrap_or_else(|| self.settings.clone()),
                    Opening::AGoneKeyboard => self.remembering_a_gone_keyboard.clone()?,
                    Opening::NoSoundDevice => self.no_sound_device.clone(),
                    Opening::SettingsItCannotUse => self.settings_it_cannot_use.clone(),
                };
                Some(Run {
                    way,
                    pressing: way.pressing.replace(FOLDER, &folder),
                    settings,
                })
            })
            .collect()
    }
}

/// One reading as it is taken.
struct Run {
    /// What it is.
    way: &'static Way,
    /// The steps it presses, with the folder to import named.
    pressing: String,
    /// The settings directory it opens on.
    settings: PathBuf,
}

/// Takes every reading at once on one display, each in a thread of its own, and gives back what
/// each read, in the order of `runs`.
fn measure_all(
    program: &Path,
    into: &Path,
    runs: &[Run],
    display: &str,
) -> Vec<Result<Vec<Measured>, String>> {
    std::thread::scope(|running| {
        let handles: Vec<_> = runs
            .iter()
            .enumerate()
            .map(|(number, run)| {
                running.spawn(move || measure_after(program, into, number, run, display))
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("the reading's own thread panicked".to_owned()))
            })
            .collect()
    })
}

/// Starts the interface once for one reading, carries out its presses, and reads back what it
/// drew, or says why it could not be read.
///
/// The instrument gets the reading's own settings directory: it restores its last settings when it
/// opens, and a test that read the user's own would measure whatever was last left on screen. It
/// also gets a home directory of this run's own, so the patch directory is this run's: the
/// instrument writes HOME and moves loose patches into MY SOUNDS when it opens, and a test must not
/// do that to the user's own library.
fn measure_after(
    program: &Path,
    into: &Path,
    number: usize,
    run: &Run,
    display: &str,
) -> Result<Vec<Measured>, String> {
    let mut starting = instrument_command(program, display, &into.join("home"), &run.settings);
    if run.way.opening == Opening::NoSoundDevice {
        starting.env("ALSA_CONFIG_PATH", into.join("no-such-alsa.conf"));
    }
    starting.args([
        "--scale",
        &run.way.factor.to_string(),
        "--pressing",
        &run.pressing,
    ]);
    // Numbered as well as named, since the four readings of the wheel share one name.
    let written = into.join(format!("drawn-{number:02}-{}.tsv", run.way.reading));
    screen::measure(starting, &written, PATIENCE)
}

/// What the spare bank holds once every reading has ended, read from disk, so a check can say what
/// Delete and Rename did to the files and not only what the screen says they did.
fn the_spare_bank(into: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let spare = phaisor_patch::places::Places::under(&into.join("home"), |_| None)
        .patches()
        .join(seeding::SPARE_BANK);
    Ok(std::fs::read_dir(&spare)
        .map_err(|why| format!("the spare bank could not be read: {why}"))?
        .filter_map(Result::ok)
        .map(|entry| {
            (
                entry.file_name().to_string_lossy().into_owned(),
                std::fs::read(entry.path()).unwrap_or_default(),
            )
        })
        .collect())
}

/// What every reading read, by the name of the field of [`Drawn`] it fills, with the names asked
/// for that no reading filled.
struct Read {
    rows: HashMap<&'static str, Vec<Measured>>,
    missing: Vec<&'static str>,
}

impl Read {
    /// Every reading's rows, those sharing a name joined in the order they were listed; or, where
    /// any reading failed, every failure, named with its reason.
    fn gathered(
        runs: &[Run],
        readings: Vec<Result<Vec<Measured>, String>>,
    ) -> Result<Self, String> {
        let mut rows: HashMap<&'static str, Vec<Measured>> = HashMap::new();
        let mut failed = Vec::new();
        for (run, reading) in runs.iter().zip(readings) {
            match reading {
                Ok(read) => rows.entry(run.way.reading).or_default().extend(read),
                Err(why) => failed.push(format!(
                    "{}, at a factor of {}, pressing {:?}: {why}",
                    run.way.reading, run.way.factor, run.pressing
                )),
            }
        }
        if !failed.is_empty() {
            return Err(format!(
                "{} of {} readings failed. {}",
                failed.len(),
                runs.len(),
                failed.join(". ")
            ));
        }
        Ok(Self {
            rows,
            missing: Vec::new(),
        })
    }

    /// Whether every field that must be filled on every machine was.
    ///
    /// [`readings!`] lists every reading under the field it fills, so the one way to miss is a
    /// `Vec<Measured>` field whose readings this machine leaves out, such as one opening on a MIDI
    /// input that is gone where there is no null output. Such a field has to be an `Option`.
    fn all_used(self) -> Result<(), String> {
        if self.missing.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "no reading this machine takes fills {:?}; a field whose readings a machine can \
                 leave out is an `Option`",
                self.missing
            ))
        }
    }
}

/// A field of [`Drawn`] that readings fill, taken from what they read by the field's name.
trait Taken {
    /// The rows of the readings of this name, taken out of `read`.
    fn taken(read: &mut Read, reading: &'static str) -> Self;
}

/// A field every machine fills: where it has no rows, it is empty, and the name is kept for
/// [`Read::all_used`] to report.
impl Taken for Vec<Measured> {
    fn taken(read: &mut Read, reading: &'static str) -> Self {
        read.rows.remove(reading).unwrap_or_else(|| {
            read.missing.push(reading);
            Vec::new()
        })
    }
}

/// A field a machine may not be able to fill, `None` where it has no rows.
impl Taken for Option<Vec<Measured>> {
    fn taken(read: &mut Read, reading: &'static str) -> Self {
        read.rows.remove(reading)
    }
}

/// What one reading reports for a kind of row the page reports once: a search box's contents, the
/// question before something is deleted, or the computer keyboard's state.
pub fn said<'a>(rows: &'a [Measured], kind: Kind, name: &str) -> Option<&'a str> {
    rows.iter()
        .find(|row| row.kind == kind && row.name == name)
        .map(|row| row.label.as_str())
}

/// A run that stopped short is refused by [`screen::read`] from either row that says so, and the
/// same run without that row is read. Without the refusal, a check that something is absent passes
/// on a run that stopped at its first step, before it could open anything.
///
/// Unlike every other test in this program, it is not ignored: it reads only files it writes
/// itself.
#[test]
fn a_run_that_stopped_short_is_not_read() {
    let read_back = |rows: &str| {
        let file = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("stopped-short-{}.tsv", std::process::id()));
        std::fs::write(&file, rows).expect("the scratch file is written");
        let read = screen::read(&file).map(|rows| rows.len());
        let _ = std::fs::remove_file(&file);
        read
    };
    let drawn = "said\trate\t48000 Hz\trate\t0\t0\t10\t2\t8\t2\t1\t1\n";
    assert_eq!(
        read_back(drawn),
        Ok(1),
        "a run that was not stopped is read"
    );
    let failed = format!(
        "{drawn}failed\tstep 1 of 1, press:Nothing: no button\t\trun\t0\t0\t0\t0\t0\t0\t0\t0\n"
    );
    assert!(
        read_back(&failed).is_err_and(|why| why.contains("could not take step 1 of 1")),
        "a run with a failed row is refused"
    );
    let unanswered =
        format!("{drawn}unanswered\tstep 1 of 1, cog\t1\trun\t0\t0\t0\t0\t0\t0\t0\t0\n");
    assert!(
        read_back(&unanswered)
            .is_err_and(|why| why.contains("waiting for the instrument's answers")),
        "a run with an unanswered row is refused"
    );
}
