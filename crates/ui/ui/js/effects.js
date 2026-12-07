/*
  The instrument's output: Volume, the reverb, Spread and the chorus. None is carried in a saved
  patch. Every reading is the instrument's own words, and a level typed in is sent back as typed,
  so the page holds no copy of a taper, a decibel rule or a percentage.

  implements: CAP.UI.PERFORMANCE.INSTRUMENT
  uses: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BUTTON.PRESS
  uses: CAP.UI.BUTTON.LIT
*/

import { faderBands, plainBands } from "./bands.js";
import { light, nameTheRun, pictureButton } from "./buttons.js";
import { dial, dimDial, paintDial } from "./dial.js";
import * as Dials from "./dials.js";
import { byId, inside } from "./elements.js";
import { act, constants, current } from "./instrument.js";

/** @import { Label, View } from "../../types/page.js" */

/** @type {Label} */
const MASTER_VOLUME = {
  name: "Volume",
  explains: "Master volume. Not saved with the patch.",
  family: "loud",
};
/** @type {Label} */
const REVERB_LEVEL = { name: "Reverb level", explains: "Reverb level", family: "loud" };
/** @type {Label} */
const ROOM_SIZE = { name: "Room size", explains: "Room size (decay time)", family: "shape" };
/** @type {Label} */
const REVERB_WIDTH = { name: "Width", explains: "Reverb stereo width. 0 is mono.", family: "loud" };
/** @type {Label} */
const SPREAD = {
  name: "Spread",
  explains: "Pans each note by key, low notes left. 0 is centred.",
  family: "loud",
};

const REVERB_OFF = "Inactive: Reverb level is off.";

/**
 * Volume, two tiles by two: it is the one setting a player reaches for while playing. The page
 * sends the place along the travel and is told back what to display; a level typed in decibels goes
 * back as decibels, and its bottom reading, `−∞ dB`, typed back is silence.
 */
export function buildVolume() {
  const box = byId("volume-dial");
  box.replaceChildren();
  const cell = dial(
    box,
    MASTER_VOLUME,
    faderBands({
      home: current().volume_opens_at,
      place: () => current().volume,
      reads: () => current().volume_reads,
      travel: (travel) => act("set_volume", { travel }),
      typed: (decibels) =>
        Number.isFinite(decibels)
          ? act("set_volume_decibels", { decibels })
          : act("set_volume", { travel: 0 }),
      parse: Dials.volumeTyped,
      title: "Volume (dB)",
    }),
    "master-volume",
  );
  cell.classList.add("wide");
  // `master` rather than `big`: `big` carries the three-ring stroke widths, and Volume has two.
  inside(cell, "svg", SVGSVGElement).classList.add("master");
}

/**
 * Reverb level, Room size and Width. Level and size are one setting at the instrument, so each
 * sends the other's value as the instrument last reported it. Reverb level at 0 is off, which costs
 * nothing until the reverb is wanted.
 */
export function buildReverb() {
  const box = byId("reverb-dials");
  box.replaceChildren();
  const [level, levelFine] = plainBands({
    get: () => current().reverb,
    put: (amount) => act("set_reverb", { amount, size: current().reverb_size }),
    least: 0,
    most: 1,
    opensAt: 0,
    format: () => current().reverb_reads,
  });
  // The level reads in decibels below its maximum, or `off`, and is typed back in decibels.
  dial(
    box,
    REVERB_LEVEL,
    [
      {
        ...level,
        typed: (decibels) => act("set_reverb_decibels", { decibels }),
        title: "Reverb level (dB)",
      },
      levelFine,
    ],
    "reverb-amount",
  );
  dial(
    box,
    ROOM_SIZE,
    plainBands({
      get: () => current().reverb_size,
      put: (size) => act("set_reverb", { amount: current().reverb, size }),
      least: 0,
      most: 1,
      opensAt: 0.5,
      format: (size) => Dials.placesShown(size, 2),
    }),
    "reverb-size",
  );
  buildReverbWidth(box);
}

/**
 * The reverb's stereo width: mono at 0, fully decorrelated sides at the top, opening at a half.
 * Kept on its own so that it can be removed on its own, with its paint lines and the
 * `set_reverb_width` commands.
 * @param {HTMLElement} box
 */
function buildReverbWidth(box) {
  const [width, fine] = plainBands({
    get: () => current().reverb_width,
    put: (value) => act("set_reverb_width", { width: value }),
    least: 0,
    most: 1,
    opensAt: 0.5,
    format: () => current().reverb_width_reads,
  });
  dial(
    box,
    REVERB_WIDTH,
    [
      {
        ...width,
        typed: (percent) => act("set_reverb_width_percent", { percent }),
        title: "Width (%)",
      },
      fine,
    ],
    "reverb-width",
  );
}

/**
 * Spread, the keyboard pan spread: each note panned by its key, low notes to the left. It opens at
 * a third; its reading is a percentage of the full width, and is typed back as one.
 */
export function buildSpread() {
  const box = byId("spread-dial");
  box.replaceChildren();
  const [spread, fine] = plainBands({
    get: () => current().spread,
    put: (amount) => act("set_spread", { amount }),
    least: 0,
    most: 1,
    opensAt: 1 / 3,
    format: () => current().spread_reads,
  });
  dial(
    box,
    SPREAD,
    [
      {
        ...spread,
        typed: (percent) => act("set_spread_percent", { percent }),
        title: "Spread (%)",
      },
      fine,
    ],
    "spread",
  );
}

/**
 * The chorus, as switches carrying short words, one lit: the chorus is in one mode or off.
 */
export function buildChorus() {
  const run = byId("chorus-settings");
  nameTheRun(run, "Chorus");
  run.replaceChildren(
    ...constants().choruses.map(({ name, explains }, which) => {
      const button = pictureButton(name, undefined);
      button.title = explains;
      button.dataset.chorus = String(which);
      button.addEventListener("click", () => void act("set_chorus", { which }));
      return button;
    }),
  );
}

/**
 * Put the instrument's answer into the output's controls.
 * @param {View} view
 */
export function paintEffects(view) {
  paintDial("master-volume");
  for (const key of ["reverb-amount", "reverb-size", "spread", "reverb-width"]) {
    paintDial(key);
  }
  dimDial("reverb-size", ROOM_SIZE.explains, !view.reverb_idle, REVERB_OFF);
  dimDial("reverb-width", REVERB_WIDTH.explains, !view.reverb_idle, REVERB_OFF);
  light(byId("chorus-settings"), (button) => Number(button.dataset.chorus) === view.chorus);
}
