//! A fault while drawing one part of the screen leaves every other part drawn, and says which part
//! failed.
//!
//! The screen draws in separate parts so that one thrown error cannot leave everything after it
//! undrawn with nothing on screen to say why.
//!
//! It runs `ui/js/parts.js` under Node with three parts, the middle one throwing, and asserts that the
//! other two still ran and that the failure was reported by name. It then runs the same parts with
//! nothing throwing and asserts the failed part is reported as fine again, which is what removes
//! its mark from the screen. It also reads the table of where each part is drawn and confirms that
//! every element it names is on the page, to be marked in.
//!
//! It does not check how a marked part looks.

use std::collections::BTreeSet;

mod common;

#[test]
fn one_part_failing_leaves_the_others_drawn() {
    let printed = common::run_under_node(
        r#"
const Parts = require(process.argv[2]);
const drawn = [];
const said = [];
const parts = (throwing) => ({
  Algorithm: () => drawn.push("Algorithm"),
  Operator: () => { if (throwing) { throw new Error("planted"); } drawn.push("Operator"); },
  Instrument: () => drawn.push("Instrument"),
});
const failed = Parts.run(parts(true), (name, error) => said.push("failed " + name + ": " + error.message),
                         (name) => said.push("fine " + name));
console.log("drawn " + drawn.join(","));
console.log("returned " + failed.join(","));
console.log(said.join("\n"));
said.length = 0;
Parts.run(parts(false), () => said.push("failed"), (name) => said.push("fine " + name));
console.log("again " + said.join(","));
"#,
        "js/parts.js",
    );
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(
        lines[0], "drawn Algorithm,Instrument",
        "the parts either side of the failing one must still draw"
    );
    assert_eq!(lines[1], "returned Operator", "the failing part is named");
    assert_eq!(
        &lines[2..5],
        &[
            "fine Algorithm",
            "failed Operator: planted",
            "fine Instrument"
        ],
        "the failure is reported with its part and its own message, and nothing is swallowed"
    );
    assert_eq!(
        lines[5], "again fine Algorithm,fine Operator,fine Instrument",
        "a part that draws again is reported fine, which is what takes its mark down"
    );
}

/// Every part's home, where a failed part is marked, is an element on the page. The redraw must give
/// every part that has a home its own work, and can name no other, which the page's type check holds
/// it to: `Parts.run` takes a record keyed by exactly the names of `Parts.HOMES`.
#[test]
fn every_part_of_the_screen_has_a_home_on_the_page() {
    let page = std::fs::read_to_string(common::page_folder().join("index.html"))
        .expect("the page must be readable");
    let on_the_page: BTreeSet<String> = common::page::tags(&page)
        .iter()
        .filter_map(|tag| tag.get("id").map(str::to_owned))
        .collect();
    let printed = common::run_under_node(
        r#"
const Parts = require(process.argv[2]);
for (const [part, ids] of Object.entries(Parts.HOMES)) {
  console.log([part, ...ids].join("\t"));
}
"#,
        "js/parts.js",
    );
    let mut parts = 0;
    for line in printed.lines() {
        let mut fields = line.split('\t');
        let part = fields.next().expect("each line names a part");
        let ids: Vec<&str> = fields.collect();
        assert!(!ids.is_empty(), "the part {part}'s home names no element");
        for id in ids {
            assert!(
                on_the_page.contains(id),
                "the part {part}'s home, {id}, is not on the page"
            );
        }
        parts += 1;
    }
    assert!(
        parts >= 5,
        "only {parts} parts have homes; the screen is drawn in more than that"
    );
}
