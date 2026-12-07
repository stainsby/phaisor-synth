/*
  The dial: one control drawn as a ring per band, with a reading box per band that has one.

  A band is worked by moving the pointer up and down rather than by tracing the ring, so the full
  sweep is the same number of pixels whatever size the ring is drawn. That number, the Shift factor
  and the wheel step all come from the instrument in its `gestures` constants, through `dials.js`.

  One ring on the whole screen is selected at a time: pressing a ring selects it, pressing it again
  deselects it, and the wheel and a double-click act on the selected ring only, never on whichever
  ring the pointer happens to be nearest.

  A gesture sends and does not wait for the answer, which redraws the screen when it comes (`Sent`
  in the page's types).

  From the keyboard each reading box is a spin button: Up and Down move its ring one wheel notch,
  Page Up and Page Down ten, and Shift makes either finer, as it does for the wheel.

  implements: CAP.UI.DIAL.DRAW
  implements: CAP.UI.DIAL.CHOOSE
  uses: CAP.UI.MARKS
*/

import * as Dials from "./dials.js";
import { setHover, svgElement, withReason } from "./elements.js";
import { constants } from "./instrument.js";

/** @import { Band, DialOnScreen, Label, Ring, Shape } from "../../types/page.js" */

/** Every dial on the screen, by the key it was built under, so it can be painted in place. */
export const dialsOnScreen = /** @type {Map<string, DialOnScreen>} */ (new Map());

/* A band's travel: 270 degrees with the gap at the bottom, or a whole circle where the band wraps,
   since a band that wraps has no ends to draw a gap between. */
const GAP_START = -135;
const GAP_SWEEP = 270;

/* How far out each ring sits in the dial's 96-unit drawing. A dial with three rings is drawn larger
   than one with two, because three rings in the space of two are too close to tell apart. */
const RADII_TWO = [36, 24];
const RADII_THREE = [36, 25, 14];

/* The keys that step a reading, in wheel notches. */
const NOTCHES_FOR_KEY = /** @type {Record<string, number>} */ ({
  ArrowUp: 1,
  ArrowDown: -1,
  PageUp: 10,
  PageDown: -10,
});

/**
 * A point on a ring, `fraction` of the way along its travel.
 * @param {number} radius
 * @param {number} fraction
 * @param {boolean} wraps
 * @returns {[number, number]}
 */
function bandPoint(radius, fraction, wraps) {
  const degrees = wraps ? 360 * fraction : GAP_START + GAP_SWEEP * fraction;
  const radians = (degrees * Math.PI) / 180;
  return [48 + radius * Math.sin(radians), 48 - radius * Math.cos(radians)];
}

/**
 * The path of a ring from one place along its travel to another.
 * @param {number} radius
 * @param {number} from
 * @param {number} to
 * @param {boolean} wraps
 */
function bandArc(radius, from, to, wraps) {
  const [x0, y0] = bandPoint(radius, from, wraps);
  const [x1, y1] = bandPoint(radius, to, wraps);
  const swept = (wraps ? 360 : GAP_SWEEP) * Math.abs(to - from);
  if (swept < 0.01) {
    return "";
  }
  if (swept > 359.9) {
    // A whole circle cannot be one arc, its two ends being the same point, so it is two halves.
    const [xm, ym] = bandPoint(radius, from + 0.5, wraps);
    return `M ${x0} ${y0} A ${radius} ${radius} 0 1 1 ${xm} ${ym} A ${radius} ${radius} 0 1 1 ${x1} ${y1}`;
  }
  return `M ${x0} ${y0} A ${radius} ${radius} 0 ${swept > 180 ? 1 : 0} ${to > from ? 1 : 0} ${x1} ${y1}`;
}

/** @type {{ key: string, index: number } | null} */
let selected = null;

/**
 * Select a ring, or deselect it where it is the selected one. Any other ring is deselected.
 * implements: CAP.UI.DIAL.CHOOSE
 * @param {string} key
 * @param {number} index
 */
export function chooseRing(key, index) {
  selected =
    selected !== null && selected.key === key && selected.index === index ? null : { key, index };
  paintSelection();
}

/** Draw every ring as selected or not, in one pass, since selecting one deselects another. */
function paintSelection() {
  for (const [key, found] of dialsOnScreen) {
    const here = selected !== null && selected.key === key ? selected.index : null;
    // The disk belongs to the whole control, so it shows whichever of its rings is selected.
    found.disk.classList.toggle("chosen", here !== null);
    found.drawn.forEach((ring, index) => {
      for (const part of [ring.fill, ring.knob, ring.moving, ring.halo]) {
        part?.classList.toggle("chosen", here === index);
      }
    });
  }
}

/**
 * A band's shape, from the view's published bands or the page's own.
 * @param {Band} band
 * @returns {Shape}
 */
function shapeOf(band) {
  return typeof band.shape === "number" ? constants().bands[band.shape] : band.shape;
}

/**
 * Draw one ring and its marks into the dial's drawing.
 * @param {SVGSVGElement} svg
 * @param {Band} band
 * @param {number} index
 * @param {number} rings
 * @returns {Ring}
 */
function drawRing(svg, band, index, rings) {
  const radius = (rings > 2 ? RADII_THREE : RADII_TWO)[index];
  const shape = shapeOf(band);
  /**
   * @type {<K extends keyof SVGElementTagNameMap>(
   *   tag: K,
   *   attributes: Record<string, string | number>,
   * ) => SVGElementTagNameMap[K]}
   */
  const add = (tag, attributes) => {
    const made = svgElement(tag, attributes);
    svg.append(made);
    return made;
  };
  add("path", { class: `band-track track-${index}`, d: bandArc(radius, 0, 1, shape.wraps) });

  /* A run of marks sits just outside its ring, as a scale beside the control; a single mark, where
     the control opens, sits across it. Marks are drawn only where the arc between two of them is
     at least the ring's stroke wide: closer than that they draw a solid fringe, not a scale. */
  const sweep = 2 * Math.PI * radius * 0.75;
  const stroke = rings > 2 ? 9 : 8;
  const many = shape.marks.length > 1;
  const legible = !many || sweep / shape.marks.length >= stroke;
  for (const mark of legible ? shape.marks : []) {
    const wide = mark.strength === "plain" ? 2 : 3.5;
    const [xa, ya] = bandPoint(many ? radius + 5 : radius - wide, mark.at, shape.wraps);
    const outer = many ? radius + (mark.strength === "plain" ? 7 : 8.5) : radius + wide;
    const [xb, yb] = bandPoint(outer, mark.at, shape.wraps);
    add("path", { class: `band-mark mark-${mark.strength}`, d: `M ${xa} ${ya} L ${xb} ${yb}` });
  }
  const halo = add("path", {
    class: index === rings - 1 && rings > 2 ? "band-halo inmost" : "band-halo",
    d: bandArc(radius, 0, 1, shape.wraps),
  });
  /* A two-ring dial colours its outer ring only, and shows the fine ring's place with a moving mark
     on a dark track: a second coloured arc would, near the bottom of the range, be bolder than the
     outer ring and read as the value. A three-ring dial, the pitch control, colours all three,
     because its bands are three settings rather than one and a fine adjustment. */
  const fine = rings === 2 && index === 1;
  return {
    band,
    shape,
    radius,
    halo,
    fill: fine ? null : add("path", { class: `band-fill band-${index}`, d: "" }),
    knob: index === 0 ? add("circle", { class: "band-knob knob-0", r: 4, cx: 0, cy: 0 }) : null,
    moving: fine ? add("path", { class: "band-mark mark-fine", d: "" }) : null,
  };
}

/* Reading boxes holding typing not yet sent, which a redraw must not write over. */
const unsent = /** @type {WeakSet<HTMLInputElement>} */ (new WeakSet());

/**
 * The reading box of one band: typed into, or stepped from the keyboard as a spin button.
 * @param {Band} band
 * @param {string} name What the box is called to assistive technology.
 * @param {string} title
 * @param {() => void} restore Put back what the box read, for typing that cannot be read.
 * @returns {HTMLInputElement}
 */
function readingBox(band, name, title, restore) {
  const entry = document.createElement("input");
  entry.className = "reading";
  entry.type = "text";
  entry.setAttribute("role", "spinbutton");
  entry.setAttribute("aria-label", name);
  entry.title = title;
  entry.addEventListener("input", () => unsent.add(entry));
  entry.addEventListener("change", () => {
    unsent.delete(entry);
    const asked = (band.parse ?? Dials.parseTyped)(entry.value);
    if (asked === null) {
      restore();
    } else {
      void band.typed(asked);
    }
  });
  entry.addEventListener("blur", () => unsent.delete(entry));
  entry.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      entry.blur();
      return;
    }
    const notches = NOTCHES_FOR_KEY[event.key];
    if (notches === undefined) {
      return;
    }
    event.preventDefault();
    unsent.delete(entry);
    void band.rolled(band.at(), notches, event.shiftKey);
  });
  return entry;
}

/**
 * Which ring a pointer event is over: the one whose radius it is nearest.
 * @param {SVGSVGElement} svg
 * @param {Ring[]} drawn
 * @param {PointerEvent} event
 */
function ringUnder(svg, drawn, event) {
  const box = svg.getBoundingClientRect();
  const scale = 96 / box.width;
  const x = (event.clientX - box.left) * scale - 48;
  const y = (event.clientY - box.top) * scale - 48;
  const away = Math.hypot(x, y);
  let nearest = 0;
  drawn.forEach((ring, index) => {
    if (Math.abs(away - ring.radius) < Math.abs(away - drawn[nearest].radius)) {
      nearest = index;
    }
  });
  return nearest;
}

/**
 * The pointer, wheel and double-click on a dial's drawing.
 * @param {string} key
 * @param {SVGSVGElement} svg
 * @param {Ring[]} drawn
 */
function bindGestures(key, svg, drawn) {
  /**
   * The press under way: which ring, where it started, and whether it has moved.
   * @type {{
   *   index: number,
   *   y: number,
   *   moved: boolean,
   *   wasSelected: boolean,
   *   from: number,
   *   fromValue: number,
   * } | null}
   */
  let held = null;
  svg.addEventListener("pointerdown", (event) => {
    const index = ringUnder(svg, drawn, event);
    const wasSelected = selected !== null && selected.key === key && selected.index === index;
    held = {
      index,
      y: event.clientY,
      moved: false,
      wasSelected,
      from: drawn[index].band.at(),
      fromValue: drawn[index].band.value(),
    };
    // Pressing a ring selects it at once, so that a drag never has to be preceded by a click.
    if (!wasSelected) {
      chooseRing(key, index);
    }
    svg.setPointerCapture(event.pointerId);
    event.preventDefault();
  });
  svg.addEventListener("pointermove", (event) => {
    if (held === null) {
      return;
    }
    // Up is positive.
    const pixels = held.y - event.clientY;
    if (Math.abs(pixels) > 2) {
      held.moved = true;
    }
    void drawn[held.index].band.dragged(held.from, held.fromValue, pixels, event.shiftKey);
  });
  /** @param {PointerEvent} event */
  const letGo = (event) => {
    if (held === null) {
      return;
    }
    // A press that never moved, on a ring already selected, deselects it.
    if (!held.moved && held.wasSelected) {
      chooseRing(key, held.index);
    }
    held = null;
    if (svg.hasPointerCapture(event.pointerId)) {
      svg.releasePointerCapture(event.pointerId);
    }
  };
  svg.addEventListener("pointerup", letGo);
  svg.addEventListener("pointercancel", letGo);

  // The wheel and a double-click act on this dial's selected ring, and on nothing otherwise.
  const selectedHere = () =>
    selected !== null && selected.key === key ? drawn[selected.index] : null;
  svg.addEventListener(
    "wheel",
    (event) => {
      const ring = selectedHere();
      if (ring === null) {
        return;
      }
      void ring.band.rolled(ring.band.at(), -Math.sign(event.deltaY), event.shiftKey);
      event.preventDefault();
    },
    { passive: false },
  );
  svg.addEventListener("dblclick", () => {
    const ring = selectedHere();
    if (ring !== null) {
      void ring.band.typedPosition(ring.shape.home);
    }
  });
}

/**
 * Build a dial into `box` and register it under `key`, which is its label's name unless given:
 * two dials can share a label, such as the operator's Level and the LFO's.
 * implements: CAP.UI.DIAL.DRAW
 * @param {HTMLElement} box
 * @param {Label} label
 * @param {Band[]} bands
 * @param {string} [key]
 * @returns {HTMLElement}
 */
export function dial(box, { name, explains, family }, bands, key = name) {
  const cell = document.createElement("div");
  cell.className = bands.length > 2 ? "dial-cell wide" : "dial-cell";
  cell.classList.add(`family-${family}`);

  const label = document.createElement("div");
  label.className = "dial-label";
  label.textContent = name;
  label.title = explains;

  const svg = svgElement("svg", {
    viewBox: "0 0 96 96",
    class: bands.length > 2 ? "dial big" : "dial",
  });
  // The reading boxes are what assistive technology reaches; the drawing repeats them.
  svg.setAttribute("aria-hidden", "true");
  setHover(svg, explains);
  // Drawn first, so that every ring sits on it: it shows which control holds the selected ring.
  const disk = svgElement("circle", {
    class: "dial-disk",
    cx: 48,
    cy: 48,
    r: bands.length > 2 ? 47 : 44,
  });
  svg.append(disk);
  const drawn = bands.map((band, index) => drawRing(svg, band, index, bands.length));

  const readings = document.createElement("div");
  readings.className = "dial-readings";
  const boxes = bands.map((band) => {
    if (band.shown === undefined) {
      return null;
    }
    const titled = bands.length > 1 && band.title !== "";
    const entry = readingBox(
      band,
      titled ? `${name}: ${band.title}` : name,
      titled ? band.title : "",
      () => paintDial(key),
    );
    readings.append(entry);
    return entry;
  });

  bindGestures(key, svg, drawn);
  dialsOnScreen.set(key, { drawn, boxes, bands, svg, label, disk });
  cell.append(label, svg, readings);
  box.append(cell);
  paintDial(key);
  paintSelection();
  return cell;
}

/**
 * Put every ring and reading of a dial where the instrument says they are.
 * implements: CAP.UI.DIAL.DRAW
 * @param {string} key
 */
export function paintDial(key) {
  const found = dialsOnScreen.get(key);
  if (found === undefined) {
    return;
  }
  found.drawn.forEach((ring, index) => {
    const { band, radius, shape } = ring;
    const at = band.at();
    ring.fill?.setAttribute("d", bandArc(radius, band.fillsFrom, at, shape.wraps));
    const [x, y] = bandPoint(radius, at, shape.wraps);
    ring.knob?.setAttribute("cx", String(x));
    ring.knob?.setAttribute("cy", String(y));
    if (ring.moving !== null) {
      // Across the fine ring's own stroke and no further, or near the knob it reads as a stray
      // line.
      const [ax, ay] = bandPoint(radius - 3, at, shape.wraps);
      const [bx, by] = bandPoint(radius + 3, at, shape.wraps);
      ring.moving.setAttribute("d", `M ${ax} ${ay} L ${bx} ${by}`);
    }
    const entry = found.boxes[index];
    if (entry != null && band.shown !== undefined) {
      const reads = band.shown(band.value());
      entry.setAttribute("aria-valuetext", reads);
      // The box being typed into is left alone, so that an answer never overwrites a half-typed
      // number.
      if (!unsent.has(entry)) {
        entry.value = reads;
      }
    }
  });
}

/**
 * Paint the dials inside these elements, and no others.
 * @param {Element[]} within
 */
export function paintDialsIn(within) {
  for (const [key, { svg }] of dialsOnScreen) {
    if (within.some((element) => element.contains(svg))) {
      paintDial(key);
    }
  }
}

/**
 * Grey out a dial and say in its hover text why it changes nothing, or restore it. The whole
 * control is greyed, its name, rings and readings, because a dial reads as one thing.
 * @param {string} key
 * @param {string} explains
 * @param {boolean} doesSomething
 * @param {string} why
 */
export function dimDial(key, explains, doesSomething, why) {
  const found = dialsOnScreen.get(key);
  if (found === undefined) {
    return;
  }
  for (const part of [found.label, found.svg, ...found.boxes]) {
    if (part == null) {
      continue;
    }
    part.classList.toggle("dimmed", !doesSomething);
    setHover(part, doesSomething ? explains : withReason(explains, why));
  }
}
