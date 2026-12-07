/*
  The Waveform group: the four waveform controls, the operator's Level, Modulation and Feedback,
  the pitch control in ratio or fixed mode with its mode switch, the DX7 detune beside the picture,
  and the Invert and Reverse switches.

  Built when a different operator is selected or its frequency mode changes, and painted in place
  otherwise: a drag ends the moment the element under the pointer is replaced.

  implements: CAP.UI.OPERATOR.CONTROLS
  implements: CAP.UI.OPERATOR.PITCH
  uses: CAP.UI.DIAL.DRAW
*/

import { faderBands, movedBy, plainBands, ringsFor, rolledBy } from "./bands.js";
import { light, pressed } from "./buttons.js";
import { dial, dialsOnScreen } from "./dial.js";
import * as Dials from "./dials.js";
import { byId } from "./elements.js";
import { act, constants, selectedOperator } from "./instrument.js";

/** @import { Band, Label, Operator, WaveformSwitch } from "../../types/page.js" */

/**
 * The four waveform controls, in the engine's order, which is how the engine takes them
 * (`controls[i]`, `opens_at[i]`, `shape_tops[i]`, `shape_steps[i]`) and may not be changed to suit
 * the screen. Each names the class that places it in the group's grid of tiles (`layout.css`).
 * Bearing is the only one that wraps: it is a direction, so its two ends are the same. The three
 * angles read in degrees, the Knot in hundredths of its travel.
 * @type {{ label: Label, wraps: boolean, angle: boolean, place: string }[]}
 */
const WAVEFORM_CONTROLS = [
  {
    label: {
      name: "δ",
      explains:
        "Where the waveform's two polynomial pieces join, from the start of the cycle (0.00) to its middle (1.00). Reverse moves the join to its mirror position in the second half",
      family: "shape",
    },
    wraps: false,
    angle: false,
    place: "shape-knot",
  },
  {
    label: {
      name: "α",
      explains:
        "How far the waveform departs from the one closest to a sine at the current δ: that waveform at 0°, no energy at the fundamental at 90°. Invert gives the waveforms beyond 90°, up to the inverted form of the one at 0°",
      family: "shape",
    },
    wraps: false,
    angle: true,
    place: "shape-departure",
  },
  {
    label: {
      name: "β",
      explains:
        "The direction in which the waveform departs from the one closest to a sine. An angle: 0° and 360° are the same. No effect while α is at either end",
      family: "shape",
    },
    wraps: true,
    angle: true,
    place: "shape-bearing",
  },
  {
    label: {
      name: "γ",
      explains: "The second angle of that direction. No effect while α is at either end",
      family: "shape",
    },
    wraps: false,
    angle: true,
    place: "shape-tilt",
  },
];

/** The order the four are drawn in: Departure, Bearing, Tilt, Knot. */
const DRAWN_IN = [1, 2, 3, 0];

/** @type {Label} */
const PITCH = {
  name: "Pitch",
  get explains() {
    return `Frequency ratio: coarse, fine and detune (±${constants().pitch.detune_cents} cents)`;
  },
  family: "push",
};
/**
 * An operator tracks the key played as a ratio or sounds at a fixed frequency, never both. The
 * reading is in hertz, so the unit is in the hover text rather than crowding a four-digit reading.
 * @type {Label}
 */
const FIXED_PITCH = {
  name: "Frequency",
  explains: "Fixed frequency in Hz, whatever note is played.",
  family: "push",
};
/**
 * The DX7 detune, beside the pitch control rather than in it: the pitch control's cents ring shifts
 * an operator by the same amount at every key, and this one shrinks as the key rises. It is drawn
 * in both frequency modes, because a DX7 patch stores it for both and shifts a fixed-frequency
 * operator by up to 6.74 cents above the middle of the control.
 * @type {Label}
 */
export const DETUNE = {
  name: "Detune",
  get explains() {
    const furthest = constants().detune_furthest;
    return `Detune, −${furthest} to +${furthest}, as on the DX7. On a ratio operator the shift in cents is smaller on higher notes.`;
  },
  family: "push",
};
/**
 * Level rather than Volume, which is the master control in the Instrument panel.
 * @type {Label}
 */
export const LEVEL = {
  name: "Level",
  explains:
    "Output level at velocity 127; Vel sens reduces it at lower velocities. Active when this operator is a carrier.",
  family: "loud",
};
/** @type {Label} */
export const MOD = {
  name: "Modulation",
  explains:
    "RMS phase deviation this operator causes in each operator it modulates, in cycles of the modulated operator, at velocity 127. The peak deviation is this times the waveform's peak-to-RMS ratio, about 1.41 for the near-sine.",
  family: "push",
};
/**
 * Its top, which the instrument sets, puts every imported DX7 feedback setting within reach once
 * raised to the hardest strike; the tone stops being settled somewhere past 0.5, as the DX7's does
 * at its top.
 * @type {Label}
 */
export const FEEDBACK = {
  name: "Feedback",
  explains:
    "Amount of this operator's own output fed back to modulate its phase, in the units of Modulation, at velocity 127. Higher settings add more harmonics; above about 0.5 the output becomes noise-like, and at lower settings on waveforms with stronger harmonics.",
  family: "push",
};

/**
 * The two waveform switches. Invert plays the waveform upside down and Reverse backwards, reaching
 * the three other copies of each waveform the dials cover once.
 * @type {{ id: string, name: string, switch: WaveformSwitch, explains: string }[]}
 */
const SWITCHES = [
  {
    id: "wave-invert",
    name: "Invert",
    switch: "invert",
    explains:
      "Invert the waveform's polarity. It can change the spectrum of the operators this one modulates, itself included through Feedback. On a carrier it is otherwise heard only where its harmonics coincide with another carrier's.",
  },
  {
    id: "wave-reverse",
    name: "Reverse",
    switch: "reverse",
    explains:
      "Reverse the waveform in time. It can change the spectrum of the operators this one modulates, itself included through Feedback, and its own spectrum while it is modulated. On a carrier it is otherwise heard only where its harmonics coincide with another carrier's.",
  },
];

/**
 * The pitch control: coarse, fine and detune bands, which the instrument multiplies together into
 * one number. The page sends the three settings and the instrument gives back the pitch; the bands'
 * shapes are the instrument's, by their place in the view's `bands`.
 * @param {Operator} operator
 * @returns {Band[]}
 */
function pitchBands(operator) {
  /**
   * @param {number} step
   * @param {number} fine
   * @param {number} cents
   */
  const send = (step, fine, cents) =>
    act("set_pitch_bands", { which: operator.which, step, fine, cents });
  const now = () => selectedOperator().pitch_bands;
  const { pitch, bands } = constants();
  /** @param {number} at */
  const stepAt = (at) => Math.round(at * (bands[0].stops - 1));
  /** @param {number} fine */
  const fineShown = (fine) => Dials.placesShown(fine, 5);
  const fineLowest = fineShown(pitch.fine_lowest);
  const fineHighest = fineShown(pitch.fine_lowest + pitch.fine_span);
  return [
    {
      shape: 0,
      at: () => now().coarse_at,
      value: () => now().step,
      shown: (step) => Dials.coarseShown(step, pitch),
      fillsFrom: 0,
      title: "Coarse ratio",
      dragged: (from, _fromValue, pixels, shift) =>
        send(stepAt(movedBy(from, pixels, shift, bands[0])), now().fine, now().cents),
      rolled: (at, notches, shift) =>
        send(stepAt(rolledBy(at, notches, shift, bands[0])), now().fine, now().cents),
      typed: (asked) => send(Dials.nearestStep(asked, pitch), now().fine, now().cents),
      typedPosition: (position) => send(stepAt(position), now().fine, now().cents),
    },
    {
      shape: 1,
      at: () => now().fine_at,
      value: () => now().fine,
      shown: fineShown,
      fillsFrom: 0,
      title: `Fine ratio (×${fineLowest} to ×${fineHighest})`,
      dragged: (from, _fromValue, pixels, shift) =>
        send(now().step, Dials.fineAt(movedBy(from, pixels, shift, bands[1]), pitch), now().cents),
      rolled: (at, notches, shift) =>
        send(now().step, Dials.fineAt(rolledBy(at, notches, shift, bands[1]), pitch), now().cents),
      typed: (asked) => send(now().step, asked, now().cents),
      typedPosition: (position) => send(now().step, Dials.fineAt(position, pitch), now().cents),
    },
    {
      shape: 2,
      at: () => now().detune_at,
      value: () => now().cents,
      shown: Dials.centsShown,
      fillsFrom: 0.5,
      title: `Detune (±${pitch.detune_cents} cents)`,
      dragged: (from, _fromValue, pixels, shift) =>
        send(now().step, now().fine, Dials.centsAt(movedBy(from, pixels, shift, bands[2]), pitch)),
      rolled: (at, notches, shift) =>
        send(now().step, now().fine, Dials.centsAt(rolledBy(at, notches, shift, bands[2]), pitch)),
      typed: (asked) => send(now().step, now().fine, asked),
      typedPosition: (position) => send(now().step, now().fine, Dials.centsAt(position, pitch)),
    },
  ];
}

/**
 * The one band a fixed-frequency operator has: a frequency in hertz, on a band logarithmic in
 * decades (`crate::pitch::FIXED_HUNDREDTHS` says why). Such an operator has no coarse, fine or
 * detune ring, so none is drawn: greyed out, they would claim settings it does not have.
 * @param {Operator} operator
 * @returns {Band[]}
 */
function fixedBands(operator) {
  /** @param {number} cycles */
  const send = (cycles) => act("set_fixed_cycles", { which: operator.which, value: cycles });
  const { pitch, bands } = constants();
  const shape = bands[3];
  /** @param {number} position */
  const cyclesAt = (position) => Dials.fixedCyclesAt(position, pitch);
  const lowest = pitch.fixed_lowest;
  const highest = pitch.fixed_highest;
  return [
    {
      shape: 3,
      at: () => selectedOperator().fixed_at ?? 0,
      value: () => selectedOperator().fixed_cycles ?? 0,
      shown: (cycles) => Dials.figuresShown(cycles, 6),
      fillsFrom: 0,
      title: `Fixed frequency, ${Dials.wholeShown(lowest)} to ${Math.floor(highest)} Hz`,
      dragged: (from, _fromValue, pixels, shift) =>
        send(cyclesAt(movedBy(from, pixels, shift, shape))),
      rolled: (at, notches, shift) => send(cyclesAt(rolledBy(at, notches, shift, shape))),
      typed: send,
      typedPosition: (position) => send(cyclesAt(position)),
    },
  ];
}

/**
 * The pitch cell: the Ratio and Fixed switch over the mode's own control, in a cell two tiles by
 * two. Pressing the mode already in force does nothing: sending it again would discard the
 * frequency set. The frequency a switch to Fixed starts at, and the ratio a switch back gives, are
 * the instrument's.
 * @param {HTMLElement} box
 * @param {Operator} operator
 */
function buildPitchCell(box, operator) {
  const cell = document.createElement("div");
  cell.className = "pitch-cell";
  box.append(cell);
  const isFixed = operator.fixed_cycles !== null;
  const kinds = document.createElement("div");
  kinds.className = "chips kinds";
  kinds.setAttribute("role", "group");
  kinds.setAttribute("aria-label", "Frequency mode");
  const modes = [
    {
      name: "Ratio",
      fixed: false,
      explains: "Frequency as a ratio of the note played",
      choose: () => act("set_ratio_mode", { which: operator.which }),
    },
    {
      name: "Fixed",
      fixed: true,
      explains: "Fixed frequency in Hz, whatever note is played",
      choose: () =>
        act("set_fixed_cycles", { which: operator.which, value: constants().pitch.fixed_opens_at }),
    },
  ];
  for (const { name, fixed, explains, choose } of modes) {
    const chip = document.createElement("button");
    chip.type = "button";
    chip.textContent = name;
    chip.title = explains;
    chip.dataset.fixed = String(fixed);
    chip.addEventListener("click", () => {
      if (fixed !== isFixed) {
        void choose();
      }
    });
    kinds.append(chip);
  }
  light(kinds, (chip) => chip.dataset.fixed === String(isFixed));
  cell.append(kinds);
  /* The mode not chosen leaves the register of dials, or it would go on being painted: a control
     that cannot be seen, holding a value nobody set. */
  dialsOnScreen.delete(isFixed ? PITCH.name : FIXED_PITCH.name);
  // The three-ring control keeps the cell's full width, or its fine reading loses a decimal.
  dial(cell, isFixed ? FIXED_PITCH : PITCH, isFixed ? fixedBands(operator) : pitchBands(operator));
}

/**
 * The detune, a tile of its own beside the waveform picture: inside the pitch cell, three controls
 * would need nearly three tiles of height. Zero is the middle of its travel, so it fills from
 * there; whole steps either side of zero, fifteen in all.
 * @param {Operator} operator
 */
function buildDetune(operator) {
  const box = byId("detune-dial");
  box.replaceChildren();
  const furthest = constants().detune_furthest;
  dial(
    box,
    DETUNE,
    ringsFor(
      plainBands({
        get: () => selectedOperator().detune,
        put: (value) => act("set_detune", { which: operator.which, value }),
        least: -furthest,
        most: furthest,
        opensAt: 0,
        format: Dials.wholeShown,
        fillsFrom: 0.5,
      }),
      2 * furthest + 1,
    ),
  );
}

/**
 * One waveform control, placed in its cell of the grid.
 * @param {HTMLElement} box
 * @param {Operator} operator
 * @param {number} index The control's position in the engine's order.
 */
function buildShapeDial(box, operator, index) {
  const { label, wraps, angle, place } = WAVEFORM_CONTROLS[index];
  const fixed = constants();
  const degrees = fixed.shape_steps[index];
  const cell = dial(
    box,
    label,
    plainBands({
      get: () => selectedOperator().controls[index],
      put: (value) => act("set_control", { which: operator.which, control: index, value }),
      least: 0,
      most: fixed.shape_tops[index],
      opensAt: fixed.opens_at[index],
      format: angle
        ? (value) => Dials.angleShown(value, degrees)
        : (value) => Dials.placesShown(value, 2),
      wraps,
      parse: angle ? (text) => Dials.angleTyped(text, degrees) : undefined,
    }),
  );
  cell.classList.add(place);
}

/**
 * Level, Modulation and Feedback, the third row of tiles, then Invert and Reverse one over the
 * other in its fourth tile.
 * @param {HTMLElement} box
 * @param {Operator} operator
 */
function buildAmounts(box, operator) {
  const { which } = operator;
  const { modulation, feedback } = constants();
  dial(
    box,
    LEVEL,
    faderBands({
      home: 1,
      place: () => selectedOperator().level,
      reads: () => selectedOperator().level_reads,
      travel: (value) => act("set_level", { which, value }),
      typed: (decibels) => act("set_level_decibels", { which, decibels }),
    }),
  );
  dial(
    box,
    MOD,
    plainBands({
      get: () => selectedOperator().amount,
      put: (value) => act("set_amount", { which, value }),
      least: 0,
      most: modulation.most,
      opensAt: modulation.opens_at / modulation.most,
      format: (value) => Dials.placesShown(value, modulation.places),
    }),
  );
  dial(
    box,
    FEEDBACK,
    plainBands({
      get: () => selectedOperator().feedback,
      put: (value) => act("set_feedback", { which, value }),
      least: 0,
      most: feedback.most,
      opensAt: feedback.opens_at / feedback.most,
      format: (value) => Dials.placesShown(value, feedback.places),
    }),
  );
  const pair = document.createElement("div");
  pair.className = "tile pair family-shape";
  for (const { id, name, switch: thrown, explains } of SWITCHES) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "toggle btn";
    button.id = id;
    button.textContent = name;
    button.title = explains;
    // Read from the button, so that the state lives in one place.
    button.addEventListener("click", () => {
      const wasOn = button.getAttribute("aria-pressed") === "true";
      void act("set_switch", { which: selectedOperator().which, switch: thrown, on: !wasOn });
    });
    pair.append(button);
  }
  box.append(pair);
}

/** Build the Waveform group for the operator being edited. */
export function buildWaveform() {
  const operator = selectedOperator();
  const box = byId("waveform-sliders");
  box.replaceChildren();
  buildPitchCell(box, operator);
  buildDetune(operator);
  for (const index of DRAWN_IN) {
    buildShapeDial(box, operator, index);
  }
  buildAmounts(box, operator);
  paintWaveSwitches();
}

/** Light the two waveform switches as the instrument says they are. */
export function paintWaveSwitches() {
  const operator = selectedOperator();
  pressed("wave-invert", operator.inverted);
  pressed("wave-reverse", operator.reversed);
}
