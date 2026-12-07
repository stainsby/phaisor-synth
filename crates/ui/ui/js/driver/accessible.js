/*
  What assistive technology is told an element is and what it is called: its role and its
  accessible name, worked out by the rules of the HTML Accessibility API Mappings and the Accessible
  Name and Description Computation, for the forms this page uses.

  Worked out here from the markup rather than asked of the browser, so that the measurement means
  the same in every engine. A check reading it therefore judges the markup only: where the web
  view's own accessibility tree, which a screen reader is given, departs from these rules, it cannot
  tell. That tree is reachable only through the desktop's accessibility bus, outside the page.
*/

/* The roles whose name comes from what they contain when nothing names them otherwise. */
const NAMED_FROM_CONTENT = new Set([
  "button",
  "cell",
  "checkbox",
  "heading",
  "link",
  "menuitem",
  "option",
  "radio",
  "switch",
  "tab",
  "treeitem",
]);

/* The roles an element's tag gives it, where the tag alone decides. */
const ROLE_OF_TAG = /** @type {Record<string, string>} */ ({
  button: "button",
  dialog: "dialog",
  option: "option",
  textarea: "textbox",
});

/* The roles an `<input>` takes from its type; a type not listed is a text box. */
const ROLE_OF_INPUT = /** @type {Record<string, string>} */ ({
  button: "button",
  checkbox: "checkbox",
  number: "spinbutton",
  radio: "radio",
  range: "slider",
  reset: "button",
  search: "searchbox",
  submit: "button",
});

/**
 * The element's role: the first token of its `role` attribute, or the one its tag implies, or
 * the empty string for an element with no role.
 * @param {Element} element
 */
export function roleOf(element) {
  const explicit = (element.getAttribute("role") ?? "").trim().split(/\s+/)[0];
  return explicit !== "" ? explicit : implicitRole(element);
}

/**
 * The role an element has from its tag and type alone.
 * @param {Element} element
 */
function implicitRole(element) {
  if (element instanceof HTMLInputElement) {
    return ROLE_OF_INPUT[element.type] ?? "textbox";
  }
  if (element instanceof HTMLSelectElement) {
    // A select showing one row at a time is a combo box; one showing several is a list box.
    return element.multiple || element.size > 1 ? "listbox" : "combobox";
  }
  if (element instanceof HTMLAnchorElement) {
    return element.hasAttribute("href") ? "link" : "";
  }
  return ROLE_OF_TAG[element.localName] ?? "";
}

/**
 * The element's accessible name, with its white space collapsed: the first of the sources below
 * that gives one, in the order the computation takes them.
 * @param {Element} element
 */
export function accessibleName(element) {
  const found =
    fromLabelledBy(element) ??
    fromAriaLabel(element) ??
    fromLabels(element) ??
    fromContent(element) ??
    fromTitle(element) ??
    fromPlaceholder(element);
  return found ?? "";
}

/**
 * Collapse white space and give null for nothing, so that an empty source passes to the next.
 * @param {string | null | undefined} text
 */
function given(text) {
  const flat = (text ?? "").replace(/\s+/g, " ").trim();
  return flat === "" ? null : flat;
}

/**
 * Step 2B: the text of every element `aria-labelledby` names, joined by spaces; an element named
 * this way counts even where it is itself hidden.
 * @param {Element} element
 */
function fromLabelledBy(element) {
  const ids = (element.getAttribute("aria-labelledby") ?? "").trim().split(/\s+/).filter(Boolean);
  return given(
    ids
      .map((id) => {
        const by = document.getElementById(id);
        return by === null ? "" : [...by.childNodes].map(contentText).join("");
      })
      .join(" "),
  );
}

/**
 * Step 2C: `aria-label`.
 * @param {Element} element
 */
function fromAriaLabel(element) {
  return given(element.getAttribute("aria-label"));
}

/**
 * Step 2D, for a form control: the text of the `<label>`s that label it, by `for` or by wrapping.
 * @param {Element} element
 */
function fromLabels(element) {
  const labelled =
    element instanceof HTMLInputElement ||
    element instanceof HTMLSelectElement ||
    element instanceof HTMLTextAreaElement ||
    element instanceof HTMLButtonElement;
  if (!labelled || element.labels === null) {
    return null;
  }
  return given([...element.labels].map(contentText).join(" "));
}

/**
 * Step 2F: what the element contains, for a role named from its content.
 * @param {Element} element
 */
function fromContent(element) {
  return NAMED_FROM_CONTENT.has(roleOf(element)) ? given(contentText(element)) : null;
}

/**
 * Step 2I: the hover text.
 * @param {Element} element
 */
function fromTitle(element) {
  return given(element.getAttribute("title"));
}

/**
 * The last resort for a text box: its placeholder, which HTML-AAM allows where nothing else names
 * it.
 * @param {Element} element
 */
function fromPlaceholder(element) {
  const typed = element instanceof HTMLInputElement || element instanceof HTMLTextAreaElement;
  return typed ? given(element.placeholder) : null;
}

/**
 * The text an element contains as assistive technology reads it: hidden subtrees left out, and a
 * drawing standing for the text of its own `<title>`, which is how an SVG names itself.
 * @param {Node} node
 * @returns {string}
 */
function contentText(node) {
  if (node.nodeType === Node.TEXT_NODE) {
    return node.textContent ?? "";
  }
  if (!(node instanceof Element) || isHidden(node)) {
    return "";
  }
  if (node instanceof SVGSVGElement) {
    return node.querySelector(":scope > title")?.textContent ?? "";
  }
  return [...node.childNodes].map(contentText).join(node instanceof HTMLElement ? "" : " ");
}

/**
 * Whether an element is hidden from assistive technology, by `aria-hidden` or `hidden`.
 * @param {Element} element
 */
function isHidden(element) {
  return element.getAttribute("aria-hidden") === "true" || element.hasAttribute("hidden");
}
