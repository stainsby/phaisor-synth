/*
  A list box that may hold thousands of patches, each a row showing its name: both patch lists and
  both columns of the bank manager.

  Only the rows in view are drawn, on a spacer as tall as the whole list. It is the number of rows
  in the document that costs, since every redraw lays out whatever the document holds: five
  thousand rows made each redraw take about 0.69 seconds. The spacer keeps every row reachable and
  the scroll bar the right size, and each row tells assistive technology its place in the whole
  list, since the document holds only a screenful of it.

  Rows are one line each and the same height, measured from a real row carrying `data-at`, which
  is what gives a row its padding, and kept fractional: rounded, the error would grow down the list
  until a row near the top was taken to be out of view.

  Which rows are marked, the patch loaded in a patch list or the patches selected in a column, is
  decided by the module drawing the list. A change of mark repaints only the drawn rows whose mark
  changed.

  implements: CAP.UI.LIBRARY.PATCHES
  implements: CAP.UI.LIBRARY.BANKS
*/

/** @import { Row } from "../../types/page.js" */

/* How many rows either side of the visible ones are drawn, so that a scroll of a few rows has
   nothing to draw before it can show them. */
const ROWS_SPARE = 12;

/* A row counts as out of view only when it is out by more than a pixel. Rows are laid out at a
   fraction of a pixel and snapped to device pixels when drawn, so a row's drawn edge and the
   arithmetic here can differ by up to one; without the tolerance a row sitting exactly on the top
   edge is taken for one above it, and the list jumps. */
const OFF_THE_SCREEN = 1;

/**
 * One list box: what it shows, which of its rows are marked, and what of it is drawn.
 * @typedef {object} LongList
 * @property {HTMLElement} box The element that scrolls, which is the list box.
 * @property {string} mark The class a marked row carries.
 * @property {(row: number) => boolean} marked Whether a row is marked, as the module drawing the
 *   list decides.
 * @property {number | null} active The row the keyboard is on, which assistive technology is told
 *   of where it is drawn.
 * @property {Row[]} patches
 * @property {number} rowHigh A row's height in pixels, measured, and fractional.
 * @property {HTMLElement | null} drawnRows The rows drawn, moved down the spacer to where they
 *   belong; null while the list holds no rows.
 * @property {number} drawnFrom
 * @property {number} drawnTo
 */

/**
 * Make a list box of an element, which draws the rows in view as it scrolls.
 * @param {HTMLElement} box
 * @param {object} marks
 * @param {string} marks.mark The class a marked row carries.
 * @param {(row: number) => boolean} marks.marked Whether a row is marked.
 * @returns {LongList}
 */
export function longList(box, { mark, marked }) {
  /** @type {LongList} */
  const list = {
    box,
    mark,
    marked,
    active: null,
    patches: [],
    rowHigh: 1,
    drawnRows: null,
    drawnFrom: -1,
    drawnTo: -1,
  };
  box.addEventListener("scroll", () => drawTheRowsInView(list));
  return list;
}

/**
 * Show these patches, keeping where the list was scrolled to, so that a list of nearly the same
 * patches, one saved or one renamed, comes back where it was. A list with no patches says why: that
 * its bank could not be read, in the words given, or otherwise `emptyWords`.
 * @param {LongList} list
 * @param {Row[]} patches
 * @param {string} emptyWords
 * @param {string | null} [unreadable]
 */
export function fill(list, patches, emptyWords, unreadable = null) {
  const { box } = list;
  const wasAt = box.scrollTop;
  list.patches = patches;
  list.drawnFrom = -1;
  list.drawnTo = -1;
  if (patches.length === 0) {
    list.drawnRows = null;
    const empty = document.createElement("div");
    empty.className = unreadable === null ? "none" : "unreadable";
    empty.textContent = unreadable ?? emptyWords;
    // An option that cannot be chosen, so that a screen reader says what the empty list says.
    empty.setAttribute("role", "option");
    empty.setAttribute("aria-disabled", "true");
    box.replaceChildren(empty);
    box.removeAttribute("aria-activedescendant");
    return;
  }
  const spacer = document.createElement("div");
  spacer.className = "rows-spacer";
  const drawnRows = document.createElement("div");
  drawnRows.className = "rows-window";
  spacer.append(drawnRows);
  box.replaceChildren(spacer);

  const ruler = document.createElement("div");
  ruler.textContent = patches[0].name;
  ruler.dataset.at = "0";
  drawnRows.append(ruler);
  list.rowHigh = ruler.getBoundingClientRect().height || 1;
  ruler.remove();

  spacer.style.height = `${list.rowHigh * patches.length}px`;
  list.drawnRows = drawnRows;
  box.scrollTop = wasAt;
  drawTheRowsInView(list);
}

/**
 * Repaint the drawn rows whose mark has changed, and nothing else, and tell assistive technology
 * which row the keyboard is on.
 * @param {LongList} list
 */
export function remark(list) {
  for (const row of list.drawnRows?.children ?? []) {
    if (row instanceof HTMLElement) {
      const at = Number(row.dataset.at);
      if (row.classList.contains(list.mark) !== list.marked(at)) {
        paint(list, row, at);
      }
    }
  }
  pointAtTheActiveRow(list);
}

/**
 * Scroll a row into view where it is out of view, and leave a list already showing it where it
 * is: to the nearer edge, as a key moving through the list does, or to the middle, as a list
 * showing a patch chosen elsewhere does. The scroll position is set directly, not through the row,
 * because the row may not be drawn yet.
 * @param {LongList} list
 * @param {number | null} row
 * @param {"nearer" | "middle"} where
 */
export function bringIntoView(list, row, where) {
  const { box, rowHigh, patches } = list;
  if (row === null || row < 0 || row >= patches.length) {
    return;
  }
  const top = row * rowHigh;
  const high = box.clientHeight;
  const above = top < box.scrollTop - OFF_THE_SCREEN;
  const below = top + rowHigh > box.scrollTop + high + OFF_THE_SCREEN;
  if (!above && !below) {
    return;
  }
  if (where === "middle") {
    box.scrollTop = Math.max(0, top - Math.floor((high - rowHigh) / 2));
  } else {
    box.scrollTop = above ? top : top + rowHigh - high;
  }
  drawTheRowsInView(list);
}

/**
 * The row a key moves to from `from`, or undefined for a key that does not move or a list with no
 * rows: Up, Down, Home, End, Page Up and Page Down, as in any list box. From no row, a key moves
 * as if from just outside the end of the list it moves away from: Down goes to the first row and Up
 * to the last, and Page Down and Page Up a page in from those ends. The patch lists and the bank
 * manager's columns move by this one rule.
 * @param {string} key
 * @param {LongList} list
 * @param {number | null} from
 */
export function rowForKey(key, { patches, box, rowHigh }, from) {
  const last = patches.length - 1;
  const page = Math.max(1, Math.floor(box.clientHeight / rowHigh) - 1);
  const at = from ?? (key === "ArrowUp" || key === "PageUp" ? patches.length : -1);
  const to = {
    ArrowDown: at + 1,
    ArrowUp: at - 1,
    PageDown: at + page,
    PageUp: at - page,
    Home: 0,
    End: last,
  }[key];
  return to === undefined || last < 0 ? undefined : Math.min(Math.max(to, 0), last);
}

/**
 * The row a press landed on, or null where it landed on none.
 * @param {LongList} list
 * @param {Event} event
 */
export function rowPressed({ box }, event) {
  const row = event.target instanceof Element ? event.target.closest("[data-at]") : null;
  return row instanceof HTMLElement && box.contains(row) ? Number(row.dataset.at) : null;
}

/**
 * Draw the rows the box can show now, and nothing else. Nothing is drawn while the rows in view
 * have not changed, so that a scroll of a pixel costs nothing.
 * @param {LongList} list
 */
function drawTheRowsInView(list) {
  const { patches, rowHigh, drawnRows, box } = list;
  if (drawnRows === null) {
    return;
  }
  const first = Math.max(0, Math.floor(box.scrollTop / rowHigh) - ROWS_SPARE);
  const fits = Math.ceil(box.clientHeight / rowHigh) + ROWS_SPARE * 2;
  const last = Math.min(patches.length, first + fits);
  if (list.drawnFrom === first && list.drawnTo === last) {
    return;
  }
  list.drawnFrom = first;
  list.drawnTo = last;

  const rows = [];
  for (let at = first; at < last; at += 1) {
    const { name } = patches[at];
    const row = document.createElement("div");
    row.textContent = name;
    row.title = name;
    row.dataset.at = String(at);
    row.id = `${box.id}-row-${at}`;
    row.setAttribute("role", "option");
    row.setAttribute("aria-setsize", String(patches.length));
    row.setAttribute("aria-posinset", String(at + 1));
    paint(list, row, at);
    rows.push(row);
  }
  drawnRows.replaceChildren(...rows);
  drawnRows.style.transform = `translateY(${first * rowHigh}px)`;
  pointAtTheActiveRow(list);
}

/**
 * Mark a row, or not, as the module drawing the list decides.
 * @param {LongList} list
 * @param {HTMLElement} row
 * @param {number} at
 */
function paint(list, row, at) {
  const marked = list.marked(at);
  row.setAttribute("aria-selected", String(marked));
  row.classList.toggle(list.mark, marked);
}

/**
 * Tell assistive technology which row the keyboard is on, where that row is drawn.
 * @param {LongList} list
 */
function pointAtTheActiveRow({ box, active, drawnFrom, drawnTo }) {
  if (active !== null && active >= drawnFrom && active < drawnTo) {
    box.setAttribute("aria-activedescendant", `${box.id}-row-${active}`);
  } else {
    box.removeAttribute("aria-activedescendant");
  }
}
