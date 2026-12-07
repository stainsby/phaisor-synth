//! The thirty-two DX7 algorithms are compared against the reference document they came from.
//!
//! `CMP.ENGINE.GRAPH` guarantees that the thirty-two algorithms match the DX7's. The engine's own
//! test pins the table against properties a plausible transcription error would break (every
//! operator a carrier or a modulator, no operator modulating itself through a connection, a real
//! feedback operator), but it cannot read the reference, so a routing transcribed wrongly would
//! pass it. This test reads the reference.
//!
//! The reference is `docs/reference/dx7-algorithms.md`, a document transcribing the thirty-two
//! algorithms. It has one table row per algorithm: the number, which operators modulate
//! which, which are carriers, and which operator has feedback. This reads that table and compares
//! all thirty-two, in all four columns, with the engine's table.
//!
//! It lives in `CMP.TOOLING` rather than beside the engine's own tests because it reads a file
//! from this repository, and the engine is a library that must not depend on where it is checked
//! out. Measuring the instrument against outside evidence is what this component is for.
//!
//! It carries no `implements:` or `uses:` markers, deliberately. Those markers say which
//! capability a piece of the instrument provides and what it depends on; a test provides no
//! capability, and no other test file in this project carries them. A `uses:` line here would
//! record as a dependency, in the code and in the wiring `CMP.TOOLING`'s specification declares,
//! something that is not a dependency of the instrument at all. The capability this exercises is
//! named in the prose above instead.

use std::collections::BTreeSet;
use std::path::PathBuf;

use phaisor_engine::graph::classic_detail;

/// One row of the reference table, as the document states it.
struct Row {
    which: u8,
    connections: BTreeSet<(u8, u8)>,
    carriers: BTreeSet<u8>,
    feedback: u8,
}

/// The reference document's path, from this crate's location.
///
/// Built from the manifest directory rather than the working directory, so the test gives the
/// same answer whichever directory the suite is started from.
fn reference() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/reference/dx7-algorithms.md")
        .canonicalize()
        .expect("the reference document is in this repository")
}

/// Every row of the reference table, parsed.
///
/// The parse is strict and reports its failures. A row it cannot read fails the test, here or in
/// the row count below, rather than being skipped silently: a test that reads twenty-nine rows and
/// passes is worse than none, because it reports coverage it does not have.
fn rows() -> Vec<Row> {
    let text = std::fs::read_to_string(reference()).expect("the reference document can be read");
    let mut found = Vec::new();
    for line in text.lines() {
        let cells: Vec<&str> = line
            .trim()
            .strip_prefix('|')
            .and_then(|rest| rest.strip_suffix('|'))
            .map(|inner| inner.split('|').map(str::trim).collect())
            .unwrap_or_default();
        if cells.len() != 4 {
            continue;
        }
        let Ok(which) = cells[0].parse::<u8>() else {
            continue; // the heading row and the separator, which carry no number
        };

        let mut connections = BTreeSet::new();
        // Algorithm 32 has every operator a carrier and none modulating another, which the
        // document writes as "none". It is the only row with no pairs, and it is handled
        // explicitly here rather than by a permissive parser.
        let feeds = if cells[1].eq_ignore_ascii_case("none") {
            ""
        } else {
            cells[1]
        };
        for pair in feeds.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (from, to) = pair
                .split_once(" to ")
                .unwrap_or_else(|| panic!("algorithm {which}: {pair:?} is not `X to Y`"));
            connections.insert((
                from.trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("algorithm {which}: {from:?} is not a number")),
                to.trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("algorithm {which}: {to:?} is not a number")),
            ));
        }

        let carriers = cells[2]
            .split(',')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|c| {
                c.parse()
                    .unwrap_or_else(|_| panic!("algorithm {which}: {c:?} is not an operator"))
            })
            .collect();

        let feedback = cells[3]
            .parse()
            .unwrap_or_else(|_| panic!("algorithm {which}: {:?} is not an operator", cells[3]));

        found.push(Row {
            which,
            connections,
            carriers,
            feedback,
        });
    }
    found
}

/// The reference document lists all thirty-two algorithms, numbered 1 to 32.
///
/// Checked separately from the comparison below, so that a document missing rows fails saying so
/// rather than as routing mismatches.
#[test]
fn the_reference_lists_all_thirty_two_algorithms() {
    let found = rows();
    let numbers: BTreeSet<u8> = found.iter().map(|row| row.which).collect();
    assert_eq!(
        found.len(),
        32,
        "the reference table parsed as {} rows, not thirty-two",
        found.len()
    );
    assert_eq!(
        numbers,
        (1..=32u8).collect::<BTreeSet<u8>>(),
        "the reference table's algorithm numbers are not one to thirty-two"
    );
}

/// Each of the thirty-two matches the reference document in routing, carriers and feedback
/// operator.
///
/// This is what makes `CMP.ENGINE.GRAPH`'s guarantee hold as written.
#[test]
fn every_classic_algorithm_matches_the_reference_document() {
    for row in rows() {
        let held = classic_detail(row.which).expect("thirty-two exist");

        let held_connections: BTreeSet<(u8, u8)> = held
            .connections()
            .iter()
            .map(|(from, to)| (from.get(), to.get()))
            .collect();
        assert_eq!(
            held_connections, row.connections,
            "algorithm {} routes operators differently from the reference document",
            row.which
        );

        let held_carriers: BTreeSet<u8> = held.carriers().iter().map(|which| which.get()).collect();
        assert_eq!(
            held_carriers, row.carriers,
            "algorithm {} hears different operators from the reference document",
            row.which
        );

        assert_eq!(
            held.feedback().get(),
            row.feedback,
            "algorithm {} records feedback on a different operator from the reference document",
            row.which
        );
    }
}
