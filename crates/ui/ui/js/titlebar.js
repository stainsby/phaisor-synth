/*
  The window's own buttons, since the system's title bar is turned off. There is no maximise: the
  window's size comes from the one scaling factor in the settings menu.

  A call the window refuses is reported on the console: a button that silently does nothing looks
  the same as a control that is not there.

  implements: CAP.UI.RUN
*/

import { losing } from "./dialogs.js";
import { byId } from "./elements.js";
import { current, described, invoke, theWindow } from "./instrument.js";

/**
 * Ask the window to do something, and report it if the window refuses.
 * @param {string} what
 * @param {() => Promise<void>} doIt
 */
async function tellTheWindow(what, doIt) {
  try {
    await doIt();
  } catch (error) {
    console.error(`The window could not ${what}:`, error);
  }
}

/* Closing asks about whatever is unsaved, on either split or both, so that closing the window
   never discards an edit without asking. What is discarded is discarded before the window closes:
   the instrument remembers the patches being edited on the way out, and the changes the question
   said were discarded would otherwise come back on reopening. */
function closeTheWindow() {
  const splits = described() ? current().splits : null;
  const both = splits !== null && splits.upper.edited && splits.lower.edited;
  const one = splits !== null && (splits.upper.edited || splits.lower.edited);
  losing(
    one,
    both
      ? "Both patches have unsaved changes. Discard them and quit?"
      : "This patch has unsaved changes. Discard them and quit?",
    async () => {
      if (one) {
        await invoke("discard_changes", {}).catch((error) => console.error(error));
      }
      await tellTheWindow("close", () => theWindow.close());
    },
  );
}

/** Bind the title bar's Minimise and Close. */
export function bindTitlebar() {
  byId("minimise").addEventListener(
    "click",
    () => void tellTheWindow("minimise", () => theWindow.minimize()),
  );
  byId("close").addEventListener("click", closeTheWindow);
}
