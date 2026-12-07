// page/every-module-is-loaded, on the fixture page, whose entry module reaches its modules directly,
// through another module, and by `import()`.

import { deepStrictEqual, throws } from "node:assert";
import { it } from "node:test";

import { Linter } from "eslint";
import tseslint from "typescript-eslint";

import rule from "../every-module-is-loaded.js";
import page from "../index.js";
import { FIXTURE, moduleOf, pageSettings, testerFor } from "./tester.js";

const unreached = { messageId: "unreached", data: { entry: "js/main.js" } };

testerFor(FIXTURE).run("every-module-is-loaded", rule, {
  valid: [
    {
      name: "the entry module",
      filename: moduleOf(FIXTURE, "js/main.js"),
      code: 'import "./decides.js";\nimport "./passes-on.js";\nimport "./round-one.js";\nvoid import("./later.js");',
    },
    {
      name: "a module the entry module imports",
      filename: moduleOf(FIXTURE, "js/decides.js"),
      code: 'import { clone } from "./controls.js";\nclone.disabled = true;',
    },
    {
      name: "a module reached through another that passes it on",
      filename: moduleOf(FIXTURE, "js/controls.js"),
      code: "export const clone = null;",
    },
    {
      name: "a module loaded by import()",
      filename: moduleOf(FIXTURE, "js/later.js"),
      code: "export const later = true;",
    },
  ],
  invalid: [
    {
      name: "a module nothing imports",
      filename: moduleOf(FIXTURE, "js/orphan.js"),
      code: "export const nobody = 1;",
      errors: [unreached],
    },
    {
      name: "a module importing from the page, which nothing imports in turn",
      filename: moduleOf(FIXTURE, "js/orphan.js"),
      code: 'import { clone } from "./controls.js";\nexport const held = clone;',
      errors: [unreached],
    },
  ],
});

it("every-module-is-loaded reads the page with a parser that offers parse, as espree does", () => {
  const linter = new Linter({ cwd: FIXTURE });
  /** @type {Linter.Config[]} */
  const config = [
    {
      plugins: { page },
      settings: pageSettings(FIXTURE),
      rules: { "page/every-module-is-loaded": "error" },
    },
  ];
  /** @param {string} name */
  const reported = (name) =>
    linter
      .verify("export const held = 1;", config, moduleOf(FIXTURE, name))
      .map(({ ruleId, message }) => `${ruleId}: ${message}`);
  deepStrictEqual(reported("js/later.js"), []);
  deepStrictEqual(reported("js/orphan.js"), [
    "page/every-module-is-loaded: Nothing reached from js/main.js imports this module, so the " +
      "page ships it and never runs it.",
  ]);
});

it("a module that does not parse is passed over, and any other failure to read one is not", () => {
  // typescript-eslint declares its parser loosely, without the options ESLint passes it.
  const typescript =
    /** @type {{ parseForESLint(text: string, options?: Linter.ParserOptions): Linter.ESLintParseResult }} */ (
      tseslint.parser
    );
  /**
   * typescript-eslint's parser, except that reading `round-two.js` throws `failure`.
   * @param {Error} failure
   * @returns {Linter.Parser}
   */
  const failingOnRoundTwo = (failure) => ({
    parseForESLint(text, options) {
      if (text.includes("The other half of the round.")) {
        throw failure;
      }
      return typescript.parseForESLint(text, options);
    },
  });
  /** @param {Error} failure */
  const reported = (failure) =>
    new Linter({ cwd: FIXTURE })
      .verify(
        "export const later = true;",
        [
          {
            plugins: { page },
            settings: pageSettings(FIXTURE),
            languageOptions: { parser: failingOnRoundTwo(failure) },
            rules: { "page/every-module-is-loaded": "error" },
          },
        ],
        moduleOf(FIXTURE, "js/later.js"),
      )
      .map(({ message }) => message);
  deepStrictEqual(
    reported(Object.assign(new SyntaxError("Unexpected token"), { lineNumber: 1 })),
    [],
  );
  throws(() => reported(new TypeError("the parser broke")), /the parser broke/);
});
