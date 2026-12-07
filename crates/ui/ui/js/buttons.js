/*
  Buttons the page builds or lights: switches, runs of buttons one of which is lit, and the mark
  that says a button opens a list.

  A switch says it is on with `aria-pressed`; a run's lit button carries `on` and `aria-pressed`
  both, so that its look and what a screen reader hears come from one place.

  A button that carries a picture rather than words (the LFO's waveforms, Glide's modes, the mod
  wheel's destinations, note cutoff's release curves) is too narrow for its name, so the name is its
  hover text and its accessible name. A choice the instrument gains appears under its own name until
  somebody draws it, which is visible rather than silently wrong.

  implements: CAP.UI.BUTTON.PRESS
  implements: CAP.UI.BUTTON.LIT
*/

import { byId, svgElement } from "./elements.js";

/** @import { Sent } from "../../types/page.js" */

/**
 * Show a switch as pressed or not.
 * @param {string} id
 * @param {boolean} on
 */
export function pressed(id, on) {
  byId(id).setAttribute("aria-pressed", String(on));
}

/**
 * Whether a switch is pressed.
 * @param {Element} button
 */
export function isPressed(button) {
  return button.getAttribute("aria-pressed") === "true";
}

/**
 * Light one button of a run, or none.
 * @param {Element} run
 * @param {(button: HTMLButtonElement) => boolean} lit
 */
export function light(run, lit) {
  for (const button of run.querySelectorAll("button")) {
    const on = lit(button);
    button.classList.toggle("on", on);
    button.setAttribute("aria-pressed", String(on));
  }
}

/**
 * A run of half-tile buttons, one per choice, with the chosen one lit. Built once and lit
 * afterwards, because rebuilding an element under the pointer ends the press on it; it is rebuilt
 * only when what its buttons say changes.
 * @param {object} run
 * @param {string} run.into The id of the run's box.
 * @param {string[]} run.names
 * @param {number} run.chosen
 * @param {(which: number) => Sent | void} run.picked
 * @param {(name: string, which: number) => string} [run.shorten] What the button itself reads.
 * @param {string[]} [run.explains] Each button's hover text, where it says more than the name.
 */
export function buttonRun({ into, names, chosen, picked, shorten, explains }) {
  const box = byId(into);
  const shown = names.map((name, which) => (shorten === undefined ? name : shorten(name, which)));
  const hovers = names.map((name, which) => explains?.[which] ?? name);
  const wanted = JSON.stringify([shown, names, hovers]);
  if (box.dataset.built !== wanted) {
    box.dataset.built = wanted;
    box.replaceChildren(
      ...names.map((name, which) => {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "btn";
        button.textContent = shown[which];
        button.title = hovers[which];
        button.setAttribute("aria-label", name);
        button.dataset.which = String(which);
        button.addEventListener("click", () => void picked(which));
        return button;
      }),
    );
  }
  light(box, (button) => Number(button.dataset.which) === chosen);
}

/**
 * Write the lit buttons' names into the reading that names a run of picture buttons, or what the
 * run says when none is lit. Read off the buttons after they are lit, so that the words cannot say
 * something the lights do not.
 * @param {string} runId
 */
export function nameTheChoice(runId) {
  const reading = document.querySelector(`.choice-name[data-names="${runId}"]`);
  if (!(reading instanceof HTMLElement)) {
    return;
  }
  const lit = [...byId(runId).querySelectorAll("button.on")].map((button) =>
    button instanceof HTMLElement ? button.dataset.name : "",
  );
  reading.textContent = lit.length === 0 ? (reading.dataset.nothing ?? "") : lit.join(" + ");
}

/**
 * The mark that says a button opens a list: a thin chevron drawn as two strokes.
 * implements: CAP.UI.CHOOSER.CHOOSE
 */
export function caret() {
  const mark = svgElement("svg", { class: "arrow", viewBox: "0 0 24 24", "aria-hidden": "true" });
  mark.append(svgElement("path", { d: "M6 9l6 7 6-7" }));
  return mark;
}

/**
 * A button showing its picture where one is drawn, and its name where none is.
 * @param {string} name The instrument's name for the choice.
 * @param {string | undefined} picture SVG markup written in this page.
 */
export function pictureButton(name, picture) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "btn";
  if (picture === undefined) {
    button.textContent = name;
  } else {
    button.innerHTML = picture;
    button.setAttribute("aria-label", name);
  }
  button.title = name;
  button.dataset.name = name;
  return button;
}

/**
 * Name a run of buttons as one group, for assistive technology; the caption beside it says the
 * same to the eye.
 * @param {HTMLElement} run
 * @param {string} name
 */
export function nameTheRun(run, name) {
  run.setAttribute("role", "group");
  run.setAttribute("aria-label", name);
}
