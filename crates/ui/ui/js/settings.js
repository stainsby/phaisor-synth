/*
  The settings menu behind the cog: the connections, Oversampling, Polyphony, Concert tuning and
  the computer keyboard; the window size; and note cutoff. Everything in it is filled from the
  instrument: the page carries no threshold, range or curve name. It is painted rather than rebuilt,
  because its dials are dragged and rebuilding one under the pointer ends the drag.

  It is a popup under the rule in `popups.js`, and Defaults' question, which stands over the open
  menu, belongs to it.

  implements: CAP.UI.SETUP.CUTOFF
  implements: CAP.UI.SETUP.DEFAULTS
  uses: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BUTTON.PRESS
  uses: CAP.UI.BUTTON.LIT
  uses: CAP.UI.CHOOSER.CHOOSE
*/

import { plainBands } from "./bands.js";
import {
  buttonRun,
  caret,
  isPressed,
  light,
  nameTheRun,
  pictureButton,
  pressed,
} from "./buttons.js";
import { releaseComputerKeys, showComputerKeys } from "./computer-keys.js";
import { dial, paintDial } from "./dial.js";
import * as Dials from "./dials.js";
import { askFirst } from "./dialogs.js";
import { byId } from "./elements.js";
import { act, constants, current } from "./instrument.js";
import { addPopup, togglePopup } from "./popups.js";
import { chooseTheWindowSize, currentGrid } from "./scaling.js";

/** @import { Cutoff, Label } from "../../types/page.js" */

/* The three release curves the gate can close on, drawn as the fall each makes, in lines rather
   than filled areas: a raised cosine departs from a straight line by about a tenth of the icon's
   height, which a filled wedge hides. The S-curve's character is exaggerated, because drawn true it
   leaves a straight line by under two pixels; the drawn shape keeps what is read off an S, flat at
   both ends and steepest halfway. Each path is generated from the instrument's arithmetic. */
const RELEASE_CURVES = [
  '<path class="curve" d="M3.00 1.50 L4.17 2.21 L5.33 2.92 L6.50 3.62 L7.67 4.33 L8.83 5.04 L10.00 5.75 L11.17 6.46 L12.33 7.17 L13.50 7.88 L14.67 8.58 L15.83 9.29 L17.00 10.00 L18.17 10.71 L19.33 11.42 L20.50 12.12 L21.67 12.83 L22.83 13.54 L24.00 14.25 L25.17 14.96 L26.33 15.67 L27.50 16.38 L28.67 17.08 L29.83 17.79 L31.00 18.50"/>',
  '<path class="curve" d="M3.00 1.50 L4.17 6.36 L5.33 8.29 L6.50 9.73 L7.67 10.90 L8.83 11.89 L10.00 12.74 L11.17 13.50 L12.33 14.17 L13.50 14.77 L14.67 15.31 L15.83 15.79 L17.00 16.22 L18.17 16.61 L19.33 16.95 L20.50 17.26 L21.67 17.53 L22.83 17.76 L24.00 17.96 L25.17 18.13 L26.33 18.26 L27.50 18.37 L28.67 18.44 L29.83 18.49 L31.00 18.50"/>',
  '<path class="curve" d="M3.00 1.50 L4.17 1.50 L5.33 1.50 L6.50 1.50 L7.67 1.51 L8.83 1.54 L10.00 1.66 L11.17 1.97 L12.33 2.62 L13.50 3.74 L14.67 5.41 L15.83 7.56 L17.00 10.00 L18.17 12.44 L19.33 14.59 L20.50 16.26 L21.67 17.38 L22.83 18.03 L24.00 18.34 L25.17 18.46 L26.33 18.49 L27.50 18.50 L28.67 18.50 L29.83 18.50 L31.00 18.50"/>',
];

/**
 * The dials the gate is set by. Each is registered under its name.
 * @type {Record<"threshold" | "hold" | "release" | "masking", Label>}
 */
const CUTOFF_DIALS = {
  threshold: {
    name: "Threshold",
    explains: "How far below the note's own peak it is cut off",
    family: "loud",
  },
  hold: {
    name: "Hold",
    get explains() {
      return `How fast note cutoff's reading of a released note's level may fall: by at most ${constants().cutoff_fall_per_hold} dB per Hold time, so a brief dip does not cut the note off. At 0 the reading follows the level exactly`;
    },
    family: "speed",
  },
  release: {
    name: "Release",
    explains: "How long the cut-off note takes to fade out",
    family: "speed",
  },
  masking: {
    name: "Masking level",
    explains:
      "How far below the instrument's whole output a released note falls before it is cut off",
    family: "loud",
  },
};

/* The instrument's numbering of note cutoff's two switches, for `set_cutoff_on`, and of its
   settings, for `set_cutoff`. Two separate lists, named apart so that one cannot be used for the
   other. */
const CUTOFF_SWITCH = { on: 0, mask: 1 };
const CUTOFF_SETTING = { threshold: 0, masking: 1, release: 2, curve: 3, hold: 4 };

/* The window sizes offered, as factors, which is what the instrument works in. Any other factor the
   command line gives still works, and lights none of them. Named as multiples, with the fraction
   characters, because a half-tile button has room for two characters. */
const WINDOW_SIZES = [0.75, 1, 1.5, 2];
const WINDOW_SIZE_NAMES = ["×¾", "×1", "×1½", "×2"];

/**
 * One of note cutoff's settings as a dial over the instrument's own bounds.
 * @param {object} setting
 * @param {number} setting.part
 * @param {() => number} setting.get
 * @param {number} setting.least
 * @param {number} setting.most
 * @param {(value: number) => string} setting.format
 * @param {(text: string) => number | null} [setting.parse]
 */
function cutoffBands({ part, get, least, most, format, parse }) {
  return plainBands({
    get,
    put: (value) => act("set_cutoff", { part, value }),
    least,
    most,
    opensAt: 0,
    format,
    parse,
  });
}

/**
 * The gate's four dials, over the bounds the constants give. A threshold is written with a minus
 * sign because it is a fall below a level, which the instrument holds as the size of the fall;
 * typed back as it reads, or as the size alone, it is the same fall.
 */
function buildCutoffDials() {
  const bounds = constants();
  /** @param {number} value */
  const fall = (value) => `-${Dials.wholeShown(value)} dB`;
  /** @param {number} value */
  const milliseconds = (value) => `${Dials.wholeShown(value)} ms`;
  const box = byId("cutoff-dials");
  dial(
    box,
    CUTOFF_DIALS.threshold,
    cutoffBands({
      part: CUTOFF_SETTING.threshold,
      get: () => current().cutoff.threshold,
      least: bounds.cutoff_least_threshold,
      most: bounds.cutoff_most_threshold,
      format: fall,
      parse: Dials.fallTyped,
    }),
  );
  dial(
    box,
    CUTOFF_DIALS.hold,
    cutoffBands({
      part: CUTOFF_SETTING.hold,
      get: () => current().cutoff.hold,
      least: bounds.cutoff_least_hold,
      most: bounds.cutoff_most_hold,
      format: milliseconds,
    }),
  );
  dial(
    box,
    CUTOFF_DIALS.release,
    cutoffBands({
      part: CUTOFF_SETTING.release,
      get: () => current().cutoff.release,
      least: bounds.cutoff_least_release,
      most: bounds.cutoff_most_release,
      format: milliseconds,
    }),
  );
  dial(
    byId("cutoff-masking-dial"),
    CUTOFF_DIALS.masking,
    cutoffBands({
      part: CUTOFF_SETTING.masking,
      get: () => current().cutoff.masking_threshold,
      least: bounds.cutoff_least_threshold,
      most: bounds.cutoff_most_threshold,
      format: fall,
      parse: Dials.fallTyped,
    }),
  );
}

/**
 * The release curves, as a run of pictures with one lit: built when the instrument's list differs
 * from what is drawn, and lit on every answer.
 * @param {Cutoff} cutoff
 */
function fillReleaseCurves(cutoff) {
  const run = byId("cutoff-curve");
  const curves = constants().cutoff_curves;
  if (run.childElementCount !== curves.length) {
    nameTheRun(run, "Release curve");
    run.replaceChildren(
      ...curves.map((name, which) => {
        const curve = RELEASE_CURVES[which];
        const button = pictureButton(
          name,
          curve === undefined
            ? undefined
            : `<svg class="icon plot" viewBox="0 0 34 20">${curve}</svg>`,
        );
        button.dataset.which = String(which);
        button.addEventListener(
          "click",
          () => void act("set_cutoff", { part: CUTOFF_SETTING.curve, value: which }),
        );
        return button;
      }),
    );
  }
  light(run, (button) => Number(button.dataset.which) === cutoff.curve);
}

/** Put the instrument's answer into the settings menu. */
export function fillSettingsMenu() {
  const view = current();
  const { cutoff } = view;
  pressed("cutoff-on", cutoff.on);
  pressed("cutoff-mask", cutoff.mask);
  pressed("computer-keys", view.computer_keys);
  if (!view.computer_keys) {
    releaseComputerKeys();
  }
  showComputerKeys();

  // While note cutoff is off its group is greyed out and unreachable, except its own switch, which
  // enables the group rather than being one control in it. The instrument holds the same rule.
  byId("cutoff-on").closest(".group")?.classList.toggle("idle", !cutoff.on);

  if (byId("cutoff-dials").childElementCount === 0) {
    buildCutoffDials();
  }
  for (const label of Object.values(CUTOFF_DIALS)) {
    paintDial(label.name);
  }
  fillReleaseCurves(cutoff);

  const sizes = byId("window-size");
  buttonRun({
    into: "window-size",
    names: WINDOW_SIZE_NAMES,
    chosen: WINDOW_SIZES.indexOf(currentGrid().factor),
    picked: (which) => chooseTheWindowSize(WINDOW_SIZES[which]),
  });
  nameTheRun(sizes, "Window size");
}

/** Open or close the menu from the cog; opened from the keyboard, the focus goes into it. */
function bindTheCog() {
  const menu = byId("cog-menu");
  const cog = byId("cog");
  // Appended rather than written in the markup, so that one place draws every caret.
  cog.append(caret());
  addPopup("settings", {
    panel: menu,
    opener: cog,
    lightsOpener: true,
    answers: (target) => target.closest("#asking") !== null,
  });
  cog.addEventListener("click", (event) => {
    event.stopPropagation();
    // A click from a key has no pointer, and its `detail` is 0.
    if (togglePopup("settings") && event.detail === 0) {
      const first = menu.querySelector("button:not(:disabled), input:not(:disabled)");
      if (first instanceof HTMLElement) {
        first.focus();
      }
    }
  });
}

/** Bind the menu's controls, once. */
export function bindSettingsMenu() {
  bindTheCog();
  for (const [id, which] of /** @type {const} */ ([
    ["cutoff-on", CUTOFF_SWITCH.on],
    ["cutoff-mask", CUTOFF_SWITCH.mask],
  ])) {
    const button = byId(id);
    button.addEventListener(
      "click",
      () => void act("set_cutoff_on", { which, on: !isPressed(button) }),
    );
  }
  const keys = byId("computer-keys");
  keys.addEventListener("click", () => void act("set_computer_keys", { on: !isPressed(keys) }));
  // Defaults asks once, then puts the menu's settings back to the instrument's. The menu stays open
  // behind the question and after it, so that the result is seen where the button was pressed.
  byId("settings-defaults").addEventListener("click", () =>
    askFirst({
      what:
        "Put the settings in this menu back to their defaults? The MIDI input, the audio " +
        "output and the window size stay as they are.",
      yes: "Defaults",
      then: () => act("settings_to_defaults", {}, "setup"),
    }),
  );
}
