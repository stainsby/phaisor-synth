/*
  The Algorithm group: the routing drawing, the operator actions beside it, and the Presets picker.

  The drawing is the instrument's, replaced whole on every redraw. On it, one press is any of
  several gestures, decided when the pointer comes up: moved onto another operator, it routes this
  operator into that one as a modulator; not moved, a press on the speaker switches whether this
  operator is a carrier and selects it, and a press anywhere else on the box selects it; moved but
  released elsewhere, it selects it. Shift or Ctrl adds this operator to the selection or removes
  it. A connection is selected by a press and removed by a second press or by Delete.

  From the keyboard each operator is a button: Enter or Space selects it, with Shift or Ctrl adding
  to the selection. Routing and the speaker are reached by pointer, or by choosing a preset.

  implements: CAP.UI.ALGORITHM.WIRE
*/

import { caret } from "./buttons.js";
import { moveAmongOptions } from "./chooser.js";
import { byId, svgElement } from "./elements.js";
import { act, current, invoke } from "./instrument.js";
import { addPopup, closePopup, togglePopup } from "./popups.js";

/** @import { View } from "../../types/page.js" */

/* How far a press must move, in screen pixels, before it is a drag rather than a press: a hand
   pressing a speaker moves a pixel or two without meaning to. Well under the smallest box drawn,
   so any drag that reaches another box has passed it. */
const DRAG_FROM = 5;

/**
 * A press on an operator, from the moment the pointer goes down until it comes up.
 * @typedef {object} Press
 * @property {number} from The operator pressed.
 * @property {boolean} speaker Whether the press was on its speaker.
 * @property {{ x: number, y: number }} at Where a connection drawn from it starts, in the
 *   drawing's units.
 * @property {number} x
 * @property {number} y
 * @property {boolean} moved
 * @property {boolean} adding Whether Shift or Ctrl was held.
 */

/** @type {Press | null} */
let pressing = null;

/** The routing drawing, where one is drawn. */
function drawing() {
  return document.querySelector("#algorithm-drawing svg");
}

/**
 * Every element in the drawing that a selector matches, as SVG elements.
 * @param {ParentNode} within
 * @param {string} selector
 * @returns {SVGElement[]}
 */
function every(within, selector) {
  return [...within.querySelectorAll(selector)].filter((found) => found instanceof SVGElement);
}

/**
 * The two operators a connection joins, from its `data-modulates`.
 * @param {SVGElement} wire
 */
function joins(wire) {
  const [from, to] = (wire.dataset.modulates ?? "").split("-").map(Number);
  return { from, to };
}

/**
 * The foot of an operator's box, in the drawing's units: where a connection dragged from it starts.
 * @param {Element} box
 */
function footOf(box) {
  return {
    x: Number(box.getAttribute("x")) + Number(box.getAttribute("width")) / 2,
    y: Number(box.getAttribute("y")) + Number(box.getAttribute("height")),
  };
}

/**
 * The operator under the pointer, or null.
 * @param {MouseEvent} event
 */
function operatorUnder(event) {
  const group = document.elementFromPoint(event.clientX, event.clientY)?.closest("g.op");
  return group instanceof SVGElement ? Number(group.dataset.op) : null;
}

/**
 * Whether one operator already reaches another through the routing drawn.
 * @param {SVGSVGElement} svg
 * @param {number} from
 * @param {number} to
 */
function reaches(svg, from, to) {
  const edges = every(svg, ".wire").map(joins);
  const seen = new Set([from]);
  const waiting = [from];
  for (let here = waiting.pop(); here !== undefined; here = waiting.pop()) {
    if (here === to) {
      return true;
    }
    for (const edge of edges) {
      if (edge.from === here && !seen.has(edge.to)) {
        seen.add(edge.to);
        waiting.push(edge.to);
      }
    }
  }
  return false;
}

/**
 * The line that follows the pointer while a connection is being made. A drag that would close a
 * loop turns its target red while it is over it; the engine decides what closes a loop, and this
 * only shows what it would say.
 * @param {SVGSVGElement} svg
 * @param {PointerEvent} event
 * @param {Press} press
 */
function drawDrag(svg, event, press) {
  const toDrawing = svg.getScreenCTM()?.inverse();
  if (toDrawing === undefined) {
    return;
  }
  const here = new DOMPoint(event.clientX, event.clientY).matrixTransform(toDrawing);
  let line = svg.querySelector("#dragging");
  if (line === null) {
    line = svgElement("path", { id: "dragging" });
    svg.append(line);
  }
  line.setAttribute("d", `M${press.at.x} ${press.at.y} L${here.x} ${here.y}`);
  const onto = operatorUnder(event);
  const wouldLoop = onto !== null && onto !== press.from && reaches(svg, onto, press.from);
  line.classList.toggle("refused", wouldLoop);
  for (const group of every(svg, "g.op")) {
    group.classList.toggle("target", wouldLoop && Number(group.dataset.op) === onto);
  }
}

/** Take away the line being dragged and any refused target. */
function clearDrag() {
  const svg = drawing();
  if (svg === null) {
    return;
  }
  svg.querySelector("#dragging")?.remove();
  for (const group of every(svg, "g.op")) {
    group.classList.remove("target");
  }
}

/**
 * What a press that has come up does.
 * @param {Press} press
 * @param {number | null} onto The operator it came up over.
 */
function release(press, onto) {
  if (press.moved && onto !== null && onto !== press.from) {
    void act("connect", { from: press.from, to: onto });
  } else if (!press.moved && press.speaker) {
    void act("toggle_carrier", { which: press.from, adding: press.adding });
  } else {
    void act(press.adding ? "pick_also" : "select", { which: press.from });
  }
}

/**
 * Make one operator's box pressable by pointer and keyboard. A press anywhere on the box starts the
 * same gesture, its marks included: they cover most of the box.
 * @param {SVGSVGElement} svg
 * @param {SVGElement} group
 */
function bindOperatorBox(svg, group) {
  const which = Number(group.dataset.op);
  const box = group.querySelector(".op-box");
  group.setAttribute("tabindex", "0");
  group.setAttribute("role", "button");
  group.setAttribute(
    "aria-label",
    `Operator ${which}${group.dataset.carrier === "yes" ? ", carrier" : ""}`,
  );
  group.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || box === null) {
      return;
    }
    event.stopPropagation();
    const pressed = event.target instanceof Element ? event.target : box;
    pressing = {
      from: which,
      speaker: pressed.closest(".op-speaker-hit") !== null,
      at: footOf(box),
      x: event.clientX,
      y: event.clientY,
      moved: false,
      adding: event.shiftKey || event.ctrlKey || event.metaKey,
    };
    /* The whole drawing captures the pointer, so that the release is heard however far it went. A
       browser refuses capture to a pointer it does not count as pressed, such as one a test
       dispatches; the release then arrives by bubbling, so the refusal is expected and not an
       error. */
    try {
      svg.setPointerCapture(event.pointerId);
    } catch {
      // Heard by bubbling instead.
    }
  });
  group.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" && event.key !== " ") {
      return;
    }
    event.preventDefault();
    void act(event.shiftKey || event.ctrlKey || event.metaKey ? "pick_also" : "select", { which });
  });
}

/**
 * A press on a connection selects it; a press on a selected one removes it.
 * @param {SVGSVGElement} svg
 * @param {SVGElement} wire
 */
function bindWire(svg, wire) {
  wire.addEventListener("pointerdown", (event) => {
    event.stopPropagation();
    if (wire.classList.contains("chosen")) {
      void act("disconnect", joins(wire));
      return;
    }
    for (const other of every(svg, ".wire")) {
      other.classList.remove("chosen");
    }
    wire.classList.add("chosen");
  });
}

/**
 * Bind the gestures on a freshly drawn routing drawing.
 * @param {SVGSVGElement} svg
 */
function bindDrawing(svg) {
  for (const group of every(svg, "g.op")) {
    bindOperatorBox(svg, group);
  }
  for (const wire of every(svg, ".wire")) {
    bindWire(svg, wire);
  }
  svg.addEventListener("pointermove", (event) => {
    if (pressing === null) {
      return;
    }
    if (
      !pressing.moved &&
      Math.hypot(event.clientX - pressing.x, event.clientY - pressing.y) < DRAG_FROM
    ) {
      return;
    }
    pressing.moved = true;
    drawDrag(svg, event, pressing);
  });
  svg.addEventListener("pointerup", (event) => {
    const press = pressing;
    pressing = null;
    clearDrag();
    if (press !== null) {
      release(press, operatorUnder(event));
    }
  });
  svg.addEventListener("pointercancel", () => {
    pressing = null;
    clearDrag();
  });
  // A press anywhere in the drawing deselects the connection; one on a connection selects it again.
  svg.addEventListener("pointerdown", () => {
    for (const wire of every(svg, ".wire")) {
      wire.classList.remove("chosen");
    }
  });
}

/**
 * Mark the operator being edited and the others selected, and decide whether Clone is available.
 * Being edited and being selected are drawn differently: the panels show the first, and the next
 * movement also reaches the second. Clone needs room for another operator and exactly one
 * selected, both answered by the instrument, and is decided here and nowhere else.
 * @param {View} view
 */
function markSelected(view) {
  for (const group of document.querySelectorAll("#algorithm-drawing g.op")) {
    if (!(group instanceof SVGElement)) {
      continue;
    }
    const which = Number(group.dataset.op);
    const selected = which === view.selected;
    const picked = !selected && view.picked[which - 1] === true;
    group.classList.toggle("selected", selected);
    group.classList.toggle("picked", picked);
    group.setAttribute("aria-pressed", String(selected || picked));
  }
  const clone = byId("op-clone", HTMLButtonElement);
  const room = view.room_for_another;
  clone.disabled = !room || !view.can_clone;
  clone.title = !room
    ? "Clone (all six operators are in use)"
    : view.can_clone
      ? "Clone"
      : "Clone (select one operator first)";
}

/**
 * Draw the routing and decide what can be done to the operators and the patch. The last operator
 * cannot be removed, and none added once all six are in use; Rename and Delete act on a saved patch
 * in a bank the player can change. Greying out says so before the instrument would refuse.
 * @param {View} view
 */
export function drawAlgorithm(view) {
  const place = byId("algorithm-drawing");
  // The drawing is replaced, so an operator holding the keyboard focus gives it to its successor.
  const focused = document.activeElement?.closest("#algorithm-drawing g.op");
  const keep = focused instanceof SVGElement ? focused.dataset.op : undefined;
  place.innerHTML = view.algorithm;
  markSelected(view);
  const svg = drawing();
  if (svg instanceof SVGSVGElement) {
    bindDrawing(svg);
  }
  if (keep !== undefined) {
    const successor = place.querySelector(`g.op[data-op="${keep}"]`);
    if (successor instanceof SVGElement) {
      successor.focus();
    }
  }
  byId("op-remove", HTMLButtonElement).disabled = view.how_many <= 1;
  byId("op-add", HTMLButtonElement).disabled = !view.room_for_another;
  const rename = byId("rename-patch", HTMLButtonElement);
  const remove = byId("delete-patch", HTMLButtonElement);
  rename.disabled = !view.can_rename_or_delete;
  remove.disabled = !view.can_rename_or_delete;
  // The hover text says why: a patch with no name has never been saved.
  const cannot = view.can_rename_or_delete
    ? ""
    : view.name_in_hand === ""
      ? " (save the patch first)"
      : " (HOME is read-only)";
  rename.title = `Rename${cannot}`;
  remove.title = `Delete${cannot}`;
}

/**
 * Fill the grid: one whole-tile button per algorithm with its picture inside and no text. The
 * pictures are the instrument's, drawn from the engine's routing table; the number is in the
 * hover text, since it says only where the algorithm sits in the DX7's table. A grid that could
 * not be drawn says so rather than opening empty, which would look like a popup that failed to
 * open.
 * @param {HTMLElement} grid
 */
async function fillPresetGrid(grid) {
  try {
    const pictures = /** @type {string[]} */ (await invoke("classic_pictures"));
    grid.replaceChildren(
      ...pictures.map((picture, index) => {
        const name = `Algorithm ${index + 1}`;
        const cell = document.createElement("div");
        cell.className = "tile";
        cell.setAttribute("role", "none");
        const button = document.createElement("button");
        button.type = "button";
        button.className = "btn";
        button.title = name;
        button.dataset.name = name;
        button.setAttribute("role", "option");
        button.setAttribute("aria-label", name);
        button.setAttribute("aria-selected", "false");
        button.tabIndex = -1;
        button.innerHTML = picture;
        button.addEventListener("click", (event) => {
          event.stopPropagation();
          closePopup("presets", document.activeElement === button);
          void act("pick_classic", { which: index + 1 });
        });
        cell.append(button);
        return cell;
      }),
    );
  } catch (error) {
    console.error("the algorithm pictures could not be drawn:", error);
    grid.textContent = "Algorithms unavailable";
  }
}

/**
 * The Presets picker: a full-size button with a caret, opening a grid of the algorithms' pictures,
 * since a list of thirty-two numbers would have to be memorised. Built once: the button applies an
 * algorithm rather than holding one, so it always reads the same, and the count is the
 * instrument's. The pictures are fetched the first time the grid opens, since the picker may
 * never be opened.
 * implements: CAP.UI.ALGORITHM.WIRE
 * uses: CAP.UI.CHOOSER.CHOOSE
 * uses: CAP.UI.BUTTON.PRESS
 */
export function fillClassicPicker() {
  const box = byId("classic-picker");
  if (box.childElementCount !== 0) {
    return;
  }
  box.classList.add("presets");
  const shown = document.createElement("button");
  shown.className = "shown btn";
  shown.type = "button";
  // A name a run driving the screen presses it by.
  shown.id = "presets";
  shown.dataset.name = "Algorithm";
  shown.setAttribute("aria-haspopup", "listbox");
  shown.setAttribute("aria-controls", "presets-grid");
  // Named for what it changes first, as every drop-down is, and holding the word it shows.
  shown.setAttribute("aria-label", "Algorithm presets");
  const label = document.createElement("span");
  label.className = "label";
  label.textContent = "Presets";
  shown.append(label, caret());

  const grid = document.createElement("div");
  grid.className = "list grid";
  grid.id = "presets-grid";
  grid.setAttribute("role", "listbox");
  grid.setAttribute("aria-label", "Algorithms");
  grid.addEventListener("keydown", (event) => {
    if (!moveAmongOptions(grid, event) && event.key === "Tab") {
      closePopup("presets");
    }
  });
  box.append(shown, grid);
  addPopup("presets", { panel: grid, opener: shown, lightsOpener: true });

  shown.addEventListener("click", (event) => {
    event.stopPropagation();
    if (togglePopup("presets")) {
      // A click from a key has no pointer position, and its `detail` is 0.
      void openPresetGrid(grid, event.detail === 0);
    }
  });
}

/**
 * Fill the preset grid the first time it opens, and put the keyboard focus on its first algorithm
 * where it was opened from the keyboard.
 * @param {HTMLElement} grid
 * @param {boolean} byKeyboard
 */
async function openPresetGrid(grid, byKeyboard) {
  if (grid.childElementCount === 0) {
    await fillPresetGrid(grid);
  }
  if (byKeyboard) {
    const first = grid.querySelector("button[role=option]");
    if (first instanceof HTMLButtonElement) {
      first.focus();
    }
  }
}

/** Bind the operator actions and the Delete key on a selected connection. */
export function bindAlgorithm() {
  // Each hands back the whole screen, as every command does.
  byId("op-add").addEventListener("click", () => void act("add_operator", {}));
  byId("op-remove").addEventListener("click", () => void act("remove_operator", {}));
  byId("op-reset").addEventListener("click", () => void act("reset_operator", {}));
  byId("op-clone").addEventListener(
    "click",
    () => void act("clone_operator", { which: current().selected }),
  );
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Delete" && event.key !== "Backspace") {
      return;
    }
    if (document.activeElement?.tagName === "INPUT") {
      return;
    }
    const chosen = document.querySelector("#algorithm-drawing .wire.chosen");
    if (chosen instanceof SVGElement) {
      void act("disconnect", joins(chosen));
    }
  });
}
