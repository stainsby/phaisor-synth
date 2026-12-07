/*
  New, Save, Rename and Delete for the patch being edited, and the naming box Save and Rename share.

  The naming box opens on the patch's own name, without "(edited)", so that saving over it is one
  press, saving beside it is a word changed, and putting it into another bank is a bank chosen. For
  Rename it offers no bank, since a patch is renamed in the bank it is in. It opens with no problem
  shown: a refusal belongs to the opening it was shown in.

  implements: CAP.UI.LIBRARY.PATCHES
*/

import { chooser, chosenIn } from "./chooser.js";
import { askFirst, cancelWith, closeDialog, losing, openDialog } from "./dialogs.js";
import { byId } from "./elements.js";
import { act, current, described, invoke, sayAt, sideInHand } from "./instrument.js";
import { deletingAPatch, HOME, MY_SOUNDS, replacing, savingInto } from "./library.js";

/** @import { Banks, Saving } from "../../types/page.js" */

/** @typedef {"save" | "rename"} Naming */

/** What the naming box is open for, so that Enter does what its button says. */
let naming = /** @type {Naming} */ ("save");

const theBox = () => byId("naming", HTMLDialogElement);
const theField = () => byId("naming-what", HTMLInputElement);

/** Whether the patch being edited has been changed since it was loaded or saved. */
function editedInHand() {
  const view = current();
  return view.splits[view.editing].edited;
}

/**
 * Ready the naming box for saving or renaming, with no problem shown.
 * @param {Naming} what
 */
function namingFor(what) {
  naming = what;
  byId("naming-yes").textContent = what === "rename" ? "Rename" : "Save";
  byId("naming-bank").hidden = what === "rename";
  const problem = byId("naming-problem");
  problem.textContent = "";
  problem.title = "";
  problem.classList.remove("problem");
}

/**
 * Open the naming box on a name, selected so that typing replaces it.
 * @param {string} name
 */
function openTheBox(name) {
  const field = theField();
  field.value = name;
  openDialog(theBox(), field);
  field.select();
}

/**
 * Fill the Bank drop-down: every bank but HOME, opening on the bank the patch came from, or on
 * MY SOUNDS where that is HOME, which saving creates where it does not exist.
 * @param {string[]} banks
 * @param {string} cameFrom
 */
function offerBanks(banks, cameFrom) {
  const into = savingInto(banks, cameFrom);
  chooser({ id: "naming-into", options: into.offered, chosen: into.at, picked: () => {} });
}

/**
 * Save: the box shows at once with the bank the patch came from alone, so that it never shows the
 * previous patch's bank, and then with every bank as soon as they are listed. Where the patch came
 * from HOME, which cannot be changed, the box says so (`ST.PATCH.12` criterion 2). It never fails:
 * a problem listing the banks is shown in the box.
 */
async function openForSaving() {
  const cameFrom = described() ? current().bank_in_hand : HOME;
  namingFor("save");
  byId("naming-home").hidden = cameFrom !== HOME;
  offerBanks([cameFrom], cameFrom);
  openTheBox(described() ? current().name_in_hand : "");
  try {
    const found = /** @type {Banks} */ (await invoke("banks_listed"));
    offerBanks(
      found.banks.map((bank) => bank.name),
      cameFrom,
    );
  } catch (error) {
    sayAt("naming", String(error));
  }
}

/* Rename, offered only for a saved patch in a bank other than HOME, which the instrument
   decides. */
function openForRenaming() {
  if (!described() || !current().can_rename_or_delete) {
    return;
  }
  namingFor("rename");
  byId("naming-home").hidden = true;
  openTheBox(current().name_in_hand);
}

/**
 * Save the patch under the name typed, into the bank chosen, creating the bank where it does not
 * exist. Replacing a patch always asks first, saving back over the patch being edited included,
 * and Cancel goes back to the box with the name and the bank as they were. Whether a patch would
 * be replaced is the instrument's answer, decided on the file the name would be written to, so
 * that a name differing only in characters made safe is caught. It never fails: a problem is shown
 * in the list's heading, where a saved patch appears.
 */
async function nameThePatch() {
  const name = theField().value.trim();
  if (name === "") {
    sayAt("naming", "Enter a name.");
    return;
  }
  const bank = chosenIn("naming-into") ?? MY_SOUNDS;
  closeDialog(theBox());
  /** @type {string | null} */
  let inTheWay;
  try {
    const found = /** @type {Banks} */ (await invoke("banks_listed"));
    if (!found.banks.some((each) => each.name === bank)) {
      await invoke("create_bank", { name: bank });
    }
    inTheWay = /** @type {string | null} */ (await invoke("patch_in_the_way", { name, bank }));
  } catch (error) {
    sayAt(sideInHand(), String(error));
    return;
  }
  /** @param {Saving} saving */
  const save = (saving) => act("save_patch", { name, bank, saving }, sideInHand());
  if (inTheWay == null) {
    void save("new");
    return;
  }
  askFirst({
    what: replacing(inTheWay, bank),
    yes: "Replace",
    then: () => save("replacing"),
    cancelled: () => openDialog(theBox(), theField()),
  });
}

/**
 * Rename the patch's file in its bank; the list and the heading follow. A name another patch in
 * the bank has is refused by the instrument, which replaces nothing, and the box stays open on the
 * name typed with the refusal shown, so that a word can be changed. It never fails: `act` shows a
 * problem in the box.
 */
async function renameThePatch() {
  const to = theField().value.trim();
  if (to === "") {
    sayAt("naming", "Enter a name.");
    return;
  }
  const view = await act("rename_patch_in_hand", { to }, "naming");
  if (view === null) {
    return;
  }
  if (view.message == null || view.message === "") {
    closeDialog(theBox());
  } else {
    theField().focus();
  }
}

function namingYes() {
  void (naming === "rename" ? renameThePatch() : nameThePatch());
}

/* Delete asks first, naming the patch and its bank and saying so where it has unsaved changes, and
   only Delete in the question deletes. The instrument then loads the first patch in the bank, or
   HOME's Piano where the bank is left empty (`ST.PATCH.17` criterion 6). */
function deleteThePatch() {
  if (!described() || !current().can_rename_or_delete) {
    return;
  }
  const { name_in_hand: name, bank_in_hand: bank } = current();
  askFirst({
    what: deletingAPatch(name, bank, editedInHand()),
    yes: "Delete",
    then: () => act("delete_patch_in_hand", {}, sideInHand()),
  });
}

/* New asks before discarding unsaved changes, and only where there are any. */
function startANewPatch() {
  losing(described() && editedInHand(), "This patch has unsaved changes. Discard them?", () =>
    act("start_a_new_patch", {}),
  );
}

/** Bind New, Save, Rename, Delete and the naming box. */
export function bindSaving() {
  byId("new-patch").addEventListener("click", startANewPatch);
  byId("save").addEventListener("click", () => void openForSaving());
  byId("rename-patch").addEventListener("click", openForRenaming);
  byId("delete-patch").addEventListener("click", deleteThePatch);
  byId("naming-yes").addEventListener("click", namingYes);
  byId("naming-no").addEventListener("click", () => closeDialog(theBox()));
  cancelWith(theBox(), () => closeDialog(theBox()));
  theField().addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      namingYes();
    }
  });
}
