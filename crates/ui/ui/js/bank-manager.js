/*
  The bank manager: two banks side by side, the actions on each, the four actions between them,
  and importing DX7 banks. Every action is the patch library's, reached through the instrument's
  own commands; the page decides only what is offered, which `offers` in `library.js` says.

  Patches in a column are selected as in a file manager: a press selects one, Ctrl-press adds or
  removes one, Shift-press selects the run from the last one pressed. From the keyboard each column
  is a list box: Up, Down, Home, End, Page Up and Page Down move the selection, and with Shift
  extend it. A column is drawn as the patch lists are, a screenful at a time, so that a bank of
  thousands costs no more than a bank of ten, and a change of selection repaints only the rows it
  changes.

  implements: CAP.UI.LIBRARY.BANKS
  uses: CAP.UI.CHOOSER.CHOOSE
  uses: CAP.UI.BUTTON.PRESS
*/

import { chooser, chosenIn } from "./chooser.js";
import { askFirst, cancelWith, closeDialog, openDialog } from "./dialogs.js";
import { byId, inside } from "./elements.js";
import { act, actGiving, invoke, listen } from "./instrument.js";
import { deletingABank, destinations, HOME, MY_SOUNDS, offers, select } from "./library.js";
import { bringIntoView, fill, longList, remark, rowForKey, rowPressed } from "./listbox.js";
import { closeEveryPopup } from "./popups.js";

/** @import { Bank, BankNamed, Banks, Command, Patches, Row, Sent } from "../../types/page.js" */
/** @import { LongList } from "./listbox.js" */

/** @typedef {"left" | "right"} Side */

/**
 * One column: the bank it shows, that bank's patches or why it shows none, which are selected,
 * the row a Shift-press counts from, and the row the keyboard last moved to.
 * @typedef {object} Column
 * @property {string} bank
 * @property {Row[]} rows
 * @property {string | null} unreadable
 * @property {number[]} selected
 * @property {number | null} anchor
 * @property {number | null} cursor
 */

/** @typedef {"new" | "rename" | "delete" | "remove"} BankAct */

const SIDES = /** @type {const} */ (["left", "right"]);

/**
 * A column showing a bank, with nothing in it read yet.
 * @param {string} bank
 * @returns {Column}
 */
function aColumn(bank) {
  return { bank, rows: [], unreadable: null, selected: [], anchor: null, cursor: null };
}

const manager = {
  banks: /** @type {Bank[]} */ ([]),
  columns: /** @type {Record<Side, Column>} */ ({ left: aColumn(HOME), right: aColumn(MY_SOUNDS) }),
};

/** Each column's list box, made when the columns are built. */
const columnLists = /** @type {Map<Side, LongList>} */ (new Map());

/**
 * One column's list box.
 * @param {Side} side
 */
function listOf(side) {
  const list = columnLists.get(side);
  if (list === undefined) {
    throw new Error(`the bank manager's ${side} column has not been built`);
  }
  return list;
}

/**
 * The other column.
 * @param {Side} side
 * @returns {Side}
 */
function across(side) {
  return side === "left" ? "right" : "left";
}

/**
 * Say what the last action did, or what went wrong with it.
 * @param {string} words
 */
function report(words) {
  const line = byId("bank-report");
  line.textContent = words;
  line.title = words;
}

/**
 * Put one column of the markup's template in place of its slot, with the names a run pressing its
 * controls knows them by.
 * @param {Side} side
 */
function buildColumn(side) {
  const made = document.importNode(byId("bank-column", HTMLTemplateElement).content, true);
  const column = inside(made, ".bank-column");
  const named = side === "left" ? "Left" : "Right";
  column.id = `${side}-column`;
  const bank = inside(column, '[data-role="bank"]');
  bank.id = `${side}-bank`;
  bank.dataset.name = `${named} bank`;
  const list = inside(column, '[data-role="patches"]');
  list.id = `${side}-patches`;
  list.setAttribute("role", "listbox");
  list.setAttribute("aria-multiselectable", "true");
  list.setAttribute("aria-label", `${named} bank's patches`);
  // Each of the column's own buttons is known to a run pressing it by the name the markup gives
  // it and its side.
  for (const button of column.querySelectorAll("button[data-act]")) {
    if (button instanceof HTMLElement) {
      const { name } = button.dataset;
      if (name === undefined) {
        throw new Error(
          `the bank column's "${button.dataset.act}" button has no data-name in the markup`,
        );
      }
      button.dataset.name = `${name} ${side}`;
    }
  }
  byId(`${side}-slot`).replaceWith(column);
  columnLists.set(
    side,
    longList(list, {
      mark: "selected",
      marked: (row) => manager.columns[side].selected.includes(row),
    }),
  );
}

/**
 * Read the banks and both columns afresh, keeping each column's bank where it is still there, and
 * its selection where those patches are. A failure is shown on the manager's own line, so that
 * this never fails and whatever started it need not wait for it.
 */
async function refreshManager() {
  try {
    const found = /** @type {Banks} */ (await invoke("banks_listed"));
    if (found.trouble) {
      report(found.trouble);
    }
    manager.banks = found.banks;
    const names = found.banks.map((bank) => bank.name);
    for (const side of SIDES) {
      await refreshColumn(side, names);
    }
    drawManager();
  } catch (error) {
    report(String(error));
  }
}

/**
 * Read one column's bank afresh, showing another where its bank is gone, and rebuild its bank
 * selector.
 *
 * A column is moved to a bank made, renamed or imported into before this reads the banks, by the
 * name the instrument gives back (`bankAct`). A bank gone otherwise, deleted here or removed from
 * the patch directory by hand, gives way to one the other column is not showing.
 * @param {Side} side
 * @param {string[]} names Every bank there is.
 */
async function refreshColumn(side, names) {
  const column = manager.columns[side];
  if (!names.includes(column.bank)) {
    column.bank = names.find((name) => name !== manager.columns[across(side)].bank) ?? HOME;
  }
  const patches = /** @type {Patches} */ (await invoke("bank_patches", { bank: column.bank }));
  const kept = column.selected.map((row) => column.rows[row].file);
  column.rows = patches.rows;
  column.unreadable = patches.unreadable;
  column.selected = kept
    .map((file) => column.rows.findIndex((row) => row.file === file))
    .filter((row) => row >= 0);
  chooser({
    id: `${side}-bank`,
    options: names,
    chosen: names.indexOf(column.bank),
    picked: (_which, name) => {
      column.bank = name;
      column.selected = [];
      column.anchor = null;
      column.cursor = null;
      return refreshManager();
    },
  });
}

/* Draw both columns, and offer only the actions allowed: HOME may only be copied out of, so a
   column showing HOME offers only Copy, and the other column offers nothing into it
   (`ST.PATCH.13` criterion 5). */
function drawManager() {
  for (const side of SIDES) {
    const column = manager.columns[side];
    const list = listOf(side);
    list.active = column.cursor;
    fill(list, column.rows, "No patches", column.unreadable);
    const offered = offers(column.bank, manager.columns[across(side)].bank);
    const under = byId(`${side}-column`);
    for (const [what, allowed] of /** @type {const} */ ([
      ["rename", offered.rename],
      ["delete", offered.delete],
      ["remove", offered.remove],
    ])) {
      inside(under, `[data-act="${what}"]`).classList.toggle("offstage", !allowed);
    }
    const towards = across(side);
    byId(`copy-${towards}`).classList.toggle("offstage", !offered.copyOut);
    byId(`move-${towards}`).classList.toggle("offstage", !offered.moveOut);
  }
}

/**
 * Select in a column, as a press or a key does, and repaint the rows whose selection changed.
 * @param {Side} side
 * @param {number} row
 * @param {{ ctrl?: boolean, shift?: boolean }} how
 */
function selectIn(side, row, how) {
  const column = manager.columns[side];
  const chosen = select(column.selected, row, how, column.anchor);
  column.selected = chosen.selected;
  column.anchor = chosen.anchor;
  column.cursor = row;
  const list = listOf(side);
  list.active = row;
  remark(list);
}

/**
 * Send one of the manager's commands, draw the screen the instrument answers with, and read the
 * banks afresh. The manager's line says what went wrong with the last action, and is emptied first,
 * since an action that worked says nothing. It never fails: `act` and `refreshManager` show their
 * own problems on that line.
 * @param {Command} command
 * @param {object} argument
 */
async function managerAct(command, argument) {
  report("");
  await act(command, argument, "manager");
  await refreshManager();
}

/**
 * Send one of the manager's commands that makes a bank, renames one or imports into one, draw the
 * screen the instrument answers with, and give back the bank as the instrument stored it, which is
 * not always as it was typed: a name is made safe as a file name, so "Brass & Strings" is stored as
 * "Brass - Strings". Null where the action was refused, or left no bank. The manager's line is
 * emptied first, or says what is under way, and shows any problem the answer carries.
 * @param {"create_bank" | "rename_bank" | "import_banks"} command
 * @param {object} argument
 * @param {string} [underWay]
 * @returns {Promise<string | null>}
 */
async function bankAct(command, argument, underWay = "") {
  report(underWay);
  const answer = await actGiving(
    command,
    argument,
    "manager",
    (/** @type {BankNamed} */ named) => named.view,
  );
  return answer?.bank ?? null;
}

/** @type {((name: string) => Sent | void) | null} */
let whenNamed = null;

/**
 * Ask for a bank's name, then act on it.
 * @param {object} asking
 * @param {string} asking.question
 * @param {string} asking.starting The name the box opens on.
 * @param {string} asking.yes What the button that goes ahead reads.
 * @param {(name: string) => Sent | void} asking.then
 */
function askForABankName({ question, starting, yes, then }) {
  byId("bank-naming-what").textContent = question;
  byId("bank-naming-yes").textContent = yes;
  const field = byId("bank-naming-name", HTMLInputElement);
  field.value = starting;
  whenNamed = then;
  openDialog(byId("bank-naming", HTMLDialogElement), field);
  field.select();
}

/* Go ahead with the name typed, where one is. */
function bankNamed() {
  const name = byId("bank-naming-name", HTMLInputElement).value.trim();
  if (name === "") {
    return;
  }
  const then = whenNamed;
  whenNamed = null;
  closeDialog(byId("bank-naming", HTMLDialogElement));
  void then?.(name);
}

function bankNamingCancelled() {
  whenNamed = null;
  closeDialog(byId("bank-naming", HTMLDialogElement));
}

/**
 * Make a new bank, and show it in the column whose button was pressed, under the name the
 * instrument stored it as.
 * @param {Column} column
 */
function newBank(column) {
  askForABankName({
    question: "New bank name",
    starting: "",
    yes: "Create",
    then: async (name) => {
      const made = await bankAct("create_bank", { name });
      if (made !== null) {
        column.bank = made;
      }
      await refreshManager();
    },
  });
}

/**
 * Rename the column's bank. Every column showing it moves to the new name the instrument stored it
 * under; a rename refused leaves the bank, and the columns, where they were.
 * @param {Column} column
 */
function renameBank(column) {
  const from = column.bank;
  askForABankName({
    question: `Rename bank ${from}`,
    starting: from,
    yes: "Rename",
    then: async (to) => {
      const renamed = await bankAct("rename_bank", { from, to });
      if (renamed !== null) {
        for (const each of Object.values(manager.columns)) {
          if (each.bank === from) {
            each.bank = renamed;
          }
        }
      }
      await refreshManager();
    },
  });
}

/**
 * Deleting a bank always asks first, saying how many patches go with it, or that it holds none
 * (`ST.PATCH.13` criterion 6). The count is the instrument's, asked for when Delete is pressed,
 * not this column's list, which may not have arrived and would then say none. A bank no longer
 * there is not asked about; the manager is drawn again without it. Nor is a bank the instrument
 * would not delete, because it holds something other than patches or cannot be read: the
 * manager's line says why, in the instrument's words. The line is emptied first, as every action
 * empties it.
 * @param {Column} column
 */
async function deleteBank(column) {
  const bank = column.bank;
  report("");
  try {
    const found = /** @type {Banks} */ (await invoke("banks_listed"));
    const listed = found.banks.find((each) => each.name === bank);
    if (listed === undefined) {
      await refreshManager();
      return;
    }
    const { patches, refused } = listed;
    if (refused !== null) {
      report(refused);
      return;
    }
    if (patches === null) {
      throw new Error(`the instrument gave ${bank} neither a count nor a reason`);
    }
    askFirst({
      what: deletingABank(bank, patches),
      yes: "Delete",
      then: () => managerAct("delete_bank", { name: bank, patches }),
    });
  } catch (error) {
    report(String(error));
  }
}

/**
 * Deleting patches asks first (`ST.PATCH.13` criterion 4).
 * @param {Column} column
 */
function removePatches(column) {
  const files = column.selected.map((row) => column.rows[row].file);
  if (files.length === 0) {
    report("Select patches first.");
    return;
  }
  askFirst({
    what:
      `Delete ${files.length} patch${files.length === 1 ? "" : "es"} from ${column.bank}? ` +
      "This cannot be undone.",
    yes: "Delete",
    then: () => {
      column.selected = [];
      return managerAct("arrange_patches", { how: "remove", patches: files, from: column.bank });
    },
  });
}

/** What each of a column's own buttons does. */
const COLUMN_ACTIONS = /** @type {Record<BankAct, (column: Column) => Sent | void>} */ ({
  new: newBank,
  rename: renameBank,
  delete: deleteBank,
  remove: removePatches,
});

/**
 * Copy or move the selected patches into the other column's bank.
 * @param {"copy" | "move"} how
 * @param {Side} from
 */
function copyOrMove(how, from) {
  const column = manager.columns[from];
  const patches = column.selected.map((row) => column.rows[row].file);
  if (patches.length === 0) {
    report("Select patches first.");
    return;
  }
  if (how === "move") {
    column.selected = [];
  }
  const to = manager.columns[across(from)].bank;
  void managerAct("arrange_patches", { how: { [how]: { to } }, patches, from: column.bank });
}

function openManager() {
  openDialog(byId("bank-manager", HTMLDialogElement), byId("left-patches"));
  return refreshManager();
}

function closeManager() {
  closeDialog(byId("bank-manager", HTMLDialogElement));
  closeEveryPopup();
}

/**
 * Bind one column's list and buttons.
 * @param {Side} side
 */
function bindColumn(side) {
  const list = listOf(side);
  list.box.addEventListener("click", (event) => {
    const row = rowPressed(list, event);
    if (row !== null) {
      selectIn(side, row, { ctrl: event.ctrlKey || event.metaKey, shift: event.shiftKey });
    }
  });
  list.box.addEventListener("keydown", (event) => {
    const row = rowForKey(event.key, list, manager.columns[side].cursor);
    if (row === undefined) {
      return;
    }
    event.preventDefault();
    selectIn(side, row, { shift: event.shiftKey });
    bringIntoView(list, row, "nearer");
  });
  inside(byId(`${side}-column`), ".manager-buttons").addEventListener("click", (event) => {
    const button = event.target instanceof Element ? event.target.closest("[data-act]") : null;
    if (button instanceof HTMLElement) {
      void COLUMN_ACTIONS[/** @type {BankAct} */ (button.dataset.act)](manager.columns[side]);
    }
  });
}

/* What is being imported, and whether an import is running: the instrument's count of the patches
   that have come in so far is shown only while one is, so that a late count cannot overwrite the
   result. */
const importing = { source: /** @type {string | null} */ (null), running: false };

/* The destination for a new bank, named after what was chosen unless the player names it. */
const NEW_BANK = "New bank";

/**
 * Offer where the patches go: a new bank, or any bank but HOME (`ST.PATCH.15` criterion 6).
 * @param {string} suggested The new bank's name to start with.
 */
function fillImportInto(suggested) {
  const field = byId("import-new-name", HTMLInputElement);
  chooser({
    id: "import-into",
    options: [NEW_BANK, ...destinations(manager.banks.map((bank) => bank.name))],
    chosen: 0,
    picked: (_which, name) => {
      field.hidden = name !== NEW_BANK;
    },
  });
  field.hidden = false;
  field.value = suggested;
}

/**
 * What choosing a file or folder in the system's dialogue does: the import box shows it and offers
 * a new bank named after it. A run driving the screen calls this directly, since no run can choose
 * in the system's dialogue.
 * @param {string} chosen
 */
export function importChosen(chosen) {
  importing.source = chosen;
  byId("import-source").textContent = chosen;
  const leaf = chosen.split("/").filter(Boolean).pop() ?? "";
  fillImportInto(leaf.replace(/\.syx$/i, ""));
}

/**
 * Ask the system's dialogue for a bank file or a folder.
 * @param {boolean} folder
 */
async function chooseImportSource(folder) {
  try {
    const chosen = /** @type {string | null} */ (await invoke("choose_import_source", { folder }));
    if (chosen != null) {
      importChosen(chosen);
    }
  } catch (error) {
    byId("import-source").textContent = String(error);
  }
}

/* Import, then show the bank the patches went into in the right-hand column, so that the import
   can be seen, unless the left-hand column already shows it. */
async function importNow() {
  if (importing.source === null) {
    byId("import-source").textContent = "Choose a file or folder first.";
    return;
  }
  const into = chosenIn("import-into");
  const isNew = into === NEW_BANK;
  closeDialog(byId("importing", HTMLDialogElement));
  importing.running = true;
  const went = await bankAct(
    "import_banks",
    {
      source: importing.source,
      into: isNew ? byId("import-new-name", HTMLInputElement).value.trim() : into,
      new: isNew,
    },
    "Importing…",
  );
  importing.running = false;
  if (went !== null && went !== manager.columns.left.bank) {
    manager.columns.right.bank = went;
  }
  await refreshManager();
}

function openImporting() {
  importing.source = null;
  byId("import-source").textContent = "No file or folder chosen.";
  fillImportInto("");
  openDialog(byId("importing", HTMLDialogElement));
}

/** Bind the bank-naming box and the import box. */
function bindTheBoxes() {
  const naming = byId("bank-naming", HTMLDialogElement);
  byId("bank-naming-yes").addEventListener("click", bankNamed);
  byId("bank-naming-no").addEventListener("click", bankNamingCancelled);
  cancelWith(naming, bankNamingCancelled);
  byId("bank-naming-name").addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      bankNamed();
    }
  });

  const importBox = byId("importing", HTMLDialogElement);
  byId("import-open").addEventListener("click", openImporting);
  byId("import-file").addEventListener("click", () => void chooseImportSource(false));
  byId("import-folder").addEventListener("click", () => void chooseImportSource(true));
  byId("import-no").addEventListener("click", () => closeDialog(importBox));
  cancelWith(importBox, () => closeDialog(importBox));
  byId("import-yes").addEventListener("click", () => {
    importNow().catch((error) => report(String(error)));
  });
  listen("import-progress", (count) => {
    if (importing.running) {
      report(`Importing… ${Number(count).toLocaleString("en-US")} patches`);
    }
  }).catch((error) => console.error(error));
}

/** Build the two columns and bind the bank manager, its boxes and its buttons. */
export function bindBankManager() {
  for (const side of SIDES) {
    buildColumn(side);
    bindColumn(side);
  }
  byId("copy-right").addEventListener("click", () => copyOrMove("copy", "left"));
  byId("move-right").addEventListener("click", () => copyOrMove("move", "left"));
  byId("copy-left").addEventListener("click", () => copyOrMove("copy", "right"));
  byId("move-left").addEventListener("click", () => copyOrMove("move", "right"));
  const dialog = byId("bank-manager", HTMLDialogElement);
  byId("banks-open").addEventListener("click", () => void openManager());
  byId("banks-close").addEventListener("click", closeManager);
  cancelWith(dialog, closeManager);
  // A press on the dimmer around the box closes it, as a press outside the settings menu closes
  // that.
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) {
      closeManager();
    }
  });
  bindTheBoxes();
}
