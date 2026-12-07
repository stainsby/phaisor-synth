//! Finding a patch by part of its name, selecting patches in the bank manager, and what a bank
//! manager column offers: the rules in `ui/js/library.js`, driven under Node, and the bank manager
//! that follows them, driven under Node through `ui/js/bank-manager.js` on a stand-in document.
//!
//! `CAP.UI.LIBRARY.SEARCH` and two of `CAP.UI.LIBRARY.BANKS`'s guarantees are decided in the page,
//! not in the instrument, so a Rust test of the instrument cannot reach them. The rules are kept in
//! `library.js`, apart from the page, so they can be run here with no window, as `parts.js` is in
//! `one_part_failing.rs`. The patch lists' use of the search rules is driven in
//! `the_patch_lists.rs`.
//!
//! The stand-in document lays nothing out, so what the bank manager looks like and what a pointer
//! can reach are left to the screen tests. That typing in a search box plays no note, that a search
//! survives a change of bank, and that the bank manager asks before anything is removed are read
//! off the running screen by `typing_in_a_search_box_plays_nothing`,
//! `changing_the_bank_keeps_the_search` and `the_bank_manager_asks_before_anything_goes` in
//! `crates/tooling/tests/what_the_running_screen_shows/`. That each search box filters only its
//! own list is asserted by nothing.

use common::page::Piece;
use serde_json::{Value, json};

mod common;

/// `ST.PATCH.14` criteria 1, 2 and 3: typing part of a name shows every patch containing it,
/// case-insensitively, and nothing else, in the bank's order; clearing the box shows the whole
/// bank; a search with no match says so.
///
/// The search reads a row's name, not its file: STRINGS is kept in a file whose name holds "piano",
/// and is not shown for it.
#[test]
fn a_search_shows_every_name_containing_it_and_nothing_else() {
    let printed = common::run_under_node(
        r#"
const Library = require(process.argv[2]);
const rows = [
  { name: "BRASS 1", file: "brass-1" },
  { name: "E.PIANO 1", file: "e-piano-1" },
  { name: "Piano Bass", file: "piano-bass" },
  { name: "STRINGS", file: "piano-strings" },
  { name: "PIANO →", file: "piano" },
];
console.log(Library.matching(rows, "piano").join(","));
console.log(Library.matching(rows, "PIANO").join(","));
console.log(Library.matching(rows, "").join(","));
console.log(Library.matching(rows, "zither").length);
console.log(Library.emptyWords("zither"));
console.log(Library.emptyWords(""));
"#,
        "js/library.js",
    );
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(
        lines[0], "1,2,4",
        "E.PIANO 1 and Piano Bass and nothing without piano in its name, whatever its file"
    );
    assert_eq!(lines[1], "1,2,4", "capitals are ignored");
    assert_eq!(lines[2], "0,1,2,3,4", "an empty box shows the whole bank");
    assert_eq!(lines[3], "0");
    assert_eq!(lines[4], "No matches", "no match says so");
    assert_eq!(lines[5], "No patches");
}

/// `CAP.UI.LIBRARY.BANKS`: selecting several patches works as in a file manager: a click selects
/// one, Ctrl-click adds or removes one, Shift-click selects a range.
#[test]
fn selecting_patches_works_as_in_a_file_manager() {
    let printed = common::run_under_node(
        r#"
const Library = require(process.argv[2]);
let now = Library.select([], 2, {}, null);
console.log(now.selected.join(","));
now = Library.select(now.selected, 5, { ctrl: true }, now.anchor);
console.log(now.selected.join(","));
now = Library.select(now.selected, 2, { ctrl: true }, now.anchor);
console.log(now.selected.join(","));
now = Library.select([3], 3, {}, null);
now = Library.select(now.selected, 6, { shift: true }, now.anchor);
console.log(now.selected.join(","));
now = Library.select(now.selected, 1, { shift: true }, now.anchor);
console.log(now.selected.join(","));
now = Library.select(now.selected, 4, {}, now.anchor);
console.log(now.selected.join(","));
"#,
        "js/library.js",
    );
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(
        lines,
        vec!["2", "2,5", "5", "3,4,5,6", "1,2,3", "4"],
        "a click selects one, Ctrl adds or removes one, Shift selects a run from the last click"
    );
}

/// `ST.PATCH.13` criterion 5 and `ST.PATCH.15` criterion 6, as the page decides them: a column
/// showing HOME offers only Copy out of it, nothing is offered into HOME, and HOME is not an
/// import's destination.
#[test]
fn a_column_showing_home_offers_only_copy_out() {
    let printed = common::run_under_node(
        r#"
const Library = require(process.argv[2]);
const say = (o) => ["copyOut", "moveOut", "rename", "remove", "delete"]
  .filter((k) => o[k]).join(",");
console.log(say(Library.offers("HOME", "MY SOUNDS")));
console.log(say(Library.offers("MY SOUNDS", "HOME")));
console.log(say(Library.offers("MY SOUNDS", "Pads")));
console.log(Library.destinations(["HOME", "MY SOUNDS", "Pads"]).join(","));
"#,
        "js/library.js",
    );
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines[0], "copyOut", "HOME offers Copy out and nothing else");
    assert_eq!(
        lines[1], "rename,remove,delete",
        "nothing is offered into HOME, neither a copy nor a move"
    );
    assert_eq!(lines[2], "copyOut,moveOut,rename,remove,delete");
    assert_eq!(
        lines[3], "MY SOUNDS,Pads",
        "HOME is not offered for an import"
    );
}

/// The save box's Bank drop-down offers every bank but HOME and opens on the bank the patch came
/// from. Where that is HOME, or a bank no longer there, it opens on MY SOUNDS, or on the first bank
/// offered if MY SOUNDS does not exist; with no bank but HOME it offers MY SOUNDS, which saving
/// creates.
///
/// The drop-down is always shown, so an edited patch can be saved into another bank in one step.
/// The bank it is told the patch came from is the instrument's, asserted by
/// `the_save_box_offers_the_patchs_own_name_and_bank_without_edited`.
#[test]
fn the_save_box_opens_on_the_patchs_own_bank_and_never_on_home() {
    let printed = common::run_under_node(
        r#"
const Library = require(process.argv[2]);
const say = (s) => s.offered.join(",") + " @ " + s.offered[s.at];
console.log(say(Library.savingInto(["HOME", "Leads", "MY SOUNDS", "Pads"], "Pads")));
console.log(say(Library.savingInto(["HOME", "Leads", "MY SOUNDS", "Pads"], "HOME")));
console.log(say(Library.savingInto(["HOME", "Leads", "MY SOUNDS", "Pads"], "Gone")));
console.log(say(Library.savingInto(["HOME", "Leads"], "HOME")));
console.log(say(Library.savingInto(["HOME"], "HOME")));
"#,
        "js/library.js",
    );
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines[0], "Leads,MY SOUNDS,Pads @ Pads", "its own bank");
    assert_eq!(
        lines[1], "Leads,MY SOUNDS,Pads @ MY SOUNDS",
        "from HOME, MY SOUNDS"
    );
    assert_eq!(
        lines[2], "Leads,MY SOUNDS,Pads @ MY SOUNDS",
        "a bank gone, MY SOUNDS"
    );
    assert_eq!(
        lines[3], "Leads @ Leads",
        "no MY SOUNDS, the first bank offered"
    );
    assert_eq!(
        lines[4], "MY SOUNDS @ MY SOUNDS",
        "only HOME, MY SOUNDS to be made"
    );
}

/// The questions asked before a patch or a bank is removed, in the screen's words: replacing a
/// patch names it and its bank, deleting a bank asks whether or not it holds patches, and deleting
/// the patch being edited names it and its bank, and says so where it has unsaved changes, which go
/// with it.
///
/// That the page asks these questions, and with which buttons, is read off the running screen by
/// `saving_over_a_patch_asks_before_replacing_it`, `the_bank_manager_asks_before_anything_goes`
/// and `deleting_the_patch_asks_first_and_a_no_changes_nothing`.
#[test]
fn every_question_says_what_would_go() {
    let printed = common::run_under_node(
        r#"
const Library = require(process.argv[2]);
console.log(Library.replacing("Distorted Piano", "MY SOUNDS"));
console.log(Library.deletingABank("MY SOUNDS", 3));
console.log(Library.deletingABank("Leads", 1));
console.log(Library.deletingABank("EMPTY", 0));
console.log(Library.deletingAPatch("Distorted Piano", "Leads"));
console.log(Library.deletingAPatch("Distorted Piano", "Leads", false));
console.log(Library.deletingAPatch("Distorted Piano", "Leads", true));
"#,
        "js/library.js",
    );
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(
        lines,
        [
            "A patch called Distorted Piano is already in MY SOUNDS. Replace it?",
            "Delete bank MY SOUNDS and its 3 patches? This cannot be undone.",
            "Delete bank Leads and its 1 patch? This cannot be undone.",
            "Delete bank EMPTY? It holds no patches. This cannot be undone.",
            "Delete patch Distorted Piano from Leads? This cannot be undone.",
            "Delete patch Distorted Piano from Leads? This cannot be undone.",
            "Delete patch Distorted Piano from Leads, with its unsaved changes? This cannot be \
             undone.",
        ]
    );
}

/// What every bank manager script starts from, after the stand-in document: the markup's column
/// template made into the columns, as the page makes them, the dialogue it opens in, the module
/// bound as the page binds it, and an instrument holding the banks in `BANKS`.
const THE_MANAGER: &str = r#"
const manager = require(process.argv[2]);

// What the stand-in document lacks and the bank manager uses: a template whose content each column
// is cloned from, an element replacing another, a modal dialogue, and a text box's text selected.
class HTMLTemplateElement extends HTMLElement {}
globalThis.HTMLTemplateElement = HTMLTemplateElement;
Object.setPrototypeOf(document.getElementById("bank-column"), HTMLTemplateElement.prototype);
document.importNode = () => {
  const make = ({ tag, attributes, text, children }) => {
    const element = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) {
      element.setAttribute(name, value);
      if (name.startsWith("data-")) {
        element.dataset[datasetKey(name)] = value;
      } else if (name === "class") {
        element.className = value;
      }
    }
    element.textContent = text;
    element.append(...children.map(make));
    return element;
  };
  const content = document.createElement("div");
  content.append(...COLUMN_TEMPLATE.map(make));
  return content;
};
Element.prototype.replaceWith = function (other) {
  const holder = this.parentElement;
  other.remove();
  holder.children.splice(holder.children.indexOf(this), 1, other);
  other.parentElement = holder;
  this.parentElement = null;
};
HTMLDialogElement.prototype.showModal = function () {
  this.open = true;
};
HTMLDialogElement.prototype.close = function () {
  this.open = false;
};
HTMLInputElement.prototype.select = function () {};
manager.bindBankManager();

/**
 * The banks the instrument holds, by name: each one's patches, or why it cannot be read, and why
 * it would not be deleted where it holds something other than patches.
 */
let BANKS = {};

/** A bank holding patches of these names. */
const bank = (names) => ({
  rows: names.map((name) => ({ name, file: name.toLowerCase() })),
  unreadable: null,
});

answer = (command, argument) => {
  if (command === "banks_listed") {
    // As the instrument lists them: a bank that cannot be read has no count, and that is why it
    // would not be deleted.
    const banks = Object.entries(BANKS).map(([name, held]) => ({
      name,
      patches: held.unreadable === null ? held.rows.length : null,
      refused: held.refused ?? held.unreadable,
    }));
    return Promise.resolve({ banks, trouble: null });
  }
  if (command === "bank_patches") {
    return Promise.resolve(BANKS[argument.bank]);
  }
  return Promise.reject(new Error(`no answer here to ${command}`));
};

/** Open the bank manager with the Banks button, and let it read the banks. */
const open = async () => {
  document.getElementById("banks-open").click();
  await settled();
};

/** Show a bank in a column, chosen in that column's bank selector. */
const choose = async (side, name) => {
  const options = document.getElementById(`${side}-bank`).querySelectorAll("[role=option]");
  options.find((option) => option.textContent === name).click();
  await settled();
};

const column = (side) => document.getElementById(`${side}-patches`);
const rows = (side) => column(side).querySelectorAll("[data-at]");

/** A column's selected rows, by name, as assistive technology is told of them. */
const selected = (side) => rows(side)
  .filter((row) => row.getAttribute("aria-selected") === "true")
  .map((row) => row.textContent)
  .join(", ");

/** Press a column's row, with the keys held that `how` names, such as `{ ctrlKey: true }`. */
const press = (side, at, how = {}) => {
  rows(side).find((row) => row.dataset.at === String(at)).dispatch("click", how);
};

/** Press a key in a column. */
const key = (side, name, how = {}) => column(side).dispatch("keydown", { key: name, ...how });

/** The actions on offer: each column's own buttons, and the four between the columns. */
const offered = () => {
  const own = (side) => document.getElementById(`${side}-column`)
    .querySelectorAll("button[data-act]")
    .filter((button) => !button.classList.contains("offstage"))
    .map((button) => button.dataset.act)
    .join(",");
  const between = ["copy-right", "move-right", "copy-left", "move-left"]
    .filter((id) => !document.getElementById(id).classList.contains("offstage"))
    .join(",");
  return `left ${own("left")}; between ${between}; right ${own("right")}`;
};
"#;

/// The bank manager column's template, as the page's markup declares it, written as a tree of
/// `{ tag, attributes, text, children }` for the driving script to make each column from.
fn the_column_template() -> String {
    let markup = std::fs::read_to_string(common::page_folder().join("index.html"))
        .expect("the page must be readable");
    let pieces =
        common::page::inside(&markup, "template").expect("the page has the column's template");
    let mut open = vec![json!({ "children": [] })];
    for piece in pieces {
        match piece {
            Piece::Opens(tag) => {
                let attributes: serde_json::Map<String, Value> = tag
                    .attributes
                    .into_iter()
                    .map(|(name, value)| (name, Value::String(value)))
                    .collect();
                open.push(json!({
                    "tag": tag.name, "attributes": attributes, "text": "", "children": [],
                }));
            }
            Piece::Closes(_) => {
                let made = open.pop().expect("every element closed was opened");
                open.last_mut()
                    .and_then(|holder| holder["children"].as_array_mut())
                    .expect("an element closes inside another")
                    .push(made);
            }
            Piece::Text(text) if !text.trim().is_empty() => {
                if let Some(holder) = open.last_mut() {
                    holder["text"] = Value::String(text.trim().to_owned());
                }
            }
            Piece::Text(_) => {}
        }
    }
    serde_json::to_string(&open[0]["children"]).expect("the template can be written out")
}

/// Runs `steps`, the body of an async function, on the bank manager, and gives back each line it
/// printed.
fn on_the_bank_manager(steps: &str) -> Vec<String> {
    let script = format!(
        "const PAGE_ELEMENTS = {};\nconst COLUMN_TEMPLATE = {};\n{}\n{THE_MANAGER}\n\
         async function drive() {{\n{steps}\n}}\n\
         drive().catch((error) => {{ console.error(error); process.exitCode = 1; }});\n",
        common::page_elements(),
        the_column_template(),
        common::DOCUMENT,
    );
    common::run_under_node(&script, "js/bank-manager.js")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The bank manager follows these rules: what each column offers is `offers`'s answer for the two
/// banks shown, a press, a Ctrl-press and a Shift-press select as `select` says, and so do the
/// keys, Shift extending the selection. Up with nothing selected yet starts from the last row, and
/// a column keeps its selection when the banks are read again, and drops it when it shows another
/// bank.
#[test]
fn the_bank_manager_offers_and_selects_as_these_rules_say() {
    let printed = on_the_bank_manager(
        r#"
BANKS = {
  HOME: bank(["Piano", "Organ", "Strings"]),
  "MY SOUNDS": bank(["A", "B", "C"]),
  Pads: bank(["Warm"]),
};
await open();
console.log(offered());
press("right", 0);
press("right", 2, { ctrlKey: true });
console.log(selected("right"));
press("right", 1, { shiftKey: true });
console.log(selected("right"));
press("right", 1, { ctrlKey: true });
console.log(selected("right"));
key("left", "ArrowUp");
console.log(selected("left"));
key("left", "Home");
key("left", "End", { shiftKey: true });
console.log(selected("left"));
await choose("left", "Pads");
console.log(offered());
console.log(`left ${selected("left")}; right ${selected("right")}`);
"#,
    );
    assert_eq!(
        printed,
        [
            "left new; between copy-right; right new,rename,delete,remove",
            "A, C",
            "B, C",
            "C",
            "Strings",
            "Piano, Organ, Strings",
            "left new,rename,delete,remove; between copy-right,move-right,copy-left,move-left; \
             right new,rename,delete,remove",
            "left ; right C",
        ],
        "HOME offers only Copy out and nothing goes into it; a press selects one, Ctrl adds or \
         removes one, Shift selects a run; Up from nothing goes to the last row; Shift and a key \
         extend; another bank drops the selection and reading the banks again keeps it"
    );
}

/// `CAP.UI.LIBRARY.BANKS` at a bank of thousands: a column draws only the rows in view, each
/// telling assistive technology its place in the whole bank, and a change of selection repaints
/// only the rows it changes, keeping every row drawn. A key moving past the rows in view scrolls
/// the column to the row it moved to. A bank that cannot be read is shown as such, not as an empty
/// one, in the instrument's words.
///
/// The repainting is counted, not timed: under the pointer a column of 5,000 patches took about 103
/// ms of work for each arrow key when every row was drawn and rebuilt, which no test here can time
/// reliably.
#[test]
fn a_column_draws_only_the_rows_in_view_and_repaints_only_what_a_selection_changes() {
    let printed = on_the_bank_manager(
        r#"
const many = Array.from({ length: 5000 }, (_, at) => `Patch ${String(at).padStart(4, "0")}`);
BANKS = {
  HOME: bank(["Piano"]),
  "MY SOUNDS": bank(many),
  Locked: {
    rows: [],
    unreadable: "/home/patches/Locked could not be read: Permission denied (os error 13)",
  },
};
await open();
const drawn = rows("right");
const place = (row) => `${row.getAttribute("aria-posinset")}/${row.getAttribute("aria-setsize")}`;
console.log(`${drawn.length} drawn, ${place(drawn[0])} to ${place(drawn.at(-1))}`);
const painted = [];
const setAttribute = Element.prototype.setAttribute;
Element.prototype.setAttribute = function (name, value) {
  if (name === "aria-selected") {
    painted.push(this.dataset.at);
  }
  return setAttribute.call(this, name, value);
};
press("right", 3);
console.log(painted.join(", "));
press("right", 5);
console.log(painted.join(", "));
const now = rows("right");
console.log(now.length === drawn.length && now.every((row, at) => row === drawn[at]));
Element.prototype.setAttribute = setAttribute;
for (let step = 0; step < 40; step += 1) {
  key("right", "ArrowDown");
}
const list = column("right");
const active = list.getAttribute("aria-activedescendant");
console.log(`${selected("right")}; ${list.scrollTop}; ${active}`);
await choose("left", "Locked");
console.log(column("left").children
  .map((child) => `${child.className}: ${child.textContent}`)
  .join());
"#,
    );
    assert_eq!(
        printed,
        [
            "34 drawn, 1/5000 to 34/5000",
            "3",
            "3, 3, 5",
            "true",
            "Patch 0045; 720; right-patches-row-45",
            "unreadable: /home/patches/Locked could not be read: Permission denied (os error 13)",
        ],
        "only the rows in view are drawn, each with its place among 5,000; a press repaints the \
         rows whose selection changed and draws nothing again; a key scrolls to its row; an \
         unreadable bank says why it is empty"
    );
}

/// `ST.PATCH.13` criterion 1, in the page: New bank shows the bank made in the column whose button
/// was pressed, and Rename moves every column showing the bank to its new name, each by the name
/// the instrument answers it stored the bank as. Here, as for a name holding a character a file
/// name made safe does not keep, that is not the name typed. A bank the instrument refuses to make
/// leaves the columns where they were, and its refusal is shown on the bank manager's line.
#[test]
fn a_column_follows_a_bank_made_or_renamed_by_the_name_it_was_stored_as() {
    let printed = on_the_bank_manager(
        r#"
BANKS = { HOME: bank(["Piano"]), "MY SOUNDS": bank(["A"]) };
/** A name as the instrument stores it, here with only its ampersand replaced. */
const stored = (name) => name.replaceAll("&", "-");
const listing = answer;
answer = (command, argument) => {
  if (command === "create_bank" && argument.name in BANKS) {
    const message = `A bank called ${argument.name} already exists.`;
    return Promise.resolve({ view: { message }, bank: null });
  }
  if (command === "create_bank") {
    BANKS[stored(argument.name)] = bank([]);
    return Promise.resolve({ view: { message: null }, bank: stored(argument.name) });
  }
  if (command === "rename_bank") {
    BANKS[stored(argument.to)] = BANKS[argument.from];
    delete BANKS[argument.from];
    return Promise.resolve({ view: { message: null }, bank: stored(argument.to) });
  }
  return listing(command, argument);
};
/** The bank each column shows, left then right. */
const shown = () => ["left", "right"]
  .map((side) => document.getElementById(`${side}-bank`).dataset.choice)
  .join(", ");
/** Press one of a column's own buttons, and answer the naming box it opens with `name`. */
const naming = async (side, act, name) => {
  document.getElementById(`${side}-column`).querySelector(`[data-act="${act}"]`).click();
  document.getElementById("bank-naming-name").value = name;
  document.getElementById("bank-naming-yes").click();
  await settled();
};
await open();
console.log(shown());
await naming("right", "new", "Brass & Strings");
console.log(shown());
await choose("left", "Brass - Strings");
await naming("left", "rename", "Pads & Leads");
console.log(shown());
await naming("right", "new", "HOME");
console.log(shown());
console.log(document.getElementById("bank-report").textContent);
"#,
    );
    assert_eq!(
        printed,
        [
            "HOME, MY SOUNDS",
            "HOME, Brass - Strings",
            "Pads - Leads, Pads - Leads",
            "Pads - Leads, Pads - Leads",
            "A bank called HOME already exists.",
        ],
        "the column whose New bank was pressed shows the bank made, and every column showing a \
         bank renamed shows it renamed, by the stored name; a refusal moves nothing and is shown"
    );
}

/// `ST.PATCH.13` criterion 6, in the page: Delete bank on a bank the instrument says it would not
/// delete, because it holds something other than patches or cannot be read, asks nothing and sends
/// no delete, and the bank manager's line says why, in the instrument's words. Delete bank on a
/// bank holding only patches asks, with its count, and empties the line, as every action does.
#[test]
fn delete_bank_on_a_bank_the_instrument_would_not_delete_says_why_and_asks_nothing() {
    let printed = on_the_bank_manager(
        r#"
BANKS = {
  HOME: bank(["Piano"]),
  "MY SOUNDS": bank(["A", "B"]),
  Kept: {
    ...bank(["C"]),
    refused: "The bank Kept holds the folder Older, which is not a patch, so it was not deleted.",
  },
  Locked: {
    rows: [],
    unreadable: "The bank Locked could not be read: Permission denied (os error 13).",
  },
};
const sent = [];
const listing = answer;
answer = (command, argument) => {
  sent.push(command);
  return listing(command, argument);
};
/** The question open, or that none is. */
const asked = () => document.getElementById("asking").open
  ? document.getElementById("asking-what").textContent
  : "nothing asked";
await open();
for (const name of ["Kept", "Locked", "MY SOUNDS"]) {
  await choose("right", name);
  document.getElementById("right-column").querySelector('[data-act="delete"]').click();
  await settled();
  console.log(`${name}: ${asked()} | ${document.getElementById("bank-report").textContent}`);
}
console.log(`deletes sent: ${sent.filter((command) => command === "delete_bank").length}`);
"#,
    );
    assert_eq!(
        printed,
        [
            "Kept: nothing asked | The bank Kept holds the folder Older, which is not a patch, so \
             it was not deleted.",
            "Locked: nothing asked | The bank Locked could not be read: Permission denied (os \
             error 13).",
            "MY SOUNDS: Delete bank MY SOUNDS and its 2 patches? This cannot be undone. | ",
            "deletes sent: 0",
        ],
        "a bank the instrument would not delete is not asked about, and the line says why; a \
         bank of patches is asked about"
    );
}
