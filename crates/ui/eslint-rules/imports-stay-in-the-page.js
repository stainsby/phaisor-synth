// page/imports-stay-in-the-page: the page imports only its own files, each by a written relative
// path. The window is given the page's folder and nothing else, and an import whose path is
// computed cannot be followed to say what the page loads. That an imported file exists is the type
// check's to say.

import path from "node:path";

import { thePage } from "./page.js";
import { importedFile, stringIn } from "./syntax.js";

/** @import { Node } from "estree" */
/** @import { Rule } from "eslint" */

/** @type {Rule.RuleModule} */
export default {
  meta: {
    type: "problem",
    docs: { description: "require every import to name a file of the page by a relative path" },
    schema: [],
    messages: {
      computed: "Name the module by a written path, so that what the page loads can be checked.",
      notRelative:
        "The window loads nothing but the page's own files: import one by its path from here.",
      outside: "This is outside the page's folder, which is all the instrument ships.",
    },
  },
  create(context) {
    /** @param {{ source?: Node | null }} node */
    const check = ({ source }) => {
      if (source == null) {
        return;
      }
      const imported = importedFile(context.filename, source);
      if (stringIn(source) === null) {
        context.report({ node: source, messageId: "computed" });
      } else if (imported === null) {
        context.report({ node: source, messageId: "notRelative" });
      } else if (path.relative(thePage(context).root, imported).startsWith("..")) {
        context.report({ node: source, messageId: "outside" });
      }
    };
    return {
      ImportDeclaration: check,
      ExportNamedDeclaration: check,
      ExportAllDeclaration: check,
      ImportExpression: check,
    };
  },
};
