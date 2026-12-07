// The rules on the instrument's own page. The configuration turns every one of them on for the
// page's modules, and the check's ESLint run applies them to every module, which is how each is
// shown to pass the page. Here each is shown to report a fault planted in one of the page's real
// modules, read across the real page, where the same module unplanted passes.

import { deepStrictEqual } from "node:assert";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { it } from "node:test";

import { ESLint } from "eslint";

import page, { HELD_PART_OF_THE_VIEW } from "../index.js";
import { THE_PAGE, moduleOf, testerFor } from "./tester.js";

/**
 * A rule's setting as the configuration resolves it: its severity, 2 for an error, ahead of any
 * options.
 * @param {unknown} setting
 */
function severity(setting) {
  return Array.isArray(setting) ? setting[0] : setting;
}

/**
 * Each page rule, and the held-part-of-the-view selector, that the configuration does not turn on
 * as an error for one module of the page. The getters rule is not asked of the screen driver,
 * which reads the screen to measure it, and a copy of the view is what it wants.
 * @param {ESLint} eslint
 * @param {string} name The module's path within the page.
 */
async function notOnFor(eslint, name) {
  const config = await eslint.calculateConfigForFile(moduleOf(THE_PAGE, name));
  const rules = /** @type {Record<string, unknown>} */ (config?.rules ?? {});
  const off = Object.keys(page.rules)
    .filter(
      (rule) => !(rule === "getters-read-the-view-of-the-moment" && name.startsWith("js/driver/")),
    )
    .filter((rule) => severity(rules[`page/${rule}`]) !== 2)
    .map((rule) => `${name}: page/${rule}`);
  const restricted = rules["no-restricted-syntax"];
  /** @type {unknown[]} */
  const options = Array.isArray(restricted) ? restricted.slice(1) : [];
  const held = options.some(
    (option) =>
      typeof option === "object" &&
      option !== null &&
      "selector" in option &&
      option.selector === HELD_PART_OF_THE_VIEW.selector,
  );
  if (severity(restricted) !== 2 || !held) {
    off.push(`${name}: no-restricted-syntax, the held part of the view`);
  }
  return off;
}

it("the configuration turns every page rule on for every module of the page", async () => {
  const eslint = new ESLint({ cwd: path.dirname(THE_PAGE) });
  const modules = readdirSync(THE_PAGE, { recursive: true }).filter((name) => name.endsWith(".js"));
  deepStrictEqual(modules.includes("js/main.js"), true, "the page's modules are found");
  const off = await Promise.all(modules.map((name) => notOnFor(eslint, name)));
  deepStrictEqual(off.flat(), []);
});

/**
 * One rule tried on one of the page's modules as it is, and with a fault planted at its end.
 * @param {keyof typeof page.rules} name The rule's name in the plugin.
 * @param {string} module The module's path within the page.
 * @param {{ what: string, code: string, reported: string }} fault What is planted, its code, and
 *   the message it is reported with.
 */
function plantedIn(name, module, { what, code: planted, reported }) {
  const filename = moduleOf(THE_PAGE, module);
  const code = readFileSync(filename, "utf8");
  testerFor(THE_PAGE).run(`${name}, on ${module}`, page.rules[name], {
    valid: [{ name: "as it is", filename, code }],
    invalid: [
      {
        name: `with ${what}`,
        filename,
        code: `${code}\n${planted}\n`,
        errors: [{ messageId: reported }],
      },
    ],
  });
}

plantedIn("getters-read-the-view-of-the-moment", "js/lfo.js", {
  what: "a getter reading a view taken when it was made",
  code: "const planted = current();\nexport const plantedGetter = () => planted.lfo.shape;",
  reported: "frozen",
});
// Clone's availability is decided in `js/algorithm.js`.
plantedIn("availability-decided-once", "js/operator.js", {
  what: "Clone's availability decided again",
  code: 'byId("op-clone").disabled = false;',
  reported: "twice",
});
plantedIn("imports-stay-in-the-page", "js/main.js", {
  what: "a package imported",
  code: 'void import("node:fs");',
  reported: "notRelative",
});

testerFor(THE_PAGE).run(
  "every-module-is-loaded, on the page",
  page.rules["every-module-is-loaded"],
  {
    valid: [
      {
        name: "js/titlebar.js as it is",
        filename: moduleOf(THE_PAGE, "js/titlebar.js"),
        code: readFileSync(moduleOf(THE_PAGE, "js/titlebar.js"), "utf8"),
      },
    ],
    invalid: [
      {
        name: "with js/orphan.js added, which nothing imports",
        filename: moduleOf(THE_PAGE, "js/orphan.js"),
        code: "export const nobody = 1;",
        errors: [{ messageId: "unreached" }],
      },
    ],
  },
);
