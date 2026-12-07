/*
  The Instrument panel and the patch-wide settings beside it: the output and effects, the
  performance settings, the LFO, the pitch envelope and Transpose, and the switches that apply to
  the whole patch.

  The panel is built once and painted on every answer afterwards, because rebuilding an element
  under the pointer ends the drag on it. Nothing in it depends on which operator is selected, so it
  never needs rebuilding.

  implements: CAP.UI.PERFORMANCE.INSTRUMENT
  uses: CAP.UI.BUTTON.LIT
*/

import { isPressed, pressed } from "./buttons.js";
import { buildChorus, buildReverb, buildSpread, buildVolume, paintEffects } from "./effects.js";
import { byId } from "./elements.js";
import { act, current } from "./instrument.js";
import { buildLfoDials, buildShapeChips, paintLfo } from "./lfo.js";
import { buildPerformance, paintPerformance } from "./performance.js";
import { buildPitchEnvelope, buildTranspose, paintPitchEnvelope } from "./pitch-envelope.js";

/** @import { Command, View } from "../../types/page.js" */

export { fillQualities } from "./performance.js";

/** Build every dial and run of buttons in the panel. */
function buildInstrumentPane() {
  buildVolume();
  buildTranspose();
  buildLfoDials();
  buildPitchEnvelope();
  buildShapeChips();
  buildReverb();
  buildSpread();
  buildPerformance();
  buildChorus();
}

/**
 * Put the instrument's answer into every part of the panel.
 * @param {View} view
 */
function paintInstrumentPane(view) {
  paintEffects(view);
  paintLfo(view);
  paintPitchEnvelope(view);
  paintPerformance(view);
  pressed("osc-key-sync", view.osc_key_sync);
  pressed("envelope-all-ops", view.envelopes_linked);
  pressed("keyboard-all-ops", view.keyboard_scaling_linked);
}

/** Build the panel where it has not been built, and paint it. */
export function drawInstrumentPane() {
  if (byId("lfo-dials").childElementCount === 0) {
    buildInstrumentPane();
  }
  paintInstrumentPane(current());
}

/**
 * Bind a switch that sends its new state under `word`. The state is read off the switch rather
 * than kept beside it, so that the reading and the thing read are one.
 * @param {string} id
 * @param {Command} command
 * @param {"on" | "restarts"} word The name the instrument's command gives the state.
 */
function bindSwitch(id, command, word) {
  const button = byId(id);
  button.addEventListener("click", () => void act(command, { [word]: !isPressed(button) }));
}

/** Bind the panel's switches, once: binding in a redraw would stack a listener each time. */
export function bindInstrumentPane() {
  bindSwitch("lfo-sync", "set_lfo_sync", "restarts");
  bindSwitch("osc-key-sync", "set_osc_key_sync", "restarts");
  bindSwitch("pitch-all-ops", "set_pitch_envelope_all_ops", "on");
  bindSwitch("envelope-all-ops", "set_envelopes_linked", "on");
  bindSwitch("keyboard-all-ops", "set_keyboard_scaling_linked", "on");
  bindSwitch("bend-on", "switch_the_pitch_wheel", "on");
}
