/*
  The page's one link to the instrument.

  Every command goes through `invoke`, and every command but a few answers with the whole screen,
  which `act` draws whole: the page never has to work out what else has gone stale. The latest
  answer is the one current view, read through `current()`. What never changes while the instrument
  runs is asked for once, before the first view, and read through `constants()`.

  A problem the instrument reports is shown where the action was taken (`sayAt`), never in the
  status bar.

  implements: CAP.UI.RUN
*/

import { byId } from "./elements.js";

/** @import { Command, Constants, Grid, Operator, Row, View } from "../../types/page.js" */

/** Tauri's global API, as `types/window.d.ts` declares it. */
const tauri = window.__TAURI__;

/** The instrument's window. */
export const theWindow = tauri.window.getCurrentWindow();

/* Every command is counted while its answer is awaited, so that a run driving the screen can wait
   until everything a press asked has been answered rather than for a guessed time. */
let awaited = 0;

/** How many commands have been sent and not yet answered. */
export function answersAwaited() {
  return awaited;
}

/**
 * Send a command to the instrument and give back its answer.
 * @param {Command} command
 * @param {object} [argument]
 * @returns {Promise<unknown>}
 */
export async function invoke(command, argument) {
  awaited += 1;
  try {
    return await tauri.core.invoke(command, argument);
  } finally {
    awaited -= 1;
  }
}

/**
 * Hear an event the instrument sends of its own accord.
 * @param {string} event
 * @param {(payload: unknown) => void} heard
 */
export function listen(event, heard) {
  return tauri.event.listen(event, (said) => heard(said.payload));
}

/** @type {View | null} */
let latest = null;

/** The screen as the instrument last described it. */
export function current() {
  if (latest === null) {
    throw new Error("the instrument has not yet described the screen");
  }
  return latest;
}

/** Whether the instrument has described the screen yet. */
export function described() {
  return latest !== null;
}

/** @type {Constants | null} */
let fixed = null;

/** Ask the instrument once for what never changes while it runs, before the page is first drawn. */
export async function takeUpTheConstants() {
  fixed = /** @type {Constants} */ (await invoke("constants"));
}

/** The ranges, steps and names the operator panels are built from, as the instrument gave them. */
export function constants() {
  if (fixed === null) {
    throw new Error("the instrument has not yet given its constants");
  }
  return fixed;
}

/* The patches in each split's list, as the instrument last sent them. It sends them only when they
   change, because sending a library of thousands on every redraw costs most of a second each time:
   a list arriving as null means unchanged, not empty. */
export const lists = {
  lower: /** @type {Row[]} */ ([]),
  upper: /** @type {Row[]} */ ([]),
};

/**
 * Take a new view as the current one, and give back the one it replaces.
 * @param {View} view
 * @returns {View | null}
 */
export function takeView(view) {
  const before = latest;
  latest = view;
  for (const side of /** @type {const} */ (["lower", "upper"])) {
    const { sent } = view.splits[side];
    if (sent !== null) {
      lists[side] = sent;
    }
  }
  return before;
}

/** @type {(view: View) => void} */
let draw = () => {};

/**
 * Say what draws the screen from a view: `main.js`, which knows every part of it.
 * @param {(view: View) => void} drawing
 */
export function drawWith(drawing) {
  draw = drawing;
}

/**
 * @typedef {"upper" | "lower" | "setup" | "naming" | "manager"} Place
 */

/** Where each place shows a problem. */
const PROBLEM_LINES = {
  upper: "upper-name",
  lower: "lower-name",
  setup: "setup-problem",
  naming: "naming-problem",
  manager: "bank-report",
};

/**
 * Show a problem where the action was taken. Its first line is what the place shows and the whole
 * is the hover text: a patch that will not load is named on the first line and its file's path is
 * on the next. Without a place the console is told, where the control that could fail is greyed
 * out instead. Every action clears it, because every action redraws these places.
 * @param {Place | null} place
 * @param {string | null | undefined} words
 */
export function sayAt(place, words) {
  if (words == null || words === "") {
    return;
  }
  if (place === null) {
    console.warn(words);
    return;
  }
  const line = byId(PROBLEM_LINES[place]);
  line.textContent = words.split("\n")[0];
  line.title = words;
  line.classList.add("problem");
}

/**
 * Show a problem the opening found, ahead of anything the opening's own actions already show in
 * that place. It is shown once those actions are done, because every action empties the line.
 * @param {Place} place
 * @param {string | null | undefined} words
 */
export function sayAhead(place, words) {
  if (words == null || words === "") {
    return;
  }
  const line = byId(PROBLEM_LINES[place]);
  const already = line.title || (line.textContent ?? "");
  // On a line of its own, so a problem whose second line is a file's path keeps the path to itself
  // in the hover text, and the shown line is this problem's first line alone.
  sayAt(place, already === "" ? words : `${words}\n${already}`);
}

/** Empty the setup menu's and the naming box's problem lines. */
function clearProblemLines() {
  for (const id of ["setup-problem", "naming-problem"]) {
    const line = byId(id);
    line.textContent = "";
    line.title = "";
  }
}

/**
 * Send a command whose answer holds the whole screen, draw the screen, and show any problem it
 * carries where the action was taken: what `act` does, for a command that answers with more than
 * the screen.
 * @template A
 * @param {Command} command
 * @param {object} argument
 * @param {Place | null} place
 * @param {(answer: A) => View} screenIn The screen within the command's answer.
 * @returns {Promise<A | null>} The whole answer, or null where the command failed.
 */
export async function actGiving(command, argument, place, screenIn) {
  clearProblemLines();
  try {
    const answer = /** @type {A} */ (await invoke(command, argument));
    const view = screenIn(answer);
    draw(view);
    sayAt(place, view.message);
    return answer;
  } catch (error) {
    sayAt(place, String(error));
    return null;
  }
}

/**
 * Send a command that answers with the whole screen, draw the answer, and show any problem it
 * carries where the action was taken.
 * @param {Command} command
 * @param {object} argument
 * @param {Place | null} [place]
 * @returns {Promise<View | null>} The view drawn, or null where the command failed.
 */
export function act(command, argument, place = null) {
  return actGiving(command, argument, place, (/** @type {View} */ view) => view);
}

/**
 * Ask for the grid the screen is drawn on, at a new factor or as it stands.
 * @param {number} [factor]
 */
export async function askForTheGrid(factor) {
  const grid =
    factor === undefined ? await invoke("scaling") : await invoke("set_scaling", { factor });
  return /** @type {Grid} */ (grid);
}

/** The operator being edited. */
export function selectedOperator() {
  const operator = operatorIn(current());
  if (operator === undefined) {
    throw new Error(`operator ${current().selected} is selected and not in the patch`);
  }
  return operator;
}

/**
 * The operator being edited in a view, if the view has one.
 * @param {View | null} view
 * @returns {Operator | undefined}
 */
function operatorIn(view) {
  return view?.operators.find((each) => each.which === view.selected);
}

/**
 * Whether the operator being edited sounds at a fixed frequency, or null where there is no view or
 * no such operator in it.
 * @param {View | null} view
 */
export function fixedIn(view) {
  const operator = operatorIn(view);
  return operator === undefined ? null : operator.fixed_cycles !== null;
}

/**
 * The split whose patch is being edited, as a place to show a problem.
 * @returns {Place}
 */
export function sideInHand() {
  return described() ? current().editing : "lower";
}
