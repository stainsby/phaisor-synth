// page/every-module-is-loaded: every module of the page is loaded, imported from the entry module
// directly or through others, statically or with `import()`. One that is not is shipped and never
// run.
//
// While a module does not parse, what it imports cannot be read, so nothing is said until it does:
// ESLint's own report names it.

import path from "node:path";

import { pageModules, thePage } from "./page.js";
import { importedFile, importsIn } from "./syntax.js";

/** @import { Rule } from "eslint" */

/** @type {Rule.RuleModule} */
export default {
  meta: {
    type: "problem",
    docs: { description: "require every module of the page to be reached from its entry module" },
    schema: [],
    messages: {
      unreached:
        "Nothing reached from {{entry}} imports this module, so the page ships it and never runs it.",
    },
  },
  create(context) {
    const keys = context.sourceCode.visitorKeys;
    return {
      Program() {
        const { root, entry } = thePage(context);
        const { modules, whole } = pageModules(context);
        if (!whole) {
          return;
        }
        const reached = new Set();
        const waiting = [entry];
        for (let file = waiting.pop(); file !== undefined; file = waiting.pop()) {
          const module = modules.get(file);
          if (reached.has(file) || module === undefined) {
            continue;
          }
          reached.add(file);
          for (const source of importsIn(module.ast, keys)) {
            const imported = importedFile(file, source);
            if (imported !== null) {
              waiting.push(imported);
            }
          }
        }
        if (!reached.has(context.filename)) {
          context.report({
            loc: { line: 1, column: 0 },
            messageId: "unreached",
            data: { entry: path.relative(root, entry) },
          });
        }
      },
    };
  },
};
