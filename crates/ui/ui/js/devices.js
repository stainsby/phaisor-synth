/*
  The audio output and the MIDI input: their two drop-downs in the settings menu, what the status
  bar says of them, the transport button, and reconnecting to the devices last used at start-up.

  implements: CAP.UI.SETUP.DEVICES.CHOOSE
  uses: CAP.UI.CHOOSER.CHOOSE
*/

import { chooser, chosenIn, refilledOnOpening } from "./chooser.js";
import { byId } from "./elements.js";
import { act, current, described, invoke, sayAt } from "./instrument.js";

/** @import { Available, View } from "../../types/page.js" */

/** @typedef {"output" | "keyboard"} Device */

/* Whether the remembered devices were found when the lists were first filled. `reconnect` reads
   it, so that the list's choice and the "no longer connected" message come from one answer. */
const attachedOnOpening = { output: false, keyboard: false };

/**
 * Ask the instrument which devices there are.
 * @param {object} [argument]
 * @returns {Promise<Available>}
 */
function devicesAvailable(argument) {
  return /** @type {Promise<Available>} */ (invoke("devices_available", argument));
}

/**
 * Fill one device list afresh, keeping what was chosen where it is still connected and saying
 * so where it is not, rather than quietly choosing another.
 * @param {Device} which
 */
async function rescanDevices(which) {
  const before = chosenIn(which);
  /** @type {Available} */
  let found;
  try {
    found = await devicesAvailable(which === "keyboard" ? { shown: before } : {});
  } catch (error) {
    sayAt("setup", String(error));
    return false;
  }
  const names = which === "output" ? found.outputs : found.keyboards;
  const at = before === null ? -1 : names.indexOf(before);
  if (before !== null && at === -1) {
    sayAt("setup", `${before} is no longer connected.`);
  }
  /* The MIDI input list starts where the instrument says: on the input it showed while that is
     connected, and otherwise on the first that is not the "Midi Through" loopback. The output list
     stays on the output it showed while that is connected, and otherwise starts where the
     instrument says, never on the null output while another is listed. */
  const start =
    which === "keyboard" ? (found.keyboard_start ?? 0) : at === -1 ? (found.output_start ?? 0) : at;
  chooser({ id: which, options: names, chosen: start, picked: chosenDevice });
  return names.length > 0;
}

/**
 * Fill both device lists, each opening on the device last used where the instrument found it,
 * matched by name rather than by place, since a device appearing or disappearing moves everything
 * after it. Where none is remembered, each list starts where the instrument says: the input on the
 * first that is not the loopback, the output on the system's default or on the first that is not
 * ALSA's null output. The instrument plays and listens to whatever the lists show.
 */
export async function fillDevices() {
  const found = await devicesAvailable();
  attachedOnOpening.output = found.output_at != null;
  attachedOnOpening.keyboard = found.keyboard_at != null;
  chooser({
    id: "output",
    options: found.outputs,
    chosen: found.output_start ?? 0,
    picked: chosenDevice,
  });
  chooser({
    id: "keyboard",
    options: found.keyboards,
    chosen: found.keyboard_start ?? 0,
    picked: chosenDevice,
  });
  // The screen is first drawn before the lists are filled, so the status bar is drawn again.
  showTheDevices();
}

/**
 * What is connected, in the status bar, read from the drop-downs themselves so that the bar cannot
 * disagree with them: the drop-downs are in the settings menu, which shows nothing once it is shut.
 */
export function showTheDevices() {
  const out = byId("out-reads");
  out.textContent = chosenIn("output") ?? "none";
  out.title = "";
  byId("in-reads").textContent = chosenIn("keyboard") ?? "none";
}

/* Choosing another device stops playback, as the transport's stop does; it starts nothing, since
   the instrument opens the new device when Play is pressed. */
function chosenDevice() {
  if (described() && current().playing) {
    void act("stop_playing", {});
  }
}

/* Start playing on what the two drop-downs show. Where nothing is playing afterwards, the Out
   reading says "not started", since the settings menu that says why may be shut; the reason is in
   the menu's own line, where the action was taken. The next redraw puts the reading back. */
async function startPlaying() {
  await act(
    "start_playing",
    { output: chosenIn("output"), keyboard: chosenIn("keyboard") },
    "setup",
  );
  if (described() && !current().playing) {
    byId("out-reads").textContent = "not started";
  }
}

/**
 * Reconnect to the devices last used, at start-up. Nothing happens where nothing was remembered.
 * A device no longer connected is reported, and the instrument starts with what it can reach.
 */
export async function reconnect() {
  if (!described()) {
    return;
  }
  const { chose_output: output, chose_keyboard: keyboard } = current();
  if (output == null && keyboard == null) {
    return;
  }
  /** @type {string[]} */
  const gone = [];
  if (output != null && !attachedOnOpening.output) {
    gone.push(output);
  }
  if (keyboard != null && !attachedOnOpening.keyboard) {
    gone.push(keyboard);
  }
  await startPlaying();
  if (gone.length > 0) {
    sayAt(
      "setup",
      `${gone.join(" and ")} ${gone.length === 1 ? "is" : "are"} no longer connected; ` +
        "using the devices available.",
    );
  }
}

/**
 * The transport button shows what pressing it will do: a triangle starts the instrument, a square
 * stops it.
 * implements: CAP.UI.RUN
 * uses: CAP.UI.BUTTON.PRESS
 * uses: CAP.UI.BUTTON.LIT
 * @param {View} view
 */
export function drawTransport(view) {
  const transport = byId("transport");
  byId("transport-mark", SVGPathElement).setAttribute(
    "d",
    view.playing ? "M5.5 5.5 h13 v13 h-13 Z" : "M7 4.5 L19 12 L7 19.5 Z",
  );
  const does = view.playing ? "Stop" : "Play";
  transport.title = does;
  transport.setAttribute("aria-label", does);
  transport.classList.toggle("on", view.playing);
}

/** Bind the device lists' rescan, the transport button, and giving the devices back on closing. */
export function bindDevices() {
  for (const which of /** @type {const} */ (["output", "keyboard"])) {
    refilledOnOpening(which, () => rescanDevices(which));
  }
  // What the button does follows what the instrument says it is doing, not how the button is
  // drawn, so that the picture never becomes the source of truth for the audio.
  byId("transport").addEventListener("click", () => {
    if (described() && current().playing) {
      void act("stop_playing", {}, "setup");
    } else {
      void startPlaying();
    }
  });
  // Give both devices back when the window closes, rather than leaving them held.
  window.addEventListener("beforeunload", () => {
    invoke("stop_playing", {}).catch((error) => console.error(error));
  });
}
