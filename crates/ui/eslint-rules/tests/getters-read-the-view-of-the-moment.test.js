// page/getters-read-the-view-of-the-moment, and the `no-restricted-syntax` entry beside it against
// holding part of the view in a name.

import { deepStrictEqual } from "node:assert";
import { it } from "node:test";

import { Linter } from "eslint";

import rule, { HELD_PART_OF_THE_VIEW } from "../getters-read-the-view-of-the-moment.js";
import { FIXTURE, testerFor } from "./tester.js";

const frozen = [{ messageId: "frozen" }];

testerFor(FIXTURE).run("getters-read-the-view-of-the-moment", rule, {
  valid: [
    { name: "a getter reading the view", code: "const get = () => current().lfo.speed;" },
    {
      name: "a getter reading the operator being edited",
      code: "const get = () => selectedOperator().level;",
    },
    {
      name: "a getter reading the constants, which never change",
      code: "const names = () => constants().glide_times.map((time) => time.name);",
    },
    {
      name: "a getter reading through a function of its module that reads the view",
      code: "const now = () => selectedOperator().keyboard;\nconst get = () => now().break_key;",
    },
    {
      name: "a getter reading through a getter it was handed",
      code: "function build(view) {\n  return { get: () => view().level };\n}",
    },
    {
      name: "an arrow given to addEventListener, which acts",
      code: 'const held = current();\nbox.addEventListener("click", () => held.lfo.go());',
    },
    {
      name: "an arrow sending a command, which acts",
      code: 'const held = current();\nconst send = () => act("set_lfo", held.lfo);',
    },
    {
      name: "an arrow acting on the window",
      code: "const shut = () => theWindow.close();",
    },
    { name: "an arrow reading no property", code: "const get = () => 3;" },
    {
      name: "a getter of the module's own state, named in notGetters",
      code: "const selectedHere = () => state.ring;",
      options: [{ notGetters: ["selectedHere"] }],
    },
  ],
  invalid: [
    {
      name: "a getter reading a view taken when it was made",
      code: "const view = current();\nconst get = () => view.lfo.shape;",
      errors: frozen,
    },
    {
      name: "a getter reading what a formatter it was handed makes of a held view",
      code: "function build(format, held) {\n  return { get: () => format(held).text };\n}",
      errors: frozen,
    },
    {
      name: "a getter reading through a function of its module that needs an argument",
      code: "const of = (which) => current().operators[which];\nconst get = () => of(1).level;",
      errors: frozen,
    },
    {
      name: "a getter not named in notGetters",
      code: "const other = () => state.ring;",
      options: [{ notGetters: ["selectedHere"] }],
      errors: frozen,
    },
  ],
});

it("holding a part of the view that holds controls' values is reported, and reading it is not", () => {
  const linter = new Linter();
  /** @param {string} code */
  const reported = (code) =>
    linter
      .verify(code, [{ rules: { "no-restricted-syntax": ["error", HELD_PART_OF_THE_VIEW] } }])
      .map(({ message }) => message);
  for (const part of ["pitch_envelope", "lfo", "operators", "reverb"]) {
    deepStrictEqual(reported(`const held = current().${part};`), [HELD_PART_OF_THE_VIEW.message]);
  }
  deepStrictEqual(reported("const speed = current().lfo.speed;"), []);
  deepStrictEqual(reported("const view = current();"), []);
  deepStrictEqual(reported("const names = current().split_points;"), []);
});
