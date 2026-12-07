/*
  The pitch envelope, its drawing and its All Ops switch, and Transpose beside them.

  Every reading goes through `current()` at the moment it is asked for, never through a copy of the
  view taken when the dial was built: each answer replaces the view, so a getter closed over an
  earlier one would keep reading the setting from when the dial was built. The bounds are read once
  on purpose; they are the instrument's fixed limits.

  implements: CAP.UI.PERFORMANCE.INSTRUMENT
  uses: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BUTTON.LIT
*/

import { plainBands, settingBands } from "./bands.js";
import { pressed } from "./buttons.js";
import { dial, paintDial } from "./dial.js";
import * as Dials from "./dials.js";
import { byId } from "./elements.js";
import { act, current } from "./instrument.js";

/** @import { Label, View } from "../../types/page.js" */

/**
 * Levels are drawn above rates, because a level is what is being chosen and a rate only how quickly
 * it is reached. Level here is a pitch; the group's heading says so.
 * @type {Label[]}
 */
const PITCH_ENVELOPE_LEVELS = [
  {
    name: "Level 1",
    explains:
      "Pitch at the end of Rate 1. 50 is no shift; above it is higher and below it lower, from four octaves down at 0 to just under four octaves up at 99",
    family: "push",
  },
  { name: "Level 2", explains: "Pitch at the end of Rate 2", family: "push" },
  {
    name: "Level 3",
    explains: "Pitch at the end of Rate 3, held while the key is down",
    family: "push",
  },
  {
    name: "Level 4",
    explains: "Pitch a note starts at, and returns to at Rate 4 once the key comes up",
    family: "push",
  },
];
/** @type {Label[]} */
const PITCH_ENVELOPE_RATES = [
  {
    name: "Rate 1",
    explains: "How fast the pitch moves to Level 1. Higher is faster",
    family: "speed",
  },
  { name: "Rate 2", explains: "How fast the pitch moves to Level 2", family: "speed" },
  { name: "Rate 3", explains: "How fast the pitch moves to Level 3", family: "speed" },
  {
    name: "Rate 4",
    explains: "How fast the pitch moves to Level 4 once the key comes up",
    family: "speed",
  },
];
/* The instrument numbers the four rates 0 to 3 and the four levels from here. */
const FIRST_LEVEL = 4;

/** @type {Label} */
const TRANSPOSE = {
  name: "Transpose",
  get explains() {
    return `Transpose in semitones, ±${current().transpose_furthest}. It does not change the frequency of fixed-frequency operators.`;
  },
  family: "push",
};

/**
 * Transpose, for the whole patch, read in semitones as the instrument writes them. It fills from
 * its middle: no transposition is the middle of the range, and a ring filling from the bottom would
 * say a downward transposition was a small amount of something.
 */
export function buildTranspose() {
  const box = byId("shift-dial");
  box.replaceChildren();
  const furthest = current().transpose_furthest;
  dial(
    box,
    TRANSPOSE,
    plainBands({
      get: () => current().transpose,
      put: (value) => act("set_transpose", { value }),
      least: -furthest,
      most: furthest,
      opensAt: 0,
      format: Dials.semitonesShown,
      fillsFrom: 0.5,
    }),
    "transpose",
  );
}

/** The pitch envelope's eight dials, levels first. */
export function buildPitchEnvelope() {
  const levels = byId("pitch-envelope-levels");
  levels.replaceChildren();
  PITCH_ENVELOPE_LEVELS.forEach((label, index) =>
    pitchEnvelopeDial(levels, label, FIRST_LEVEL + index),
  );
  const rates = byId("pitch-envelope-rates");
  rates.replaceChildren();
  PITCH_ENVELOPE_RATES.forEach((label, index) => pitchEnvelopeDial(rates, label, index));
}

/**
 * One of the eight. A level fills from the resting level, which is no pitch shift, as the detune
 * ring fills from its middle; a rate has a real low end and fills from there.
 * @param {HTMLElement} box
 * @param {Label} label
 * @param {number} part The instrument's number for the setting.
 */
function pitchEnvelopeDial(box, label, part) {
  const top = current().pitch_envelope.top;
  const resting = current().pitch_envelope.resting;
  const [outer, ...fine] = settingBands({
    get: () => current().pitch_envelope.dials[part].setting,
    put: (value) => act("set_pitch_envelope", { part, value }),
    top,
    opensAt: current().pitch_envelope.dials[part].opens_at,
  });
  const fillsFrom = part >= FIRST_LEVEL ? resting / top : outer.fillsFrom;
  dial(box, label, [{ ...outer, fillsFrom }, ...fine], `pitch-envelope-${part}`);
}

/**
 * Put the instrument's answer into the pitch envelope and Transpose. The drawing is replaced on
 * every answer, so that the line and the dials can never disagree.
 * @param {View} view
 */
export function paintPitchEnvelope(view) {
  view.pitch_envelope.dials.forEach((_dial, part) => paintDial(`pitch-envelope-${part}`));
  byId("pitch-envelope-drawing").innerHTML = view.pitch_envelope.drawing;
  pressed("pitch-all-ops", view.pitch_envelope.all_ops);
  paintDial("transpose");
}
