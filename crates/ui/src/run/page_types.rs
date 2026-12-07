//! The page's declared types are what the instrument sends.
//!
//! The page reads each command's answer through the types `crates/ui/types/page.js` declares, and
//! its type check trusts them: the answer is cast to the declared type, not checked. A field
//! renamed, retyped, added or dropped on this side would leave the page type-correct and wrong.
//!
//! These tests serialise what the instrument sends — the view every command answers with, the
//! constants, the grid, the bank manager's banks and patches, and the devices the machine offers —
//! and compare each, field by field and level by level, with the type `page.js` declares for it. A
//! field sent but not declared, a field declared but not sent, and a value of another type than the
//! one declared each fail.
//!
//! What is compared is what one view holds. A field that is null in it is checked only for being
//! allowed to be null, so the views below are chosen so that between them every field the view can
//! leave null is also sent with a value: one has a problem to show, one holds a patch with a
//! fixed-frequency operator, and one is opened on a patch library, with both lists sent, a patch
//! loaded on each split and both devices named.
//!
//! The other direction is the commands' names and the words their arguments take. The page names
//! every command it calls through the type `Command` that `page.js` declares, which its type check
//! holds every call to, and one test here holds that type to the commands the interface registers.
//! Others hold the words the page sends for a waveform switch, a side of the break point and a
//! save, and the report of a run that stopped short, to what the commands read.
//!
//! implements: nothing; it binds `types/page.js` to the structures `CAP.UI.RUN` sends and the
//! commands it registers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::banks::{BankNamed, BankView, BanksView, PatchesView};
use super::constants::constants;
use super::layout::{ScalingView, Stopped};
use super::operator::Switch;
use super::{COMMANDS, Setting};
use crate::devices::Available;
use crate::keyboard::BreakSide;
use crate::patches::Saving;
use crate::side::Side;

/// One declared object type: each property's name, its declared type, and whether it may be
/// absent.
type Declared = BTreeMap<String, (String, bool)>;

/// Every `@typedef {object}` in `page.js`, by name, with its `@property` lines.
fn declared_types(source: &str) -> BTreeMap<String, Declared> {
    let mut types = BTreeMap::new();
    let mut open: Option<(String, Declared)> = None;
    for raw in source.lines() {
        let raw = raw.trim();
        let line = raw.trim_start_matches("/**").trim_start_matches('*').trim();
        if let Some(rest) = line.strip_prefix("@typedef {object} ") {
            let name = rest.split_whitespace().next().unwrap_or_default();
            open = Some((name.to_owned(), Declared::new()));
        } else if let Some(rest) = line.strip_prefix("@property ")
            && let Some((_, properties)) = open.as_mut()
        {
            let (ty, after) = braced(rest).expect("a property's type is in braces");
            let name = after.split_whitespace().next().unwrap_or_default();
            let optional = name.starts_with('[');
            let name = name.trim_matches(|c| c == '[' || c == ']');
            properties.insert(name.to_owned(), (ty.to_owned(), optional));
        }
        // A typedef ends with the comment that holds it.
        if raw.ends_with("*/")
            && let Some((name, properties)) = open.take()
        {
            types.insert(name, properties);
        }
    }
    types
}

/// The text inside the braces that open `text`, and what follows them.
fn braced(text: &str) -> Option<(&str, &str)> {
    let inner = text.strip_prefix('{')?;
    let mut depth = 1_usize;
    for (at, character) in inner.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((&inner[..at], &inner[at + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

/// A type split at its top-level `|`, outside brackets, parentheses and quotes.
fn alternatives(ty: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut depth = 0_i32;
    let mut quoted = false;
    let mut start = 0;
    for (at, character) in ty.char_indices() {
        match character {
            '"' => quoted = !quoted,
            '(' | '[' | '<' | '{' if !quoted => depth += 1,
            ')' | ']' | '>' | '}' if !quoted => depth -= 1,
            '|' if !quoted && depth == 0 => {
                found.push(ty[start..at].trim());
                start = at + 1;
            }
            _ => {}
        }
    }
    found.push(ty[start..].trim());
    found
}

/// What kind of JSON value a declared type, with no `|` at its top level, describes.
fn kind_of(ty: &str, types: &BTreeMap<String, Declared>) -> Option<&'static str> {
    match ty {
        "number" => Some("number"),
        "string" => Some("string"),
        "boolean" => Some("boolean"),
        _ if ty.starts_with('"') => Some("string"),
        _ if ty.ends_with("[]") => Some("array"),
        _ if types.contains_key(ty) => Some("object"),
        _ => None,
    }
}

/// The kind of a JSON value, in the same words.
const fn kind_of_value(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Check one value against a declared type, saying at `at` what does not agree.
fn check(
    ty: &str,
    value: &Value,
    at: &str,
    types: &BTreeMap<String, Declared>,
    wrong: &mut Vec<String>,
) {
    let ty = ty.trim();
    let ty = ty
        .strip_prefix('(')
        .and_then(|inner| inner.strip_suffix(')'))
        .filter(|inner| alternatives(inner).len() > 1 || !inner.contains('('))
        .unwrap_or(ty);
    let choices = alternatives(ty);
    if value.is_null() {
        if !choices.contains(&"null") {
            wrong.push(format!("{at} is sent as null, which {ty} does not allow"));
        }
        return;
    }
    let sent = kind_of_value(value);
    let fitting: Vec<&str> = choices
        .iter()
        .copied()
        .filter(|choice| kind_of(choice, types) == Some(sent))
        .collect();
    let literals: Vec<&str> = fitting
        .iter()
        .filter_map(|choice| {
            choice
                .strip_prefix('"')
                .and_then(|inner| inner.strip_suffix('"'))
        })
        .collect();
    match (fitting.first(), value) {
        (None, _) => wrong.push(format!(
            "{at} is sent as a {sent}, where page.js declares {ty}"
        )),
        (Some(_), Value::String(text)) if !literals.is_empty() => {
            if !literals.contains(&text.as_str()) && !fitting.contains(&"string") {
                wrong.push(format!(
                    "{at} is sent as {text:?}, which is none of {}",
                    literals.join(", ")
                ));
            }
        }
        (Some(choice), Value::Array(items)) => {
            let element = choice.strip_suffix("[]").unwrap_or(choice);
            for (place, item) in items.iter().enumerate() {
                check(element, item, &format!("{at}[{place}]"), types, wrong);
            }
        }
        (Some(choice), Value::Object(fields)) => {
            let declared = &types[*choice];
            for (name, item) in fields {
                match declared.get(name) {
                    Some((property, _)) => {
                        check(property, item, &format!("{at}.{name}"), types, wrong);
                    }
                    None => wrong.push(format!(
                        "{at}.{name} is sent, and page.js does not declare it in {choice}"
                    )),
                }
            }
            for (name, (_, optional)) in declared {
                if !optional && !fields.contains_key(name) {
                    wrong.push(format!(
                        "{at}.{name} is declared in {choice}, and the instrument does not send it"
                    ));
                }
            }
        }
        (Some(_), _) => {}
    }
}

/// The text of `types/page.js`.
fn page_types() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("types")
            .join("page.js"),
    )
    .expect("the page's types must be readable")
}

/// The words `page.js` declares in the union of quoted words it names `name`, such as `Command`, or
/// `None` where it declares no such type.
///
/// A member that is not a quoted word, such as `string`, is given as written, so that it fails
/// the comparison rather than being passed over.
fn declared_words(source: &str, name: &str) -> Option<Vec<String>> {
    source.split("/**").skip(1).find_map(|comment| {
        let body = comment
            .split("*/")
            .next()?
            .lines()
            .map(|line| line.trim().trim_start_matches('*').trim())
            .collect::<Vec<_>>()
            .join(" ");
        let (ty, after) = braced(body.split_once("@typedef ")?.1)?;
        (after.split_whitespace().next() == Some(name)).then(|| {
            alternatives(ty)
                .into_iter()
                .map(|name| {
                    name.strip_prefix('"')
                        .and_then(|inner| inner.strip_suffix('"'))
                        .unwrap_or(name)
                        .to_owned()
                })
                .collect()
        })
    })
}

/// What does not agree between a value the instrument sends and the type `page.js` declares for
/// it.
fn disagreements(sent: &impl Serialize, declared_as: &str) -> Vec<String> {
    let types = declared_types(&page_types());
    assert!(
        types.contains_key(declared_as),
        "page.js declares no {declared_as}"
    );
    let value = serde_json::to_value(sent).expect("what the instrument sends serialises");
    let mut wrong = Vec::new();
    check(declared_as, &value, declared_as, &types, &mut wrong);
    wrong
}

/// Fail with every disagreement found, one per line.
fn assert_agrees(sent: &impl Serialize, declared_as: &str) {
    let wrong = disagreements(sent, declared_as);
    assert!(
        wrong.is_empty(),
        "types/page.js declares {declared_as} otherwise than the instrument sends it:\n{}",
        wrong.join("\n")
    );
}

/// The view every command answers with, as the page's `View` declares it: on an instrument as it
/// opens, with a problem to show; holding a patch imported from a varied DX7 bank; as it opens with
/// no patch library; and opened on a library, with both patch lists sent, a HOME patch loaded on
/// each split and both devices named.
#[test]
fn the_page_declares_the_view_as_the_instrument_sends_it() {
    let home = phaisor_test_support::Scratch::new("page-types");
    let mut opened = super::test_support::opened_on_my_sounds(&home);
    assert_agrees(&opened.view(Some("a problem".to_owned())), "View");
    let patch = phaisor_patch::dx7::import(&super::test_support::varied_bank(), 1)
        .expect("the varied bank's first patch imports");
    let mut varied = super::test_support::holding(patch);
    assert_agrees(&varied.view(None), "View");
    let mut fresh = Setting::default();
    assert_agrees(&fresh.view(None), "View");

    let library = super::test_support::patch_directory("page-types");
    let mut listing = super::test_support::opened_on(&library);
    // A list names its patches by file, without the extension.
    let first = phaisor_patch::home::built_in()[0]
        .name
        .trim_end_matches(".phaisor");
    for side in [Side::Lower, Side::Upper] {
        listing
            .load_saved(side, first)
            .expect("a HOME patch loads onto each split");
    }
    listing.output = Some("An audio output".to_owned());
    listing.keyboard = Some("A MIDI keyboard".to_owned());
    let view = listing.view(None);
    let (lists, setup) = (&view.lists, &view.setup);
    assert!(
        lists.splits.upper.sent.is_some()
            && lists.splits.lower.sent.is_some()
            && lists.splits.upper.row.is_some()
            && lists.splits.lower.row.is_some()
            && setup.chose_output.is_some()
            && setup.chose_keyboard.is_some(),
        "this view must send every list, row and device with a value, or the fields it is here to \
         check are checked only for being allowed to be null"
    );
    assert_agrees(&view, "View");
}

/// The page names exactly the commands the interface registers.
///
/// The page's type check holds every call to a name in `Command`, through whatever function passes
/// the name on, and this holds `Command` to [`COMMANDS`]. A command renamed or removed on either
/// side then fails here or in the type check, rather than only where a screen test happens to call
/// it.
#[test]
fn the_page_names_exactly_the_commands_the_interface_has() {
    let declared =
        declared_words(&page_types(), "Command").expect("page.js declares the type Command");
    let named: BTreeSet<&str> = declared.iter().map(String::as_str).collect();
    let registered: BTreeSet<&str> = COMMANDS.iter().copied().collect();
    let unknown: Vec<&str> = named.difference(&registered).copied().collect();
    let unnamed: Vec<&str> = registered.difference(&named).copied().collect();
    assert!(
        unknown.is_empty() && unnamed.is_empty(),
        "the page's Command names {unknown:?}, which the interface does not register, and leaves \
         out {unnamed:?}, which it does"
    );
}

/// Fail unless the values read from what a type declares are every value in `every`, each once.
fn assert_each_read_once<T: PartialEq + std::fmt::Debug>(
    declared_as: &str,
    declared: &[String],
    read: &[T],
    every: &[T],
) {
    assert!(
        read.len() == every.len() && every.iter().all(|value| read.contains(value)),
        "{declared_as} declares {declared:?}, read as {read:?}, where the instrument reads each of \
         {every:?} once"
    );
}

/// Fail unless each word the union of quoted words `declared_as` declares is read as a value of
/// `T`, and the words together as every value in `every` once.
fn read_as<T: DeserializeOwned + PartialEq + std::fmt::Debug>(declared_as: &str, every: &[T]) {
    let words = declared_words(&page_types(), declared_as)
        .unwrap_or_else(|| panic!("page.js declares the type {declared_as}"));
    let read: Vec<T> = words
        .iter()
        .map(|word| {
            serde_json::from_value(Value::String(word.clone())).unwrap_or_else(|_| {
                panic!("{declared_as} declares \"{word}\", which the instrument does not read")
            })
        })
        .collect();
    assert_each_read_once(declared_as, &words, &read, every);
}

/// The words the page sends for a waveform switch and for a side of the break point are the words
/// `set_switch`, `set_keyboard_depth` and `set_keyboard_shape` read.
///
/// The page's type check holds what it sends to `WaveformSwitch` and `BreakSide`; this holds each
/// word those types declare to a value the command reads it as, and the words together to every
/// value once.
#[test]
fn the_page_names_switches_and_sides_as_the_commands_read_them() {
    read_as("WaveformSwitch", &[Switch::Invert, Switch::Reverse]);
    read_as("BreakSide", &[BreakSide::Left, BreakSide::Right]);
}

/// The words the page sends for whether a save may replace a patch are the words `save_patch`
/// reads, each as its own [`Saving`], so that the page cannot ask for a replacement by a word the
/// instrument reads as a new save, or the other way round.
#[test]
fn the_page_names_a_save_as_save_patch_reads_it() {
    read_as("Saving", &[Saving::New, Saving::Replacing]);
}

/// What the page sends when a run driving the screen stops short is what `drawn` reads: each
/// object type the union `Stopped` names, with its one property given a step, reads as its own
/// [`Stopped`], and an object naming both is refused, so that a report cannot say two things.
#[test]
fn the_page_names_a_stopped_run_as_drawn_reads_it() {
    let source = page_types();
    let types = declared_types(&source);
    let shapes = declared_words(&source, "Stopped").expect("page.js declares the type Stopped");
    let step = "step 1 of 1, press:Save";
    let read: Vec<Stopped> = shapes
        .iter()
        .map(|shape| {
            let properties = types.get(shape).unwrap_or_else(|| {
                panic!("Stopped names {shape}, which page.js does not declare as an object")
            });
            let sent: serde_json::Map<String, Value> = properties
                .keys()
                .map(|name| (name.clone(), Value::String(step.to_owned())))
                .collect();
            serde_json::from_value(Value::Object(sent.clone())).unwrap_or_else(|_| {
                panic!("{shape} declares {sent:?}, which `drawn` does not read")
            })
        })
        .collect();
    assert_each_read_once(
        "Stopped",
        &shapes,
        &read,
        &[
            Stopped::Unanswered(step.to_owned()),
            Stopped::Failed(step.to_owned()),
        ],
    );
    assert!(
        serde_json::from_value::<Stopped>(
            serde_json::json!({ "unanswered": step, "failed": step })
        )
        .is_err(),
        "a run reported as both unanswered and failed must be refused"
    );
}

/// The constants the page asks for once, as `Constants` declares them.
#[test]
fn the_page_declares_the_constants_as_the_instrument_sends_them() {
    assert_agrees(&constants(), "Constants");
}

/// The grid the screen is drawn on, as `Grid` declares it, with a refused factor to report.
#[test]
fn the_page_declares_the_grid_as_the_instrument_sends_it() {
    assert_agrees(
        &ScalingView {
            factor: 1.0,
            tile: 1.0,
            padding: 1.0,
            trouble: Some("refused".to_owned()),
            measuring: false,
            reporting: false,
            pressing: String::new(),
        },
        "Grid",
    );
}

/// The bank manager's banks and one bank's patches, as `Banks` and `Patches` declare them: a bank
/// with a count and nothing in the way of deleting it, and one that could not be read, with no
/// count and why it would not be deleted.
#[test]
fn the_page_declares_the_banks_and_patches_as_the_instrument_sends_them() {
    let mut banks = BanksView::nothing("unreachable");
    banks.banks.push(BankView {
        name: "MY SOUNDS".to_owned(),
        patches: Some(1),
        refused: None,
    });
    banks.banks.push(BankView {
        name: "Locked".to_owned(),
        patches: None,
        refused: Some("unreadable".to_owned()),
    });
    assert_agrees(&banks, "Banks");
    assert_agrees(
        &PatchesView {
            rows: vec![crate::patches::Row {
                name: "A patch".to_owned(),
                file: "a-patch".to_owned(),
            }],
            unreadable: Some("unreadable".to_owned()),
        },
        "Patches",
    );
}

/// What `create_bank`, `rename_bank` and `import_banks` answer, as `BankNamed` declares it: with
/// the bank as it was stored, and with none, as a refused action answers.
#[test]
fn the_page_declares_a_bank_named_as_the_instrument_sends_it() {
    let mut fresh = Setting::default();
    for bank in [Some("Brass - Strings".to_owned()), None] {
        assert_agrees(
            &BankNamed {
                view: fresh.view(None),
                bank,
            },
            "BankNamed",
        );
    }
}

/// The devices the machine offers, as `Available` declares them: once with every place named, and
/// once as a machine with nothing attached, where every place is null.
#[test]
fn the_page_declares_the_devices_as_the_instrument_sends_them() {
    assert_agrees(
        &Available {
            outputs: vec!["An audio output".to_owned()],
            keyboards: vec!["A MIDI keyboard".to_owned()],
            output_at: Some(0),
            output_start: Some(0),
            keyboard_at: Some(0),
            keyboard_start: Some(0),
        },
        "Available",
    );
    assert_agrees(&Available::default(), "Available");
}

/// The comparison finds a field sent but not declared, a field declared but not sent, a value of
/// the wrong kind, and a word outside a closed set, so that a pass above means agreement rather than
/// a comparison that looked at nothing.
#[test]
fn the_comparison_finds_each_kind_of_disagreement() {
    let source = "/**\n * @typedef {object} Inner\n * @property {\"a\" | \"b\"} word\n */\n\
                  /**\n * @typedef {object} Outer\n * @property {number} count\n\
                  * @property {Inner[]} inners\n * @property {string | null} [maybe]\n */\n";
    let types = declared_types(source);
    let mut wrong = Vec::new();
    check(
        "Outer",
        &serde_json::json!({ "count": "three", "inners": [{ "word": "c" }], "extra": 1 }),
        "Outer",
        &types,
        &mut wrong,
    );
    wrong.sort();
    assert_eq!(
        wrong,
        [
            "Outer.count is sent as a string, where page.js declares number",
            "Outer.extra is sent, and page.js does not declare it in Outer",
            "Outer.inners[0].word is sent as \"c\", which is none of a, b",
        ],
        "each planted disagreement is found, and nothing else"
    );
    let mut missing = Vec::new();
    check(
        "Outer",
        &serde_json::json!({ "inners": [] }),
        "Outer",
        &types,
        &mut missing,
    );
    assert_eq!(
        missing,
        ["Outer.count is declared in Outer, and the instrument does not send it"],
        "a declared field the instrument does not send is found; an optional one is not"
    );
}
