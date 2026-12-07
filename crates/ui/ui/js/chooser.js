/*
  The drop-down: a button reading the choice, opening a list of the others.

  It is built by hand rather than as a `<select>` so that it looks like every other control here,
  and it carries the listbox pattern so that it works without a pointer: Down, Up, Enter or Space
  on the button open the list with the choice focused; in the list, Up, Down, Home and End move,
  Enter or Space choose, and Escape or Tab close it.

  implements: CAP.UI.CHOOSER.CHOOSE
  uses: CAP.UI.BUTTON.PRESS
*/

import { caret } from "./buttons.js";
import { byId } from "./elements.js";
import { addPopup, closePopup, popupIsOpen, togglePopup } from "./popups.js";

/** @import { Sent } from "../../types/page.js" */

const NONE_FOUND = "None found";

/**
 * Move the keyboard focus among the options of a list, or of a grid such as the algorithm picker's:
 * Up and Down move a row, Left and Right one option where a row holds more than one, and Home and
 * End go to the first and the last. From no option focused, an arrow goes to the first.
 * @param {HTMLElement} box
 * @param {KeyboardEvent} event
 * @returns {boolean} Whether the key moved it.
 */
export function moveAmongOptions(box, event) {
  const options = [...box.querySelectorAll("[role=option]")].filter(
    (option) => option instanceof HTMLElement,
  );
  if (options.length === 0) {
    return false;
  }
  const last = options.length - 1;
  const at = options.findIndex((option) => option === document.activeElement);
  const across = options.filter((option) => option.offsetTop === options[0].offsetTop).length;
  /** @type {Record<string, number>} */
  const steps = { ArrowDown: across, ArrowUp: -across };
  if (across > 1) {
    steps.ArrowRight = 1;
    steps.ArrowLeft = -1;
  }
  const step = steps[event.key];
  /** @type {number | undefined} */
  let to;
  if (event.key === "Home") {
    to = 0;
  } else if (event.key === "End") {
    to = last;
  } else if (step !== undefined) {
    to = at < 0 ? 0 : Math.min(last, Math.max(0, at + step));
  }
  if (to === undefined) {
    return false;
  }
  event.preventDefault();
  options[to].focus();
  return true;
}

/**
 * Build a drop-down into the element with this id. The button reads the chosen option, or
 * `placeholder` while nothing is chosen; the algorithm picker always reads its placeholder,
 * because choosing applies an algorithm rather than holding one.
 * @param {object} drop
 * @param {string} drop.id
 * @param {string[]} drop.options
 * @param {number | null} drop.chosen
 * @param {(which: number, name: string) => Sent | void} drop.picked
 * @param {string} [drop.placeholder]
 */
export function chooser({ id, options, chosen, picked, placeholder }) {
  const box = byId(id);
  // The drop-down's own name, from the markup, so that it is announced and measured as the
  // control rather than as whatever is chosen in it at the moment.
  const name = box.dataset.name ?? "";

  const shown = document.createElement("button");
  shown.type = "button";
  shown.className = "shown";
  if (name !== "") {
    shown.dataset.name = name;
  }
  shown.setAttribute("aria-haspopup", "listbox");
  shown.setAttribute("aria-controls", `${id}-list`);
  const label = document.createElement("span");
  label.className = "label";
  /**
   * Show an option as chosen, or other words where none is, and keep the option on the box for
   * `chosenIn`, so that what was chosen is never read back from the words shown.
   * @param {string} words
   * @param {string | undefined} option
   */
  const read = (words, option) => {
    label.textContent = words;
    shown.title = words;
    shown.setAttribute("aria-label", name === "" ? words : `${name}: ${words}`);
    if (option === undefined) {
      delete box.dataset.choice;
    } else {
      box.dataset.choice = option;
    }
  };
  const first = options[chosen ?? -1] ?? (placeholder === undefined ? options[0] : undefined);
  read(options.length === 0 ? NONE_FOUND : (first ?? placeholder ?? ""), first);
  shown.append(label, caret());
  shown.disabled = options.length === 0;

  const list = document.createElement("div");
  list.className = "list";
  list.id = `${id}-list`;
  list.setAttribute("role", "listbox");
  list.setAttribute("aria-label", name);
  const rows = options.map((option, index) => {
    const row = document.createElement("div");
    row.textContent = option;
    row.title = option;
    row.setAttribute("role", "option");
    row.setAttribute("aria-selected", String(index === chosen));
    row.tabIndex = -1;
    if (index === chosen) {
      row.className = "chosen";
    }
    row.addEventListener("click", (event) => {
      event.stopPropagation();
      closePopup(id, document.activeElement === row);
      read(option, option);
      void picked(index, option);
    });
    return row;
  });
  list.append(...rows);
  list.addEventListener("keydown", (event) => {
    if (moveAmongOptions(list, event)) {
      return;
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (document.activeElement instanceof HTMLElement && list.contains(document.activeElement)) {
        document.activeElement.click();
      }
    } else if (event.key === "Tab") {
      closePopup(id);
    }
  });

  /** @param {boolean} byKeyboard */
  const open = (byKeyboard) => {
    if (togglePopup(id) && byKeyboard) {
      (rows[chosen ?? 0] ?? rows[0])?.focus();
    }
  };
  // A click from a key on the focused button has no pointer behind it, and its `detail` is 0.
  shown.addEventListener("click", (event) => {
    event.stopPropagation();
    open(event.detail === 0 && document.activeElement === shown);
  });
  shown.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      open(true);
    }
  });
  box.replaceChildren(shown, list);
  box.dataset.chosen = String(chosen);
  addPopup(id, { panel: list, opener: shown });
}

/**
 * The option a drop-down shows as chosen, or null where it shows none.
 * @param {string} id
 */
export function chosenIn(id) {
  return byId(id).dataset.choice ?? null;
}

/**
 * Make a drop-down ask for its options afresh each time it opens, so that something connected or
 * copied in after start-up appears. A press on the closed button opens it; a press on a row is a
 * choice and goes to the drop-down itself.
 * @param {string} id
 * @param {() => Promise<boolean>} refill Rebuilds the drop-down, and says whether it offers
 *   anything.
 */
export function refilledOnOpening(id, refill) {
  const box = byId(id);
  /** @param {boolean} byKeyboard */
  const opening = async (byKeyboard) => {
    if (popupIsOpen(id)) {
      closePopup(id, byKeyboard);
      return;
    }
    if (!(await refill())) {
      return;
    }
    if (!popupIsOpen(id)) {
      togglePopup(id);
    }
    // The rebuilt button replaced the one that held the keyboard focus, so the focus goes on to
    // the choice, as a drop-down opened from the keyboard does.
    if (byKeyboard) {
      const option = box.querySelector(".list .chosen") ?? box.querySelector(".list [role=option]");
      if (option instanceof HTMLElement) {
        option.focus();
      }
    }
  };
  /** @param {Event} event */
  const onTheButton = (event) =>
    event.target instanceof Element && event.target.closest(".list") === null;
  box.addEventListener(
    "click",
    (event) => {
      if (!onTheButton(event)) {
        return;
      }
      event.stopPropagation();
      // A click from a key on the focused button has no pointer behind it, and its `detail` is 0.
      const fromAKey = event.detail === 0 && document.activeElement === box.querySelector(".shown");
      void opening(fromAKey);
    },
    true,
  );
  box.addEventListener(
    "keydown",
    (event) => {
      if (onTheButton(event) && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
        event.preventDefault();
        event.stopPropagation();
        void opening(true);
      }
    },
    true,
  );
}
