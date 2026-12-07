// page/availability-decided-once, on the fixture page: `js/decides.js` decides the availability of
// "op-clone" and "op-add", which `js/controls.js` binds and `js/passes-on.js` passes on.

import rule from "../availability-decided-once.js";
import { FIXTURE, moduleOf, testerFor } from "./tester.js";

const other = moduleOf(FIXTURE, "js/other.js");

/**
 * The report for an element whose availability is also decided in `js/decides.js`.
 * @param {string} id
 * @param {number} line The line of `js/decides.js` that decides it.
 */
const alsoInDecides = (id, line) => ({
  messageId: "twice",
  data: { control: `the element "${id}"`, elsewhere: `js/decides.js:${line}` },
});

testerFor(FIXTURE).run("availability-decided-once", rule, {
  valid: [
    {
      name: "the module that decides each, as it is on disk",
      filename: moduleOf(FIXTURE, "js/decides.js"),
      code: 'import { adding, clone } from "./controls.js";\nclone.disabled = true;\nadding.setAttribute("disabled", "");',
    },
    {
      name: "an element decided nowhere else",
      filename: other,
      code: 'import { byId } from "./elements.js";\nbyId("op-delete").disabled = true;',
    },
    {
      name: "a name followed round two modules that pass everything on to each other",
      filename: other,
      code: 'import { round } from "./round-one.js";\nround.disabled = true;',
    },
  ],
  invalid: [
    {
      name: "looked up by its id",
      filename: other,
      code: 'import { byId } from "./elements.js";\nbyId("op-clone").disabled = false;',
      errors: [alsoInDecides("op-clone", 5)],
    },
    {
      name: "imported from the module that binds it",
      filename: other,
      code: 'import { clone } from "./controls.js";\nclone.disabled = false;',
      errors: [alsoInDecides("op-clone", 5)],
    },
    {
      name: "passed on under another name",
      filename: other,
      code: 'import { copy } from "./passes-on.js";\ncopy.disabled = false;',
      errors: [alsoInDecides("op-clone", 5)],
    },
    {
      name: "passed on with everything else, and decided through its attribute",
      filename: other,
      code: 'import { adding } from "./passes-on.js";\nadding.toggleAttribute("disabled", true);',
      errors: [alsoInDecides("op-add", 6)],
    },
    {
      name: "read from a module imported whole",
      filename: other,
      code: 'import * as Controls from "./passes-on.js";\nControls.clone.removeAttribute("disabled");',
      errors: [alsoInDecides("op-clone", 5)],
    },
    {
      name: "twice in one module",
      filename: other,
      code: 'import { byId } from "./elements.js";\nconst save = byId("save");\nsave.disabled = true;\nsave.disabled = false;',
      errors: [
        {
          messageId: "twice",
          data: { control: 'the element "save"', elsewhere: "js/other.js:4" },
        },
        {
          messageId: "twice",
          data: { control: 'the element "save"', elsewhere: "js/other.js:3" },
        },
      ],
    },
    {
      name: "an element the page made itself, named by its module and its name there",
      filename: other,
      code: 'const row = document.createElement("button");\nrow.disabled = true;\nrow.disabled = false;',
      errors: [
        { messageId: "twice", data: { control: "js/other.js: row", elsewhere: "js/other.js:3" } },
        { messageId: "twice", data: { control: "js/other.js: row", elsewhere: "js/other.js:2" } },
      ],
    },
  ],
});
