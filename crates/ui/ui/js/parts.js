/*
  Drawing the screen one part at a time, so that a fault in one part leaves the others drawn.

  Drawn in one pass, anything that threw part-way would stop everything after it, and the screen
  would be left missing controls with nothing to say why.

  A fault is not swallowed. Every part that throws is handed to `failed` with its error, and the
  page outlines that part, gives the reason in its hover text, and reports it on the console.

  Kept apart from the page so that it can be driven directly: `tests/one_part_failing.rs` runs it
  under Node with a part that throws, and checks that every home below is on the page. No window or
  document, as in `dials.js`.

  implements: CAP.UI.LAYOUT
*/

/**
 * Where each part of the screen is, so that a failed one can be marked in place: the ids of
 * elements in the groups it draws. The mark goes on each element's group. The redraw gives each of
 * these its own work and names no other, which the type check holds it to.
 * @satisfies {Record<string, string[]>}
 */
export const HOMES = {
  Algorithm: ["algorithm-drawing"],
  Operator: ["waveform-drawing", "envelope-drawing", "keyboard-drawing"],
  Patches: ["saved"],
  "Status line": ["connections"],
  "Play button": ["transport"],
  Instrument: ["volume-dial", "reverb-dials", "perform-dials", "lfo-dials", "pitch-envelope-rates"],
  Oversampling: ["quality"],
  "Algorithm picker": ["classic-picker"],
  "Settings menu": ["cog"],
};

/** @typedef {keyof typeof HOMES} Part */

/**
 * Run each part's work, in the order given. A part that throws is reported to
 * `failed(part, error)` and the rest still run; a part that finishes is reported to `fine(part)`,
 * so that a part that failed earlier can lose its outline once it draws again. Every part with a
 * home must be given its own work, which the type check holds the redraw to, so that the screen
 * cannot fold back into fewer parts than it has homes.
 * @param {Record<Part, () => void>} parts
 * @param {(part: Part, error: unknown) => void} failed
 * @param {(part: Part) => void} fine
 * @returns {Part[]} The parts that failed.
 */
export function run(parts, failed, fine) {
  /** @type {Part[]} */
  const failures = [];
  for (const [part, work] of /** @type {[Part, () => void][]} */ (Object.entries(parts))) {
    try {
      work();
    } catch (error) {
      failures.push(part);
      failed(part, error);
      continue;
    }
    fine(part);
  }
  return failures;
}
