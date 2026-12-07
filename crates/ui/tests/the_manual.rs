//! The user manual in `docs/manual/`: `CAP.DOCS.MANUAL`, for `ST.LEARN.01`.
//!
//! The manual is a set of pages kept with the source, and `CMP.DOCS` has no crate of its own, so
//! the two checks a machine can make of it live beside the screen it describes. One follows every
//! link and confirms that the page and heading it names exist (criterion 1); the other searches for
//! the project's internal identifiers (criterion 5, in part).
//!
//! It does not check whether every control is described under the screen's name, whether a quoted
//! label matches the screen, or whether a word is an ordinary one (criteria 2 to 5). Those need a
//! person reading beside the running screen.

use std::path::{Path, PathBuf};

/// Where the manual is.
fn manual() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual")
}

/// Every page of the manual, by file name, with its text, in name order.
fn pages() -> Vec<(String, String)> {
    let mut pages: Vec<(String, String)> = std::fs::read_dir(manual())
        .expect("the manual can be read")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "md"))
        .map(|path| {
            (
                path.file_name()
                    .expect("a page has a name")
                    .to_string_lossy()
                    .into_owned(),
                std::fs::read_to_string(&path).expect("a page can be read"),
            )
        })
        .collect();
    pages.sort();
    pages
}

/// Every link a page makes, as the text between the brackets' closing `](` and its `)`.
fn links_in(text: &str) -> Vec<String> {
    text.match_indices("](")
        .filter_map(|(at, _)| {
            let rest = &text[at + 2..];
            rest.find(')').map(|end| rest[..end].to_owned())
        })
        .collect()
}

/// The anchor a heading is reached by, as Markdown renderers make it: lower case, with every
/// character that is not a letter, a digit, a space, a hyphen or an underscore dropped, and each
/// space a hyphen.
fn anchor_of(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|kind| kind.is_alphanumeric() || matches!(kind, ' ' | '-' | '_'))
        .map(|kind| if kind == ' ' { '-' } else { kind })
        .collect()
}

/// The anchors of every heading on a page, outside fenced code.
fn anchors_in(text: &str) -> Vec<String> {
    let mut fenced = false;
    let mut anchors = Vec::new();
    for line in text.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let hashes = line.chars().take_while(|kind| *kind == '#').count();
        if hashes > 0 && line[hashes..].starts_with(' ') {
            anchors.push(anchor_of(line[hashes..].trim()));
        }
    }
    anchors
}

/// `ST.LEARN.01` criterion 1: every link in the contents and in the chapters opens the page and
/// heading it names, and the contents page lists a quick start and links to every chapter.
#[test]
fn every_link_in_the_manual_opens_the_page_and_heading_it_names() {
    let pages = pages();
    let found = |name: &str| pages.iter().find(|(page, _)| page == name);
    let mut broken = Vec::new();
    let mut followed = 0;
    for (page, text) in &pages {
        for link in links_in(text) {
            if link.contains("://") || link.starts_with("mailto:") {
                continue;
            }
            followed += 1;
            let (file, heading) = link.split_once('#').unwrap_or((link.as_str(), ""));
            let target = if file.is_empty() { page.as_str() } else { file };
            match found(target) {
                None => broken.push(format!("{page}: {link} names no page")),
                Some((_, there)) if !heading.is_empty() => {
                    if !anchors_in(there).iter().any(|anchor| anchor == heading) {
                        broken.push(format!("{page}: {link} names no heading on {target}"));
                    }
                }
                Some(_) => {}
            }
        }
    }
    assert!(
        broken.is_empty(),
        "links that lead nowhere:\n{}",
        broken.join("\n")
    );
    assert!(followed > 0, "the manual's links were found and followed");

    let (_, contents) = found("README.md").expect("the manual has a contents page");
    assert!(
        anchors_in(contents)
            .iter()
            .any(|anchor| anchor.contains("quick-start")),
        "the contents page holds a quick start"
    );
    let listed = links_in(contents);
    for (page, _) in pages.iter().filter(|(page, _)| page != "README.md") {
        assert!(
            listed.iter().any(|link| link == page),
            "the contents page does not list the chapter {page}"
        );
    }
}

/// `ST.LEARN.01` criterion 5, in part: the manual uses none of the project's internal reference
/// codes: no component, capability or story identifier, and no work-item number of the form `T-`
/// and four digits. Whether every word is an ordinary one is a person's judgement.
#[test]
fn the_manual_uses_no_reference_codes() {
    let code = |word: &str| {
        let word = word.trim_matches(|kind: char| !kind.is_alphanumeric());
        let parts: Vec<&str> = word.split('.').collect();
        let capitals =
            |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_uppercase());
        let identifier = parts.len() >= 2
            && matches!(parts[0], "CMP" | "CAP" | "ST")
            && parts[1..].iter().all(|part| {
                capitals(part) || (!part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
            });
        let numbered = word.len() == 6
            && word.starts_with("T-")
            && word[2..].chars().all(|c| c.is_ascii_digit());
        identifier || numbered
    };
    let found: Vec<String> = pages()
        .iter()
        .flat_map(|(page, text)| {
            text.split_whitespace()
                .filter(|word| code(word))
                .map(|word| format!("{page}: {word}"))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        found.is_empty(),
        "reference codes in the manual:\n{}",
        found.join("\n")
    );
}
