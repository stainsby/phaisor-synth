//! A file that is not a patch this version can load is refused, naming the file and what is wrong,
//! and never loaded silently wrong.

use phaisor_engine::op::{Detune, Frequency, FrequencyRatio, Tuning};

use super::support::patch_from_text;
use super::{a_patch, at_version, scratch};
use crate::{CONTENTS_VERSION, Error, Patch, load, save};

/// A patch file naming a contents version this version does not read is refused, naming both
/// versions plainly and never loaded silently wrong: the version after the current one, and 18,
/// another number larger than the current one. Neither is called newer, whatever its number.
#[test]
fn a_patch_in_a_format_this_version_does_not_read_is_refused() {
    let directory = scratch("versions");
    let file = directory.join("in another format.phaisor");
    save(&a_patch(), &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");

    for found in [CONTENTS_VERSION + 1, 18] {
        std::fs::write(&file, at_version(&text, found)).expect("the scratch file can be rewritten");
        let refused = load(&file).expect_err(
            "a patch in a format this version does not read must not be loaded: loading part of a \
             sound gives back something that is not the sound that was saved",
        );
        let said = refused.to_string();
        println!("{said}");
        let Error::FormatNotRead { found: named, .. } = refused else {
            panic!("it should name both formats, and said: {said}")
        };
        assert_eq!(named, found);
        assert!(
            said.contains(&format!("is in patch format {found}")),
            "it names the file's format: {said}"
        );
        assert!(
            said.contains("this version of phaisor-synth reads format 1"),
            "it names the format this version reads: {said}"
        );
        assert!(
            !said.contains("newer"),
            "a file in a format this version does not read is never called newer: {said}"
        );
    }
}

/// A file the reader must refuse: what it is, which is also its file name; what it holds; and
/// what its refusal must name as wrong.
struct Rubbish {
    name: &'static str,
    contents: String,
    wrong: &'static str,
}

/// A patch that writes every line the cases in [`one_value_unusable`] change, each away from its
/// default.
fn every_line_written() -> Patch {
    let mut patch = a_patch();
    patch.osc_key_sync = false;
    patch.envelopes_linked = true;
    patch.keyboard_scaling_linked = true;
    patch.operators[0].tuning = Tuning::Ratio {
        ratio: FrequencyRatio::new(2.0).expect("a positive ratio"),
        detune: Detune::new(3).expect("within the range"),
    };
    patch.operators[1].tuning = Tuning::Fixed {
        at: Frequency::new(440.0).expect("a real pitch"),
        detune: Detune::new(-2).expect("within the range"),
    };
    patch
}

/// The files [`rubbish_is_refused_in_plain_words`] gives the reader that are not patches, or hold
/// a contents version no patch has, a ratio or a level no operator can have, or a name that is not
/// text.
fn not_patches() -> Vec<Rubbish> {
    let mut cases = vec![
        Rubbish {
            name: "empty",
            contents: String::new(),
            wrong: "it is empty",
        },
        Rubbish {
            name: "truncated",
            contents: "contents: 1\nmodulates:\n  - [1,\n".to_owned(),
            wrong: "not a valid patch file",
        },
        Rubbish {
            name: "another kind",
            contents: "<html><body>not a patch at all</body></html>".to_owned(),
            wrong: "contents version",
        },
    ];

    // The first operator's ratio and level, found where the writer puts them.
    let whole = crate::format::text_of(&a_patch(), None, None);
    let first = |key: &str| {
        whole
            .lines()
            .find(|line| line.trim_start().starts_with(key))
            .expect("a patch names its operators' ratios and levels")
            .to_owned()
    };
    let (ratio, level) = (first("ratio: "), first("level: "));
    for (name, line, to, wrong) in [
        (
            "right shape, impossible values",
            &ratio,
            "    ratio: -1.0e0",
            "operator 1's ratio",
        ),
        (
            "right shape, a ratio of nought",
            &ratio,
            "    ratio: 0.0e0",
            "operator 1's ratio",
        ),
        (
            "right shape, a level past the loudest",
            &level,
            "    level: 9.9e1",
            "operator 1's level",
        ),
        (
            "right shape, a level below silence",
            &level,
            "    level: -1.0e-3",
            "operator 1's level",
        ),
    ] {
        cases.push(Rubbish {
            name,
            contents: whole.replacen(line.as_str(), to, 1),
            wrong,
        });
    }
    // A patch whose contents version is nought, which no version of the format has carried: it is
    // refused for its version, not read as the current one.
    cases.push(Rubbish {
        name: "a contents version of nought",
        contents: whole.replacen(
            &format!("\ncontents: {CONTENTS_VERSION}\n"),
            "\ncontents: 0\n",
            1,
        ),
        wrong: "contents version",
    });
    // A name that is not text is refused as any other field is, rather than passed over for the
    // file name.
    let named = crate::format::text_of(&a_patch(), Some("Lead"), None);
    assert!(named.contains("\nname: \"Lead\"\n"), "the writer names it");
    cases.push(Rubbish {
        name: "a name that is not text",
        contents: named.replacen("\nname: \"Lead\"\n", "\nname: [Lead]\n", 1),
        wrong: "its name",
    });
    cases
}

/// The files [`rubbish_is_refused_in_plain_words`] gives the reader that are patches, each with
/// one value this instrument cannot use where every other value loads.
fn one_value_unusable() -> Vec<Rubbish> {
    let mut cases = Vec::new();
    let fixture = every_line_written();
    let full = crate::format::text_of(&fixture, None, None);
    assert_eq!(
        patch_from_text(&full, "every line.phaisor").expect("the fixture loads"),
        fixture,
        "the fixture must load, or the cases made from it test nothing"
    );
    for (name, line, to, wrong) in [
        (
            "oscillator key sync neither on nor off",
            "\noscillator key sync: false\n",
            "\noscillator key sync: perhaps\n",
            "its oscillator key sync",
        ),
        (
            "envelopes linked neither on nor off",
            "\nenvelopes linked: true\n",
            "\nenvelopes linked: perhaps\n",
            "its envelopes linked",
        ),
        (
            "keyboard scaling linked neither on nor off",
            "\nkeyboard scaling linked: true\n",
            "\nkeyboard scaling linked: perhaps\n",
            "its keyboard scaling linked",
        ),
        (
            "a detune between steps",
            "\n    detune: 3\n",
            "\n    detune: 3.5\n",
            "operator 1's detune",
        ),
        (
            "a detune past its range",
            "\n    detune: 3\n",
            "\n    detune: 8\n",
            "operator 1's detune",
        ),
        (
            "a fixed detune between steps",
            "\n    fixed detune: -2\n",
            "\n    fixed detune: -2.5\n",
            "operator 2's fixed detune",
        ),
        (
            "a fixed detune past its range",
            "\n    fixed detune: -2\n",
            "\n    fixed detune: 9\n",
            "operator 2's fixed detune",
        ),
        (
            "an operator number in words",
            "\n  - number: 1\n",
            "\n  - number: one\n",
            "an operator's number",
        ),
        (
            "an operator number past six",
            "\n  - number: 1\n",
            "\n  - number: 7\n",
            "an operator's number",
        ),
    ] {
        assert!(full.contains(line), "the fixture writes `{}`", line.trim());
        cases.push(Rubbish {
            name,
            contents: full.replacen(line, to, 1),
            wrong,
        });
    }
    cases
}

/// Anything that is not a patch is refused, and the refusal names the file and what is wrong.
///
/// The cases are an empty file, a truncated one, an HTML file, and patches of the current contents
/// version each with one value this instrument cannot use: a negative ratio, a ratio of nought, an
/// operator level past the loudest and one below silence; oscillator key sync and the two link
/// switches neither true nor false; a detune and a fixed-frequency operator's detune that are not
/// whole numbers or are out of range; an operator number that is not a number or is out of range;
/// and a name that is not text. Each is refused for its value rather than its version: a case at
/// another contents version would be refused for its version before its values were read, and
/// would hide a value accepted.
#[test]
fn rubbish_is_refused_in_plain_words() {
    let directory = scratch("rubbish");
    for Rubbish {
        name,
        contents,
        wrong,
    } in not_patches().into_iter().chain(one_value_unusable())
    {
        let file = directory.join(format!("{name}.phaisor"));
        std::fs::write(&file, contents).expect("a scratch file can be written");
        let fault = load(&file).expect_err(&format!("{name} must be refused"));
        let said = fault.to_string();
        println!("{name}: {said}");
        assert!(
            said.contains(name),
            "the refusal must name the file, and said: {said}"
        );
        assert!(
            said.contains(wrong),
            "the refusal must name what is wrong, {wrong}, and said: {said}"
        );
        assert!(
            !matches!(fault, Error::FormatNotRead { .. }),
            "{name} was refused for its version rather than its contents: {said}"
        );
    }
}

/// A transpose outside ±24 semitones (25, -25 and 48 are tried) is refused rather than applied.
///
/// A patch file can be edited by hand, so it can hold any value. The range is two octaves either
/// way; a value beyond it is not a setting the instrument has, and loading it would put every note
/// somewhere the person editing the file did not intend.
#[test]
fn a_shift_beyond_two_octaves_is_refused() {
    let directory = scratch("impossible transpose");
    for named in ["25", "-25", "48"] {
        let file = directory.join(format!("transposed {named}.phaisor"));
        save(&a_patch(), &file, None, None).expect("saving works");
        let text = std::fs::read_to_string(&file).expect("readable");
        let rewritten = text.replace(
            &format!("transpose: {}", a_patch().transpose.get()),
            &format!("transpose: {named}"),
        );
        assert_ne!(
            text, rewritten,
            "the fixture must actually have been changed"
        );
        std::fs::write(&file, rewritten).expect("the scratch file can be rewritten");
        assert!(
            load(&file).is_err(),
            "a transpose of {named} semitones must be refused, not obeyed"
        );
    }
}

/// A file whose routing closes a loop, operator 1 modulating operator 2 which modulates operator
/// 1, is refused as a loop: its words name the file and the connection that closes the loop, which
/// is the routing's own reason, and it gives no source beside them. So is an operator modulating
/// itself through the routing.
#[test]
fn a_routing_with_a_loop_is_refused() {
    use std::error::Error as _;
    let directory = scratch("routing loop");
    let text = crate::format::text_of(&a_patch(), None, None);
    assert!(text.contains("\n  - [2, 1]\n"), "{text}");
    for (name, closing, said) in [
        (
            "two operators",
            "[1, 2]",
            "connecting operator 1 to operator 2",
        ),
        ("itself", "[3, 3]", "connecting operator 3 to itself"),
    ] {
        let file = directory.join(format!("{name}.phaisor"));
        std::fs::write(
            &file,
            text.replacen(
                "\n  - [2, 1]\n",
                &format!("\n  - [2, 1]\n  - {closing}\n"),
                1,
            ),
        )
        .expect("written");
        match load(&file) {
            Err(refused @ Error::Loops { .. }) => {
                assert!(
                    refused.source().is_none(),
                    "the loop is in the words, so it is not given again as the source"
                );
                assert!(
                    refused.to_string().contains(name),
                    "the refusal names the file: {refused}"
                );
                assert!(
                    refused.to_string().contains(said),
                    "the refusal names the connection that closes the loop: {refused}"
                );
            }
            other => panic!("a routing looping through {name} was not refused: {other:?}"),
        }
    }
}

/// A file naming a feedback loop that no ready-made algorithm has is refused, naming the loop,
/// rather than loaded with a loop this instrument cannot otherwise produce or with none at all.
#[test]
fn a_feedback_loop_no_algorithm_has_is_refused() {
    let directory = scratch("impossible loop");
    let file = directory.join("written.phaisor");
    let mut patch = a_patch();
    patch.algorithm = phaisor_engine::graph::classic(4).expect("algorithm 4 is among the 32");
    save(&patch, &file, None, None).expect("saving works");
    let text = std::fs::read_to_string(&file).expect("readable");
    assert!(text.contains("feedback loop: [4, 6]\n"), "{text}");
    for wrong in ["[2, 6]", "[6, 4]", "[4, 4]", "[4]", "[4, 6, 1]", "four"] {
        let damaged = directory.join(format!("damaged {wrong}.phaisor"));
        std::fs::write(
            &damaged,
            text.replace("feedback loop: [4, 6]", &format!("feedback loop: {wrong}")),
        )
        .expect("written");
        match load(&damaged) {
            Err(Error::NotAPatch { because, .. }) => {
                assert!(because.contains("feedback loop"), "{wrong}: {because}");
            }
            other => panic!("a feedback loop of {wrong} was not refused: {other:?}"),
        }
    }
}
