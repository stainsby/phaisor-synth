//! Turning a voice name into a file name: `CAP.PATCH.NAME`.
//!
//! A DX7 voice name is ten characters chosen by its author, and nothing stopped an author using a
//! slash, a full stop, or nothing at all. Those names become file names here, where a slash means a
//! directory and a leading full stop hides the file. Getting it wrong writes files nobody can find,
//! or silently loses one patch behind another of the same name, and real banks repeat names.
//!
//! The file name is what a person sees wherever a patch carries no name of its own:
//! `CAP.PATCH.COLLECT` then shows the file's stem. So the rules below keep as much of the author's
//! name as they safely can, rather than reducing it to something merely safe.
//!
//! implements: CAP.PATCH.NAME

use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

/// The file stem for a voice whose author left the name empty.
///
/// Numbered by its position in the bank, so that thirty-two unnamed voices stay thirty-two files
/// rather than collapsing into one.
#[must_use]
pub fn unnamed(voice: usize) -> String {
    format!("sound {voice}")
}

/// A voice name made safe to use as a file name, keeping as much of it as possible.
///
/// The rules, in order:
///
/// - ASCII letters, digits, spaces, hyphens and full stops are kept. Everything else, such as the
///   slashes, colons and control characters a DX7 name may hold, becomes a hyphen, so that the name
///   still reads as itself.
/// - Spaces at either end are removed, and a run of spaces inside becomes one. Names in DX7 banks
///   are padded to ten characters with spaces.
/// - A name that begins with a full stop gains a leading hyphen, because a leading full stop hides
///   a file on this platform, and a patch nobody can see is worse than a renamed one.
/// - A name left empty, or holding only full stops, becomes [`unnamed`].
#[must_use]
pub fn file_stem_for(name: &str, voice: usize) -> String {
    safe_stem(name).unwrap_or_else(|| unnamed(voice))
}

/// The same rules, returning `None` for a name that leaves nothing usable.
///
/// Separate so that the rules have one home: the interface applies the same character rules to a
/// name a person types, and a second copy of them could disagree, so that a patch one wrote the
/// other could not open. Only the substitute for an unusable name differs between the two callers:
/// an imported voice is numbered by its position in the bank, and a typed name becomes untitled.
#[must_use]
pub fn safe_stem(name: &str) -> Option<String> {
    let mut out = String::with_capacity(name.len());
    let mut last_was_space = true; // so that leading spaces are dropped
    for character in name.chars() {
        let kept = if character.is_ascii_alphanumeric() || character == '-' || character == '.' {
            character
        } else if character == ' ' {
            ' '
        } else {
            '-'
        };
        if kept == ' ' {
            if last_was_space {
                continue;
            }
            last_was_space = true;
        } else {
            last_was_space = false;
        }
        out.push(kept);
    }
    let out = out.trim_end().to_owned();

    if out.is_empty() || out.chars().all(|character| character == '.') {
        return None;
    }
    if out.starts_with('.') {
        return Some(format!("-{out}"));
    }
    Some(out)
}

/// A voice's ten name bytes as the DX7's display shows them.
///
/// The DX7's display differs from ASCII in three characters: the backslash shows as ¥, the tilde
/// as →, and the delete character as ←. A byte with its top bit set is read without it, as the DX7
/// reads it: the name field is ten seven-bit characters with a spare top bit.
///
/// Padding is removed from the end: spaces, and zero bytes, which some editors wrote instead of
/// spaces. Any other byte below 32 shows as a space. The DX7's display shows nothing recognisable
/// for those, and kept as they are they would make the saved patch file unreadable, since the file
/// format does not allow them. This is an implementation choice, not part of the specification; a
/// bank with more than four such names is refused as not a voice bank before it reaches here
/// (`importing`).
///
/// implements: CAP.PATCH.NAME
#[must_use]
pub fn as_the_dx7_shows(bytes: &[u8]) -> String {
    let shown: String = bytes
        .iter()
        .map(|byte| match byte & 0x7f {
            0x5c => '¥',
            0x7e => '→',
            0x7f => '←',
            seven if seven < 0x20 && seven != 0 => ' ',
            seven => char::from(seven),
        })
        .collect();
    shown.trim_end_matches([' ', '\0']).replace('\0', " ")
}

/// Whether a slot of a bank holds only a placeholder rather than a voice: its name, once padding is
/// removed, is empty or only hyphens.
///
/// One large collection of DX7 banks holds 3,217 slots named with ten hyphens, which an editor
/// writes into an unused slot, and many with empty names. Importing them would fill a bank with
/// identical patches called `----------`. `ST.PATCH.15` criterion 3.
///
/// implements: CAP.PATCH.NAME
#[must_use]
pub fn is_a_placeholder(bytes: &[u8]) -> bool {
    let shown = as_the_dx7_shows(bytes);
    shown.trim().chars().all(|character| character == '-')
}

/// The same name, made different from every name already taken.
///
/// Banks repeat names, and two patches sharing a file name means the second silently replaces the
/// first. A number is added in brackets, which reads as a copy rather than as part of the name.
///
/// `already` holds the stems in use; this does not add to it, so the caller decides what counts as
/// taken.
#[must_use]
pub fn made_unique(wanted: &str, already: &BTreeSet<String>) -> String {
    if !already.contains(wanted) {
        return wanted.to_owned();
    }
    // The ceiling derives from how many names are taken. At most `already.len()` names are in use,
    // and one of them is `wanted` itself, which is not of this form, so at most `already.len() - 1`
    // of the candidates below can be taken and one of the first `already.len()` is always free.
    // That bounds the loop and is always enough.
    //
    // A fixed ceiling would fail on an import of a directory tree, where a name like `BRASS 1`
    // recurs in many cartridges. Asserted by `a_name_in_two_banks_of_one_import_gives_two_sounds`,
    // which imports seventy of them.
    for copy in 2..=already.len() + 1 {
        let tried = format!("{wanted} ({copy})");
        if !already.contains(&tried) {
            return tried;
        }
    }
    // Unreachable by the counting above. Returning a name rather than failing leaves the caller's
    // own check for an existing file to refuse the patch, which is tested; nothing in this project
    // may panic on a patch it cannot name.
    format!("{wanted} ({})", already.len() + 2)
}
