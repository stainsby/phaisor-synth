/*
  Finding and making the page's elements.

  An element the markup is expected to hold is looked up through `byId`, which throws where it is
  missing or of another kind, so that a renamed element fails where it is looked for rather than
  later, as a call on null.
*/

const SVG = "http://www.w3.org/2000/svg";

/**
 * The element with this id, which must exist and be of this kind.
 * @template {Element} [T=HTMLElement]
 * @param {string} id
 * @param {{ new (): T, prototype: T }} [kind] `HTMLElement` where not given.
 * @returns {T}
 */
export function byId(id, kind) {
  const found = document.getElementById(id);
  const wanted = /** @type {{ new (): T, prototype: T }} */ (kind ?? HTMLElement);
  if (!(found instanceof wanted)) {
    throw new Error(`the page has no ${wanted.name} with the id "${id}"`);
  }
  return found;
}

/**
 * The first element inside `within` that the selector matches, which must exist and be of this
 * kind.
 * @template {Element} [T=HTMLElement]
 * @param {ParentNode} within
 * @param {string} selector
 * @param {{ new (): T, prototype: T }} [kind] `HTMLElement` where not given.
 * @returns {T}
 */
export function inside(within, selector, kind) {
  const found = within.querySelector(selector);
  const wanted = /** @type {{ new (): T, prototype: T }} */ (kind ?? HTMLElement);
  if (!(found instanceof wanted)) {
    throw new Error(`nothing matches "${selector}" as a ${wanted.name}`);
  }
  return found;
}

/**
 * A new SVG element with these attributes.
 * @template {keyof SVGElementTagNameMap} K
 * @param {K} tag
 * @param {Record<string, string | number>} [attributes]
 * @returns {SVGElementTagNameMap[K]}
 */
export function svgElement(tag, attributes = {}) {
  const made = document.createElementNS(SVG, tag);
  for (const [name, value] of Object.entries(attributes)) {
    made.setAttribute(name, String(value));
  }
  return made;
}

/**
 * Set an element's hover text. An HTML element shows its `title` attribute; an SVG element ignores
 * that attribute and shows a `<title>` child instead.
 * @param {Element} element
 * @param {string} text
 */
export function setHover(element, text) {
  if (element instanceof SVGElement) {
    let title = element.querySelector(":scope > title");
    if (title === null) {
      title = svgElement("title");
      element.prepend(title);
    }
    title.textContent = text;
  } else if (element instanceof HTMLElement) {
    element.title = text;
  }
}

/**
 * A hover text followed by the reason its control is inactive, with one full stop between them.
 * @param {string} explains
 * @param {string} why
 */
export function withReason(explains, why) {
  return explains + (explains.endsWith(".") ? " " : ". ") + why;
}

/**
 * Two animation frames: what says the browser has laid out and drawn the last change.
 * @returns {Promise<void>}
 */
export function twoFrames() {
  return new Promise((drawn) => {
    requestAnimationFrame(() => requestAnimationFrame(() => drawn()));
  });
}
