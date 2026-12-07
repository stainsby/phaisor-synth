/*
  The names of the commands the page calls, the shapes of what the instrument sends the page, and
  the shapes of the page's own controls, declared for the type check. Kept outside `ui/`, which is
  what the instrument ships: nothing here runs, and the modules name it only in `@import` comments.

  The view is the instrument's `View`, flattened from its parts on the Rust side
  (`crates/ui/src/run.rs`); each field is named as the Rust side names it.
*/

/**
 * Every command the page can call, by the name the instrument registers it under: `COMMANDS` in
 * `crates/ui/src/run.rs`. Every call names its command through this type, so the type check
 * refuses a call to a name not here, and `the_page_names_exactly_the_commands_the_interface_has`,
 * in `crates/ui/src/run/page_types.rs`, holds this list to `COMMANDS`.
 * @typedef {"view"
 *   | "constants"
 *   | "discard_changes"
 *   | "scaling"
 *   | "set_scaling"
 *   | "measured"
 *   | "drawn"
 *   | "select"
 *   | "set_control"
 *   | "set_switch"
 *   | "set_level"
 *   | "set_level_decibels"
 *   | "set_pitch_bands"
 *   | "pick_also"
 *   | "set_fixed_cycles"
 *   | "set_ratio_mode"
 *   | "set_rate_scaling"
 *   | "set_velocity"
 *   | "set_transpose"
 *   | "set_detune"
 *   | "set_keyboard_break"
 *   | "set_keyboard_depth"
 *   | "set_keyboard_shape"
 *   | "set_amount"
 *   | "set_feedback"
 *   | "set_amp_mod_sensitivity"
 *   | "pick_classic"
 *   | "classic_pictures"
 *   | "add_operator"
 *   | "remove_operator"
 *   | "reset_operator"
 *   | "clone_operator"
 *   | "set_envelope"
 *   | "set_envelope_level_decibels"
 *   | "step_envelope_level"
 *   | "connect"
 *   | "disconnect"
 *   | "toggle_carrier"
 *   | "show_side"
 *   | "set_quality"
 *   | "set_polyphony"
 *   | "set_cutoff_on"
 *   | "set_computer_keys"
 *   | "settings_to_defaults"
 *   | "computer_key"
 *   | "set_cutoff"
 *   | "set_glide"
 *   | "set_glide_time"
 *   | "set_split_point"
 *   | "set_chorus"
 *   | "set_spread"
 *   | "set_spread_percent"
 *   | "start_a_new_patch"
 *   | "set_volume"
 *   | "set_volume_decibels"
 *   | "set_reverb"
 *   | "set_reverb_decibels"
 *   | "set_reverb_width"
 *   | "set_reverb_width_percent"
 *   | "set_performance"
 *   | "set_tuning_in_hertz"
 *   | "point_the_mod_wheel"
 *   | "switch_the_pitch_wheel"
 *   | "set_lfo"
 *   | "set_lfo_shape"
 *   | "set_lfo_sync"
 *   | "set_osc_key_sync"
 *   | "set_pitch_envelope"
 *   | "set_pitch_envelope_all_ops"
 *   | "set_envelopes_linked"
 *   | "set_keyboard_scaling_linked"
 *   | "save_patch"
 *   | "load_patch"
 *   | "banks_listed"
 *   | "bank_patches"
 *   | "show_bank"
 *   | "patch_in_the_way"
 *   | "rename_patch_in_hand"
 *   | "delete_patch_in_hand"
 *   | "create_bank"
 *   | "rename_bank"
 *   | "delete_bank"
 *   | "arrange_patches"
 *   | "choose_import_source"
 *   | "import_banks"
 *   | "devices_available"
 *   | "start_playing"
 *   | "stop_playing"
 *   | "settings_not_used"} Command
 */

/**
 * One of an operator's two waveform switches, as `set_switch` reads it. Held to the instrument's
 * `Switch` by `the_page_names_switches_and_sides_as_the_commands_read_them`.
 * @typedef {"invert" | "reverse"} WaveformSwitch
 */

/**
 * A side of the keyboard scaling break point, as `set_keyboard_depth` and `set_keyboard_shape` read
 * it. Held to the instrument's `BreakSide` by the same test.
 * @typedef {"below" | "above"} BreakSide
 */

/**
 * @typedef {object} Mark
 * @property {number} at Where along the band's travel, from 0 to 1.
 * @property {"plain" | "strong" | "home"} strength
 */

/**
 * The shape of a band: how many stops it has, whether it wraps, where it opens and its marks.
 * @typedef {object} Shape
 * @property {number} stops Zero for a band that does not step.
 * @property {boolean} wraps
 * @property {number} home
 * @property {Mark[]} marks
 */

/**
 * @typedef {object} Gestures
 * @property {number} sweep Pixels of vertical movement across the whole travel.
 * @property {number} finer_with_shift
 * @property {number} wheel_fraction Share of the travel one wheel notch moves.
 */

/**
 * @typedef {object} Pitch
 * @property {number[]} steps
 * @property {number} fine_lowest
 * @property {number} fine_span
 * @property {number} detune_cents
 * @property {number} fixed_hundredths
 * @property {number} fixed_lowest
 * @property {number} fixed_highest
 * @property {number} fixed_opens_at
 */

/**
 * @typedef {object} PitchBands
 * @property {number} step
 * @property {number} coarse_at
 * @property {number} fine
 * @property {number} fine_at
 * @property {number} cents
 * @property {number} detune_at
 */

/**
 * @typedef {object} KeyboardScaling
 * @property {number} break_key
 * @property {string} break_reads
 * @property {number} left_depth
 * @property {number} right_depth
 * @property {number} left_shape
 * @property {number} right_shape
 * @property {boolean} changes_nothing
 * @property {boolean} asks_to_rise_with_no_room
 */

/**
 * @typedef {object} Operator
 * @property {number} which Counted from 1.
 * @property {boolean} carrier
 * @property {boolean} modulates Whether it modulates another operator present in the patch.
 * @property {number} level
 * @property {string} level_reads
 * @property {number} amount
 * @property {number} feedback
 * @property {number} amp_mod_sensitivity
 * @property {number[]} controls The four waveform controls, in the engine's order.
 * @property {boolean} inverted
 * @property {boolean} reversed
 * @property {number[]} envelope Four rates, then four levels.
 * @property {string[]} envelope_level_reads
 * @property {number | null} ratio
 * @property {number | null} fixed_cycles
 * @property {number | null} fixed_at
 * @property {number} rate_scaling
 * @property {number} detune
 * @property {boolean} detune_does_nothing
 * @property {KeyboardScaling} keyboard
 * @property {number} velocity
 * @property {PitchBands} pitch_bands
 */

/**
 * One of the LFO's dials.
 * @typedef {object} LfoDial
 * @property {number} setting
 * @property {number} top
 * @property {number} opens_at
 */

/**
 * @typedef {object} Lfo
 * @property {LfoDial[]} dials Rate, delay, pitch depth, pitch sensitivity and amplitude depth.
 * @property {number} shape
 * @property {boolean} sync
 * @property {boolean} pitch_idle
 * @property {boolean} sensitivity_idle
 * @property {boolean} level_idle
 * @property {boolean} amp_idle
 */

/**
 * One of the pitch envelope's dials.
 * @typedef {object} PitchEnvelopeDial
 * @property {number} setting
 * @property {number} opens_at
 */

/**
 * @typedef {object} PitchEnvelope
 * @property {PitchEnvelopeDial[]} dials Four rates, then four levels.
 * @property {number} top
 * @property {number} resting
 * @property {boolean} all_ops
 * @property {string} drawing
 */

/**
 * One glide time on offer.
 * @typedef {object} GlideTime
 * @property {string} name
 * @property {number} seconds
 */

/**
 * One polyphony choice.
 * @typedef {object} Voices
 * @property {string} name
 * @property {number} voices
 */

/**
 * One chorus setting.
 * @typedef {object} Chorus
 * @property {string} name
 * @property {string} explains Its hover text.
 */

/**
 * The Modulation or Feedback dial's range from 0.
 * @typedef {object} AmountRange
 * @property {number} most
 * @property {number} opens_at
 * @property {number} places How many decimal places its reading shows.
 */

/**
 * What never changes while the instrument runs: the ranges, steps and names the operator panels
 * are built from, and the lists of choices the rest of the screen offers, asked for once as the
 * page opens.
 * @typedef {object} Constants
 * @property {Gestures} gestures
 * @property {Shape[]} bands The pitch control's coarse, fine and detune bands, then the fixed one.
 * @property {Pitch} pitch
 * @property {AmountRange} modulation
 * @property {AmountRange} feedback
 * @property {number} amp_mod_sensitivity_top
 * @property {number} rate_scaling_top
 * @property {string[]} keyboard_shapes
 * @property {number} keyboard_depth_top
 * @property {number} keyboard_lowest
 * @property {number} keyboard_highest
 * @property {string[]} key_names Every MIDI note's name, from 0.
 * @property {number} detune_furthest
 * @property {number} velocity_top
 * @property {number[]} opens_at
 * @property {number[]} shape_steps
 * @property {number[]} shape_tops
 * @property {string[]} split_points
 * @property {string[]} glide_modes
 * @property {GlideTime[]} glide_times
 * @property {Chorus[]} choruses
 * @property {Voices[]} note_counts
 * @property {string[]} lfo_shapes
 * @property {string[]} qualities
 * @property {number[]} quality_factors
 * @property {string[]} quality_explains
 * @property {string[]} cutoff_curves
 * @property {number} cutoff_least_threshold
 * @property {number} cutoff_most_threshold
 * @property {number} cutoff_least_release
 * @property {number} cutoff_most_release
 * @property {number} cutoff_least_hold
 * @property {number} cutoff_most_hold
 * @property {number} cutoff_fall_per_hold How far the level Note cutoff reads may fall over one
 *   hold time, in dB.
 */

/**
 * One of the Performance group's dials.
 * @typedef {object} PerformDial
 * @property {number} setting
 * @property {number} lowest
 * @property {number} highest
 * @property {number} opens_at
 */

/**
 * One of the mod wheel's destinations.
 * @typedef {object} Destination
 * @property {string} name
 * @property {boolean} pointed_at
 * @property {boolean} idle
 */

/**
 * @typedef {object} Perform
 * @property {PerformDial[]} dials
 * @property {string} tune_reads
 * @property {string} tune_hertz
 * @property {Destination[]} destinations
 * @property {boolean} bend_on
 * @property {boolean} bend_range_idle
 * @property {boolean} bend_step_idle
 * @property {boolean} mod_idle
 */

/**
 * @typedef {object} Cutoff
 * @property {boolean} on
 * @property {number} threshold
 * @property {boolean} mask
 * @property {number} masking_threshold
 * @property {number} release
 * @property {number} hold
 * @property {number} curve
 */

/**
 * One row of a patch list: the name it shows, and the file it stands for, which is what the page
 * sends back when the row is pressed.
 * @typedef {object} Row
 * @property {string} name
 * @property {string} file
 */

/**
 * One split's patch list, and what that split holds.
 * @typedef {object} SplitList
 * @property {string} named
 * @property {number | null} row
 * @property {boolean} edited
 * @property {boolean} live
 * @property {string} bank
 * @property {Row[] | null} sent Null where the list is unchanged since the last view.
 * @property {string | null} unreadable Why the list's bank could not be read.
 */

/**
 * Both splits' patch lists, by split.
 * @typedef {object} SplitLists
 * @property {SplitList} lower
 * @property {SplitList} upper
 */

/**
 * The whole screen, as every command answers.
 * @typedef {object} View
 * @property {number} selected The operator being edited, counted from 1.
 * @property {number} how_many
 * @property {boolean} room_for_another
 * @property {string} algorithm The routing drawing, as SVG.
 * @property {boolean[]} picked
 * @property {boolean} can_clone
 * @property {Operator[]} operators
 * @property {string} waveform
 * @property {string} envelope
 * @property {string} keyboard_drawing
 * @property {boolean} envelopes_linked
 * @property {boolean} keyboard_scaling_linked
 * @property {number} polyphony
 * @property {number} split_point
 * @property {number} glide
 * @property {number} glide_time
 * @property {number} chorus
 * @property {number} spread
 * @property {string} spread_reads
 * @property {boolean} glide_idle
 * @property {number} note_counts_open_at
 * @property {number} volume
 * @property {string} volume_reads
 * @property {number} volume_opens_at
 * @property {number} reverb
 * @property {string} reverb_reads
 * @property {number} reverb_size
 * @property {boolean} reverb_idle
 * @property {number} reverb_width
 * @property {string} reverb_width_reads
 * @property {number} transpose
 * @property {string} transpose_reads
 * @property {number} transpose_furthest
 * @property {boolean} osc_key_sync
 * @property {Lfo} lfo
 * @property {Perform} perform
 * @property {PitchEnvelope} pitch_envelope
 * @property {string} rate
 * @property {number} quality
 * @property {boolean} computer_keys
 * @property {Cutoff} cutoff
 * @property {string | null} chose_output
 * @property {string | null} chose_keyboard
 * @property {boolean} playing
 * @property {SplitLists} splits
 * @property {"lower" | "upper"} editing The split whose patch the panels show. Its part of `splits`
 *   is the patch being edited.
 * @property {string} name_in_hand
 * @property {string} bank_in_hand
 * @property {boolean} can_rename_or_delete
 * @property {string | null} message A problem to show where the action was taken.
 */

/**
 * The grid the screen is drawn on, and what this run was started to do.
 * @typedef {object} Grid
 * @property {number} factor
 * @property {number} tile
 * @property {number} padding
 * @property {boolean} measuring
 * @property {boolean} reporting
 * @property {string} pressing
 * @property {string | null} trouble
 */

/**
 * One bank: how many patches it holds, null where its folder could not be read, and why Delete
 * bank would not delete it, null where it would.
 * @typedef {object} Bank
 * @property {string} name
 * @property {number | null} patches
 * @property {string | null} refused
 */

/**
 * @typedef {object} Banks
 * @property {Bank[]} banks
 * @property {string | null} trouble
 */

/**
 * @typedef {object} Patches
 * @property {Row[]} rows
 * @property {string | null} unreadable Why the bank could not be read, where it could not.
 */

/**
 * The whole screen, and the bank a bank manager action left in place, as `create_bank`,
 * `rename_bank` and `import_banks` answer. The bank is named as the instrument stored it, which is
 * not always as it was typed; it is null where the action was refused or left no bank.
 * @typedef {object} BankNamed
 * @property {View} view
 * @property {string | null} bank
 */

/**
 * Whether a save may replace a patch of the same name, as `save_patch` reads it: `"replacing"` once
 * the player has chosen Replace, `"new"` before. Held to the instrument's `Saving` by
 * `the_page_names_a_save_as_save_patch_reads_it`.
 * @typedef {"new" | "replacing"} Saving
 */

/**
 * A run driving the screen stopped waiting for the instrument's answers after this step.
 * @typedef {object} Unanswered
 * @property {string} unanswered
 */

/**
 * A run driving the screen could not take this step, and what it could not find.
 * @typedef {object} Failed
 * @property {string} failed
 */

/**
 * Why a run driving the screen stopped short of its last step, as `drawn` reads it. Held to the
 * instrument's `Stopped` by `the_page_names_a_stopped_run_as_drawn_reads_it`.
 * @typedef {Unanswered | Failed} Stopped
 */

/**
 * The devices the machine offers, as `devices_available` answers.
 * @typedef {object} Available
 * @property {string[]} outputs
 * @property {string[]} keyboards
 * @property {number | null} output_at The remembered output's place, or null where it is absent.
 * @property {number | null} output_start The place the output list starts on.
 * @property {number | null} keyboard_at
 * @property {number | null} keyboard_start
 */

/**
 * What a dial is called, its hover text, and the family whose colour it wears.
 * @typedef {object} Label
 * @property {string} name
 * @property {string} explains Where it states a range the instrument holds, a getter that reads the
 *   range when the text is shown, so the two cannot disagree.
 * @property {"push" | "loud" | "speed" | "shape"} family
 */

/**
 * One ring of a dial: where it sits, what it reads, and what each gesture on it sends.
 * @typedef {object} Band
 * @property {number | Shape} shape A place in the view's `bands`, or a shape of the page's own.
 * @property {() => number} at Where the ring sits along its travel, from 0 to 1.
 * @property {() => number} value
 * @property {(value: number) => string} [shown] What its reading box shows; absent on a ring
 *   with no reading of its own.
 * @property {(text: string) => number | null} [parse] A typed reading as a value, or null.
 * @property {number} fillsFrom Where its fill starts, as a place along the travel.
 * @property {string} title
 * @property {(from: number, fromValue: number, pixels: number, shift: boolean) => Sent} dragged
 * @property {(at: number, notches: number, shift: boolean) => Sent} rolled
 * @property {(asked: number) => Sent} typed
 * @property {(position: number) => Sent} typedPosition
 */

/**
 * What a control sends: the command's answer, settled once the instrument has answered and the
 * screen is redrawn. A command never fails it, since it shows its own problem where the action was
 * taken, so a control that only sends need not wait for it.
 * @typedef {Promise<unknown>} Sent
 */

/**
 * One ring as drawn: its band and the SVG elements that show it.
 * @typedef {object} Ring
 * @property {Band} band
 * @property {Shape} shape
 * @property {number} radius
 * @property {SVGPathElement | null} fill
 * @property {SVGCircleElement | null} knob
 * @property {SVGPathElement | null} moving
 * @property {SVGPathElement} halo
 */

/**
 * A dial on the screen, kept so that it can be painted in place.
 * @typedef {object} DialOnScreen
 * @property {Ring[]} drawn
 * @property {(HTMLInputElement | null)[]} boxes One reading box per ring, or null.
 * @property {Band[]} bands
 * @property {SVGSVGElement} svg
 * @property {HTMLElement} label
 * @property {SVGCircleElement} disk
 */

/**
 * One row of a measurement of the screen, as `crates/ui/src/run/layout.rs` reads it.
 * @typedef {object} Measured
 * @property {string} kind
 * @property {string} name
 * @property {string} label
 * @property {string} within
 * @property {number} x
 * @property {number} y
 * @property {number} wide
 * @property {number} high
 * @property {number} text_wide
 * @property {number} text_high
 * @property {number} fits_wide
 * @property {number} fits_high
 */

export {};
