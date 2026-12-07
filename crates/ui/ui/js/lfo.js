/*
  The LFO, one for the whole patch: five dials, its waveforms and its Key sync switch.

  implements: CAP.UI.PERFORMANCE.INSTRUMENT
  uses: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BUTTON.PRESS
  uses: CAP.UI.BUTTON.LIT
*/

import { settingBands } from "./bands.js";
import { light, nameTheRun, pictureButton, pressed } from "./buttons.js";
import { dial, dimDial, paintDial } from "./dial.js";
import { byId } from "./elements.js";
import { act, constants, current } from "./instrument.js";

/** @import { Label, View } from "../../types/page.js" */

/**
 * The five dials, in the order the instrument publishes them. Pitch sens is here because the engine
 * moves the pitch by the depth and the sensitivity together: without it, Pitch would do nothing on
 * a patch whose sensitivity is 0, with no way to change that.
 * @type {Label[]}
 */
const LFO_DIALS = [
  { name: "Rate", explains: "LFO rate", family: "speed" },
  {
    name: "Delay",
    explains:
      "LFO delay: from the first note of a phrase the modulation is held off, then fades in. At 0 there is no delay",
    family: "speed",
  },
  { name: "Pitch", explains: "Pitch modulation depth", family: "push" },
  {
    name: "Pitch sens",
    get explains() {
      return `Pitch modulation sensitivity, 0 to ${current().lfo.dials[LFO.sensitivity].top}`;
    },
    family: "push",
  },
  {
    name: "Level",
    explains:
      "Amplitude modulation depth. It applies only to operators whose LFO depth is above 0.",
    family: "loud",
  },
];

/** Each dial's place in the instrument's list, where the page says which of them is idle. */
const LFO = { pitch: 2, sensitivity: 3, level: 4 };

/* The waveforms, drawn, keyed by the instrument's name for each: a half-tile button is too narrow
   for "sawtooth down". */
const SHAPE_PICTURES = /** @type {Record<string, string>} */ ({
  Triangle: '<path class="l" d="M1 14 L7 2 L13 14 L19 2 L25 14"/>',
  "Saw down": '<path class="l" d="M1 2 L11 14 L11 2 L21 14 L21 2"/>',
  "Saw up": '<path class="l" d="M1 14 L11 2 L11 14 L21 2 L21 14"/>',
  Square: '<path class="l" d="M1 14 L1 2 L9 2 L9 14 L17 14 L17 2 L25 2"/>',
  Sine: '<path class="l" d="M1 8 C 5 0 8 16 13 8 C 18 0 21 16 25 8"/>',
  "S&H":
    '<path class="l" d="M1 11 L5 11 L5 4 L9 4 L9 13 L13 13 L13 6 L17 6 L17 12 L21 12 L21 3 L25 3"/>',
});

/** The LFO's five dials, each one of the DX7's own settings. */
export function buildLfoDials() {
  const box = byId("lfo-dials");
  box.replaceChildren();
  LFO_DIALS.forEach((label, part) => {
    dial(
      box,
      label,
      settingBands({
        get: () => current().lfo.dials[part].setting,
        put: (value) => act("set_lfo", { part, value }),
        top: current().lfo.dials[part].top,
        opensAt: current().lfo.dials[part].opens_at,
      }),
      `lfo-${part}`,
    );
  });
}

/**
 * The waveforms, as two rows of three: six half-tile buttons are three tiles across and the group
 * gives them two. The rows are built here because how many waveforms there are is the instrument's
 * to say.
 */
export function buildShapeChips() {
  const run = byId("lfo-shapes");
  nameTheRun(run, "LFO waveform");
  const shapes = constants().lfo_shapes;
  const half = Math.ceil(shapes.length / 2);
  const rows = [document.createElement("span"), document.createElement("span")];
  for (const row of rows) {
    row.className = "row";
  }
  shapes.forEach((name, which) => {
    const drawn = SHAPE_PICTURES[name];
    const chip = pictureButton(
      name,
      drawn === undefined ? undefined : `<svg class="icon" viewBox="0 0 26 16">${drawn}</svg>`,
    );
    chip.dataset.shape = String(which);
    chip.id = `lfo-shape-${which}`;
    chip.addEventListener("click", () => void act("set_lfo_shape", { which }));
    rows[which < half ? 0 : 1].append(chip);
  });
  run.replaceChildren(...rows);
}

/**
 * Put the instrument's answer into the LFO. Which dials can be turned to no effect depends on what
 * else is set; the instrument works that out, and the page greys them out and says why.
 * @param {View} view
 */
export function paintLfo(view) {
  LFO_DIALS.forEach((_label, part) => paintDial(`lfo-${part}`));
  light(byId("lfo-shapes"), (chip) => Number(chip.dataset.shape) === view.lfo.shape);
  pressed("lfo-sync", view.lfo.sync);
  dimDial(
    `lfo-${LFO.pitch}`,
    LFO_DIALS[LFO.pitch].explains,
    !view.lfo.pitch_idle,
    "Inactive: Pitch sens is 0.",
  );
  dimDial(
    `lfo-${LFO.sensitivity}`,
    LFO_DIALS[LFO.sensitivity].explains,
    !view.lfo.sensitivity_idle,
    "Inactive: Pitch is 0.",
  );
  dimDial(
    `lfo-${LFO.level}`,
    LFO_DIALS[LFO.level].explains,
    !view.lfo.amp_idle,
    "Inactive: no operator has LFO depth above 0.",
  );
}
