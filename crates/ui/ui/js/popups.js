/*
  The rule every popup on the screen follows: the settings menu, the Presets grid and every
  drop-down list.

  While a popup is open, a press outside it closes it and reaches nothing else, so popups are
  modal. The rule listens in the capture phase, before any control, because a popup that closed on
  a click bubbling up to the page would stay open after a click on a control that stops its clicks
  bubbling, and that control would act. A press inside an open popup, or on the control that opened
  it, goes through. A wheel outside is held too, since it would move a dial behind the popup, but it
  does not close the popup: scrolling is not a choice to leave it.

  Escape closes the innermost open popup and returns the keyboard focus to the control that opened
  it.

  The question dialogue and the other dialogues are modal through `<dialog>` and are not popups.

  implements: CAP.UI.CHOOSER.CHOOSE
  implements: CAP.UI.SETUP.CUTOFF
*/

/**
 * @typedef {object} Popup
 * @property {HTMLElement} panel The popup itself, shown and hidden with its `hidden` attribute.
 * @property {HTMLElement} opener The control that opens it.
 * @property {boolean} [lightsOpener] Whether its opener is lit while it is open: true of the two
 *   that open something over the screen, the settings menu and the Presets grid, and of no
 *   drop-down, which holds a value.
 * @property {(target: Element) => boolean} [answers] Whether a press elsewhere belongs to it, as
 *   an answer to a question it put does.
 */

/** Every popup, by a name of its own, so that one rebuilt replaces the one it was. */
const popups = /** @type {Map<string, Popup>} */ (new Map());

/**
 * Put a popup under the rule.
 * @param {string} name
 * @param {Popup} popup
 */
export function addPopup(name, popup) {
  popups.set(name, popup);
  popup.panel.hidden = true;
  popup.opener.setAttribute("aria-expanded", "false");
}

/** @param {Popup} popup */
function isOpen(popup) {
  return popup.panel.isConnected && !popup.panel.hidden;
}

/** The popups open now, innermost last. */
function openPopups() {
  return [...popups.values()].filter(isOpen);
}

/**
 * Whether a popup is open.
 * @param {string} name
 */
export function popupIsOpen(name) {
  const popup = popups.get(name);
  return popup !== undefined && isOpen(popup);
}

/**
 * Show or hide one popup, and light its opener where it lights one.
 * @param {Popup} popup
 * @param {boolean} open
 */
function setOpen(popup, open) {
  popup.panel.hidden = !open;
  popup.opener.setAttribute("aria-expanded", String(open));
  if (popup.lightsOpener === true) {
    popup.opener.classList.toggle("on", open);
  }
}

/**
 * Open a popup, closing every other one that does not hold it, or close it where it is open.
 * @param {string} name
 * @returns {boolean} Whether it is open now.
 */
export function togglePopup(name) {
  const popup = popups.get(name);
  if (popup === undefined) {
    return false;
  }
  const opening = !isOpen(popup);
  for (const other of openPopups()) {
    if (other !== popup && !other.panel.contains(popup.opener)) {
      setOpen(other, false);
    }
  }
  setOpen(popup, opening);
  return opening;
}

/**
 * Close one popup, and give the keyboard focus back to its opener where asked.
 * @param {string} name
 * @param {boolean} [refocus]
 */
export function closePopup(name, refocus = false) {
  const popup = popups.get(name);
  if (popup === undefined || !isOpen(popup)) {
    return;
  }
  setOpen(popup, false);
  if (refocus) {
    popup.opener.focus();
  }
}

/** Close every popup. */
export function closeEveryPopup() {
  for (const popup of openPopups()) {
    setOpen(popup, false);
  }
}

/**
 * Whether a press belongs to a popup: inside it, on its opener, or answering it.
 * @param {Popup} popup
 * @param {Element} target
 */
function holds(popup, target) {
  return (
    popup.panel.contains(target) ||
    popup.opener.contains(target) ||
    popup.answers?.(target) === true
  );
}

/**
 * Whether a press is outside every open popup, with at least one open.
 * @param {EventTarget | null} target
 */
function outsideEveryPopup(target) {
  if (!(target instanceof Element)) {
    return false;
  }
  const open = openPopups();
  return open.length > 0 && open.every((popup) => !holds(popup, target));
}

/** Bind the rule's listeners on the document. */
export function bindPopups() {
  let swallowingTheClick = false;
  /** @param {Event} event */
  const swallow = (event) => {
    event.preventDefault();
    event.stopPropagation();
  };
  document.addEventListener(
    "pointerdown",
    (event) => {
      swallowingTheClick = outsideEveryPopup(event.target);
      if (swallowingTheClick) {
        swallow(event);
        closeEveryPopup();
      }
    },
    true,
  );
  // A click with no press before it, from a key or a run pressing a control by name, is held the
  // same way, so that the rule does not depend on how the click came.
  document.addEventListener(
    "click",
    (event) => {
      const swallowing = swallowingTheClick || outsideEveryPopup(event.target);
      swallowingTheClick = false;
      if (swallowing) {
        swallow(event);
        closeEveryPopup();
      }
    },
    true,
  );
  document.addEventListener(
    "wheel",
    (event) => {
      if (outsideEveryPopup(event.target)) {
        swallow(event);
      }
    },
    { capture: true, passive: false },
  );
  // A click that reaches the page closes every popup it does not belong to. Controls inside a
  // popup that act and close it stop their own clicks.
  document.addEventListener("click", (event) => {
    const target = event.target;
    for (const popup of openPopups()) {
      if (!(target instanceof Element) || !holds(popup, target)) {
        setOpen(popup, false);
      }
    }
  });
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || event.defaultPrevented) {
      return;
    }
    // Inside an open dialogue, only a popup of that dialogue's own is above it; any other is under
    // it, and Escape is the dialogue's Cancel. Taken before the dialogue sees the key, so that
    // Escape on an open list closes the list and not the dialogue.
    const dialogs = [...document.querySelectorAll("dialog[open]")];
    const top = dialogs.at(-1);
    const innermost = openPopups()
      .filter((popup) => top === undefined || top.contains(popup.panel))
      .filter(
        (popup, _at, open) =>
          !open.some((other) => other !== popup && popup.panel.contains(other.panel)),
      );
    const last = innermost.at(-1);
    if (last !== undefined) {
      event.preventDefault();
      setOpen(last, false);
      last.opener.focus();
    }
  });
}
