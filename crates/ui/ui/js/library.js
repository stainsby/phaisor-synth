/*
  The rules the patch lists and the bank manager follow, kept apart from the page so that
  `tests/finding_a_patch.rs` can drive them under Node with no page, window or document, as
  `parts.js` and `dials.js` are.

  implements: CAP.UI.LIBRARY.PATCHES
  implements: CAP.UI.LIBRARY.SEARCH
  implements: CAP.UI.LIBRARY.BANKS
  implements: CAP.UI.WORDS

  The last for the words of the questions put before a patch is replaced or a bank is deleted,
  which `every_question_says_what_would_go` reads from here.
*/

/** @import { Row } from "../../types/page.js" */

/**
 * The bank of patches built into the instrument. Its name is `CMP.PATCH`'s, written here once so
 * that the page carries one copy.
 */
export const HOME = "HOME";

/** The bank a patch from HOME is saved into, named as HOME is. */
export const MY_SOUNDS = "MY SOUNDS";

/**
 * What the save box's Bank drop-down offers, and which bank it opens on: every bank but HOME,
 * opening on the bank the patch came from; where that is HOME or no longer exists, on MY SOUNDS;
 * and where MY SOUNDS does not exist either, on the first bank offered. MY SOUNDS is offered where
 * no other bank is, and saving creates it.
 * @param {string[]} banks
 * @param {string} cameFrom
 */
export function savingInto(banks, cameFrom) {
  const others = destinations(banks);
  const offered = others.length === 0 ? [MY_SOUNDS] : others;
  const own = offered.indexOf(cameFrom);
  return { offered, at: own >= 0 ? own : Math.max(0, offered.indexOf(MY_SOUNDS)) };
}

/**
 * The question before a patch is replaced, naming the patch that would go and its bank.
 * @param {string} name
 * @param {string} bank
 */
export function replacing(name, bank) {
  return `A patch called ${name} is already in ${bank}. Replace it?`;
}

/**
 * The question before the patch being edited is deleted with the Algorithm group's Delete, naming
 * the patch and its bank, and saying so where it has unsaved changes, which go with it, since the
 * first patch in the bank is loaded in its place.
 * @param {string} name
 * @param {string} bank
 * @param {boolean} [edited]
 */
export function deletingAPatch(name, bank, edited = false) {
  const what = edited ? `${name} from ${bank}, with its unsaved changes` : `${name} from ${bank}`;
  return `Delete patch ${what}? This cannot be undone.`;
}

/**
 * The question before a bank is deleted, which is always asked: with how many patches go with it,
 * or that it holds none. `ST.PATCH.13` criterion 6.
 * @param {string} bank
 * @param {number} holds
 */
export function deletingABank(bank, holds) {
  if (holds === 0) {
    return `Delete bank ${bank}? It holds no patches. This cannot be undone.`;
  }
  return (
    `Delete bank ${bank} and its ${holds} patch${holds === 1 ? "" : "es"}? ` +
    "This cannot be undone."
  );
}

/**
 * The rows of a list that match what is typed in its search box: the places of every row whose
 * name contains it anywhere, ignoring case, in the bank's own order. An empty box matches every
 * row. `ST.PATCH.14` criteria 1 and 2.
 * @param {Row[]} rows
 * @param {string | null | undefined} typed
 */
export function matching(rows, typed) {
  const wanted = (typed ?? "").toLowerCase();
  /** @type {number[]} */
  const places = [];
  rows.forEach(({ name }, place) => {
    if (wanted === "" || name.toLowerCase().includes(wanted)) {
      places.push(place);
    }
  });
  return places;
}

/**
 * What an empty list says: that nothing matches, where something was typed, so that a search with
 * no match is never mistaken for an empty bank (`ST.PATCH.14` criterion 3).
 * @param {string | null | undefined} typed
 */
export function emptyWords(typed) {
  return (typed ?? "") === "" ? "No patches" : "No matches";
}

/**
 * Selecting patches as in a file manager: a click selects one, Ctrl-click adds or removes one, and
 * Shift-click selects the run from the last one clicked. Gives back the new selection, in list
 * order, and the row a later Shift-click counts from.
 * @param {number[]} selected
 * @param {number} row
 * @param {{ shift?: boolean, ctrl?: boolean }} how
 * @param {number | null | undefined} anchor
 * @returns {{ selected: number[], anchor: number }}
 */
export function select(selected, row, how, anchor) {
  if (how.shift && anchor != null) {
    const [from, to] = anchor <= row ? [anchor, row] : [row, anchor];
    /** @type {number[]} */
    const run = [];
    for (let at = from; at <= to; at += 1) {
      run.push(at);
    }
    return { selected: run, anchor };
  }
  if (how.ctrl) {
    const now = selected.includes(row)
      ? selected.filter((at) => at !== row)
      : [...selected, row].sort((a, b) => a - b);
    return { selected: now, anchor: row };
  }
  return { selected: [row], anchor: row };
}

/**
 * What a bank manager column offers, given the bank it shows and the bank in the other column. An
 * action that is not allowed is not offered: HOME may only be copied out of, so a column showing
 * HOME offers only Copy, and the other column offers nothing into it. `ST.PATCH.13` criterion 5.
 * @param {string} bank
 * @param {string} across
 */
export function offers(bank, across) {
  const mine = bank !== HOME;
  const theirs = across !== HOME;
  return {
    copyOut: theirs && bank !== across,
    moveOut: mine && theirs && bank !== across,
    rename: mine,
    remove: mine,
    delete: mine,
  };
}

/**
 * Where an import may go: every bank but HOME. `ST.PATCH.15` criterion 6.
 * @param {string[]} banks
 */
export function destinations(banks) {
  return banks.filter((name) => name !== HOME);
}
