/*
  The computer keyboard as a controller, while the settings menu's Computer keys switch is on.

  Keys are matched by position (`event.code`), not by the letter they print, so that the layout is
  the same on any national keyboard: the row from A is the white keys from C and the row above it
  the black keys, as on most software instruments. Z and X move the octave, C and V the velocity.
  A key's note is fixed when it goes down, so moving the octave while a key is held still ends the
  right note. Keys typed into a text box play nothing.

  implements: CAP.UI.SETUP.COMPUTER.KEYS
  uses: CAP.IO.SEND
*/

import { byId } from "./elements.js";
import { constants, current, described, invoke } from "./instrument.js";

/** Semitones above the lowest key, by key position. */
const COMPUTER_NOTES = /** @type {Record<string, number>} */ ({
  KeyA: 0,
  KeyW: 1,
  KeyS: 2,
  KeyE: 3,
  KeyD: 4,
  KeyF: 5,
  KeyT: 6,
  KeyG: 7,
  KeyY: 8,
  KeyH: 9,
  KeyU: 10,
  KeyJ: 11,
  KeyK: 12,
  KeyO: 13,
  KeyL: 14,
  KeyP: 15,
  Semicolon: 16,
  Quote: 17,
});

/** What Z, X, C and V move: the lowest key in semitones, and the velocity by one place. */
const MOVES = /** @type {Record<string, { octave: number, velocity: number }>} */ ({
  KeyZ: { octave: -12, velocity: 0 },
  KeyX: { octave: 12, velocity: 0 },
  KeyC: { octave: 0, velocity: -1 },
  KeyV: { octave: 0, velocity: 1 },
});

const VELOCITIES = [1, 32, 64, 80, 100, 127];
/** The highest C that A may play, C8: the row's top key is then F9, within MIDI's 127. */
const HIGHEST_LOWEST_KEY = 108;

const keys = {
  /** The note A plays. */
  lowest: 60,
  /** A place in `VELOCITIES`. */
  velocity: 4,
  /** The note each key held down is playing, by key position. */
  held: /** @type {Map<string, number>} */ (new Map()),
};

/**
 * Send one key down or up. A key that cannot be sent is reported on the console, not on the screen:
 * nothing on the screen was pressed.
 * @param {number} note
 * @param {number} velocity
 * @param {boolean} down
 */
function sendKey(note, velocity, down) {
  invoke("computer_key", { note, velocity, down }).catch((error) => console.error(error));
}

/** Say in the settings menu which note A plays, by the instrument's name, and at what velocity. */
export function showComputerKeys() {
  byId("computer-keys-help").textContent =
    `A is ${constants().key_names[keys.lowest]}, velocity ` +
    `${VELOCITIES[keys.velocity]}. Z X octave, C V velocity.`;
}

/** Release every note the computer keyboard is holding. */
export function releaseComputerKeys() {
  for (const note of keys.held.values()) {
    sendKey(note, 0, false);
  }
  keys.held.clear();
}

/** How many notes the computer keyboard is holding, for a run measuring the screen. */
export function keysHeld() {
  return keys.held.size;
}

/** Whether the keyboard focus is somewhere that takes typing. */
function typingSomewhere() {
  const at = document.activeElement;
  return (
    at instanceof HTMLInputElement ||
    at instanceof HTMLTextAreaElement ||
    (at instanceof HTMLElement && at.isContentEditable)
  );
}

/**
 * A key going down that plays a note.
 * @param {KeyboardEvent} event
 * @param {number} offset
 */
function playKey(event, offset) {
  event.preventDefault();
  /* A key's release can go to another window, when the window has lost the focus first, and the
     window then marks the key's next press as a repeat. Leaving the window has already released
     every note, so a repeat of a key not held here is a fresh press and plays; a fresh press of a
     key still counted as held ends the old note before playing. */
  const stale = keys.held.get(event.code);
  if (event.repeat && stale !== undefined) {
    return;
  }
  if (stale !== undefined) {
    sendKey(stale, 0, false);
  }
  const note = keys.lowest + offset;
  if (note > 127) {
    return;
  }
  keys.held.set(event.code, note);
  sendKey(note, VELOCITIES[keys.velocity], true);
}

/**
 * A key going down that moves the octave or the velocity.
 * @param {KeyboardEvent} event
 * @param {{ octave: number, velocity: number }} move
 */
function moveKeys(event, move) {
  event.preventDefault();
  if (event.repeat) {
    return;
  }
  keys.lowest = Math.min(HIGHEST_LOWEST_KEY, Math.max(0, keys.lowest + move.octave));
  keys.velocity = Math.min(VELOCITIES.length - 1, Math.max(0, keys.velocity + move.velocity));
  showComputerKeys();
}

/** Listen to the computer keyboard, and release every note when the window is left. */
export function bindComputerKeys() {
  document.addEventListener("keydown", (event) => {
    if (!described() || !current().computer_keys) {
      return;
    }
    if (event.ctrlKey || event.metaKey || event.altKey || typingSomewhere()) {
      return;
    }
    const offset = COMPUTER_NOTES[event.code];
    const move = MOVES[event.code];
    if (offset !== undefined) {
      playKey(event, offset);
    } else if (move !== undefined) {
      moveKeys(event, move);
    }
  });
  document.addEventListener("keyup", (event) => {
    const note = keys.held.get(event.code);
    if (note !== undefined) {
      keys.held.delete(event.code);
      sendKey(note, 0, false);
    }
  });
  // A key released while the window has no focus would leave its note hanging.
  window.addEventListener("blur", releaseComputerKeys);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      releaseComputerKeys();
    }
  });
}
