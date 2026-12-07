// page/imports-stay-in-the-page, as modules of the fixture page.

import rule from "../imports-stay-in-the-page.js";
import { FIXTURE, moduleOf, testerFor } from "./tester.js";

const filename = moduleOf(FIXTURE, "js/other.js");

testerFor(FIXTURE).run("imports-stay-in-the-page", rule, {
  valid: [
    { name: "a module beside it", filename, code: 'import { clone } from "./controls.js";' },
    { name: "every name of one, passed on", filename, code: 'export * from "./controls.js";' },
    {
      name: "a name of one, passed on",
      filename,
      code: 'export { clone } from "./controls.js";',
    },
    { name: "a module loaded when asked", filename, code: 'void import("./later.js");' },
    {
      name: "a path that leaves a folder of the page and comes back into it",
      filename,
      code: 'import { later } from "../js/later.js";',
    },
    { name: "an export of its own, which names no file", filename, code: "export const own = 1;" },
  ],
  invalid: [
    {
      name: "a package",
      filename,
      code: 'import { readFileSync } from "node:fs";',
      errors: [{ messageId: "notRelative" }],
    },
    {
      name: "a package loaded when asked",
      filename,
      code: 'void import("node:fs");',
      errors: [{ messageId: "notRelative" }],
    },
    {
      name: "a path worked out as the page runs",
      filename,
      code: 'const name = "./later.js";\nvoid import(name);',
      errors: [{ messageId: "computed" }],
    },
    {
      name: "a file outside the page's folder",
      filename,
      code: 'import { notShipped } from "../../outside.js";',
      errors: [{ messageId: "outside" }],
    },
    {
      name: "everything of a file outside the page's folder, passed on",
      filename,
      code: 'export * from "../../outside.js";',
      errors: [{ messageId: "outside" }],
    },
  ],
});
