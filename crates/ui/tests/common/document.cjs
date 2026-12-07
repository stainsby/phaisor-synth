/*
  A document for driving the page's modules under Node, which has none: the elements the page's
  markup declares, by id, and the ones a module makes, with their attributes, children, classes and
  listeners; and Tauri's `invoke`, which records each command in `sent` and answers with whatever
  `answer` returns.

  The driving script sets `PAGE_ELEMENTS` before this, one `{ tag, id, attributes }` for each
  element of `index.html` with an id. They are placed side by side in the body, not nested as the
  markup nests them.

  Nothing is laid out: every element is 200 pixels high and every box measured is 20. A selector
  may be tag names, ids, classes and attributes, joined by spaces for descendants, or one such
  compound after `:scope >` for an element's own children; one using anything else is refused
  rather than answered wrongly.
*/

"use strict";

/** `data-patch-name` as the `dataset` key the browser makes of it, `patchName`. */
const datasetKey = (attribute) => attribute.slice("data-".length)
  .replace(/-([a-z])/g, (_, letter) => letter.toUpperCase());

/** A test of one element against one compound selector, such as `div.list[role=option]`. */
function compound(selector) {
  const part = /([a-z][\w-]*)|#([\w-]+)|\.([\w-]+)|\[([\w-]+)(?:=["']?([^"'\]]*)["']?)?\]/gy;
  const tests = [];
  let read = 0;
  for (const [whole, tag, id, className, attribute, value] of selector.matchAll(part)) {
    read += whole.length;
    if (tag !== undefined) {
      tests.push((element) => element.tagName === tag.toUpperCase());
    } else if (id !== undefined) {
      tests.push((element) => element.id === id);
    } else if (className !== undefined) {
      tests.push((element) => element.classList.contains(className));
    } else {
      tests.push((element) => {
        const held = attribute.startsWith("data-")
          ? element.dataset[datasetKey(attribute)]
          : element.getAttribute(attribute) ?? undefined;
        return held !== undefined && (value === undefined || held === value);
      });
    }
  }
  if (read === 0 || read !== selector.length) {
    throw new Error(`the stand-in document cannot answer the selector "${selector}"`);
  }
  return (element) => tests.every((test) => test(element));
}

/** A test of one element against a selector of compounds joined by spaces, for descendants. */
function selector(text) {
  const compounds = text.trim().split(/\s+/).map(compound);
  return (element) => {
    if (!compounds.at(-1)(element)) {
      return false;
    }
    let ancestor = element.parentElement;
    for (const test of compounds.slice(0, -1).reverse()) {
      while (ancestor !== null && !test(ancestor)) {
        ancestor = ancestor.parentElement;
      }
      if (ancestor === null) {
        return false;
      }
      ancestor = ancestor.parentElement;
    }
    return true;
  };
}

class Element {
  constructor(tag) {
    this.tagName = tag.toUpperCase();
    this.id = "";
    this.className = "";
    this.title = "";
    this.textContent = "";
    this.value = "";
    this.type = "";
    this.hidden = false;
    this.disabled = false;
    this.tabIndex = -1;
    this.scrollTop = 0;
    this.clientHeight = 200;
    this.dataset = {};
    this.style = {};
    this.children = [];
    this.parentElement = null;
    this.attributes = new Map();
    this.listeners = [];
  }

  get classList() {
    const names = () => this.className.split(/\s+/).filter((name) => name !== "");
    const keep = (kept) => {
      this.className = [...new Set(kept)].join(" ");
    };
    return {
      contains: (name) => names().includes(name),
      add: (...added) => keep([...names(), ...added]),
      remove: (...removed) => keep(names().filter((name) => !removed.includes(name))),
      toggle: (name, on = !names().includes(name)) => {
        keep(on ? [...names(), name] : names().filter((each) => each !== name));
        return on;
      },
    };
  }

  get isConnected() {
    return document.body.contains(this);
  }

  setAttribute(name, value) {
    this.attributes.set(name, String(value));
  }

  getAttribute(name) {
    return this.attributes.get(name) ?? null;
  }

  removeAttribute(name) {
    this.attributes.delete(name);
  }

  append(...nodes) {
    for (const node of nodes) {
      node.remove();
      node.parentElement = this;
      this.children.push(node);
    }
  }

  prepend(...nodes) {
    const after = this.children;
    this.children = [];
    this.append(...nodes);
    this.children.push(...after);
  }

  replaceChildren(...nodes) {
    for (const child of this.children) {
      child.parentElement = null;
    }
    this.children = [];
    this.append(...nodes);
  }

  remove() {
    if (this.parentElement !== null) {
      const siblings = this.parentElement.children;
      siblings.splice(siblings.indexOf(this), 1);
      this.parentElement = null;
    }
  }

  contains(other) {
    for (let at = other; at != null; at = at.parentElement) {
      if (at === this) {
        return true;
      }
    }
    return false;
  }

  /** Every element below this one, in document order. */
  descendants() {
    return this.children.flatMap((child) => [child, ...child.descendants()]);
  }

  matches(text) {
    return selector(text)(this);
  }

  closest(text) {
    const test = selector(text);
    for (let at = this; at !== null; at = at.parentElement) {
      if (test(at)) {
        return at;
      }
    }
    return null;
  }

  querySelectorAll(text) {
    const children = /^:scope\s*>\s*/.exec(text);
    if (children !== null) {
      return this.children.filter(compound(text.slice(children[0].length).trim()));
    }
    return this.descendants().filter(selector(text));
  }

  querySelector(text) {
    return this.querySelectorAll(text)[0] ?? null;
  }

  addEventListener(type, listener) {
    this.listeners.push({ type, listener });
  }

  /** Send an event to this element and on up through those holding it, as a click bubbles. */
  dispatch(type, fields = {}) {
    let stopped = false;
    const event = {
      type,
      target: this,
      detail: 1,
      key: "",
      shiftKey: false,
      ...fields,
      preventDefault() {},
      stopPropagation() {
        stopped = true;
      },
    };
    for (let at = this; at !== null && !stopped; at = at.parentElement) {
      for (const { type: heard, listener } of at.listeners) {
        if (heard === type) {
          listener(event);
        }
      }
    }
    return event;
  }

  click() {
    this.dispatch("click");
  }

  focus() {
    document.activeElement = this;
  }

  blur() {
    if (document.activeElement === this) {
      document.activeElement = null;
    }
  }

  getBoundingClientRect() {
    return { top: 0, left: 0, width: 200, height: 20 };
  }
}

class HTMLElement extends Element {}
class HTMLInputElement extends HTMLElement {}
class HTMLButtonElement extends HTMLElement {}
class HTMLDialogElement extends HTMLElement {}
class SVGElement extends Element {}

const KINDS = { input: HTMLInputElement, button: HTMLButtonElement, dialog: HTMLDialogElement };

Object.assign(globalThis, {
  Element,
  HTMLElement,
  HTMLInputElement,
  HTMLButtonElement,
  HTMLDialogElement,
  SVGElement,
});

globalThis.document = {
  body: new HTMLElement("body"),
  activeElement: null,
  getElementById(id) {
    return this.body.descendants().find((element) => element.id === id) ?? null;
  },
  createElement: (tag) => new (KINDS[tag] ?? HTMLElement)(tag),
  createElementNS: (_namespace, tag) => new SVGElement(tag),
  querySelectorAll(text) {
    return this.body.querySelectorAll(text);
  },
  querySelector(text) {
    return this.body.querySelector(text);
  },
};

for (const { tag, id, attributes } of PAGE_ELEMENTS) {
  const element = document.createElement(tag);
  element.id = id;
  for (const [name, value] of Object.entries(attributes)) {
    element.setAttribute(name, value);
    if (name.startsWith("data-")) {
      element.dataset[datasetKey(name)] = value;
    } else if (name === "class") {
      element.className = value;
    } else if (name === "type" || name === "value") {
      element[name] = value;
    }
  }
  document.body.append(element);
}

/** Every command the page has sent, in order, as `{ command, argument }`. */
const sent = [];

/** What the instrument answers a command with: set by the driving script for each step. */
let answer = () => Promise.reject(new Error("the driving script gave the instrument no answer"));

globalThis.window = {
  __TAURI__: {
    core: {
      invoke(command, argument) {
        sent.push({ command, argument });
        return answer(command, argument);
      },
    },
    event: { listen: async () => () => {} },
    window: { getCurrentWindow: () => ({}) },
  },
};

/** Wait until everything the page started has run as far as it can without a further answer. */
const settled = () => new Promise((resolve) => {
  setImmediate(resolve);
});
