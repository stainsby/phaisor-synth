/*
  The page's entry point: draws the screen from each view the instrument sends, binds every control,
  and opens the screen.

  Each part of the screen draws on its own (`parts.js`), so that a fault in one leaves the others
  drawn and is marked where it happened: outlined, with the reason in its hover text, and reported
  on the console once per new fault rather than on every redraw.

  implements: CAP.UI.RUN
  implements: CAP.UI.LAYOUT
*/

import { drawAlgorithm, fillClassicPicker, bindAlgorithm } from "./algorithm.js";
import { bindBankManager } from "./bank-manager.js";
import { bindComputerKeys } from "./computer-keys.js";
import { bindDevices, drawTransport, fillDevices, reconnect, showTheDevices } from "./devices.js";
import { bindQuestion } from "./dialogs.js";
import { byId } from "./elements.js";
import {
  act,
  drawWith,
  invoke,
  sayAhead,
  sayAt,
  takeUpTheConstants,
  takeView,
} from "./instrument.js";
import { bindInstrumentPane, drawInstrumentPane, fillQualities } from "./instrument-pane.js";
import { drawOperator } from "./operator.js";
import * as Parts from "./parts.js";
import { bindPatchLists, drawPatchLists } from "./patch-lists.js";
import { bindPopups } from "./popups.js";
import { bindSaving } from "./saving.js";
import { currentGrid, takeUpTheGrid } from "./scaling.js";
import { bindSettingsMenu, fillSettingsMenu } from "./settings.js";
import { bindTitlebar } from "./titlebar.js";

/** @import { View } from "../../types/page.js" */
/** @import { Part } from "./parts.js" */

/**
 * The elements a failed part is marked on: each home's group, or its panel.
 * @param {Part} part
 */
function partHomes(part) {
  // Looked up leniently: failing to mark a fault would hide it.
  return Parts.HOMES[part]
    .map((id) => document.getElementById(id))
    .map((inner) => inner?.closest(".group") ?? inner?.closest(".panel") ?? inner)
    .filter((home) => home instanceof HTMLElement);
}

/**
 * The message each failed part last reported, so that the console is written only when it is new:
 * a drawing fault repeats on every change.
 * @type {Map<Part, string>}
 */
const partFaults = new Map();

/**
 * Mark a part that failed to draw, with the reason in its hover text.
 * @param {Part} part
 * @param {unknown} error
 */
function partFailed(part, error) {
  const said = error instanceof Error ? error.message : String(error);
  for (const home of partHomes(part)) {
    if (!home.classList.contains("failed")) {
      home.dataset.titleBefore = home.title;
    }
    home.classList.add("failed");
    home.title = `Display error: ${said}`;
  }
  if (partFaults.get(part) !== said) {
    partFaults.set(part, said);
    console.error(part, error);
  }
}

/**
 * Take the mark off a part that drew, where it had failed.
 * @param {Part} part
 */
function partFine(part) {
  if (!partFaults.delete(part)) {
    return;
  }
  for (const home of partHomes(part)) {
    home.classList.remove("failed");
    home.title = home.dataset.titleBefore ?? "";
    delete home.dataset.titleBefore;
  }
}

/**
 * Draw the whole screen from a view.
 * @param {View} view
 */
function show(view) {
  const previous = takeView(view);
  Parts.run(
    {
      Algorithm: () => drawAlgorithm(view),
      Operator: () => drawOperator(view, previous),
      Patches: drawPatchLists,
      "Status line": () => {
        byId("rate").textContent = view.rate;
        showTheDevices();
      },
      "Play button": () => drawTransport(view),
      Instrument: drawInstrumentPane,
      Oversampling: fillQualities,
      "Algorithm picker": fillClassicPicker,
      "Settings menu": fillSettingsMenu,
    },
    partFailed,
    partFine,
  );
}

/* A fault outside the redraw, such as in a click or a drag, is reported on the console rather than
   silently leaving part of the screen undone; a rejected promise as much as a thrown error. */
window.addEventListener("error", (event) => {
  console.error("This screen failed:", event.message, "line", event.lineno);
});
window.addEventListener("unhandledrejection", (event) => {
  console.error("This screen failed:", event.reason);
});

/* A right-click opens no menu, except in a text box: the web view's own menu offers Back, Forward
   and Reload, which have no place in an instrument, and Reload discards the page's state. A text
   box keeps it for Cut, Copy and Paste; the Split slider is an input but not a text box.
   implements: CAP.UI.RUN */
document.addEventListener("contextmenu", (event) => {
  const typing =
    event.target instanceof Element &&
    event.target.closest('input[type="text"], input:not([type]), textarea') !== null;
  if (!typing) {
    event.preventDefault();
  }
});

drawWith(show);
bindPopups();
bindQuestion();
bindTitlebar();
bindAlgorithm();
bindInstrumentPane();
bindSettingsMenu();
bindPatchLists();
bindSaving();
bindBankManager();
bindDevices();
bindComputerKeys();

/* The grid is taken up before anything is drawn: every size on the page is the factor times the
   tile or the padding, so drawing first would show one layout and then another. A run started to
   measure the screen, report when it has drawn or press controls loads the code that does so; a
   player's run never loads it. */
const refused = await takeUpTheGrid();
await takeUpTheConstants();
await act("view", {});
/* A failure to list the devices is shown in the settings menu, where they are chosen, and the rest
   of the opening goes on: the screen is drawn, and each device drop-down lists the devices afresh
   when it is opened. */
try {
  await fillDevices();
  await reconnect();
} catch (error) {
  sayAt("setup", `The audio and MIDI devices could not be listed: ${String(error)}`);
}
/* What the instrument found as it opened and could not use is said in the settings menu, ahead of
   what the devices said there: a settings file it could not use (`ST.PLAY.19` criterion 7), and
   ahead of that a factor it refused, which is the setting the player typed. */
try {
  sayAhead("setup", /** @type {string | null} */ (await invoke("settings_not_used")));
} catch (error) {
  sayAhead("setup", String(error));
}
sayAhead("setup", refused);
const grid = currentGrid();
if (grid.measuring || grid.reporting || grid.pressing !== "") {
  const { drive } = await import("./driver/steps.js");
  await drive(grid);
}
