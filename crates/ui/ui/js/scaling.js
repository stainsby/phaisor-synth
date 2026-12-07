/*
  The grid the screen is drawn on: one factor times a tile and a padding, set on the root element,
  which every rule in the stylesheet reads. The factor is the instrument's answer, never one this
  page decides; the page only applies it. That is why a factor the instrument refuses reports itself
  and changes nothing.

  implements: CAP.UI.LAYOUT
*/

import { act, askForTheGrid, sayAt } from "./instrument.js";

/** @import { Grid } from "../../types/page.js" */

/**
 * What the page holds before the instrument answers: the factor the stylesheet's own resting values
 * are drawn at, and a run that is only played.
 * @type {Grid}
 */
let grid = {
  factor: 1,
  tile: 0,
  padding: 0,
  measuring: false,
  reporting: false,
  pressing: "",
  trouble: null,
};

/** The grid the screen is drawn on now, and what this run was started to do. */
export function currentGrid() {
  return grid;
}

/**
 * Put a grid the instrument has handed back onto the page.
 * @param {Grid} taken
 */
function applyTheGrid(taken) {
  grid = taken;
  const root = document.documentElement;
  root.style.setProperty("--s", String(taken.factor));
  root.style.setProperty("--T", `calc(${taken.tile}px * var(--s))`);
  root.style.setProperty("--p", `calc(${taken.padding}px * var(--s))`);
}

/**
 * Draw the whole screen at a different size. The instrument resizes its window and the page
 * redraws at what it answers; the settings menu is then redrawn from the answer, so the size lit is
 * the size the screen is actually at.
 * @param {number} factor
 */
export async function chooseTheWindowSize(factor) {
  /** @type {Grid} */
  let taken;
  try {
    taken = await askForTheGrid(factor);
  } catch (error) {
    sayAt("setup", String(error));
    return;
  }
  applyTheGrid(taken);
  await act("view", {});
}

/**
 * Take up the grid the instrument opens at, before anything is drawn: drawing first would show one
 * layout and then another. Gives back what to say about a factor it refused, if anything.
 * @returns {Promise<string | null>}
 */
export async function takeUpTheGrid() {
  /** @type {Grid} */
  let taken;
  try {
    taken = await askForTheGrid();
  } catch (error) {
    // The page keeps the resting values its stylesheet declares: a screen drawn at its opening size
    // is better than one that refused to draw because it could not ask what size to be.
    console.error("the instrument did not say what size to draw at:", error);
    return null;
  }
  applyTheGrid(taken);
  return taken.trouble || null;
}
