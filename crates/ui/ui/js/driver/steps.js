/*
  Driving the screen for a run started to press controls, report when it has drawn, or measure.

  Pressing is how a program that takes screenshots reaches a state, the settings popup open or a
  question on the screen, without naming a position in pixels, which would go wrong whenever the
  layout changed. Each step names what it drives and never where it is, and does what the gesture
  does by calling what the gesture calls, so that a control moving cannot misdirect one.

  Each step waits for the instrument to answer, because every control sends a command and the
  screen is redrawn from what comes back: 400 milliseconds, then until every command the step sent
  has been answered, up to ten seconds, then two frames. A fixed wait alone can press a question's
  Cancel before the question is there on a busy machine. `at-once:<step>` is pressed without
  waiting for the step before it, as by a hand faster than the instrument.

  An answer that never comes stops the run, and the run says so: the page cannot tell which command
  it is still waiting on, so one lost answer would hold every later step for its ten seconds. The
  measurement then carries an `unanswered` row and the drawn report says `unanswered`, and a check
  reading either fails rather than judge a state the steps never reached.

  A step that cannot be taken stops the run the same way: one whose name no step has, whose control
  is not on the screen, or whose bank the instrument will not show. The measurement carries a
  `failed` row and the drawn report says `failed`, each naming the step and what it could not find.
  A press the instrument refuses is not such a step: its refusal is shown where it was pressed, and
  that is a state a check may read.

  implements: CAP.UI.RUN
*/

import { importChosen } from "../bank-manager.js";
import { chooseRing, dialsOnScreen } from "../dial.js";
import { byId, twoFrames } from "../elements.js";
import { act, answersAwaited, constants, invoke, theWindow } from "../instrument.js";
import { listState } from "../patch-lists.js";
import { measureTheScreen, statement } from "./measure.js";

/** @import { Band, DialOnScreen, Grid, Measured, Sent, Stopped } from "../../../types/page.js" */

/**
 * One ring read before and after it was moved, and where it sat along its travel.
 * @typedef {object} Moved
 * @property {string} name
 * @property {string} before
 * @property {string} after
 * @property {number} from
 * @property {number} to
 */

/** How long a step waits for the instrument's answers, in milliseconds. */
const ANSWERS_AWAITED_FOR = 10000;

/** How long a step waits for a row it is to press to be drawn, in tries of a tenth of a second. */
const ROW_TRIES = 50;

/**
 * Wait a while.
 * @param {number} milliseconds
 * @returns {Promise<void>}
 */
function rest(milliseconds) {
  return new Promise((done) => {
    setTimeout(done, milliseconds);
  });
}

/**
 * Wait until every command sent has been answered, up to ten seconds, then two frames.
 * @returns {Promise<boolean>} Whether everything was answered.
 */
async function allAnswered() {
  const until = performance.now() + ANSWERS_AWAITED_FOR;
  while (answersAwaited() > 0 && performance.now() < until) {
    await rest(50);
  }
  if (answersAwaited() > 0) {
    return false;
  }
  await twoFrames();
  return true;
}

/** A run of steps: what it has read, and whether it stopped short of its last step, and why. */
class Drive {
  /** @param {string[]} wanted */
  constructor(wanted) {
    this.wanted = wanted;
    /** The step being taken, counted from 0. */
    this.at = 0;
    /**
     * Why the run stopped short of its last step, or null while it has not: the step after which
     * it stopped waiting for the instrument's answers, or the step it could not take. A step that
     * could not be taken after its answers stopped coming is reported as the step not taken.
     * @type {Stopped | null}
     */
    this.stopped = null;
    /** @type {Moved[]} Rings moved by the wheel. */
    this.wheeled = [];
    /** @type {Moved[]} Rings moved from the keyboard. */
    this.stepped = [];
  }

  /** The step being taken, as a stopped run names it. */
  get step() {
    return `step ${this.at + 1} of ${this.wanted.length}, ${this.wanted[this.at]}`;
  }

  /** Wait for the step's answers, unless the next step is to be pressed at once. */
  async settle() {
    if ((this.wanted[this.at + 1] ?? "").startsWith("at-once:")) {
      return;
    }
    await rest(400);
    if (!(await allAnswered())) {
      const awaited = `${answersAwaited()} answer(s) still awaited after ten seconds`;
      this.stopped = { unanswered: `${this.step}, with ${awaited}` };
    }
  }
}

/**
 * What a ring's reading shows, or its value where it has no reading of its own.
 * @param {Band} band
 */
function reading(band) {
  return String(band.shown === undefined ? band.value() : band.shown(band.value()));
}

/**
 * Move one ring with `move`, wait for the answer, and keep what it read before and after.
 * @param {Drive} run
 * @param {Moved[]} into
 * @param {string} name
 * @param {Band} band
 * @param {() => Sent | void} move
 */
async function moveAndRead(run, into, name, band, move) {
  const before = reading(band);
  const from = band.at();
  void move();
  await run.settle();
  into.push({ name, before, after: reading(band), from, to: band.at() });
}

/**
 * The dials whose place in the order of their names falls in one share, so that the turning can be
 * run as several readings at once. By name rather than by the order the page built them in, so
 * that the shares do not hold the page to an order. Each is turned only after the last is answered:
 * some dials send their setting together with a neighbour's, Reverb level with Room size, so
 * turning two at once would read one as unmoved.
 * @param {number} share
 * @param {number} shares
 */
function dialsInShare(share, shares) {
  return [...dialsOnScreen]
    .sort(([one], [other]) => (one < other ? -1 : 1))
    .filter((_dial, place) => place % shares === share);
}

/**
 * Whether a dial is at the top of its travel, judged by its outer ring, since an inner ring's place
 * is a fraction that wraps. A dial there is moved down, every other up, and never the other way as
 * a second try, which would let a ring that does not turn up pass.
 * @param {DialOnScreen} found
 */
function atTop(found) {
  return found.drawn[0] !== undefined && found.drawn[0].band.at() >= 0.999;
}

/**
 * `each-ring-in-turn`: select every ring of every dial, one after another, so that a check can ask
 * whether selecting one deselects whatever was selected before, on every dial the screen has.
 */
async function eachRingInTurn() {
  for (const [name, found] of dialsOnScreen) {
    found.drawn.forEach((_ring, index) => chooseRing(name, index));
  }
}

/**
 * `wheel-every-dial:<ring>:<share>:<shares>`: one notch of the wheel over that ring of every dial
 * in the share, each read before and after.
 * @param {string[]} args
 * @param {Drive} run
 */
async function wheelEveryDial([ring, share, shares], run) {
  const index = Number(ring);
  const moved = run.wheeled.length;
  for (const [name, found] of dialsInShare(Number(share), Number(shares))) {
    const band = found.drawn[index]?.band;
    if (band !== undefined) {
      const notch = atTop(found) ? -1 : 1;
      await moveAndRead(run, run.wheeled, `${name} ring ${index}`, band, () =>
        band.rolled(band.at(), notch, false),
      );
    }
  }
  if (run.wheeled.length === moved) {
    throw new Error(`no dial in share ${share} of ${shares} has a ring ${ring}`);
  }
}

/**
 * Press a key on a dial's reading box, as a player does with the box focused.
 * @param {HTMLInputElement} box
 * @param {string} key
 * @param {boolean} shiftKey
 */
function pressKeyOn(box, key, shiftKey) {
  box.focus();
  box.dispatchEvent(
    new KeyboardEvent("keydown", { key, shiftKey, bubbles: true, cancelable: true }),
  );
}

/**
 * `arrow-every-dial:<ring>:<share>:<shares>`: the keyboard's twin of `wheel-every-dial`. Up on the
 * reading box of that ring of every dial in the share that has one, or Down where the dial is at
 * its top, each read before and after.
 * @param {string[]} args
 * @param {Drive} run
 */
async function arrowEveryDial([ring, share, shares], run) {
  const index = Number(ring);
  const moved = run.stepped.length;
  for (const [name, found] of dialsInShare(Number(share), Number(shares))) {
    const box = found.boxes[index];
    const band = found.drawn[index]?.band;
    if (box != null && band !== undefined) {
      const key = atTop(found) ? "ArrowDown" : "ArrowUp";
      await moveAndRead(run, run.stepped, `${name} ring ${index}`, band, () =>
        pressKeyOn(box, key, false),
      );
    }
  }
  if (run.stepped.length === moved) {
    throw new Error(`no dial in share ${share} of ${shares} has a reading at ring ${ring}`);
  }
}

/**
 * `arrow:<dial>:<ring>:<key>[:shift]`: one key, ArrowUp, ArrowDown, PageUp or PageDown, pressed on
 * one dial's reading box, Shift held where asked, read before and after.
 * @param {string[]} args
 * @param {Drive} run
 */
async function arrow([name, ring, key, shift], run) {
  const found = dialsOnScreen.get(name);
  const box = found?.boxes[Number(ring)];
  const band = found?.drawn[Number(ring)]?.band;
  if (box == null || band === undefined) {
    throw new Error(`no reading on a dial called ${name} at ring ${ring}`);
  }
  await moveAndRead(run, run.stepped, `${name} ring ${ring}`, band, () =>
    pressKeyOn(box, key, shift === "shift"),
  );
}

/**
 * `turn:<dial>:<ring>:<notches>`: roll the wheel over one ring of one dial, named by its key, the
 * ring by its place from the outside, down for negative notches. Each notch waits for the answer,
 * since a notch is worked out from where the dial reads.
 * @param {string[]} args
 * @param {Drive} run
 */
async function turn([name, ring, notches], run) {
  const band = dialsOnScreen.get(name)?.drawn[Number(ring)]?.band;
  if (band === undefined) {
    throw new Error(`no dial called ${name} with a ring ${ring}`);
  }
  const step = Number(notches) < 0 ? -1 : 1;
  for (let n = 0; n < Math.abs(Number(notches)); n += 1) {
    void band.rolled(band.at(), step, false);
    await run.settle();
  }
}

/**
 * `type:<dial>:<ring>:<what>`: type a value into one of a dial's readings, the one gesture exact by
 * construction.
 * @param {string[]} args
 * @param {Drive} run
 */
async function typeInto([name, ring, ...what], run) {
  const box = dialsOnScreen.get(name)?.boxes[Number(ring)];
  if (box == null) {
    throw new Error(`no reading on a dial called ${name} at ring ${ring}`);
  }
  box.value = what.join(":");
  box.dispatchEvent(new Event("change"));
  await run.settle();
}

/**
 * `scroll:<list>:<rows>`: scroll a patch list down by rows, as the wheel does; rows rather than
 * pixels, so that the step means the same at any factor.
 * @param {string[]} args
 * @param {Drive} run
 */
async function scroll([list, rows], run) {
  const box = document.getElementById(list);
  const state = listState.get(list);
  if (box === null || state === undefined) {
    throw new Error(`no list of patches called ${list}`);
  }
  box.scrollTop += Number(rows) * state.rowHigh;
  box.dispatchEvent(new Event("scroll"));
  await run.settle();
}

/**
 * `split:<place>`: move the Split slider to a place named as the screen names it, `Upper only`,
 * `C4` or `Lower only`, through its own `input` handler, so that an end that switches off a split
 * holding an edit asks first, as it does under the pointer.
 * @param {string[]} args
 * @param {Drive} run
 */
async function split(args, run) {
  const named = args.join(":");
  const place = constants().split_points.indexOf(named);
  if (place < 0) {
    throw new Error(`the split has no place called ${named}`);
  }
  const slider = byId("split-point", HTMLInputElement);
  slider.value = String(place);
  slider.dispatchEvent(new Event("input"));
  await run.settle();
}

/**
 * `bank:<upper|lower>:<bank>`: show a bank in one split's list, through the bank selector's own
 * command, so that it cannot show something the selector could not. The instrument refuses a bank
 * that is not there by answering with the list's bank unchanged and a message, not by failing the
 * command, so the step reads which bank the answer shows.
 * @param {string[]} args
 * @param {Drive} run
 */
async function bank([side, ...named], run) {
  if (side !== "upper" && side !== "lower") {
    throw new Error(`there is no ${side} list, only the upper and the lower`);
  }
  const shown = named.join(":");
  const view = await act("show_bank", { side, bank: shown });
  if (view === null || view.splits[side].bank !== shown) {
    throw new Error(`the instrument would not show a bank called ${shown} in the ${side} list`);
  }
  await run.settle();
}

/**
 * Press the row a list has drawn with these words, waiting up to five seconds for it to be drawn,
 * since a list the step before opened may be filled by commands not yet answered. Pressing the
 * drawn row goes through the handler a click reaches, and cannot press what is not on the screen.
 * @param {string} id
 * @param {string} rows A selector for the list's rows.
 * @param {string} wanted
 * @param {Drive} run
 */
async function pressRow(id, rows, wanted, run) {
  const box = document.getElementById(id);
  for (let tries = 0; tries < ROW_TRIES && box !== null; tries += 1) {
    const row = [...box.querySelectorAll(rows)].find((each) => each.textContent === wanted);
    if (row instanceof HTMLElement) {
      row.click();
      await run.settle();
      return;
    }
    await rest(100);
  }
  throw new Error(`nothing called ${wanted} is drawn in ${id}`);
}

/**
 * `choose:<drop-down>:<option>`: choose a drop-down's option by its words.
 * @param {string[]} args
 * @param {Drive} run
 */
function choose([id, ...named], run) {
  return pressRow(id, ".list > div", named.join(":"), run);
}

/**
 * `pick:<list>:<patch>`: choose a patch in a list by its name.
 * @param {string[]} args
 * @param {Drive} run
 */
function pick([list, ...named], run) {
  return pressRow(list, "div[data-at]", named.join(":"), run);
}

/* The parts of an operator's box a pointer step can press. */
const OPERATOR_PARTS = /** @type {Record<string, string>} */ ({
  box: ".op-box",
  speaker: ".op-speaker-hit",
  feedback: ".op-mark-hit",
});

/**
 * The middle of one part of an operator's box in the routing picture: `box`, `speaker` or
 * `feedback`.
 * @param {string} op
 * @param {string} part
 * @returns {{ x: number, y: number } | null}
 */
function partOfOperator(op, part) {
  const selector = OPERATOR_PARTS[part];
  const group = document.querySelector(`#algorithm-drawing g.op[data-op="${op}"]`);
  const el = group === null || selector === undefined ? null : group.querySelector(selector);
  if (el === null) {
    return null;
  }
  const box = el.getBoundingClientRect();
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

/**
 * Send one pointer event to whatever a pointer at that point would land on, so that anything
 * covering a part takes the press as it would from a hand.
 * @param {string} type
 * @param {{ x: number, y: number }} point
 * @param {number} buttons
 */
function pointer(type, point, buttons) {
  const there = document.elementFromPoint(point.x, point.y) ?? document.body;
  there.dispatchEvent(
    new PointerEvent(type, {
      bubbles: true,
      cancelable: true,
      composed: true,
      pointerId: 1,
      pointerType: "mouse",
      isPrimary: true,
      button: type === "pointermove" ? -1 : 0,
      buttons,
      clientX: point.x,
      clientY: point.y,
    }),
  );
}

/**
 * `drag:<from>:<part>:<to>:<part>`: press on a part of one operator's box, move onto a part of
 * another's in four moves, and release.
 * @param {string[]} args
 * @param {Drive} run
 */
async function drag([from, fromPart, to, toPart], run) {
  const start = partOfOperator(from, fromPart);
  const end = partOfOperator(to, toPart);
  if (start === null || end === null) {
    throw new Error(`no such part of an operator to press: ${from} ${fromPart} or ${to} ${toPart}`);
  }
  pointer("pointerdown", start, 1);
  for (const along of [0.25, 0.5, 0.75, 1]) {
    pointer(
      "pointermove",
      { x: start.x + (end.x - start.x) * along, y: start.y + (end.y - start.y) * along },
      1,
    );
    await new Promise((drawn) => {
      requestAnimationFrame(drawn);
    });
  }
  pointer("pointerup", end, 0);
  await run.settle();
}

/**
 * `tap:<op>:<part>[:<pixels>]`: press on one part of an operator's box and release, moving that
 * many pixels across while it is down, as a hand does on a press it means to keep still: a press
 * that barely moves must still be a press and not a drag.
 * @param {string[]} args
 * @param {Drive} run
 */
async function tap([op, part, pixels], run) {
  const start = partOfOperator(op, part);
  if (start === null) {
    throw new Error(`no such part of an operator to press: ${op} ${part}`);
  }
  pointer("pointerdown", start, 1);
  let letGo = start;
  if (Number(pixels) > 0) {
    letGo = { x: start.x + Number(pixels), y: start.y };
    pointer("pointermove", letGo, 1);
    await new Promise((drawn) => {
      requestAnimationFrame(drawn);
    });
  }
  pointer("pointerup", letGo, 0);
  await run.settle();
}

/**
 * `wire:<from>:<to>`: connect one operator to another through the command a drag ends in.
 * @param {string[]} args
 * @param {Drive} run
 */
async function wire([from, to], run) {
  await act("connect", { from: Number(from), to: Number(to) });
  await run.settle();
}

/**
 * `narrow:<group>`: take one column away from a group, so that it holds more than fits across,
 * which no group on the screen otherwise does: the one step that is not something a player does,
 * there so that the rule sending what does not fit to the next row can be seen working. It changes
 * the two classes every group's width is written with, and nothing else.
 * @param {string[]} args
 */
async function narrow(args) {
  const name = args.join(":");
  const group = [...document.querySelectorAll(".group")].find(
    (each) => each.querySelector(":scope > .name")?.textContent === name,
  );
  const wide = group === undefined ? null : /\bwide-(\d+)\b/.exec(group.className);
  if (group === undefined || wide === null) {
    throw new Error(`no group called ${name} to narrow`);
  }
  const across = Number(wide[1]);
  group.classList.replace(`wide-${across}`, `wide-${across - 1}`);
  group
    .querySelectorAll(":scope > .tiles")
    .forEach((run) => run.classList.replace(`cols-${across}`, `cols-${across - 1}`));
  await twoFrames();
}

/**
 * `keys:<box>:<letters>`: type letters as a keyboard does, each a key going down on the box named
 * and into it, so that it reaches every handler a real key reaches. `page` types with no box
 * focused, which plays the computer keyboard. No key is released, so a note played is still held
 * when the screen is measured.
 * @param {string[]} args
 * @param {Drive} run
 */
async function keys([target, ...letters], run) {
  const box = target === "page" ? null : document.getElementById(target);
  if (target !== "page" && !(box instanceof HTMLInputElement)) {
    throw new Error(`no box called ${target}`);
  }
  if (box instanceof HTMLInputElement) {
    box.focus();
  } else if (document.activeElement instanceof HTMLElement) {
    document.activeElement.blur();
  }
  for (const letter of letters.join(":")) {
    const code = /[a-z]/i.test(letter) ? `Key${letter.toUpperCase()}` : "";
    (box ?? document.body).dispatchEvent(
      new KeyboardEvent("keydown", { key: letter, code, bubbles: true, cancelable: true }),
    );
    if (box instanceof HTMLInputElement) {
      box.value += letter;
      box.dispatchEvent(new Event("input", { bubbles: true }));
    }
  }
  await run.settle();
}

/**
 * `import:<path>`: what the Import box's system dialogue would answer with, which no run can
 * choose in itself.
 * @param {string[]} args
 * @param {Drive} run
 */
async function importing(args, run) {
  importChosen(args.join(":"));
  await run.settle();
}

/**
 * `press:<name>`: press a button by its `data-name`, for the buttons with no id of their own, such
 * as each bank manager column's Delete bank.
 * @param {string[]} args
 * @param {Drive} run
 */
async function press(args, run) {
  const name = args.join(":");
  const button = [...document.querySelectorAll("button")].find(
    (each) => each.dataset.name === name,
  );
  if (button === undefined) {
    throw new Error(`no button called ${name}`);
  }
  button.click();
  await run.settle();
}

/**
 * Anything else: the control with that id, clicked.
 * @param {string} id
 * @param {Drive} run
 */
async function click(id, run) {
  const control = document.getElementById(id);
  if (control === null) {
    throw new Error(`nothing on this screen is called ${id}`);
  }
  control.click();
  await run.settle();
}

/**
 * Every step a run can ask for by name, before its first colon.
 * @type {Map<string, (args: string[], run: Drive) => Promise<void>>}
 */
const STEPS = new Map([
  ["each-ring-in-turn", eachRingInTurn],
  ["wheel-every-dial", wheelEveryDial],
  ["arrow-every-dial", arrowEveryDial],
  ["arrow", arrow],
  ["turn", turn],
  ["type", typeInto],
  ["scroll", scroll],
  ["split", split],
  ["bank", bank],
  ["choose", choose],
  ["pick", pick],
  ["drag", drag],
  ["tap", tap],
  ["wire", wire],
  ["narrow", narrow],
  ["keys", keys],
  ["import", importing],
  ["press", press],
]);

/**
 * Take one step: a step by its name, or else a control by its id, which is the whole step.
 * @param {string} step
 * @param {Drive} run
 */
async function take(step, run) {
  const [name, ...args] = step.replace(/^at-once:/, "").split(":");
  const handler = STEPS.get(name);
  if (handler !== undefined) {
    await handler(args, run);
  } else if (args.length > 0) {
    throw new Error(`no step is called ${name}`);
  } else {
    await click(name, run);
  }
}

/**
 * A `wheeled` or `stepped` row: the readings before and after, kept as they read, and the ring's
 * place along its travel before and after, in the left and width fields, which a row with no box
 * has free.
 * @param {string} kind
 * @param {Moved} moved
 * @returns {Measured}
 */
function movedRow(kind, { name, before, after, from, to }) {
  return { ...statement(kind, name, "", "run"), label: `${before} -> ${after}`, x: from, wide: to };
}

/**
 * Say that the page has drawn, with the window's inner size, once everything asked has been
 * answered, and again after each change of the window's size, so that a program that resized the
 * window can wait for the page to draw at the new size.
 * @param {Drive} run
 */
async function reportDrawn(run) {
  let said = false;
  const sayDrawn = async () => {
    await twoFrames();
    await invoke("drawn", {
      wide: window.innerWidth,
      high: window.innerHeight,
      stopped: run.stopped,
    });
  };
  window.addEventListener("resize", () => {
    if (said) {
      sayDrawn().catch((error) => console.error(String(error)));
    }
  });
  if (run.stopped === null && !(await allAnswered())) {
    run.stopped = {
      unanswered:
        `the opening of the screen, with ${answersAwaited()} answer(s) still awaited ` +
        "after ten seconds",
    };
  }
  said = true;
  try {
    await sayDrawn();
  } catch (error) {
    console.error(String(error));
  }
}

/**
 * Measure the screen and hand it to the instrument, with what the run moved, whether it stopped
 * short and why, and what the running window says about itself. The window is a fixed size;
 * asking it is the strongest check the test's virtual display allows, having no window manager to
 * refuse a drag, and a setting that says a window is fixed and a window that is fixed are two
 * different facts.
 * @param {Drive} run
 */
async function reportMeasured(run) {
  const rows = measureTheScreen();
  const { stopped } = run;
  if (stopped !== null && "unanswered" in stopped) {
    rows.push(statement("unanswered", stopped.unanswered, String(answersAwaited()), "run"));
  }
  if (stopped !== null && "failed" in stopped) {
    rows.push(statement("failed", stopped.failed, "", "run"));
  }
  rows.push(...run.wheeled.map((moved) => movedRow("wheeled", moved)));
  rows.push(...run.stepped.map((moved) => movedRow("stepped", moved)));
  let resizable = true;
  try {
    resizable = await theWindow.isResizable();
  } catch (error) {
    console.error(`the window would not say whether it can be resized: ${String(error)}`);
  }
  rows.push(statement("window", "window resizable", resizable ? "yes" : "no", "screen"));
  await invoke("measured", { rows });
}

/**
 * Carry out what the run was told to press, then report that it has drawn and measure the screen,
 * where it was told to. Begun once the page has settled: the typeface every width depends on is
 * loaded from a file, so a page measured before it arrives is measured in another font.
 * @param {Grid} grid
 */
export async function drive(grid) {
  const wanted = grid.pressing
    .split(",")
    .map((word) => word.trim())
    .filter(Boolean);
  if (!grid.measuring && !grid.reporting && wanted.length === 0) {
    return;
  }
  await document.fonts.ready;
  await twoFrames();
  const run = new Drive(wanted);
  for (run.at = 0; run.at < wanted.length && run.stopped === null; run.at += 1) {
    try {
      await take(wanted[run.at], run);
    } catch (error) {
      run.stopped = {
        failed: `${run.step}: ${error instanceof Error ? error.message : String(error)}`,
      };
    }
  }
  if (grid.reporting) {
    await reportDrawn(run);
  }
  if (grid.measuring) {
    try {
      await reportMeasured(run);
    } catch (error) {
      console.error(String(error));
    }
  }
}
