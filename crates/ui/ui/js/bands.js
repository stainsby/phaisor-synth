/*
  The bands an ordinary dial is built from: an outer ring over the whole range and, where the range
  is fine enough to need one, a fine ring beside it.

  The only things about a band the page decides for itself are its shape for an ordinary control,
  continuous with one mark where the control opens, and how much of the range a fine ring covers.
  Every other number that governs a gesture comes from the instrument through its `gestures`
  constants, so no such number is written in two places.

  implements: CAP.UI.BAND
*/

import * as Dials from "./dials.js";
import { constants } from "./instrument.js";

/** @import { Band, Sent, Shape } from "../../types/page.js" */

/* A dial with this many settings or fewer gets no fine ring. A full turn of the fine ring covers a
   tenth of the range, so on thirty settings it moves three at most, while the outer ring already
   lands on every one of them; a drag that lands on the fine ring by accident would then do almost
   nothing, and the control would feel stuck. */
const FEW_ENOUGH_SETTINGS_FOR_ONE_RING = 30;

/** How many full turns of a fine ring cover its outer ring's range: a turn covers a tenth. */
const FINE_TURNS = 10;

/**
 * The shape of an ordinary control's band: continuous, with one mark where it opens.
 * @param {number} home
 * @param {boolean} wraps
 * @returns {Shape}
 */
function plainShape(home, wraps) {
  return { stops: 0, wraps, home, marks: [{ at: home, strength: "home" }] };
}

/**
 * A place along a band moved by a drag.
 * @param {number} from
 * @param {number} pixels
 * @param {boolean} shift
 * @param {Shape} shape
 */
export function movedBy(from, pixels, shift, shape) {
  return Dials.dragged(from, pixels, shift, shape, constants().gestures);
}

/**
 * A place along a band moved by the wheel.
 * @param {number} at
 * @param {number} notches
 * @param {boolean} shift
 * @param {Shape} shape
 */
export function rolledBy(at, notches, shift, shape) {
  return Dials.rolled(at, notches, shift, shape, constants().gestures);
}

/**
 * The bands to draw for a dial with this many settings: one ring, or both.
 * @param {Band[]} bands
 * @param {number} steps
 */
export function ringsFor(bands, steps) {
  return steps <= FEW_ENOUGH_SETTINGS_FOR_ONE_RING ? bands.slice(0, 1) : bands;
}

/**
 * How far wheel notches move a fine ring, in the units of an outer range `span` wide: a tenth of
 * what they move the outer ring, and less again with Shift.
 * @param {number} notches
 * @param {boolean} shift
 * @param {number} span
 */
function fineNotches(notches, shift, span) {
  const { wheel_fraction, finer_with_shift } = constants().gestures;
  return (notches * wheel_fraction * span) / (FINE_TURNS * (shift ? finer_with_shift : 1));
}

/**
 * The fine ring beside an outer ring. A full turn of it covers a tenth of the outer ring's range,
 * so carrying it past its end moves the outer ring on by that tenth, which is why it wraps. It has
 * no reading of its own: the outer ring's reading says where both are.
 * @param {object} fine
 * @param {number} fine.opensAt Where the control opens, as a place along the outer travel.
 * @param {() => number} fine.place Where the control is, as a place along the outer travel.
 * @param {() => number} fine.value The control's value.
 * @param {number} fine.span The outer ring's range, in the units of `value`.
 * @param {(value: number) => Sent} fine.put Send a value.
 * @param {(asked: number) => Sent} fine.typed
 * @param {number} fine.home The value a double-click returns to.
 * @param {Band["rolled"]} [fine.rolled] What a wheel notch does, where not the plain tenth.
 * @returns {Band}
 */
function fineRing({ opensAt, place, value, span, put, typed, home, rolled }) {
  /** @param {boolean} shift */
  const finer = (shift) => (shift ? constants().gestures.finer_with_shift : 1);
  return {
    shape: plainShape(Dials.fraction(opensAt * FINE_TURNS), true),
    at: () => Dials.fraction(place() * FINE_TURNS),
    value,
    fillsFrom: 0,
    title: "Fine adjust",
    dragged: (_from, fromValue, pixels, shift) =>
      put(fromValue + ((pixels / (constants().gestures.sweep * finer(shift))) * span) / FINE_TURNS),
    rolled: rolled ?? ((_at, notches, shift) => put(value() + fineNotches(notches, shift, span))),
    typed,
    typedPosition: () => put(home),
  };
}

/**
 * A control along a range, read and sent as its value: the whole range on the outer ring, a tenth
 * of it on the fine ring.
 * @param {object} control
 * @param {() => number} control.get
 * @param {(value: number) => Sent} control.put
 * @param {number} control.least
 * @param {number} control.most
 * @param {number} control.opensAt Where it opens, as a place along its travel.
 * @param {(value: number) => string} control.format What its reading shows for a value.
 * @param {boolean} [control.wraps]
 * @param {(text: string) => number | null} [control.parse] A typed reading as a value.
 * @param {number} [control.fillsFrom] Where its fill starts; 0.5 for a control centred on zero.
 * @returns {Band[]}
 */
export function plainBands({
  get,
  put,
  least,
  most,
  opensAt,
  format,
  wraps = false,
  parse,
  fillsFrom = 0,
}) {
  const span = most - least;
  const shape = plainShape(opensAt, wraps);
  /** @param {number} value */
  const held = (value) => (wraps ? value : Math.min(Math.max(value, least), most));
  /** @type {Band} */
  const outer = {
    shape,
    at: () => (get() - least) / span,
    value: get,
    shown: format,
    parse,
    fillsFrom,
    title: "",
    dragged: (from, _fromValue, pixels, shift) =>
      put(least + movedBy(from, pixels, shift, shape) * span),
    // One notch moves the reading at least one place, or a dial whose reading shows whole units
    // would move less than a place and be rounded straight back.
    rolled: (at, notches, shift) =>
      put(
        least +
          Dials.notchToNextReading(
            at,
            (k) => rolledBy(at, notches * k, shift, shape),
            (position) => format(least + position * span),
            shift,
          ) *
            span,
      ),
    typed: put,
    typedPosition: (position) => put(least + position * span),
  };
  const fine = fineRing({
    opensAt,
    place: () => (get() - least) / span,
    value: get,
    span,
    put,
    typed: put,
    home: least + opensAt * span,
    rolled: (_at, notches, shift) => {
      const by = fineNotches(notches, shift, span);
      const now = get();
      /* A notch here moves the reading at least one place as well. A reading written from the
         instrument's last answer cannot say where a place ends, so where the value is a whole
         number across ten or more, the whole numbers are its places. */
      const whole = Number.isInteger(now) && Math.abs(span) >= 10;
      /** @param {number} value */
      const readingOf = (value) => format(value) + (whole ? ` ${Math.round(value)}` : "");
      return put(Dials.notchToNextReading(now, (k) => held(now + by * k), readingOf, shift));
    },
  });
  return [outer, fine];
}

/**
 * One of the DX7's own settings: a whole number from 0 to a top the instrument publishes.
 * @param {object} setting
 * @param {() => number} setting.get
 * @param {(value: number) => Sent} setting.put
 * @param {number} setting.top
 * @param {number} setting.opensAt The setting it opens at.
 * @param {(value: number) => string} [setting.format] Its reading: a whole number unless given.
 */
export function settingBands({ get, put, top, opensAt, format = Dials.wholeShown }) {
  const bands = plainBands({
    get,
    put,
    least: 0,
    most: top,
    opensAt: top === 0 ? 0 : opensAt / top,
    format,
  });
  // Whole settings from 0 to the top, so the count is the top.
  return ringsFor(bands, top);
}

/**
 * A dial that steps through a list of choices the instrument names, such as Polyphony's note
 * counts: its value is a place in the list, and its reading the instrument's words for that place.
 * @param {object} choices
 * @param {() => number} choices.place
 * @param {(which: number) => Sent} choices.choose Sent only where the choice changes.
 * @param {() => string[]} choices.names
 * @param {number} choices.opensAt The place it opens at.
 * @param {(text: string) => number | null} choices.parse A typed reading as a place.
 */
export function choiceBands({ place, choose, names, opensAt, parse }) {
  const last = names().length - 1;
  /** @param {number} value */
  const nearest = (value) => Math.max(0, Math.min(last, Math.round(value)));
  return ringsFor(
    plainBands({
      get: place,
      put: async (value) => {
        if (nearest(value) !== place()) {
          await choose(nearest(value));
        }
      },
      least: 0,
      most: last,
      opensAt: last === 0 ? 0 : opensAt / last,
      format: (value) => names()[nearest(value)] ?? "",
      parse,
    }),
    last + 1,
  );
}

/**
 * A fader read in decibels, which the page sends as a place along its travel and is told back what
 * to display: the taper and the steps a level is held on live in the instrument alone. Where `step`
 * is given, a wheel notch on either ring is one of the instrument's steps, which levels held on
 * steps about 1.5 dB apart need, or a notch would snap back to where it was.
 * @param {object} fader
 * @param {number} fader.home Where it opens, as a place along its travel.
 * @param {() => number} fader.place
 * @param {() => string} fader.reads
 * @param {(value: number) => Sent} fader.travel Send a place along the travel.
 * @param {(decibels: number) => Sent} fader.typed Send a level typed in decibels.
 * @param {(steps: number) => Sent} [fader.step]
 * @param {(text: string) => number | null} [fader.parse]
 * @param {string} [fader.title]
 * @returns {Band[]}
 */
export function faderBands({
  home,
  place,
  reads,
  travel,
  typed,
  step,
  parse = Dials.levelTyped,
  title = "Level (dB)",
}) {
  const shape = plainShape(home, false);
  /** @type {Band["rolled"] | undefined} */
  const stepped = step === undefined ? undefined : (_at, notches) => step(notches);
  /** @type {Band} */
  const outer = {
    shape,
    at: place,
    value: place,
    shown: reads,
    parse,
    fillsFrom: 0,
    title,
    dragged: (from, _fromValue, pixels, shift) => travel(movedBy(from, pixels, shift, shape)),
    rolled: stepped ?? ((at, notches, shift) => travel(rolledBy(at, notches, shift, shape))),
    typed,
    typedPosition: travel,
  };
  const fine = fineRing({
    opensAt: home,
    place,
    value: place,
    span: 1,
    put: travel,
    typed,
    home,
    rolled: stepped,
  });
  return [outer, fine];
}
