//! What the parameter catalogue says can be reached on screen is what the interface offers.
//!
//! `ST.PATCH.03` criterion 12: which settings can be seen and changed on screen is answered by a
//! test from the interface itself rather than by a document maintained by hand.
//!
//! `docs/reference/dx7-parameter-coverage.md` carries five columns for each of the DX7's 155 voice
//! parameters. Three of them (read, heard, saved) rest on a check that flips all 1,024 bits of a
//! packed voice and asks the instrument. The two screen columns (shown, editable) are checked
//! here, in two directions:
//!
//! 1. The count table is arithmetic over the rows above it, not numbers typed in. Every
//!    per-parameter row says how many parameters it covers, through its byte column, and whether
//!    each is reachable. A row changed without its total, or a total without its row, fails here.
//! 2. Every row the catalogue calls reachable is reached by a command the interface registers, and
//!    every command that reaches a catalogued parameter is claimed by a row. The map below joins
//!    the two and is the one hand-written part, but a control added without an entry fails.
//!
//! The registered command list is what the instrument accepts, which is not quite what can be seen:
//! a command could exist with no control drawn for it. That weaker reading is the one checked here;
//! reading controls back out of the running page is not built, and is recorded as a gap in
//! `CMP.UI`. So a row passing here means the instrument accepts a change to that parameter, and
//! screenshots show that it is drawn.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use phaisor_ui::run::COMMANDS;

/// Where the catalogue lives.
fn catalogue() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference/dx7-parameter-coverage.md")
}

/// One row of a per-parameter table.
#[derive(Debug)]
struct Row {
    /// What the catalogue calls it.
    name: String,
    /// How many of the 155 parameters this row stands for.
    covers: usize,
    /// Whether it is shown on screen, and whether it can be changed there.
    shown: bool,
    editable: bool,
}

/// How many parameters a row covers, read from its byte column.
///
/// A row naming particular bits is one parameter; a row naming a run of whole bytes is one per
/// byte, which is how "Envelope rates 1 to 4" is four and the voice name is ten. This is the rule
/// the tables were written to, derived here rather than restated, since a count column could
/// disagree with the bytes beside it.
fn covered_by(bytes: &str) -> usize {
    if bytes.contains("bit") {
        return 1;
    }
    let range = bytes.trim();
    if let Some((first, last)) = range.split_once('\u{2013}') {
        let first: usize = first.trim().parse().expect("a byte number");
        let last: usize = last.trim().parse().expect("a byte number");
        return last - first + 1;
    }
    1
}

/// Whether a cell says the thing is there. `Partial` counts, and carries its own footnote.
fn present(cell: &str) -> bool {
    let cell = cell.trim();
    cell.starts_with("Yes") || cell.starts_with("Partial")
}

/// The rows of one per-parameter table, named by the heading above it.
fn rows_under(text: &str, heading: &str) -> Vec<Row> {
    let from = text
        .find(heading)
        .unwrap_or_else(|| panic!("the catalogue should carry the heading {heading}"));
    let rest = &text[from..];
    let mut rows = Vec::new();
    for line in rest.lines().skip(1) {
        if line.starts_with("##") {
            break;
        }
        if !line.starts_with("| ") || line.starts_with("|---") {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        // Byte, Parameter, Range, Read, Heard, Saved, Shown, Editable.
        if cells.len() != 8 || cells[0] == "Byte, bits" {
            continue;
        }
        rows.push(Row {
            name: cells[1].to_owned(),
            covers: covered_by(cells[0]),
            shown: present(cells[6]),
            editable: present(cells[7]),
        });
    }
    assert!(!rows.is_empty(), "no rows found under {heading}");
    rows
}

/// A number out of a cell like `**16 of 21**` or `**96**`.
fn number_in(cell: &str) -> usize {
    let cleaned: String = cell.replace('*', "");
    let first = cleaned.split_whitespace().next().unwrap_or_default();
    first
        .parse()
        .unwrap_or_else(|_| panic!("expected a number in the cell {cell:?}"))
}

/// One row of the count table, by its label.
fn count_row(text: &str, label: &str) -> (usize, usize) {
    let line = text
        .lines()
        .find(|line| line.starts_with(&format!("| {label} |")))
        .unwrap_or_else(|| panic!("the count table should carry a row for {label}"));
    let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
    // Label, Read, Heard, Saved, Shown, Editable.
    assert_eq!(cells.len(), 6, "the count table has six columns");
    (number_in(cells[4]), number_in(cells[5]))
}

/// The count table is arithmetic over the rows above it, so its totals cannot be retyped by hand
/// out of step with the rows.
#[test]
fn the_screen_counts_are_the_sum_of_the_rows_they_stand_for() {
    /// Six operators, so a per-operator parameter is six of the 155.
    const OPERATORS: usize = 6;

    let text = std::fs::read_to_string(catalogue()).expect("the catalogue can be read");
    let per_operator = rows_under(&text, "### Per operator, six times over");
    let whole = rows_under(&text, "### The whole sound");

    let total = |rows: &[Row], pick: fn(&Row) -> bool| -> usize {
        rows.iter().filter(|r| pick(r)).map(|r| r.covers).sum()
    };
    let all = |rows: &[Row]| -> usize { rows.iter().map(|r| r.covers).sum() };

    // Each table's own size first, so a row lost or gained is caught before anything else.
    assert_eq!(all(&per_operator), 21, "one operator carries 21 settings");
    assert_eq!(all(&whole), 29, "the whole sound carries 29 settings");
    assert_eq!(
        all(&per_operator) * OPERATORS + all(&whole),
        155,
        "the reference instrument's patch is 155 settings"
    );

    let operator_shown = total(&per_operator, |r| r.shown);
    let operator_editable = total(&per_operator, |r| r.editable);
    let whole_shown = total(&whole, |r| r.shown);
    let whole_editable = total(&whole, |r| r.editable);

    let (stated_operator_shown, stated_operator_editable) = count_row(&text, "Per operator");
    assert_eq!(
        (operator_shown, operator_editable),
        (stated_operator_shown, stated_operator_editable),
        "the per-operator counts should be the sum of the per-operator rows, which are \
         {operator_shown} shown and {operator_editable} editable"
    );

    let (stated_six_shown, stated_six_editable) = count_row(&text, "Six operators");
    assert_eq!(
        (operator_shown * OPERATORS, operator_editable * OPERATORS),
        (stated_six_shown, stated_six_editable),
        "six operators is six times one"
    );

    let (stated_whole_shown, stated_whole_editable) = count_row(&text, "The whole sound");
    assert_eq!(
        (whole_shown, whole_editable),
        (stated_whole_shown, stated_whole_editable),
        "the whole-sound counts should be the sum of the whole-sound rows, which are \
         {whole_shown} shown and {whole_editable} editable"
    );

    let (stated_all_shown, stated_all_editable) = count_row(&text, "**All of it**");
    assert_eq!(
        (
            operator_shown * OPERATORS + whole_shown,
            operator_editable * OPERATORS + whole_editable
        ),
        (stated_all_shown, stated_all_editable),
        "the total should be six operators plus the whole sound"
    );
    println!(
        "reachable on screen: {stated_all_shown} of 155 shown, {stated_all_editable} of 155 editable"
    );
}

/// Which catalogue rows each command the interface registers makes reachable.
///
/// The one hand-written part, where the two sides are joined. A command with no entry fails the
/// test below, so a control cannot be added without saying what it reaches; a row the catalogue
/// calls reachable with nothing claiming it fails too.
///
/// An empty list is a real answer, not an omission: many commands set things this instrument has
/// and the DX7 does not, such as the master volume, the reverb and the audio output in use, and
/// those are not in a catalogue of the DX7's 155. They are listed in
/// `COMMANDS_REACHING_NO_DX7_SETTING`.
fn what_each_command_reaches() -> BTreeMap<&'static str, Vec<&'static str>> {
    let mut reaches = commands_reaching_dx7_settings();
    reaches.extend(
        COMMANDS_REACHING_NO_DX7_SETTING
            .iter()
            .map(|&command| (command, vec![])),
    );
    reaches
}

/// The commands that set one or more of the DX7's 155 voice parameters, with the rows each reaches.
fn commands_reaching_dx7_settings() -> BTreeMap<&'static str, Vec<&'static str>> {
    BTreeMap::from([
        // The operator's own settings.
        (
            "set_envelope",
            vec!["Envelope rates 1 to 4", "Envelope levels 1 to 4"],
        ),
        (
            "set_envelope_level_decibels",
            vec!["Envelope levels 1 to 4"],
        ),
        ("step_envelope_level", vec!["Envelope levels 1 to 4"]),
        ("set_rate_scaling", vec!["Keyboard rate scaling"]),
        ("set_velocity", vec!["Key velocity sensitivity"]),
        ("set_detune", vec!["Detune"]),
        (
            "set_keyboard_break",
            vec!["Keyboard level scaling break point"],
        ),
        (
            "set_keyboard_depth",
            vec![
                "Keyboard level scaling left depth",
                "Keyboard level scaling right depth",
            ],
        ),
        (
            "set_keyboard_shape",
            vec![
                "Keyboard level scaling left curve",
                "Keyboard level scaling right curve",
            ],
        ),
        ("set_level", vec!["Output level"]),
        ("set_level_decibels", vec!["Output level"]),
        (
            "set_amp_mod_sensitivity",
            vec!["Amplitude modulation sensitivity"],
        ),
        (
            "set_fixed_cycles",
            vec!["Oscillator mode: follows the note, or fixed"],
        ),
        (
            "set_ratio_mode",
            vec!["Oscillator mode: follows the note, or fixed"],
        ),
        (
            "set_pitch_bands",
            vec!["Coarse frequency", "Fine frequency"],
        ),
        // The whole patch.
        (
            "set_pitch_envelope",
            vec![
                "Pitch envelope rates 1 to 4",
                "Pitch envelope levels 1 to 4",
            ],
        ),
        ("pick_classic", vec!["Algorithm"]),
        ("set_feedback", vec!["Feedback"]),
        (
            "set_lfo",
            vec![
                "LFO speed",
                "LFO delay",
                "LFO pitch modulation depth",
                "LFO amplitude modulation depth",
                "Pitch modulation sensitivity",
            ],
        ),
        ("set_lfo_sync", vec!["LFO sync"]),
        ("set_osc_key_sync", vec!["Oscillator sync"]),
        ("set_lfo_shape", vec!["LFO waveform"]),
        ("set_transpose", vec!["Transpose"]),
        ("save_patch", vec!["Voice name"]),
    ])
}

/// The commands that reach none of the DX7's 155 voice parameters: settings this instrument has
/// and the DX7 does not, and actions that change no setting of a patch at all.
const COMMANDS_REACHING_NO_DX7_SETTING: &[&str] = &[
    // The two All Ops switches: the DX7 has one pitch envelope and no link between envelopes.
    "set_pitch_envelope_all_ops",
    "set_envelopes_linked",
    // The Keyboard scaling group's All Ops switch: no such link on the DX7 either.
    "set_keyboard_scaling_linked",
    "set_control",
    // The waveform switches, Invert and Reverse: the DX7 has no variable waveform to invert.
    "set_switch",
    "set_amount",
    "set_volume",
    "set_volume_decibels",
    "set_reverb",
    "set_reverb_decibels",
    // The DX7 has no reverb, so no reverb width either.
    "set_reverb_width",
    "set_reverb_width_percent",
    // The performance settings are the DX7's own and still in this list, which is not a
    // contradiction. This catalogue counts the 155 parameters a voice carries; pitch bend range
    // and step, mod wheel range and mod wheel assignment are four of the fourteen settings the
    // DX7 keeps outside every voice, and its master tune is a front-panel control with no
    // parameter number at all. Those fourteen are in
    // `docs/reference/dx7-performance-controls.md`, and none of them appears in the coverage
    // catalogue this test reads.
    "set_performance",
    // Concert tuning typed in hertz, which is the first of the settings above set another way.
    "set_tuning_in_hertz",
    // Polyphony widens the DX7's mono/poly setting, and is in this list for the same
    // reason as the row above: the DX7 numbers it 64, among the fourteen it keeps outside every
    // voice, and this catalogue counts the 155 a voice carries.
    "set_polyphony",
    // Glide is the DX7's portamento, its settings 67 to 69, and in this list for the same
    // reason as the two rows above: those are among the fourteen it keeps outside every voice,
    // and this catalogue counts the 155 a voice carries.
    "set_glide",
    "set_glide_time",
    // The split is something the DX7 cannot do at all, having no keyboard zones, so there is
    // no DX7 parameter for this row to name.
    "set_split_point",
    // Nor has the DX7 any chorus; this one follows a different instrument, the Roland Juno-106.
    // There is no DX7 parameter for this row to name and nothing of the DX7's to measure it
    // against.
    "set_chorus",
    // Keyboard spread neither: the DX7's output is mono, so it has no setting that pans a note.
    "set_spread",
    "set_spread_percent",
    "set_quality",
    // The window's scaling factor is nothing the DX7 has and nothing a patch carries. It is a
    // setting of this program's window, listed because every command the interface registers
    // must be accounted for; reaching no DX7 setting is the real answer.
    "set_scaling",
    // Note cutoff is nothing the DX7 has, and not a setting of a patch: it decides how long a
    // released note goes on being rendered, which the DX7 decides by its envelope alone. Both
    // are in this list for that reason.
    "set_cutoff_on",
    "set_cutoff",
    // Playing from the computer keyboard is a way to play, not a setting of a patch.
    "set_computer_keys",
    // Selecting which operators an edit acts on changes no setting of a patch.
    "pick_also",
];

/// Every command that changes a setting says which, and every reachable row has a command.
///
/// Both directions: a control removed would leave a row claiming to be reachable with nothing
/// reaching it, and a control added would arrive with no entry saying what it reaches.
#[test]
fn what_the_interface_accepts_and_what_the_catalogue_claims_agree() {
    let text = std::fs::read_to_string(catalogue()).expect("the catalogue can be read");
    let reaches = what_each_command_reaches();
    let registered: BTreeSet<&str> = COMMANDS.iter().copied().collect();

    // Every registered command is accounted for. Commands that are not settings at all (asking for
    // the current screen, adding and removing operators, selecting a saved patch) are not in the
    // map and are not expected to be; only the ones that set something are.
    let unaccounted: Vec<&str> = registered
        .iter()
        .copied()
        .filter(|name| {
            name.starts_with("set_") || name.starts_with("pick_") || *name == "save_patch"
        })
        .filter(|name| !reaches.contains_key(name))
        .collect();
    assert!(
        unaccounted.is_empty(),
        "the interface registers {unaccounted:?}, and nothing says which of the reference \
         instrument's settings they make reachable. Add an entry to \
         `commands_reaching_dx7_settings`, or, for a setting that instrument does not have, to \
         `COMMANDS_REACHING_NO_DX7_SETTING`."
    );

    // Nothing in the map has gone: a command removed while the catalogue still claims its row is
    // the other direction of the same fault.
    let vanished: Vec<&&str> = reaches
        .keys()
        .filter(|name| !registered.contains(*name))
        .collect();
    assert!(
        vanished.is_empty(),
        "the map claims {vanished:?} are registered and the interface does not register them"
    );

    // Every row the catalogue calls reachable is claimed by some command.
    let claimed: BTreeSet<&str> = reaches.values().flatten().copied().collect();
    let mut unreached = Vec::new();
    for row in rows_under(&text, "### Per operator, six times over")
        .into_iter()
        .chain(rows_under(&text, "### The whole sound"))
    {
        let is_claimed = claimed.contains(row.name.as_str());
        if row.editable && !is_claimed {
            unreached.push(format!(
                "{} is called reachable and nothing reaches it",
                row.name
            ));
        }
        if is_claimed && !row.editable {
            unreached.push(format!(
                "{} is reached by a command and the catalogue does not call it reachable",
                row.name
            ));
        }
    }
    assert!(
        unreached.is_empty(),
        "the catalogue and the interface disagree: {unreached:#?}"
    );
    println!(
        "{} commands set something, covering {} catalogued settings",
        reaches.len(),
        claimed.len()
    );
}
