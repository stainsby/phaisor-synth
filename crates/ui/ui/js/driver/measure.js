/*
  Writing down where every control ended up, for a run started with `--measure`.

  This is what makes the screen checkable by machine: a test starts the instrument with nobody
  present and reads what it displays. The page is the only thing that knows where an element ended
  up, because the layout engine is here; the Rust side only writes what this hands it.

  Everything is reported as the browser reports it: no arithmetic, no rounding, no judgement of
  whether a number is right. What a number means is the test's business, so that the thing
  measured and the thing deciding cannot agree by accident.

  `scrollWidth` and `scrollHeight` are the room an element's contents need and `clientWidth` and
  `clientHeight` the room they were given, which is how a word leaving its button is caught.
  Neither pair is the box on the screen, which for a button in a run is scaled down to make its own
  gap; comparing across them would make every such button look as though its word had left it.

  implements: CAP.UI.RUN
*/

import { chosenIn } from "../chooser.js";
import { keysHeld } from "../computer-keys.js";
import { dialsOnScreen } from "../dial.js";
import { byId } from "../elements.js";
import { current, described } from "../instrument.js";
import { accessibleName, roleOf } from "./accessible.js";

/** @import { Measured } from "../../../types/page.js" */

/* Everything that occupies tiles, whether the markup calls it a tile or the dial builder made
   it. */
const TILES = ".tile, .dial-cell, .graph-3, .pitch-cell";

/* The things on this screen that are drawn over everything else when a press opens them: the list
   a drop-down opens (the algorithm grid included), the settings popup, the two dialogues the
   instrument puts, and the bank manager. Named rather than found by shape, so that a run reports
   nothing where nothing is open, which is itself the finding when a press was meant to open
   something. */
const OVER_THE_TOP = ".chooser > .list, #cog-menu, #naming, #asking, #bank-manager";

/* Everything a player can reach or operate, for the accessibility rows. */
const OPERABLE =
  "button, input, select, textarea, [tabindex]:not([tabindex='-1']), " +
  "[role=option], [role=listbox], [role=button], [role=dialog], dialog[open]";

/**
 * Words with their white space collapsed to single spaces and trimmed.
 * @param {string} words
 */
function flat(words) {
  return words.replace(/\s+/g, " ").trim();
}

/**
 * A row with no box: a statement about the screen or the run rather than a place on the screen.
 * Its words are taken with their white space collapsed, since a row is one line of tab-separated
 * fields.
 * @param {string} kind
 * @param {string} name
 * @param {string} label
 * @param {string} within
 * @returns {Measured}
 */
export function statement(kind, name, label, within) {
  return {
    kind,
    name: flat(name),
    label: flat(label),
    within: flat(within),
    x: 0,
    y: 0,
    wide: 0,
    high: 0,
    text_wide: 0,
    text_high: 0,
    fits_wide: 0,
    fits_high: 0,
  };
}

/**
 * The rows of one measurement, and what the rows already written say about the screen.
 */
class Measurement {
  constructor() {
    /** @type {Measured[]} */
    this.rows = [];
    /** How many rows of each kind each place holds so far, for numbering them. */
    this.counted = /** @type {Map<string, number>} */ (new Map());
    /** Every measured tile, with the name its row was given. */
    this.tiles = /** @type {Map<Element, string>} */ (new Map());
  }

  /**
   * The next number for a row of this kind in this place.
   * @param {string} kind
   * @param {string} home
   */
  place(kind, home) {
    const key = `${kind}\u0000${home}`;
    const next = (this.counted.get(key) ?? 0) + 1;
    this.counted.set(key, next);
    return next;
  }

  /**
   * A row for an element, with its box and the room its contents need and were given.
   * @param {string} kind
   * @param {string} name
   * @param {string} label
   * @param {string} within
   * @param {Element} element
   */
  boxed(kind, name, label, within, element) {
    const box = element.getBoundingClientRect();
    this.rows.push({
      kind,
      name,
      label: label.replace(/[\t\n]/g, " "),
      within,
      x: box.x,
      y: box.y,
      wide: box.width,
      high: box.height,
      text_wide: element.scrollWidth,
      text_high: element.scrollHeight,
      fits_wide: element.clientWidth,
      fits_high: element.clientHeight,
    });
  }

  /**
   * A control's row. Every row's name is its own and the same at any size, so that two runs can be
   * laid side by side: its place, its number in that place, and its label where it has one. The
   * label is also given on its own, since picking it out of the name would need a rule about where
   * the name ends.
   * @param {string} kind
   * @param {string | undefined} label
   * @param {string} within
   * @param {Element} element
   */
  add(kind, label, within, element) {
    const own = (label ?? "").trim().slice(0, 40);
    this.boxed(kind, `${within} ${this.place(kind, within)} ${own}`, own, within, element);
  }

  /**
   * A statement read whole rather than cut to a label's length, such as a question whose count is
   * at its end, named for itself.
   * @param {string} kind
   * @param {string} name
   * @param {string} label
   * @param {Element} element
   */
  whole(kind, name, label, element) {
    this.boxed(kind, name, label, name, element);
  }

  /**
   * A statement with no box.
   * @param {string} kind
   * @param {string} name
   * @param {string} label
   * @param {string} within
   */
  said(kind, name, label, within) {
    this.rows.push(statement(kind, name, label, within));
  }

  /**
   * The tile that holds an element, by the name its row was given, or "nothing". It climbs past a
   * cell that was not measured, such as a dial inside the pitch control's two-by-two cell.
   * @param {Element} element
   */
  holder(element) {
    let at = element.closest(TILES);
    while (at !== null) {
      const found = this.tiles.get(at);
      if (found !== undefined) {
        return found;
      }
      at = at.parentElement?.closest(TILES) ?? null;
    }
    return "nothing";
  }
}

/**
 * A group's own name, or its id where it has none.
 * @param {Element} element
 */
function named(element) {
  return element.querySelector(":scope > .name")?.textContent ?? element.id;
}

/**
 * What an element is inside: its group, else its panel, else "nothing", which on a screen whose
 * rule is that every control occupies tiles is a finding in itself.
 * @param {Element} element
 */
function groupOf(element) {
  const group = element.closest(".group");
  if (group !== null) {
    return named(group);
  }
  return element.closest(".panel")?.id ?? "nothing";
}

/**
 * Whether an element is open: a dialogue by its `open`, anything else by its `hidden`, and either
 * only where it has a box.
 * @param {Element} element
 */
function isOpen(element) {
  const shut =
    element instanceof HTMLDialogElement
      ? !element.open
      : element instanceof HTMLElement && element.hidden;
  return !shut && element.getClientRects().length > 0;
}

/**
 * How much of an element can be seen after every ancestor that clips has had its effect: a list
 * hanging below its control would be cut by a tile that clipped it while its own box still
 * reported the full size. A fixed element is clipped by the window and nothing else.
 * @param {Element} element
 * @returns {[number, number]}
 */
function visiblePart(element) {
  const box = element.getBoundingClientRect();
  let [left, top, right, bottom] = [box.left, box.top, box.right, box.bottom];
  let at = getComputedStyle(element).position === "fixed" ? null : element.parentElement;
  while (at !== null) {
    const style = getComputedStyle(at);
    if (style.overflowX !== "visible" || style.overflowY !== "visible") {
      const clip = at.getBoundingClientRect();
      left = Math.max(left, clip.left);
      top = Math.max(top, clip.top);
      right = Math.min(right, clip.right);
      bottom = Math.min(bottom, clip.bottom);
    }
    at = at.parentElement;
  }
  const wide = Math.min(right, window.innerWidth) - Math.max(left, 0);
  const high = Math.min(bottom, window.innerHeight) - Math.max(top, 0);
  return [Math.max(0, wide), Math.max(0, high)];
}

/**
 * Everything a press opened, and how much of it can be seen. Here `fits` means what can be seen:
 * for something drawn over the screen that differs from the room its contents were given, and the
 * difference is what is checked.
 * @param {Measurement} m
 */
function revealed(m) {
  for (const el of document.querySelectorAll(OVER_THE_TOP)) {
    if (!isOpen(el)) {
      continue;
    }
    const box = el.getBoundingClientRect();
    const [seenWide, seenHigh] = visiblePart(el);
    m.rows.push({
      kind: "revealed",
      name: el.id === "" ? `${groupOf(el)} list` : el.id,
      label: el.id === "" ? "list" : el.id,
      within: groupOf(el),
      x: box.x,
      y: box.y,
      wide: box.width,
      high: box.height,
      text_wide: el.scrollWidth,
      text_high: el.scrollHeight,
      fits_wide: seenWide,
      fits_high: seenHigh,
    });
  }
}

/**
 * The box a question is drawn in, and its words. The dialogue itself is the full-window dimmer, so
 * its own box is the window, and comparing it at two sizes would teach nothing.
 * @param {Measurement} m
 */
function asked(m) {
  for (const question of document.querySelectorAll("#asking, #naming")) {
    if (!isOpen(question)) {
      continue;
    }
    for (const [what, selector] of [
      ["box", ".box"],
      ["words", ".box p"],
    ]) {
      const el = question.querySelector(selector);
      if (el !== null && el.getClientRects().length > 0) {
        m.boxed("asked", `${question.id} ${what}`, what, question.id, el);
      }
    }
  }
}

/**
 * Panels, and groups, each named by its own name and said to be in its panel: which panel a
 * control is in is what `ST.SCREEN.01`'s third criterion asks.
 * @param {Measurement} m
 */
function panelsAndGroups(m) {
  document.querySelectorAll(".panel").forEach((el) => m.add("panel", el.id, "screen", el));
  for (const el of document.querySelectorAll(".group")) {
    m.boxed("group", named(el), named(el), el.closest(".panel")?.id ?? "nothing", el);
  }
}

/**
 * Every cell of the grid. Only the outermost of a cell inside another cell of the same group: the
 * dial inside the pitch control's cell is not itself a cell of the grid. Across groups both count,
 * since the settings popup's tiles hang from the tile the cog sits in and are a grid of their own.
 * @param {Measurement} m
 */
function tiles(m) {
  for (const el of document.querySelectorAll(TILES)) {
    const outer = el.parentElement?.closest(TILES) ?? null;
    if (outer !== null && outer.closest(".group") === el.closest(".group")) {
      continue;
    }
    const group = groupOf(el);
    const name = `${group} ${m.place("tile", group)} `;
    m.tiles.set(el, name);
    m.boxed("tile", name, "", group, el);
  }
}

/**
 * A button's name: the one the code gave it, its words, its hover text, or its id. A button that
 * holds only a picture has no words, though the markup's layout leaves spaces in it.
 * @param {HTMLElement} el
 */
function buttonName(el) {
  return el.dataset.name || el.textContent?.trim() || el.title || el.id;
}

/**
 * Every button that is drawn, and every greyed one again. A button made `offstage` is not on the
 * screen, as a bank manager column's actions are not for HOME.
 * @param {Measurement} m
 */
function buttons(m) {
  for (const el of document.querySelectorAll("button")) {
    if (!el.classList.contains("offstage")) {
      m.add("button", buttonName(el), m.holder(el), el);
    }
  }
  for (const el of document.querySelectorAll("button:disabled")) {
    if (el instanceof HTMLElement && !el.classList.contains("offstage")) {
      m.add("greyed", buttonName(el), m.holder(el), el);
    }
  }
}

/**
 * The label written with a dial's drawing, which is what the player reads.
 * @param {Element} el
 */
function dialLabel(el) {
  return el.closest(".dial-cell, .pitch-cell")?.querySelector(".dial-label")?.textContent ?? null;
}

/**
 * Every dial by its label, every dial greyed because it does nothing at present by the key it is
 * kept under, every slider, and each dial's readings with the room they need and have.
 * @param {Measurement} m
 */
function dials(m) {
  for (const [key, found] of dialsOnScreen) {
    if (found.svg.classList.contains("dimmed")) {
      m.add("faded", key, m.holder(found.svg), found.svg);
    }
  }
  document
    .querySelectorAll("svg.dial")
    .forEach((el) => m.add("dial", dialLabel(el) ?? "", m.holder(el), el));
  for (const el of document.querySelectorAll("input[type=range]")) {
    if (el instanceof HTMLInputElement) {
      m.add("slider", el.dataset.name || el.id, m.holder(el), el);
    }
  }
  for (const [key, found] of dialsOnScreen) {
    found.boxes.forEach((box, ring) => {
      if (box !== null) {
        m.whole("reading", `${key} ${ring}`, box.value, box);
      }
    });
  }
}

/**
 * Each patch a list is showing and where it is, and each list's own box. A row is reported by its
 * own position, which is what the promise that choosing a patch does not move the list is about;
 * a row outside the drawn window is not on the screen and is not reported.
 * @param {Measurement} m
 */
function patchLists(m) {
  for (const el of document.querySelectorAll(".patch-rows div[data-at]")) {
    m.add("patch", el.textContent ?? "", el.closest(".patch-rows")?.id ?? "nothing", el);
  }
  document.querySelectorAll(".patch-rows").forEach((el) => m.add("list", el.id, el.id, el));
}

/**
 * What the search boxes hold and what the question says, with its button's word.
 * @param {Measurement} m
 */
function searchesAndQuestion(m) {
  for (const el of document.querySelectorAll("input.search")) {
    if (el instanceof HTMLInputElement) {
      m.whole("typed", el.id, el.value, el);
    }
  }
  const asking = byId("asking", HTMLDialogElement);
  if (asking.open) {
    m.whole("said", "asking", byId("asking-what").textContent ?? "", asking);
    const yes = byId("asking-yes");
    m.whole("said", "asking-yes", yes.textContent ?? "", yes);
  }
}

/**
 * What the save box offers while it is open: the name, the bank, whether it says HOME is
 * read-only, its button's word and what it says is wrong.
 * @param {Measurement} m
 */
function savingBox(m) {
  if (!byId("naming", HTMLDialogElement).open) {
    return;
  }
  const field = byId("naming-what", HTMLInputElement);
  m.whole("typed", "naming-what", field.value, field);
  m.whole("said", "naming-into", chosenIn("naming-into") ?? "", byId("naming-into"));
  const aside = byId("naming-home");
  m.whole("said", "naming-home", aside.hidden ? "hidden" : "shown", aside);
  const yes = byId("naming-yes");
  m.whole("said", "naming-yes", yes.textContent ?? "", yes);
  const problem = byId("naming-problem");
  m.whole("said", "naming-problem", problem.textContent ?? "", problem);
}

/**
 * Which bank each of the bank manager's columns shows, while it is open.
 * @param {Measurement} m
 */
function bankColumns(m) {
  if (!byId("bank-manager", HTMLDialogElement).open) {
    return;
  }
  for (const id of ["left-bank", "right-bank"]) {
    m.whole("said", id, chosenIn(id) ?? "", byId(id));
  }
}

/**
 * Each list's heading and its hover text, the status bar's whole text and its three readings, the
 * setup menu's and the bank manager's own lines, and what the computer keyboard holds. The whole
 * text shows anything put in the status bar beside the three readings, whatever it is called.
 * @param {Measurement} m
 */
function linesOfText(m) {
  for (const heading of ["upper-name", "lower-name"]) {
    const el = byId(heading);
    m.whole("said", heading, el.textContent ?? "", el);
    m.whole("hover", heading, el.title, el);
  }
  const bar = document.querySelector("footer");
  if (bar !== null) {
    m.whole("said", "status-bar", bar.textContent ?? "", bar);
  }
  for (const reading of ["in-reads", "out-reads", "rate", "setup-problem", "bank-report"]) {
    const el = byId(reading);
    m.whole("said", reading, el.textContent ?? "", el);
  }
  const keysHelp = byId("computer-keys-help");
  m.whole("keys", "computer keys", `${keysHeld()} held; ${keysHelp.textContent ?? ""}`, keysHelp);
}

/**
 * The colours the Algorithm group's actions are drawn in, and the theme's own values to compare
 * them with.
 * @param {Measurement} m
 */
function colours(m) {
  for (const el of document.querySelectorAll(".toolcol > .btn")) {
    if (el instanceof HTMLElement) {
      const drawnIn = getComputedStyle(el);
      m.whole(
        "colour",
        el.dataset.name ?? "",
        `${drawnIn.color} on ${drawnIn.borderTopColor} filled ${drawnIn.backgroundColor}`,
        el,
      );
    }
  }
  const theme = getComputedStyle(document.documentElement);
  for (const name of ["--loud", "--speed", "--stop", "--ink", "--line", "--quiet"]) {
    m.said("theme", name, theme.getPropertyValue(name), "screen");
  }
}

/**
 * What is in the selected state, one row each: a dial by its disk, which says the whole control
 * is selected, and a selected connection in the routing picture, which keeps a selected state of
 * its own that selecting a dial does not clear, reported so that the gap stays visible.
 * @param {Measurement} m
 */
function selected(m) {
  document
    .querySelectorAll(".dial-disk.chosen")
    .forEach((el) => m.add("selected", dialLabel(el) ?? "dial", m.holder(el), el));
  document
    .querySelectorAll(".wire.chosen")
    .forEach((el) => m.add("selected", "wire", m.holder(el), el));
}

/**
 * What each run of picture buttons says is chosen, which of its buttons are lit, and each button's
 * hover text, against the run's identifier, since the words need not sit in the run's own tile.
 * A run with no words is reported with empty words, so that it is a finding rather than an absence.
 * @param {Measurement} m
 */
function runsOfButtons(m) {
  for (const run of document.querySelectorAll(".bgroup.icons[id], .bgroup.icons > .row[id]")) {
    const runButtons = [...run.querySelectorAll("button")];
    if (runButtons.length === 0) {
      continue;
    }
    const reading = document.querySelector(`.choice-name[data-names="${run.id}"]`);
    const box = run.getBoundingClientRect();
    m.rows.push({
      kind: "chosen",
      name: run.id,
      label: reading?.textContent ?? "",
      within: run.id,
      x: box.x,
      y: box.y,
      wide: box.width,
      high: box.height,
      text_wide: reading?.scrollWidth ?? 0,
      text_high: reading?.scrollHeight ?? 0,
      fits_wide: reading?.clientWidth ?? 0,
      fits_high: reading?.clientHeight ?? 0,
    });
    for (const button of runButtons) {
      if (button.classList.contains("on")) {
        m.add("lit", button.dataset.name || button.textContent || "", run.id, button);
      }
      m.whole("hover", `${run.id} ${button.dataset.name ?? ""}`, button.title, button);
    }
  }
}

/**
 * Whether the page refuses a right-click on a dial, in the upper search box and on the Split
 * slider: the web view's own menu is to open only where text is typed.
 * @param {Measurement} m
 */
function rightClicks(m) {
  /** @type {[string, Element | null][]} */
  const places = [
    ["a dial", document.querySelector(".dial-disk")],
    ["upper-search", byId("upper-search")],
    ["split slider", byId("split-point")],
  ];
  for (const [name, element] of places) {
    if (element !== null) {
      const allowed = element.dispatchEvent(
        new MouseEvent("contextmenu", { bubbles: true, cancelable: true, button: 2 }),
      );
      m.whole("right-click", name, allowed ? "menu" : "no menu", element);
    }
  }
}

/**
 * Whether a switch is on.
 * @param {Element} el
 */
function onOrOff(el) {
  return el.getAttribute("aria-pressed") === "true" ? "on" : "off";
}

/**
 * While the settings menu is open: whether a pointer at the centre of each switch reaches it, what
 * every setting in it reads, so that a check can ask what Defaults put back and what it left, and
 * each button's hover text in its runs of buttons that show words, named for the run and the
 * button's words. A run of picture buttons has its hover text reported by `runsOfButtons`.
 * @param {Measurement} m
 */
function settingsMenu(m) {
  const menu = byId("cog-menu");
  if (menu.hidden) {
    return;
  }
  for (const el of menu.querySelectorAll("button.toggle[id]")) {
    const box = el.getBoundingClientRect();
    const there = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
    const reached = there !== null && el.contains(there);
    m.whole("reaches", el.id, `${onOrOff(el)}${reached ? ", reached" : ", not reached"}`, el);
  }
  for (const el of menu.querySelectorAll("svg.dial")) {
    const cell = el.closest(".dial-cell");
    const readings = cell === null ? [] : [...cell.querySelectorAll("input.reading")];
    m.whole(
      "setting",
      dialLabel(el) ?? "",
      readings.map((box) => (box instanceof HTMLInputElement ? box.value : "")).join(" "),
      el,
    );
  }
  for (const run of menu.querySelectorAll(".bgroup[id]")) {
    const lit = run.querySelector("button.on");
    const words = lit instanceof HTMLElement ? lit.title || lit.textContent || "" : "none";
    m.whole("setting", run.id, words, run);
    if (!run.classList.contains("icons")) {
      for (const button of run.querySelectorAll("button")) {
        m.whole("hover", `${run.id} ${flat(button.textContent ?? "")}`, button.title, button);
      }
    }
  }
  menu
    .querySelectorAll("button.toggle[id]")
    .forEach((el) => m.whole("setting", el.id, onOrOff(el), el));
  menu
    .querySelectorAll(".chooser[id]")
    .forEach((el) => m.whole("setting", el.id, chosenIn(el.id) ?? "", el));
  const keysHelp = byId("computer-keys-help");
  m.whole("said", "computer-keys-help", keysHelp.textContent ?? "", keysHelp);
}

/**
 * Each connection in the routing picture: how wide its line and the band around it that takes a
 * press are drawn on the screen, its stroke in the drawing's units times the drawing's scale.
 * @param {Measurement} m
 * @param {SVGSVGElement} drawing
 */
function wires(m, drawing) {
  const scale = drawing.getScreenCTM()?.a ?? 0;
  for (const wire of drawing.querySelectorAll(".wire")) {
    const line = wire.querySelector(".wire-line");
    const grab = wire.querySelector(".wire-grab");
    if (line === null || grab === null || !(wire instanceof SVGElement)) {
      continue;
    }
    /** @param {Element} part */
    const width = (part) => (parseFloat(getComputedStyle(part).strokeWidth) * scale).toFixed(2);
    m.whole("wire", wire.dataset.modulates ?? "", `line ${width(line)}; band ${width(grab)}`, line);
  }
}

/**
 * The connections drawn, the carriers and the operator being edited, so that a check can ask what
 * a gesture changed.
 * @param {Measurement} m
 * @param {SVGSVGElement} drawing
 */
function wiring(m, drawing) {
  /**
   * @param {string} selector
   * @param {string} field
   */
  const each = (selector, field) =>
    [...drawing.querySelectorAll(selector)]
      .map((el) => (el instanceof SVGElement ? (el.dataset[field] ?? "") : ""))
      .sort();
  const inHand = described() ? String(current().selected) : "";
  m.whole(
    "wiring",
    "algorithm",
    `modulates ${each(".wire", "modulates").join(" ")}; carriers ` +
      `${each("g.op[data-carrier]", "op").join(" ")}; in hand ${inHand}`,
    drawing,
  );
}

/**
 * For each operator's box and its two marks, fifteen points spread across it and how many a
 * pointer would land on inside that operator, which is what a press or a drop there reaches.
 * @param {Measurement} m
 * @param {SVGSVGElement} drawing
 */
function landings(m, drawing) {
  const parts = [
    ["box", ".op-box"],
    ["speaker", ".op-speaker-hit"],
    ["feedback", ".op-mark-hit"],
  ];
  for (const group of drawing.querySelectorAll("g.op")) {
    for (const [part, selector] of parts) {
      const el = group.querySelector(selector);
      if (el === null || !(group instanceof SVGElement)) {
        continue;
      }
      const box = el.getBoundingClientRect();
      let landed = 0;
      let tried = 0;
      for (const across of [0.1, 0.3, 0.5, 0.7, 0.9]) {
        for (const down of [0.2, 0.5, 0.8]) {
          tried += 1;
          const there = document.elementFromPoint(
            box.x + box.width * across,
            box.y + box.height * down,
          );
          if (there !== null && group.contains(there)) {
            landed += 1;
          }
        }
      }
      m.whole("lands", `op ${group.dataset.op ?? ""} ${part}`, `${landed} of ${tried}`, el);
    }
  }
}

/**
 * What the routing picture shows and whether a pointer lands where it should on it.
 * @param {Measurement} m
 */
function routing(m) {
  const drawing = document.querySelector("#algorithm-drawing svg");
  if (drawing instanceof SVGSVGElement) {
    wires(m, drawing);
    wiring(m, drawing);
    landings(m, drawing);
  }
}

/**
 * Whether an element is on the screen to be reached: it has a box, is not made invisible, and is
 * not in a part of the screen set aside.
 * @param {Element} el
 */
function isDrawn(el) {
  return (
    el.getClientRects().length > 0 &&
    getComputedStyle(el).visibility !== "hidden" &&
    el.closest(".offstage") === null
  );
}

/**
 * What each reading box is called by: its dial's key and ring, and its dial's label.
 * @returns {Map<Element, { name: string, label: string }>}
 */
function readingBoxes() {
  const boxes = new Map();
  for (const [key, found] of dialsOnScreen) {
    found.boxes.forEach((box, ring) => {
      if (box !== null) {
        boxes.set(box, { name: `${key} ${ring}`, label: found.label.textContent ?? "" });
      }
    });
  }
  return boxes;
}

/**
 * An element's identifier for the accessibility rows: its id, else its `data-name`, else an
 * operator's number, else where it is and what it is called.
 * @param {Element} el
 */
function identify(el) {
  if (el.id !== "") {
    return el.id;
  }
  const name = el.getAttribute("data-name");
  if (name !== null && name !== "") {
    return name;
  }
  if (el.matches("g.op[data-op]")) {
    return `op ${el.getAttribute("data-op")}`;
  }
  const home = el.parentElement?.closest("[id]")?.id ?? "page";
  return `${home} ${roleOf(el) || el.localName} ${accessibleName(el).slice(0, 40)}`;
}

/**
 * For every element a player can reach or operate that is drawn, its role and its accessible
 * name, one row each; and for every drop-down's button, what it says it opens. A reading box is
 * named by its dial's key and ring and placed within its dial's label, so that a check can ask
 * whether it is named after its dial. Statements with no box, so that they take no part in the
 * checks of where things are.
 * @param {Measurement} m
 */
function accessibility(m) {
  const readings = readingBoxes();
  for (const el of document.querySelectorAll(OPERABLE)) {
    if (!isDrawn(el)) {
      continue;
    }
    const reading = readings.get(el);
    const name = reading?.name ?? identify(el);
    const within = reading?.label ?? groupOf(el);
    m.said("role", name, roleOf(el), within);
    m.said("named", name, accessibleName(el), within);
  }
  for (const el of document.querySelectorAll(".chooser > button.shown")) {
    if (isDrawn(el) && el instanceof HTMLElement) {
      const box = el.parentElement;
      const called = box instanceof HTMLElement ? (box.dataset.name ?? "") : "";
      m.said("drop-down", identify(el), el.getAttribute("aria-haspopup") ?? "", called);
    }
  }
}

/**
 * Measure the whole screen.
 * @returns {Measured[]}
 */
export function measureTheScreen() {
  const m = new Measurement();
  revealed(m);
  asked(m);
  panelsAndGroups(m);
  tiles(m);
  buttons(m);
  dials(m);
  patchLists(m);
  searchesAndQuestion(m);
  savingBox(m);
  bankColumns(m);
  linesOfText(m);
  colours(m);
  selected(m);
  runsOfButtons(m);
  rightClicks(m);
  settingsMenu(m);
  routing(m);
  accessibility(m);
  return m.rows;
}
