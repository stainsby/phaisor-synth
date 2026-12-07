/*
  The operator panels: the Waveform, Envelope and Keyboard scaling groups, which show the operator
  being edited, and their three graphs.

  The graphs are pictures of settings, replaced whole on every redraw. The dials are built when a
  different operator is selected or its frequency mode changes, and painted in place otherwise: a
  drag ends the moment the element under the pointer is replaced, so rebuilding on every change
  would stop every drag after one movement.

  implements: CAP.UI.OPERATOR.CONTROLS
*/

import { dimDial, paintDialsIn } from "./dial.js";
import { byId } from "./elements.js";
import { buildEnvelope } from "./envelope.js";
import { fixedIn, selectedOperator } from "./instrument.js";
import {
  AMP_MOD_SENSITIVITY,
  buildKeyboardScaling,
  buildSensitivities,
  lightKeyboardShapes,
} from "./keyboard-scaling.js";
import { buildWaveform, DETUNE, FEEDBACK, LEVEL, MOD, paintWaveSwitches } from "./waveform.js";

/** @import { Label, View } from "../../types/page.js" */

/**
 * Grey out whichever of the operator's controls currently changes nothing, and say why.
 * @param {View} view
 */
function markWhatDoesNothing(view) {
  const { which, carrier, modulates, detune_does_nothing: detuneDoesNothing } = selectedOperator();
  /**
   * @param {Label} label
   * @param {boolean} doesSomething
   * @param {string} why
   */
  const idle = (label, doesSomething, why) =>
    dimDial(label.name, label.explains, doesSomething, why);
  idle(LEVEL, carrier, `Inactive: Op ${which} is not a carrier. Click the speaker in its box.`);
  idle(
    MOD,
    modulates,
    `Inactive: Op ${which} modulates nothing. Drag its box onto another operator.`,
  );
  // Feedback changes the operator's own output, so it matters wherever that output goes.
  idle(
    FEEDBACK,
    carrier || modulates,
    `Inactive: Op ${which} is neither a carrier nor a modulator.`,
  );
  // The LFO's Level is the other half of this pair, and the instrument says whether it is at 0.
  idle(AMP_MOD_SENSITIVITY, !view.lfo.level_idle, "Inactive: LFO Level is 0.");
  /* A fixed-frequency operator is detuned only upward, the DX7's own rule: eight of the fifteen
     positions sound alike on it. All are still offered, so that an imported patch reads back as it
     was set. */
  idle(
    DETUNE,
    !detuneDoesNothing,
    "On a fixed-frequency operator, only positive detune has an effect.",
  );
}

/**
 * Draw the operator panels from a view, given the view it replaces, or null for the first.
 * @param {View} view
 * @param {View | null} previous
 */
export function drawOperator(view, previous) {
  byId("waveform-drawing").innerHTML = view.waveform;
  byId("envelope-drawing").innerHTML = view.envelope;
  byId("keyboard-drawing").innerHTML = view.keyboard_drawing;
  /* The pitch cell holds a different control for each frequency mode, so a change of mode rebuilds
     too; loading a patch can change the mode without changing the selection. */
  const rebuild =
    previous?.selected !== view.selected ||
    fixedIn(previous) !== fixedIn(view) ||
    byId("waveform-sliders").childElementCount === 0;
  if (rebuild) {
    buildWaveform();
    buildEnvelope();
    buildSensitivities();
    buildKeyboardScaling();
  } else {
    // The three groups this part draws; the other panels' dials are painted by their own parts.
    paintDialsIn(
      ["waveform-sliders", "envelope-sliders", "keyboard-dials"].map(
        (id) => byId(id).closest(".group") ?? byId(id),
      ),
    );
    paintWaveSwitches();
    lightKeyboardShapes();
  }
  markWhatDoesNothing(view);
}
