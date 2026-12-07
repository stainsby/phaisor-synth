//! What can be checked of the page's markup and stylesheets without a browser: that the page loads
//! its one module and every stylesheet, that the status bar holds its three readings and nothing
//! else, and that no style rule is written twice.
//!
//! The page's modules are checked by `npm --prefix crates/ui run check`: `ESLint`, with the page's
//! own rules in `crates/ui/eslint-rules/`, and TypeScript's type checker. Between them they report
//! a module that does not parse, an import of a file that is not there or is outside the page's
//! folder, and a module that nothing reached from `js/main.js` imports. Neither reads HTML or CSS,
//! so these tests do.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use common::page::{self, Piece};

/// The page, as the program ships it.
fn the_page() -> String {
    std::fs::read_to_string(common::page_folder().join("index.html"))
        .expect("the page must be readable")
}

/// The page holds no script of its own and loads exactly one, its entry module. The policy allows
/// no inline script (`script-src 'self'`), so a script written into the page would be refused.
#[test]
fn the_page_loads_one_module_and_holds_no_script() {
    let page = the_page();
    let scripts: Vec<Vec<(String, String)>> = page::tags(&page)
        .into_iter()
        .filter(|tag| tag.name == "script")
        .map(|tag| {
            let mut attributes = tag.attributes;
            attributes.sort();
            attributes
        })
        .collect();
    let entry = vec![
        ("src".to_owned(), "js/main.js".to_owned()),
        ("type".to_owned(), "module".to_owned()),
    ];
    assert_eq!(
        scripts,
        [entry],
        "the page must load its script as the one module `js/main.js`, and hold none of its own"
    );
    let written = page::inside(&page, "script").expect("the entry module's tag must be closed");
    assert!(
        written
            .iter()
            .all(|piece| matches!(piece, Piece::Text(text) if text.trim().is_empty())),
        "the entry module's tag must be empty: a module with a `src` runs nothing written inside it"
    );
}

/// Every stylesheet the page links exists, and every stylesheet in its folder is linked.
#[test]
fn every_stylesheet_is_linked_and_every_link_is_there() {
    let folder = common::page_folder();
    let linked: BTreeSet<PathBuf> = page::tags(&the_page())
        .iter()
        .filter(|tag| tag.name == "link" && tag.get("rel") == Some("stylesheet"))
        .filter_map(|tag| tag.get("href"))
        .map(|href| folder.join(href))
        .collect();
    for sheet in &linked {
        assert!(
            sheet.is_file(),
            "the page links {}, which does not exist",
            sheet.display()
        );
    }
    let present: BTreeSet<PathBuf> = common::files_under(&folder, |path| {
        path.extension().is_some_and(|it| it == "css")
    })
    .into_iter()
    .collect();
    assert!(
        !present.is_empty(),
        "the page's folder holds no stylesheets, so it is not where the page is"
    );
    let unlinked: Vec<_> = present.difference(&linked).collect();
    assert!(
        unlinked.is_empty(),
        "these stylesheets are in the page's folder and the page does not link them: {unlinked:?}"
    );
}

/// The status bar holds In, Out and Sample rate, each with its reading, and nothing else: no
/// messages, confirmations, reports or errors. A problem is shown where the action was taken.
///
/// Its elements are the three labels, the three readings and the group holding them, and every
/// word in it is a label's or a reading's.
#[test]
fn the_status_bar_holds_three_readings() {
    /// The ids of the readings, which the page fills in.
    const READINGS: [&str; 3] = ["in-reads", "out-reads", "rate"];

    let bar = page::inside(&the_page(), "footer").expect("the page must have a status bar");
    let mut named: Vec<&str> = bar
        .iter()
        .filter_map(|piece| match piece {
            Piece::Opens(tag) => tag.get("id"),
            Piece::Closes(_) | Piece::Text(_) => None,
        })
        .collect();
    named.sort_unstable();
    assert_eq!(
        named,
        ["connections", "in-reads", "out-reads", "rate"],
        "the status bar must hold the three readings and nothing else"
    );
    let labels: Vec<&str> = bar
        .windows(2)
        .filter_map(|pair| match pair {
            [Piece::Opens(tag), Piece::Text(text)] if tag.has_class("what") => Some(text.trim()),
            _ => None,
        })
        .collect();
    assert_eq!(
        labels,
        ["In:", "Out:", "Sample rate:"],
        "the status bar's labels must be the three readings' and no others"
    );
    for (at, piece) in bar.iter().enumerate() {
        let Piece::Text(text) = piece else {
            continue;
        };
        let held_by = at.checked_sub(1).and_then(|before| match &bar[before] {
            Piece::Opens(tag) => Some(tag),
            Piece::Closes(_) | Piece::Text(_) => None,
        });
        let a_label_or_a_reading = held_by.is_some_and(|tag| {
            tag.has_class("what") || tag.get("id").is_some_and(|id| READINGS.contains(&id))
        });
        assert!(
            text.trim().is_empty() || a_label_or_a_reading,
            "the status bar says {:?}, which is neither a reading nor its label",
            text.trim()
        );
    }
}

/// The page has no element for messages: a problem is shown where the action was taken.
#[test]
fn the_page_has_no_message_area() {
    let message_areas: Vec<page::Tag> = page::tags(&the_page())
        .into_iter()
        .filter(|tag| tag.get("id") == Some("message"))
        .collect();
    assert!(
        message_areas.is_empty(),
        "the page has an element called message again: {message_areas:?}"
    );
}

/// No rule in the stylesheets is written twice under two different selectors.
///
/// A rule written out twice drifts: the copies go out of step, so one control is styled two ways
/// and a copy can be left that never applies.
///
/// It asserts a shape, not a named list of rules, since a list would pass the day a new duplicate
/// appeared: any body of three or more declarations appearing under two selectors, in one
/// stylesheet or across two, is reported.
///
/// Three, because below that the same declarations recur without meaning anything: `fill: none;
/// stroke: none` on two unrelated marks is not a rule written twice. Measured 2026-12-02: at three
/// the stylesheets have 146 such bodies and none is repeated.
///
/// It cannot see two rules that say the same thing in different words (`padding: 4px` against
/// `padding: 4px 4px 4px 4px`), or a rule duplicated between a stylesheet and an element's own
/// attributes.
#[test]
fn no_rule_of_the_screen_is_written_twice() {
    /// Below this many declarations, a repeated body is coincidence rather than a copy.
    const ENOUGH_TO_BE_A_RULE: usize = 3;

    let folder = common::page_folder();
    let mut under: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for (sheet, styles) in common::page_files(&["css"]) {
        let sheet = sheet
            .strip_prefix(&folder)
            .unwrap_or(&sheet)
            .display()
            .to_string();
        for rule in page::rules(&styles) {
            if rule.declarations.len() < ENOUGH_TO_BE_A_RULE {
                continue;
            }
            let mut declarations = rule.declarations;
            declarations.sort();
            under
                .entry(declarations)
                .or_default()
                .push(format!("{} in {sheet}", rule.selector));
        }
    }

    let twice: Vec<String> = under
        .iter()
        .filter(|(_, selectors)| selectors.len() > 1)
        .map(|(declarations, selectors)| {
            format!(
                "{} declarations are written under {} selectors — {} — beginning `{}`",
                declarations.len(),
                selectors.len(),
                selectors.join(", "),
                declarations[0]
            )
        })
        .collect();

    println!(
        "{} rule bodies of {ENOUGH_TO_BE_A_RULE} or more declarations were compared",
        under.len()
    );
    assert!(
        twice.is_empty(),
        "the same rule is written more than once, so a change to one copy will not reach the \
         other:\n  {}",
        twice.join("\n  ")
    );
}
