//! The upper split's patch list, driven under Node through the module the page draws it with,
//! `ui/js/patch-lists.js`, on a stand-in document holding the elements the page's markup declares.
//!
//! The list holds the saved patches and nothing else, and which of its rows reads as chosen is the
//! instrument's answer, read afresh on every redraw. Both are decided in the page, where the
//! instrument's own tests cannot reach.
//!
//! The module is driven as the page drives it: each view the instrument sends is taken as the
//! current one and the lists are drawn from it, and pressing a row sends a command and draws the
//! answer. The stand-in document lays nothing out, so what can be reached with a mouse and what the
//! list looks like are left to the screen tests, which read them off the running instrument.

mod common;

/// The lists' part of a view the instrument sends, as `SENT`: three saved patches in the upper list
/// and one in the lower, the first of each playing and the upper split being edited. Serialised by
/// the instrument itself; one of its own tests holds this file to what it sends.
const SENT: &str = include_str!("the_patch_lists.json");

/// What every driving script starts from, after the stand-in document and `SENT`: the module and
/// the page's link to the instrument loaded, the lists bound and drawn as the page draws them, the
/// constants the split point is named from, and a view built on `SENT`.
const THE_LISTS: &str = r#"
const path = require("node:path");
const lists = require(process.argv[2]);
const instrument = require(path.join(path.dirname(process.argv[2]), "instrument.js"));

// What `main.js` does with each view the instrument sends, for the part of the screen tested here.
instrument.drawWith((shown) => {
  instrument.takeView(shown);
  lists.drawPatchLists();
});
lists.bindPatchLists();

/**
 * Take up the constants as the page does as it opens, holding only the split points' names, which
 * is all the lists read of them, and forget the command that asked for them.
 */
const takeUpTheConstants = async () => {
  answer = () => Promise.resolve({ split_points: ["C3", "C#3"] });
  await instrument.takeUpTheConstants();
  sent.length = 0;
};

const NAMES = SENT.splits.upper.sent.map((row) => row.name);
const FILES = SENT.splits.upper.sent.map((row) => row.file);

/**
 * A view of the three patches, the first of them playing on the upper side, with `upper` changed in
 * the upper split's part and `changes` in the rest.
 */
const view = (upper = {}, changes = {}) => ({
  ...SENT,
  splits: { ...SENT.splits, upper: { ...SENT.splits.upper, ...upper } },
  split_point: 0,
  message: null,
  ...changes,
});

/** Draw a view as the page draws each one the instrument sends. */
const redraw = (upper, changes) => {
  instrument.takeView(view(upper, changes));
  lists.drawPatchLists();
};

const upperList = document.getElementById("upper-list");

/** The upper list's rows by name, a chosen one marked `*`. */
const rows = () => upperList.querySelectorAll("[data-at]")
  .map((row) => row.textContent + (row.getAttribute("aria-selected") === "true" ? "*" : ""))
  .join(", ");

/** Press the upper list's row of this name. */
const press = async (name) => {
  const row = upperList.querySelectorAll("[data-at]").find((each) => each.textContent === name);
  row.click();
  await settled();
};

/** Type into the upper list's search box. */
const search = (typed) => {
  const box = document.getElementById("upper-search");
  box.value = typed;
  box.dispatch("input");
};
"#;

/// Runs `steps`, the body of an async function, on the patch lists, and gives back each line it
/// printed.
fn on_the_patch_lists(steps: &str) -> Vec<String> {
    let script = format!(
        "const PAGE_ELEMENTS = {};\n{}\nconst SENT = {SENT};\n{THE_LISTS}\n\
         async function drive() {{\nawait takeUpTheConstants();\n{steps}\n}}\n\
         drive().catch((error) => {{ console.error(error); process.exitCode = 1; }});\n",
        common::page_elements(),
        common::DOCUMENT,
    );
    common::run_under_node(&script, "js/patch-lists.js")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The upper split's patch list holds saved patches and nothing else.
///
/// There is no "none" row putting the upper split back to having no patch of its own: the Split
/// slider's right-hand end already gives one patch across the whole keyboard, so such a row would
/// only keep a split point, and would read as a patch called "none". The list shows the patches of
/// its bank, narrowed by its search box, and every row sends its own patch's file and nothing
/// else, whether or not a search has narrowed the list; the empty name, which the instrument reads
/// as "no patch of its own", is never sent.
#[test]
fn the_upper_sides_chooser_holds_saved_patches_and_nothing_else() {
    let printed = on_the_patch_lists(
        r#"
answer = (_command, argument) =>
  Promise.resolve(view({ row: FILES.indexOf(argument.name), sent: null }));
redraw({});
console.log(rows());
search("piano");
console.log(rows());
search("");
for (const name of NAMES) {
  await press(name);
}
console.log(sent.map(({ command, argument }) => `${command} ${argument.side} ${JSON.stringify(argument.name)}`).join(", "));
redraw({ sent: [], row: null, named: "(unnamed)" });
console.log(upperList.children.map((child) => `${child.className}: ${child.textContent}`).join(", "));
const before = sent.length;
upperList.children[0].click();
await settled();
console.log(`${sent.length - before} sent`);
redraw({});
search("piano");
await press("E.PIANO 1");
console.log(sent[sent.length - 1].argument.name);
"#,
    );
    assert_eq!(
        printed[0], "BRASS 1*, E.PIANO 1, STRINGS",
        "the list must be the saved patches, with nothing in front of them"
    );
    assert_eq!(
        printed[1], "E.PIANO 1",
        "a search narrows the list to the saved patches holding it"
    );
    assert_eq!(
        printed[2],
        "load_patch upper \"brass-1\", \
         load_patch upper \"e-piano-1\", \
         load_patch upper \"strings\"",
        "each row must load its own patch's file onto the upper side, and nothing else"
    );
    assert_eq!(
        printed[3], "none: No patches",
        "an empty bank shows that it is empty, with no row standing for no patch"
    );
    assert_eq!(
        printed[4], "0 sent",
        "pressing an empty list must send nothing"
    );
    assert_eq!(
        printed[5], "e-piano-1",
        "a row pressed while a search narrows the list loads its own patch's file, not the file at \
         its place in the narrowed list"
    );
    assert_eq!(printed.len(), 6, "nothing else was printed: {printed:?}");
}

/// The upper list shows what is actually playing, read afresh on every redraw.
///
/// Writing the pressed row into the list's selection at once is right for a setting that always
/// takes and wrong for one that can be refused: selecting a file the instrument cannot read would
/// show that file as selected while the patch already playing went on playing, with a correct
/// refusal message contradicted by the list. So which row reads as chosen is the instrument's own
/// answer, read on every redraw and found in the list as its search box narrows it, and a refused
/// selection is never shown as the chosen one.
#[test]
fn the_upper_sides_closed_control_is_corrected_to_what_is_really_playing() {
    let printed = on_the_patch_lists(
        r#"
let pending = null;
answer = () => new Promise((resolve, reject) => {
  pending = { resolve, reject };
});
redraw({});
console.log(rows());
await press("STRINGS");
console.log(rows());
pending.reject("STRINGS could not be read.\n/home/patches/strings.phaisor");
await settled();
console.log(rows());
console.log(document.getElementById("upper-name").textContent);
await press("STRINGS");
pending.resolve(view({ row: 2, named: "strings", sent: null }));
await settled();
console.log(rows());
redraw({ row: 1, sent: null });
console.log(rows());
search("piano");
console.log(rows());
redraw({ row: 2, sent: null });
console.log(rows());
"#,
    );
    assert_eq!(
        printed[0], "BRASS 1*, E.PIANO 1, STRINGS",
        "the row chosen is the patch playing"
    );
    assert_eq!(
        printed[1], "BRASS 1*, E.PIANO 1, STRINGS",
        "until the instrument answers, the patch playing is still the one shown as chosen"
    );
    assert_eq!(
        printed[2], "BRASS 1*, E.PIANO 1, STRINGS",
        "a refused patch must not be shown as chosen while the one before it plays on"
    );
    assert_eq!(
        printed[3], "STRINGS could not be read.",
        "the refusal is shown where the choice was made"
    );
    assert_eq!(
        printed[4], "BRASS 1, E.PIANO 1, STRINGS*",
        "a patch the instrument takes is shown as chosen once it says so"
    );
    assert_eq!(
        printed[5], "BRASS 1, E.PIANO 1*, STRINGS",
        "which row is chosen is read afresh on every redraw, not only after a press"
    );
    assert_eq!(
        printed[6], "E.PIANO 1*",
        "the patch playing is found in the list as its search box narrows it"
    );
    assert_eq!(
        printed[7], "E.PIANO 1",
        "where the patch playing is not in the narrowed list, no row reads as chosen"
    );
    assert_eq!(printed.len(), 8, "nothing else was printed: {printed:?}");
}

/// What a list says where it shows no patches, and what it tells assistive technology.
///
/// A search with no match says so rather than reading as an empty bank (`ST.PATCH.14` criterion
/// 3), and a bank that cannot be read is not shown as an empty one: the list says why, in the words
/// the instrument sends, which are `CMP.PATCH`'s. Each row drawn carries its place in the whole
/// list, since only the rows in view are in the document. A patch's name that brings nothing back
/// when pressed is announced as a button that does nothing.
#[test]
fn a_list_says_why_it_is_empty_and_where_each_row_stands() {
    let printed = on_the_patch_lists(
        r#"
const children = () => upperList.children
  .map((child) => `${child.className}: ${child.textContent}`)
  .join(", ");
const disabled = () => ["upper-name", "lower-name"]
  .map((id) => document.getElementById(id).getAttribute("aria-disabled"))
  .join(", ");
redraw({});
console.log(upperList.querySelectorAll("[data-at]")
  .map((row) => `${row.getAttribute("aria-posinset")}/${row.getAttribute("aria-setsize")}`)
  .join(", "));
search("zither");
console.log(children());
search("");
redraw({
  sent: [],
  row: null,
  unreadable: "/home/patches/Locked could not be read: Permission denied (os error 13)",
});
console.log(children());
console.log(disabled());
redraw({}, { editing: "lower" });
console.log(disabled());
"#,
    );
    assert_eq!(
        printed,
        [
            "1/3, 2/3, 3/3",
            "none: No matches",
            "unreadable: /home/patches/Locked could not be read: Permission denied (os error 13)",
            "true, false",
            "false, true",
        ],
        "each row says its place in the list; a search with no match and an unreadable bank each \
         say so; the name of the split being edited is announced as doing nothing"
    );
}
