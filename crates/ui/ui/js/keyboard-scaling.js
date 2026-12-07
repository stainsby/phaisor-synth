/*
  The Keyboard scaling group: the break point and the two depths, the four curves on each side of
  the break point, and the operator's two sensitivities, LFO depth and Vel sens, which set how its
  level follows the LFO and the key velocity.

  Moving one of these gives every selected operator that one setting; the instrument does that.

  implements: CAP.UI.OPERATOR.KEYBOARD
  uses: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BUTTON.PRESS
  uses: CAP.UI.BUTTON.LIT
*/

import { plainBands, settingBands } from "./bands.js";
import { light, pictureButton } from "./buttons.js";
import { dial } from "./dial.js";
import * as Dials from "./dials.js";
import { byId } from "./elements.js";
import { act, constants, selectedOperator } from "./instrument.js";

/** @import { BreakSide, Label } from "../../types/page.js" */

/**
 * Break reads as a note name, which the instrument works out: the page does not know that 60 is C4.
 * @type {Label}
 */
const KEYBOARD_BREAK = {
  name: "Break",
  explains: "Keyboard level scaling break point",
  family: "push",
};
/** @type {Label} */
const KEYBOARD_BELOW = {
  name: "Depth below",
  explains: "Level scaling depth below the break point",
  family: "loud",
};
/** @type {Label} */
const KEYBOARD_ABOVE = {
  name: "Depth above",
  explains: "Level scaling depth above the break point",
  family: "loud",
};
/**
 * How much of the LFO's amplitude modulation this operator takes: the LFO's Level reaches an
 * operator only where this says so.
 * @type {Label}
 */
export const AMP_MOD_SENSITIVITY = {
  name: "LFO depth",
  get explains() {
    return `Amplitude modulation sensitivity, 0 to ${constants().amp_mod_sensitivity_top}: how much of the LFO's amplitude modulation is applied to this operator.`;
  },
  family: "loud",
};
/** @type {Label} */
const VELOCITY = {
  name: "Vel sens",
  get explains() {
    return `Velocity sensitivity, 0 to ${constants().velocity_top}. At velocity 127 this operator's Level, Modulation and Feedback are as set; lower velocities reduce them, by more at higher settings. At 0 velocity has no effect. On a modulator it changes the timbre.`;
  },
  family: "loud",
};

/*
  The four curves on each side, each drawn on the side of the keyboard it governs, so that the rows
  read without words; the hover text names each. The level line runs the whole width with the
  filled shape on it. The exponential pair curve strongly, hugging the level line near the break
  point and falling away at the far end, which is the shape the instrument makes and one a
  straight line cannot be mistaken for.

  Matched to the instrument's list by position; a fifth curve would appear under its own name
  rather than with another's picture.
*/
const KEYBOARD_CURVES = {
  below: [
    '<path class="area" d="M3 18.5 L22 5 L3 5 Z"/><path class="base" d="M3 5 L31 5"/>',
    '<path class="area" d="M3 18.5 C 5.5 8.5 15 5 22 5 L3 5 Z"/><path class="base" d="M3 5 L31 5"/>',
    '<path class="area" d="M3 1.5 L22 15 L3 15 Z"/><path class="base" d="M3 15 L31 15"/>',
    '<path class="area" d="M3 1.5 C 5.5 11.5 15 15 22 15 L3 15 Z"/><path class="base" d="M3 15 L31 15"/>',
  ],
  above: [
    '<path class="area" d="M31 18.5 L12 5 L31 5 Z"/><path class="base" d="M3 5 L31 5"/>',
    '<path class="area" d="M31 18.5 C 28.5 8.5 19 5 12 5 L31 5 Z"/><path class="base" d="M3 5 L31 5"/>',
    '<path class="area" d="M31 1.5 L12 15 L31 15 Z"/><path class="base" d="M3 15 L31 15"/>',
    '<path class="area" d="M31 1.5 C 28.5 11.5 19 15 12 15 L31 15 Z"/><path class="base" d="M3 15 L31 15"/>',
  ],
};

/**
 * The two rows of curves, below the break point and above it, each in `keyboard-shapes-<side>`.
 * @type {BreakSide[]}
 */
const SIDES = ["below", "above"];

/**
 * Build LFO depth and Vel sens for the operator being edited. They stand together because the DX7
 * keeps its two per-operator sensitivities together.
 */
export function buildSensitivities() {
  const operator = selectedOperator();
  const fixed = constants();
  const box = byId("vel-sens-dial");
  box.replaceChildren();
  dial(
    box,
    AMP_MOD_SENSITIVITY,
    plainBands({
      get: () => selectedOperator().amp_mod_sensitivity,
      put: (value) => act("set_amp_mod_sensitivity", { which: operator.which, value }),
      least: 0,
      most: fixed.amp_mod_sensitivity_top,
      opensAt: 1,
      format: Dials.wholeShown,
    }),
  );
  dial(
    box,
    VELOCITY,
    settingBands({
      get: () => selectedOperator().velocity,
      put: (value) => act("set_velocity", { which: operator.which, value }),
      top: fixed.velocity_top,
      opensAt: 0,
    }),
  );
}

/**
 * Build the break point, the two depths and the curves for the operator being edited. Every
 * reading goes to the view of the moment, never to a copy taken when the dial was built.
 */
export function buildKeyboardScaling() {
  const operator = selectedOperator();
  const fixed = constants();
  const breakKeys = Dials.breakKeyNames(fixed);
  const box = byId("keyboard-dials");
  box.replaceChildren();
  const now = () => selectedOperator().keyboard;
  dial(
    box,
    KEYBOARD_BREAK,
    plainBands({
      get: () => now().break_key,
      put: (value) => act("set_keyboard_break", { which: operator.which, value }),
      least: fixed.keyboard_lowest,
      most: fixed.keyboard_highest,
      opensAt: fixed.keyboard_lowest,
      format: () => now().break_reads,
      parse: (text) => Dials.keyTyped(text, breakKeys, fixed.keyboard_lowest),
    }),
  );
  for (const [label, side] of /** @type {[Label, BreakSide][]} */ ([
    [KEYBOARD_BELOW, "below"],
    [KEYBOARD_ABOVE, "above"],
  ])) {
    dial(
      box,
      label,
      plainBands({
        get: () => (side === "above" ? now().right_depth : now().left_depth),
        put: (value) => act("set_keyboard_depth", { which: operator.which, side, value }),
        least: 0,
        most: fixed.keyboard_depth_top,
        opensAt: 0,
        format: Dials.wholeShown,
      }),
    );
  }
  lightKeyboardShapes();
}

/**
 * One side's curves as a row of half-tile buttons. A curve is chosen, not turned. The buttons are
 * built once and lit afterwards; each acts on the operator being edited when it is pressed.
 * @param {HTMLElement} row
 * @param {BreakSide} side
 */
function buildShapes(row, side) {
  const pictures = KEYBOARD_CURVES[side];
  row.setAttribute("role", "group");
  row.setAttribute("aria-label", `Curve ${side} the break point`);
  row.replaceChildren(
    ...constants().keyboard_shapes.map((name, which) => {
      const picture = pictures[which];
      const chip = pictureButton(
        name,
        picture === undefined
          ? undefined
          : `<svg class="icon plot" viewBox="0 0 34 20" aria-hidden="true">${picture}</svg>`,
      );
      chip.title = `${name}, ${side} the break point`;
      chip.setAttribute("aria-label", chip.title);
      chip.dataset.name = `${name}, ${side}`;
      chip.dataset.which = String(which);
      chip.addEventListener(
        "click",
        () =>
          void act("set_keyboard_shape", { which: selectedOperator().which, side, shape: which }),
      );
      return chip;
    }),
  );
}

/** Light the curve each side of the operator being edited has, building the rows where needed. */
export function lightKeyboardShapes() {
  const { keyboard } = selectedOperator();
  const count = constants().keyboard_shapes.length;
  for (const side of SIDES) {
    const above = side === "above";
    const row = byId(`keyboard-shapes-${side}`);
    if (row.childElementCount !== count) {
      buildShapes(row, side);
    }
    const chosen = above ? keyboard.right_shape : keyboard.left_shape;
    light(row, (chip) => Number(chip.dataset.which) === chosen);
  }
}
