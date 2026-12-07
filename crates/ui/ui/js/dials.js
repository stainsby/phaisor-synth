/*
  The arithmetic behind the dials, kept apart from the page so that it can be driven directly.

  Everything here is a second implementation of a rule the Rust side already has and tests:
  `crate::band` for the gestures and `crate::pitch` for the three pitch bands. Two implementations
  of one rule have to be kept in step. `tests/page_arithmetic.rs` runs this file under Node over a
  table of cases, works the same cases through the Rust side, and fails on any disagreement. It
  generates the cases on each run rather than reading stored answers, so nothing here can go stale
  unnoticed.

  No page, window, document or state: every function takes what it needs and returns an answer,
  which is what lets the file run without a browser.

  implements: CAP.UI.OPERATOR.CONTROLS
  implements: CAP.UI.DIAL.DRAW
  uses: CAP.UI.BAND
  (`hold`, `dragged` and `rolled` below are the page's side of the band's gesture rules, and take
  their sweep, Shift factor and wheel step from the instrument's `gestures` constants, which it
  fills from `crate::band`.)
*/

/** @import { Constants, Gestures, Pitch, Shape } from "../../types/page.js" */

/**
 * Hold a position inside its band, as `crate::band::Band::hold` does, branch for branch.
 *
 * Not-a-number gives the value the control opens at. On a band that wraps, an infinite position
 * also gives the opening value, because a circle has no place for infinity; on a band that does
 * not wrap, it is held at the nearer end.
 *
 * Exported for `the_page_works_a_gesture_out_the_same_way_the_instrument_does` in
 * `tests/page_arithmetic.rs`, which holds it to the Rust side; the page calls it only within this
 * file.
 * @param {number} at
 * @param {Shape} shape
 * @returns {number}
 */
export function hold(at, shape) {
  if (Number.isNaN(at)) {
    return shape.home;
  }
  /** @type {number} */
  let held;
  if (shape.wraps) {
    held = Number.isFinite(at) ? at - Math.floor(at) : shape.home;
  } else {
    held = Math.min(Math.max(at, 0), 1);
  }
  if (shape.stops > 0) {
    const last = shape.stops - 1;
    held = Math.round(held * last) / last;
  }
  return held;
}

/**
 * A position moved by a drag: the distance moved divided by the sweep, finer while Shift is held. A
 * movement that is not a finite number leaves the position where it was.
 * @param {number} from
 * @param {number} pixels
 * @param {boolean} shift
 * @param {Shape} shape
 * @param {Gestures} gestures
 */
export function dragged(from, pixels, shift, shape, gestures) {
  if (!Number.isFinite(pixels)) {
    return hold(from, shape);
  }
  const finer = shift ? gestures.finer_with_shift : 1;
  return hold(from + pixels / (gestures.sweep * finer), shape);
}

/**
 * A position moved by the wheel. A stepped band moves one stop a notch; any other band moves by the
 * wheel fraction, finer while Shift is held.
 * @param {number} from
 * @param {number} notches
 * @param {boolean} shift
 * @param {Shape} shape
 * @param {Gestures} gestures
 */
export function rolled(from, notches, shift, shape, gestures) {
  if (!Number.isFinite(notches)) {
    return hold(from, shape);
  }
  const step =
    shape.stops > 0
      ? 1 / (shape.stops - 1)
      : gestures.wheel_fraction / (shift ? gestures.finer_with_shift : 1);
  return hold(from + notches * step, shape);
}

/**
 * Where one notch of the wheel lands, moved at least one place of what the dial's reading shows.
 * Shift keeps its finer notch. A reading that does not change anywhere between here and the end of
 * the band, because it is written from the instrument's last answer rather than from the place
 * asked about, is left to the plain notch: stepping on until such a reading changed would throw the
 * dial to the end of its travel.
 * @param {number} start
 * @param {(notches: number) => number} next Where that many plain notches land, in the terms of
 *   `start`.
 * @param {(at: number) => string} readingAt The dial's own reading of a place.
 * @param {boolean} shift
 */
export function notchToNextReading(start, next, readingAt, shift) {
  const to = next(1);
  if (shift) {
    return to;
  }
  const before = readingAt(start);
  if (readingAt(to) !== before) {
    return to;
  }
  // Sampled well along the band and at its end, so that a ring that wraps is not taken for one
  // whose reading never changes.
  if (![10, 100, 250, 500, 1000].some((k) => readingAt(next(k)) !== before)) {
    return to;
  }
  let landed = to;
  let reached = 0;
  for (let k = 2; k <= 1000; k += 1) {
    const further = next(k);
    if (further === landed) {
      break;
    }
    landed = further;
    if (readingAt(landed) !== before) {
      reached = k;
      break;
    }
  }
  if (reached === 0) {
    return landed;
  }
  // Into the middle of the place reached, not onto its edge: a value on the edge of the next
  // reading can be held by the instrument on the near side of it, and the dial would then read as
  // before. The place ends where its reading changes again, or at the band's end.
  const arrived = readingAt(landed);
  let leaves = reached;
  for (let k = reached + 1; k <= 1000; k += 1) {
    const further = next(k);
    if (further === next(k - 1) || readingAt(further) !== arrived) {
      break;
    }
    leaves = k;
  }
  return next(Math.round((reached + leaves) / 2));
}

/**
 * The fractional part of a number, held inside 0 to 1.
 * @param {number} value
 */
export function fraction(value) {
  if (!Number.isFinite(value)) {
    return 0;
  }
  const left = value - Math.floor(value);
  return left >= 1 ? 0 : left;
}

/**
 * The fine multiplier at a position along the fine band.
 * @param {number} position
 * @param {Pitch} pitch
 */
export function fineAt(position, pitch) {
  return pitch.fine_lowest + position * pitch.fine_span;
}

/**
 * The detune, in cents, at a position along the detune band.
 * @param {number} position
 * @param {Pitch} pitch
 */
export function centsAt(position, pitch) {
  return (position - 0.5) * 2 * pitch.detune_cents;
}

/**
 * The coarse ratio at a step, held to the last step rather than running off the end.
 *
 * Exported for `the_page_works_a_pitch_out_the_same_way_the_instrument_does` in
 * `tests/page_arithmetic.rs`, which holds it to the Rust side; the page calls it only within this
 * file.
 * @param {number} step
 * @param {Pitch} pitch
 */
export function coarseRatio(step, pitch) {
  return pitch.steps[Math.min(Math.max(step, 0), pitch.steps.length - 1)];
}

/**
 * The coarse reading: "x" and the step's ratio to three places at most, with no trailing zeros, so
 * that 2/3 reads "x0.667" rather than "x0.6666666666666666", which its box cuts off. Every other
 * step reads as before, "x1", "x0.125", "x1.5". Typed back, the reading is the nearest step, which
 * three places always identify: a reading is within 0.0005 of its step, and no two steps are nearer
 * each other than 1/6 and 1/5, 0.033 apart.
 * @param {number} step
 * @param {Pitch} pitch
 */
export function coarseShown(step, pitch) {
  return `x${Number(coarseRatio(step, pitch).toFixed(3))}`;
}

/**
 * The frequency of a fixed-frequency operator at a position along its band, in hertz. The band is
 * logarithmic, in decades, rather than linear in hertz: `crate::pitch::fixed_cycles_at` says why,
 * and this must agree with it.
 * @param {number} position
 * @param {Pitch} pitch
 */
export function fixedCyclesAt(position, pitch) {
  if (Number.isNaN(position)) {
    return 1;
  }
  return 10 ** ((Math.min(Math.max(position, 0), 1) * pitch.fixed_hundredths) / 100);
}

/**
 * A number typed into a reading, or null if it cannot be read. Every character that cannot be part
 * of a number is stripped first, so "440 Hz", "x2" and "25.00 c" all read: a reading shows its
 * units, and typing them back is not an error.
 * @param {string} text
 * @returns {number | null}
 */
export function parseTyped(text) {
  const cleaned = String(text).replace(/[^0-9eE+\-.]/g, "");
  /* An empty remainder is rejected explicitly, because JavaScript reads the empty string as zero:
     clearing a reading or typing a word into it would otherwise set the control to 0. Asserted by
     `a_typed_reading_is_read_the_same_way_the_instrument_would_read_it`. */
  if (cleaned === "") {
    return null;
  }
  const number = Number(cleaned);
  if (!Number.isFinite(number)) {
    return null;
  }
  return number;
}

/**
 * A number typed with a word for its unit, such as "120 ms" or "8 voices", read as `parseTyped`
 * reads it once the letters are dropped, so that the `e` of a word is not taken for an exponent.
 * @param {string} text
 */
function numberBeforeWords(text) {
  return parseTyped(String(text).replace(/\p{L}/gu, ""));
}

/**
 * The last place in a rising list whose value is at or below `wanted`, or the first place.
 * @param {number[]} values
 * @param {number} wanted
 */
function lastAtOrBelow(values, wanted) {
  let best = 0;
  values.forEach((value, which) => {
    if (value <= wanted) {
      best = which;
    }
  });
  return best;
}

/**
 * A glide time typed in, as a place in the list of times on offer, or null if it holds no number:
 * milliseconds where it has no unit and seconds where it says so, taken as the nearest offered time
 * at or below it, as the instrument takes a time it cannot trust. A time's own name typed back,
 * such as `instant`, which holds no number, is that time.
 * @param {string} text
 * @param {number[]} seconds The times on offer, rising, in seconds.
 * @param {string[]} names What each time reads on screen.
 */
export function glideTimeTyped(text, seconds, names) {
  const said = String(text).trim().toLowerCase();
  const named = names.findIndex((name) => name.toLowerCase() === said);
  if (named !== -1) {
    return named;
  }
  const number = numberBeforeWords(said);
  if (number === null) {
    return null;
  }
  const typed = said.includes("s") && !said.includes("ms") ? number : number / 1000;
  return lastAtOrBelow(seconds, typed + 1e-9);
}

/**
 * A number of voices typed in, as a place in the list of counts on offer, or null if it holds no
 * number: the nearest offered count at or below it.
 * @param {string} text
 * @param {number[]} counts The counts on offer, rising.
 */
export function voicesTyped(text, counts) {
  const wanted = numberBeforeWords(text);
  return wanted === null ? null : lastAtOrBelow(counts, wanted);
}

/**
 * A setting as the player reads it, from the fraction the instrument holds. Each of the four
 * envelope rates is published as a fraction of the DX7's 0 to 99 and shown as that whole number, so
 * a DX7 patch chart's rates can be read straight onto this panel.
 * @param {number} held
 */
export function asSetting(held) {
  return String(Math.round(held * 99));
}

/**
 * The reverse, for a setting typed in. Text that is not a number gives null, through `parseTyped`,
 * so a cleared box is left alone rather than read as 0.
 * @param {string} text
 */
export function fromSetting(text) {
  const number = parseTyped(text);
  return number === null ? null : number / 99;
}

/**
 * Silence, as `levelTyped` sends it: a level far below the dial's floor, since the instrument's
 * command takes a number.
 */
const LEVEL_OFF = -1000;

/**
 * An operator's Level typed in decibels below full, with or without the unit. The word `off` is
 * silence, `LEVEL_OFF`. Any other text that is not a number gives null.
 * @param {string} text
 */
export function levelTyped(text) {
  return /^\s*off\s*$/i.test(String(text)) ? LEVEL_OFF : parseTyped(text);
}

/**
 * The master volume typed in decibels, with or without the unit. Its bottom reads `−∞ dB`, and that
 * reading typed back, or `-inf`, is silence, returned as minus infinity because decibels have no
 * other number for it. Any other text reads as `parseTyped` reads it.
 * @param {string} text
 */
export function volumeTyped(text) {
  return /^\s*[-−]\s*(∞|inf)/i.test(String(text)) ? -Infinity : parseTyped(text);
}

/**
 * A fall below a level typed in decibels, such as note cutoff's Threshold, which reads "-25 dB" and
 * is held by the instrument as the size of the fall, 25. Typed as it reads, with the minus sign, or
 * as the size alone, it is the same fall. Text that is not a number gives null.
 * @param {string} text
 */
export function fallTyped(text) {
  const number = parseTyped(text);
  return number === null ? null : Math.abs(number);
}

/**
 * One of the three waveform angles, read in degrees: Departure and Tilt turn through 180 degrees
 * over the control's travel and Bearing through 360, which the instrument publishes as
 * `shape_steps`. The instrument holds each on a whole degree, so the whole number shown is the
 * setting.
 * @param {number} position
 * @param {number} degrees
 */
export function angleShown(position, degrees) {
  return `${Math.round(position * degrees)}°`;
}

/**
 * A reading in whole numbers: the value rounded.
 * @param {number} value
 */
export function wholeShown(value) {
  return String(Math.round(value));
}

/**
 * A reading in whole semitones, marked `st`: Transpose and the pitch bend Range.
 * @param {number} value
 */
export function semitonesShown(value) {
  return `${wholeShown(value)} st`;
}

/**
 * A reading to a fixed number of decimal places.
 * @param {number} value
 * @param {number} places
 */
export function placesShown(value, places) {
  return value.toFixed(places);
}

/**
 * A reading to a number of significant figures, as the fixed frequency is shown.
 * @param {number} value
 * @param {number} figures
 */
export function figuresShown(value, figures) {
  return value.toPrecision(figures);
}

/**
 * The Pitch control's detune ring: cents to two decimal places, marked `c`.
 * @param {number} cents
 */
export function centsShown(cents) {
  return `${placesShown(cents, 2)} c`;
}

/**
 * The reverse, for an angle typed in degrees: the place along the control's travel.
 * @param {string} text
 * @param {number} degrees
 */
export function angleTyped(text, degrees) {
  const number = parseTyped(text);
  return number === null ? null : number / degrees;
}

/**
 * A key typed into the Break reading, by the name the reading shows ("C4", "F#0"), or null.
 *
 * Matched against the instrument's own key names, so the page holds no second copy of how a key is
 * named. Letter case and spaces are ignored. A plain number is taken as a key number.
 * @param {string} text
 * @param {string[]} names The names of the keys that may be typed, running upward from `lowest`.
 * @param {number} lowest
 */
export function keyTyped(text, names, lowest) {
  const wanted = String(text).replace(/\s+/g, "").toUpperCase();
  const found = names.findIndex((name) => name.toUpperCase() === wanted);
  if (found >= 0) {
    return lowest + found;
  }
  return /^[+-]?[0-9.]+$/.test(wanted) ? parseTyped(wanted) : null;
}

/**
 * The names of the keys the Break dial can reach, taken from the instrument's names for every MIDI
 * note: from the keyboard's lowest key to its highest, and no others, so that a name outside them
 * is refused rather than moved to the nearest end.
 * @param {Pick<Constants, "key_names" | "keyboard_lowest" | "keyboard_highest">} fixed
 */
export function breakKeyNames(fixed) {
  return fixed.key_names.slice(fixed.keyboard_lowest, fixed.keyboard_highest + 1);
}

/**
 * The coarse step nearest a ratio, measured as an interval rather than as a difference of numbers:
 * the steps are spaced by ratio, so the distance that matters is between their logarithms.
 * @param {number} ratio
 * @param {Pitch} pitch
 */
export function nearestStep(ratio, pitch) {
  let best = 0;
  pitch.steps.forEach((value, index) => {
    if (Math.abs(Math.log(value / ratio)) < Math.abs(Math.log(pitch.steps[best] / ratio))) {
      best = index;
    }
  });
  return best;
}
