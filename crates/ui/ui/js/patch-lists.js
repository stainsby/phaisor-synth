/*
  The two lists of saved patches, one for each split: what each shows and has selected, its bank
  selector and search box, the names of the two patches, and the Split slider.

  Either list shows the patch it holds in the panels: both splits' patches are held at once and
  either can have unsaved changes, so choosing in a list points the panels at that split and loads
  into it, leaving the other split's patch and its changes alone. Choosing the patch already
  showing loads it again, which is how a player discards their own edits.

  A row shows a name and sends back a file, and the two are not the same string: a patch carries
  its author's name inside it, padding and all, while its file is named by the rule that makes a
  name safe. Names also repeat, so a name cannot say which patch is meant.

  From the keyboard each list is a list box: Up, Down, Home, End, Page Up and Page Down load the
  neighbouring patch as pressing its row does.

  implements: CAP.UI.LIBRARY.PATCHES
  implements: CAP.UI.LIBRARY.SEARCH
*/

import { chooser, chosenIn, refilledOnOpening } from "./chooser.js";
import { losing } from "./dialogs.js";
import { byId } from "./elements.js";
import { act, constants, current, described, invoke, lists, sayAt } from "./instrument.js";
import { emptyWords, matching } from "./library.js";
import { bringIntoView, fill, longList, remark, rowForKey, rowPressed } from "./listbox.js";

/** @import { Banks, Row } from "../../types/page.js" */
/** @import { LongList } from "./listbox.js" */

/** @typedef {"upper" | "lower"} Side */

/**
 * Each split's list: its element, its name to assistive technology, and what choosing in it does.
 * The upper list holds saved patches and nothing else, with no "none" row: the Split slider's
 * right-hand end already gives one patch across the whole keyboard, and such a row would read like
 * a patch called "none".
 */
const SIDES = {
  lower: {
    list: "saved",
    label: "Lower patches",
    question: "The lower patch has unsaved changes. Discard them?",
  },
  upper: {
    list: "upper-list",
    label: "Upper patches",
    question: "The upper patch has unsaved changes. Discard them?",
  },
};

/**
 * What a split's list shows, as read from the view and its search box.
 * @typedef {object} Shown
 * @property {Row[]} rows
 * @property {number | null} loaded The row of the patch loaded, or null.
 * @property {string} emptyWords What the list says when it is empty: an empty bank and a search
 *   with no match say different things (`ST.PATCH.14` criterion 3).
 * @property {string | null} unreadable Why its bank could not be read, where it could not.
 */

/**
 * One split's list as drawn: the list box, and what it was last filled from, so that a list whose
 * patches have not changed is not filled again. Every command redraws the screen, and without this
 * moving one dial would rebuild the whole library and have the browser lay it out again: with
 * thousands of patches the screen becomes unusably slow.
 * @typedef {object} SplitList
 * @property {LongList} listBox
 * @property {Shown | null} filledFrom
 */

/** Each split's list as drawn, made when the lists are bound. */
const splitLists = /** @type {Map<Side, SplitList>} */ (new Map());

/**
 * Each split's list box, by the id of its element, for the driver's `scroll` step, which scrolls
 * by rows and so needs a row's height.
 */
export const listState = /** @type {Map<string, LongList>} */ (new Map());

/**
 * Load a patch into a split, asking first where that split's patch has unsaved changes.
 * @param {Side} side
 * @param {string} file
 */
function pick(side, file) {
  const { question } = SIDES[side];
  losing(current().splits[side].edited, question, () =>
    act("load_patch", { side, name: file }, side),
  );
}

/**
 * What a split's list shows: the patches whose names hold what its search box holds, and which of
 * them is loaded, read afresh from the view.
 * @param {Side} side
 * @returns {Shown}
 */
function shownIn(side) {
  const typed = byId(`${side}-search`, HTMLInputElement).value;
  const all = lists[side];
  const places = matching(all, typed);
  const { row, unreadable } = current().splits[side];
  const at = row === null ? -1 : places.indexOf(row);
  return {
    rows: places.map((place) => all[place]),
    loaded: at < 0 ? null : at,
    emptyWords: emptyWords(typed),
    unreadable,
  };
}

/**
 * Both lists, each narrowed to what its search box holds. Drawn on every redraw and on every key
 * typed in a search box; `patchList` leaves alone a list whose rows have not changed.
 *
 * implements: CAP.UI.LIBRARY.SEARCH
 * uses: CAP.UI.LIBRARY.PATCHES
 */
function drawTheLists() {
  if (!described()) {
    return;
  }
  patchList("lower", shownIn("lower"));
  patchList("upper", shownIn("upper"));
}

/**
 * Whether what a list shows has changed: its patches' names, the files behind them, or, where it
 * holds none, what it says instead. Which one is loaded is deliberately not part of this, since
 * choosing a patch is no reason to fill the list again. The count is compared first, so that the
 * common case costs a comparison of two numbers.
 * @param {Shown | null} was
 * @param {Shown} now
 */
function contentsChanged(was, now) {
  if (was === null || was.rows.length !== now.rows.length) {
    return true;
  }
  if (now.rows.length === 0) {
    return was.emptyWords !== now.emptyWords || was.unreadable !== now.unreadable;
  }
  return now.rows.some(
    (row, index) => was.rows[index].name !== row.name || was.rows[index].file !== row.file,
  );
}

/**
 * Draw a split's list, or leave it alone where it would come out the same, and bring the loaded
 * patch into view where it is out of view. Choosing a patch moves the highlight and nothing else:
 * filling the list again would put its scroll position back to the top, the loaded patch would
 * then be out of view and centred, and the list would move under the pointer that pressed it.
 * @param {Side} side
 * @param {Shown} shown
 */
function patchList(side, shown) {
  const split = splitLists.get(side);
  if (split === undefined) {
    return;
  }
  const filling = contentsChanged(split.filledFrom, shown);
  if (!filling && split.filledFrom?.loaded === shown.loaded) {
    return;
  }
  split.filledFrom = shown;
  split.listBox.active = shown.loaded;
  if (filling) {
    fill(split.listBox, shown.rows, shown.emptyWords, shown.unreadable);
  } else {
    remark(split.listBox);
  }
  bringIntoView(split.listBox, shown.loaded, "middle");
}

/* What each list shows as loaded, which split the panels edit, and the split point. */
function markTheLists() {
  const view = current();
  /**
   * Pressing a patch's name brings the controls back to that split, so that editing can resume on
   * the other patch; nothing is loaded and nothing is lost. Only a split that plays a key can be
   * brought back, so the hover text offers it only there, and elsewhere the name is announced as
   * a button that does nothing.
   * @param {HTMLElement} element
   * @param {string} named
   * @param {boolean} reachable
   */
  const name = (element, named, reachable) => {
    element.textContent = named;
    element.classList.remove("problem");
    element.classList.toggle("pressable", reachable);
    element.setAttribute("aria-disabled", String(!reachable));
    element.title = reachable ? `${named} — press to bring the controls back to this patch` : named;
  };
  for (const side of /** @type {const} */ (["lower", "upper"])) {
    const split = view.splits[side];
    name(byId(`${side}-name`), split.named, view.editing !== side && split.live);
    // The split being edited is marked, so that a player turning a dial can see which patch it
    // changes.
    byId(`${side}-group`).classList.toggle("editing", view.editing === side);
  }

  /* The split point, as a slider over the keys it can be set at; its two ends switch one split
     off. Which split is greyed out is the instrument's answer, not worked out from the slider, so
     that the screen cannot show a split as live that plays no key. */
  const slider = byId("split-point", HTMLInputElement);
  const { split_points } = constants();
  const reads = split_points[view.split_point] ?? "";
  slider.max = String(split_points.length - 1);
  if (document.activeElement !== slider) {
    slider.value = String(view.split_point);
  }
  slider.setAttribute("aria-valuetext", reads);
  byId("split-name").textContent = reads;
  for (const side of /** @type {const} */ (["lower", "upper"])) {
    byId(`${side}-group`).classList.toggle("idle", !view.splits[side].live);
  }
}

/**
 * Draw a split's bank selector, which shows a bank in that split's list and loads nothing
 * (`ST.PATCH.11` criterion 1).
 *
 * implements: CAP.UI.LIBRARY.PATCHES
 * uses: CAP.UI.CHOOSER.CHOOSE
 * @param {Side} side
 * @param {string[]} names
 * @param {number} at
 */
function bankChooser(side, names, at) {
  chooser({
    id: `${side}-bank`,
    options: names,
    chosen: at,
    picked: (_which, bank) => act("show_bank", { side, bank }),
  });
}

/**
 * Fill a bank selector with the banks there are now, asked afresh each time it opens, so that a
 * folder copied into the patch directory appears without a restart and a damaged HOME is written
 * out again (`ST.PATCH.11` criterion 4, `ST.PATCH.12` criterion 3).
 * @param {Side} side
 */
async function listTheBanks(side) {
  /** @type {Banks} */
  let found;
  try {
    found = /** @type {Banks} */ (await invoke("banks_listed"));
  } catch (error) {
    sayAt(side, String(error));
    return false;
  }
  if (found.trouble) {
    sayAt(side, found.trouble);
  }
  const names = found.banks.map((bank) => bank.name);
  bankChooser(side, names, Math.max(0, names.indexOf(current().splits[side].bank)));
  return names.length > 0;
}

/** Draw both lists, the patches' names, the split, and the bank each list shows. */
export function drawPatchLists() {
  drawTheLists();
  markTheLists();
  // A bank selector is rebuilt only when its bank changes, so that one just opened is not shut.
  for (const side of /** @type {const} */ (["upper", "lower"])) {
    const showing = current().splits[side].bank;
    if (chosenIn(`${side}-bank`) !== showing) {
      bankChooser(side, [showing], 0);
    }
  }
}

/**
 * Bind one split's list: pressing a row, scrolling, and the keys.
 * @param {Side} side
 */
function bindList(side) {
  const { list, label } = SIDES[side];
  const box = byId(list);
  box.setAttribute("role", "listbox");
  box.setAttribute("aria-label", label);
  box.tabIndex = 0;
  /** @type {SplitList} */
  const split = {
    listBox: longList(box, {
      mark: "chosen",
      marked: (row) => row === split.filledFrom?.loaded,
    }),
    filledFrom: null,
  };
  splitLists.set(side, split);
  listState.set(list, split.listBox);
  box.addEventListener("click", (event) => {
    const row = rowPressed(split.listBox, event);
    const file = row === null ? undefined : split.filledFrom?.rows[row]?.file;
    if (file !== undefined) {
      pick(side, file);
    }
  });
  box.addEventListener("keydown", (event) => {
    const loaded = split.filledFrom?.loaded ?? null;
    const to = rowForKey(event.key, split.listBox, loaded);
    if (to === undefined) {
      return;
    }
    event.preventDefault();
    const file = split.filledFrom?.rows[to]?.file;
    if (to !== loaded && file !== undefined) {
      pick(side, file);
    }
  });
}

/**
 * Bind one split's bank selector, search box and patch name.
 * @param {Side} side
 */
function bindSide(side) {
  refilledOnOpening(`${side}-bank`, () => listTheBanks(side));
  /* Each list has its own search box, and searching one does not filter the other (`ST.PATCH.14`
     criterion 5). Typing in it plays nothing: the computer keyboard ignores keys typed into a
     text box. */
  const search = byId(`${side}-search`, HTMLInputElement);
  search.addEventListener("input", drawTheLists);
  search.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      search.value = "";
      drawTheLists();
      search.blur();
    }
  });
  const name = byId(`${side}-name`);
  name.addEventListener("click", () => void act("show_side", { side }));
  name.addEventListener("keydown", (event) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      name.click();
    }
  });
}

/* The Split slider sends its place, not a key: the split points are the instrument's. It sends on
   `input` rather than `change`, so that the two lists light and grey out as it moves. Moving it to
   an end switches a split off, and an edit left in a split that is off could be neither heard nor
   returned to, so that asks first; the slider is put back while the question stands, so that it
   does not sit at a setting the instrument has not taken. */
function splitMoved() {
  const slider = byId("split-point", HTMLInputElement);
  const view = current();
  const to = Number(slider.value);
  const losingUpper = to === constants().split_points.length - 1 && view.splits.upper.edited;
  const losingLower = to === 0 && view.splits.lower.edited;
  const go = () => act("set_split_point", { which: to });
  if (!losingUpper && !losingLower) {
    void go();
    return;
  }
  slider.value = String(view.split_point);
  losing(
    true,
    losingUpper
      ? "This turns the upper patch off. Discard its unsaved changes?"
      : "This turns the lower patch off. Discard its unsaved changes?",
    go,
  );
}

/** Bind both lists, their bank selectors, search boxes and names, and the Split slider. */
export function bindPatchLists() {
  for (const side of /** @type {const} */ (["upper", "lower"])) {
    bindList(side);
    bindSide(side);
  }
  byId("split-point").addEventListener("input", splitMoved);
}
