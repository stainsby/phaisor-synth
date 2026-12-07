//! Reading the page's markup and stylesheets, which neither `ESLint` nor the type check reads: as
//! much of HTML and CSS as the page is written in, read as a browser reads it.

use super::without_comments;

/// One element's opening tag: its name, in lower case, and its attributes in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub attributes: Vec<(String, String)>,
}

impl Tag {
    /// One attribute's value, or `None` where the tag does not carry it. An attribute written
    /// without a value, such as `hidden`, has the empty string.
    pub fn get(&self, attribute: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(name, _)| name == attribute)
            .map(|(_, value)| value.as_str())
    }

    /// Whether `class` is one of the element's classes.
    pub fn has_class(&self, class: &str) -> bool {
        self.get("class")
            .is_some_and(|classes| classes.split_whitespace().any(|one| one == class))
    }
}

/// What markup is made of, in the order written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// An element's opening tag, or the whole of an element that has no closing tag.
    Opens(Tag),
    /// A closing tag, by the element's name in lower case.
    Closes(String),
    /// The text between two tags, as written: a character reference such as `&mdash;` is left as
    /// it is.
    Text(String),
}

/// The pieces of some markup, with its comments and its document type left out.
///
/// A tag may run over several lines, and an attribute's value may be in either quotes or none.
/// What is inside a `<script>` or `<style>` element is read as markup; the page holds neither
/// inline.
pub fn pieces(markup: &str) -> Vec<Piece> {
    let markup = without_comments(markup, "<!--", "-->");
    let mut pieces = Vec::new();
    let mut rest = markup.as_str();
    while let Some(at) = rest.find('<') {
        if at > 0 {
            pieces.push(Piece::Text(rest[..at].to_owned()));
        }
        rest = &rest[at + 1..];
        if let Some(closing) = rest.strip_prefix('/') {
            let (name, after) = closing.split_once('>').unwrap_or((closing, ""));
            pieces.push(Piece::Closes(name.trim().to_ascii_lowercase()));
            rest = after;
        } else if rest.starts_with('!') {
            rest = rest.split_once('>').map_or("", |(_, after)| after);
        } else {
            let (tag, after) = opening_tag(rest);
            pieces.push(Piece::Opens(tag));
            rest = after;
        }
    }
    if !rest.is_empty() {
        pieces.push(Piece::Text(rest.to_owned()));
    }
    pieces
}

/// An opening tag read from just after its `<`, and what follows its `>`.
fn opening_tag(from: &str) -> (Tag, &str) {
    let ends_a_name = |c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/');
    let named = from.find(ends_a_name).unwrap_or(from.len());
    let mut tag = Tag {
        name: from[..named].to_ascii_lowercase(),
        attributes: Vec::new(),
    };
    let mut rest = &from[named..];
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if rest.is_empty() {
            return (tag, rest);
        }
        if let Some(after) = rest.strip_prefix('>') {
            return (tag, after);
        }
        let named = rest.find(ends_a_name).unwrap_or(rest.len());
        let name = rest[..named].to_ascii_lowercase();
        rest = rest[named..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            (value, rest) = match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    after[1..].split_once(quote).unwrap_or((&after[1..], ""))
                }
                _ => after.split_at(
                    after
                        .find(|c: char| c.is_whitespace() || c == '>')
                        .unwrap_or(after.len()),
                ),
            };
        }
        tag.attributes.push((name, value.to_owned()));
    }
}

/// Every opening tag in some markup, in order.
pub fn tags(markup: &str) -> Vec<Tag> {
    pieces(markup)
        .into_iter()
        .filter_map(|piece| match piece {
            Piece::Opens(tag) => Some(tag),
            Piece::Closes(_) | Piece::Text(_) => None,
        })
        .collect()
}

/// The pieces inside the first element named `name`, between its opening and closing tags, or
/// `None` where there is no such element.
pub fn inside(markup: &str, name: &str) -> Option<Vec<Piece>> {
    let pieces = pieces(markup);
    let opens = pieces
        .iter()
        .position(|piece| matches!(piece, Piece::Opens(tag) if tag.name == name))?;
    let mut depth = 0_usize;
    for (at, piece) in pieces.iter().enumerate().skip(opens + 1) {
        match piece {
            Piece::Opens(tag) if tag.name == name => depth += 1,
            Piece::Closes(closed) if closed == name => {
                if depth == 0 {
                    return Some(pieces[opens + 1..at].to_vec());
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

/// One rule of a stylesheet: its selector, and its declarations in the order written, each with
/// its whitespace collapsed to single spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub selector: String,
    pub declarations: Vec<String>,
}

/// Every rule in a stylesheet, in order, with its comments left out.
///
/// A rule inside a block of rules, such as `@media`'s, is read as a rule of its own; an at-rule
/// whose block holds declarations, such as `@font-face`, is a rule whose selector is the at-rule.
/// A brace or semicolon inside a quoted string is part of the string.
pub fn rules(stylesheet: &str) -> Vec<Rule> {
    let mut found = Vec::new();
    rules_in(&without_comments(stylesheet, "/*", "*/"), &mut found);
    found
}

fn rules_in(text: &str, found: &mut Vec<Rule>) {
    let mut rest = text;
    while let Some(opens) = outside_strings(rest)
        .find(|&(_, c)| c == '{')
        .map(|(at, _)| at)
    {
        let mut depth = 0_usize;
        let closes = outside_strings(&rest[opens..])
            .find(|&(_, c)| {
                match c {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                depth == 0
            })
            .map_or(rest.len(), |(at, _)| opens + at);
        // A statement such as `@import …;` ends before the selector begins.
        let prelude = rest[..opens].rsplit(';').next().unwrap_or_default();
        let block = &rest[opens + 1..closes.min(rest.len())];
        if outside_strings(block).any(|(_, c)| c == '{') {
            rules_in(block, found);
        } else {
            let mut declarations = Vec::new();
            let mut from = 0;
            for (at, _) in outside_strings(block).filter(|&(_, c)| c == ';') {
                declarations.push(collapsed(&block[from..at]));
                from = at + 1;
            }
            declarations.push(collapsed(&block[from..]));
            declarations.retain(|one| !one.is_empty());
            found.push(Rule {
                selector: collapsed(prelude),
                declarations,
            });
        }
        rest = rest.get(closes + 1..).unwrap_or_default();
    }
}

/// Each character of `text` that is not inside a quoted string, with where it is.
fn outside_strings(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut quoted: Option<char> = None;
    let mut escaped = false;
    text.char_indices().filter(move |&(_, c)| {
        let inside = quoted.is_some();
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if quoted == Some(c) {
            quoted = None;
        } else if quoted.is_none() && matches!(c, '"' | '\'') {
            quoted = Some(c);
        }
        !inside && quoted.is_none()
    })
}

/// Some text with each run of whitespace made one space, and none at either end.
fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
