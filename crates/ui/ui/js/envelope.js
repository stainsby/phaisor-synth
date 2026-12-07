/*
  The Envelope group: the operator's four rates and four levels, and rate scaling beside the graph.

  The DX7's own scheme, four rates then four levels, so that a DX7 patch chart reads straight onto
  the panel. A rate reads as the setting 0 to 99 the instrument holds; a level reads in decibels
  below full on a fader, as the operator's Level does.

  implements: CAP.UI.OPERATOR.ENVELOPE
  uses: CAP.UI.DIAL.DRAW
*/

import { faderBands, plainBands, settingBands } from "./bands.js";
import { dial } from "./dial.js";
import * as Dials from "./dials.js";
import { byId } from "./elements.js";
import { act, constants, selectedOperator } from "./instrument.js";

/** @import { Label, Operator } from "../../types/page.js" */

/** The eight envelope controls, in the instrument's order: four rates, then four levels. */
const ENVELOPE_CONTROLS = /** @type {Label[]} */ ([
  { name: "Rate 1", explains: "Rate 1: attack, towards Level 1", family: "speed" },
  { name: "Rate 2", explains: "Rate 2: towards Level 2", family: "speed" },
  { name: "Rate 3", explains: "Rate 3: towards Level 3, the sustain level", family: "speed" },
  { name: "Rate 4", explains: "Rate 4: release, towards Level 4", family: "speed" },
  { name: "Level 1", explains: "Level at the end of Rate 1", family: "loud" },
  { name: "Level 2", explains: "Level at the end of Rate 2", family: "loud" },
  { name: "Level 3", explains: "Sustain level", family: "loud" },
  { name: "Level 4", explains: "Level after release; off is silence", family: "loud" },
]);

const RATES = 4;

/**
 * One number for the whole envelope rather than one per rate, as on the DX7.
 * @type {Label}
 */
const RATE_SCALING = {
  name: "Rate scaling",
  get explains() {
    return `Envelope rate scaling, 0 to ${constants().rate_scaling_top}: how much faster the envelope runs on higher notes. At 0 the rates are the same on every key.`;
  },
  family: "speed",
};

/**
 * One of the four rates. Its home mark is where it stood when the panel was built.
 * @param {HTMLElement} box
 * @param {Operator} operator
 * @param {number} part Counted from Rate 1.
 */
function rateDial(box, operator, part) {
  dial(
    box,
    ENVELOPE_CONTROLS[part],
    plainBands({
      get: () => selectedOperator().envelope[part],
      put: (value) => act("set_envelope", { which: operator.which, part, value }),
      least: 0,
      most: 1,
      opensAt: operator.envelope[part],
      format: Dials.asSetting,
      parse: Dials.fromSetting,
    }),
  );
}

/**
 * One of the four levels: a fader whose wheel notch is one of the instrument's steps, about 1.5 dB
 * apart. Its home mark is where it stood when the panel was built, as the rates' is.
 * @param {HTMLElement} box
 * @param {Operator} operator
 * @param {number} part Counted from Rate 1, so 4 to 7.
 */
function levelDial(box, operator, part) {
  const { which } = operator;
  dial(
    box,
    ENVELOPE_CONTROLS[part],
    faderBands({
      home: operator.envelope[part],
      place: () => selectedOperator().envelope[part],
      reads: () => selectedOperator().envelope_level_reads[part - RATES],
      travel: (value) => act("set_envelope", { which, part, value }),
      typed: (decibels) => act("set_envelope_level_decibels", { which, part, decibels }),
      step: (steps) => act("step_envelope_level", { which, part, steps }),
    }),
  );
}

/**
 * Build the Envelope group for the operator being edited: the rates on one row, the levels on the
 * next, and rate scaling, which governs all four rates and none of the levels, beside the graph
 * above the rates.
 */
export function buildEnvelope() {
  const operator = selectedOperator();
  const box = byId("envelope-sliders");
  box.replaceChildren();
  ENVELOPE_CONTROLS.forEach((_label, part) => {
    if (part < RATES) {
      rateDial(box, operator, part);
    } else {
      levelDial(box, operator, part);
    }
  });
  const scaling = byId("rate-scaling-dial");
  scaling.replaceChildren();
  dial(
    scaling,
    RATE_SCALING,
    settingBands({
      get: () => selectedOperator().rate_scaling,
      put: (value) => act("set_rate_scaling", { which: operator.which, value }),
      top: constants().rate_scaling_top,
      opensAt: 0,
    }),
  );
}
