/*
  The dialogues: boxes over the whole window that take every press until they are answered. Each is
  a `<dialog>` shown modal, so the page behind it is inert to the pointer and the keyboard alike,
  Escape is its Cancel, and the keyboard focus goes back to where it was when it closes.

  One of them is the question put before anything is discarded, deleted or replaced: Cancel and a
  button that says what it does, acting only on that button.

  implements: CAP.UI.WORDS
*/

import { byId } from "./elements.js";
import { described } from "./instrument.js";

/** @import { Sent } from "../../types/page.js" */

/** Where the keyboard focus was when each open dialogue opened. */
const focusBefore = /** @type {WeakMap<HTMLDialogElement, Element | null>} */ (new WeakMap());

/**
 * Show a dialogue, modal, and put the keyboard focus on `focus`.
 * @param {HTMLDialogElement} dialog
 * @param {HTMLElement} [focus]
 */
export function openDialog(dialog, focus) {
  if (!dialog.open) {
    focusBefore.set(dialog, document.activeElement);
    dialog.showModal();
  }
  focus?.focus();
}

/**
 * Close a dialogue, and give the keyboard focus back to where it was before it opened.
 * @param {HTMLDialogElement} dialog
 */
export function closeDialog(dialog) {
  if (!dialog.open) {
    return;
  }
  dialog.close();
  const before = focusBefore.get(dialog);
  focusBefore.delete(dialog);
  if (before instanceof HTMLElement && before.isConnected) {
    before.focus();
  }
}

/**
 * Make Escape do what a dialogue's own Cancel does, rather than just closing it.
 * @param {HTMLDialogElement} dialog
 * @param {() => void} cancel
 */
export function cancelWith(dialog, cancel) {
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    cancel();
  });
}

/** @type {{ then: () => Sent | void, cancelled?: () => Sent | void } | null} */
let answering = null;

/**
 * Put a question, with Cancel and a button that says what it does, and act only on that button.
 * @param {object} question
 * @param {string} question.what
 * @param {string} question.yes What the button that goes ahead reads.
 * @param {() => Sent | void} question.then
 * @param {() => Sent | void} [question.cancelled] What Cancel does after closing the question.
 */
export function askFirst({ what, yes, then, cancelled }) {
  byId("asking-what").textContent = what;
  byId("asking-yes").textContent = yes;
  answering = { then, cancelled };
  openDialog(byId("asking", HTMLDialogElement), byId("asking-no"));
}

/**
 * Close the question, and act on the answer. Cancel changes nothing but what `cancelled` does.
 * @param {boolean} goingAhead
 */
function answer(goingAhead) {
  const asked = answering;
  answering = null;
  closeDialog(byId("asking", HTMLDialogElement));
  if (asked !== null) {
    void (goingAhead ? asked.then : asked.cancelled)?.();
  }
}

/**
 * Ask before unsaved changes are discarded, and only where there is something to lose: a question
 * that appears when nothing is at stake is soon clicked through without being read.
 * @param {boolean} atStake
 * @param {string} what
 * @param {() => Sent | void} goAhead
 */
export function losing(atStake, what, goAhead) {
  if (!described() || !atStake) {
    void goAhead();
    return;
  }
  askFirst({ what, yes: "Discard", then: goAhead });
}

/** Bind the question's two buttons and its Escape. */
export function bindQuestion() {
  byId("asking-yes").addEventListener("click", () => answer(true));
  byId("asking-no").addEventListener("click", () => answer(false));
  cancelWith(byId("asking", HTMLDialogElement), () => answer(false));
}
