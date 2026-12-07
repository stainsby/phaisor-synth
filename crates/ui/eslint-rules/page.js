// The page as a whole, for the rules that look across its modules: where it is, which module it
// loads, and every module's syntax tree.
//
// The configuration names the page in its shared settings, as `settings.page.root`, the folder the
// instrument ships to its window, and `settings.page.entry`, the one module the page loads,
// relative to that folder.

import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

/** @import { Program } from "estree" */
/** @import { Linter, Rule } from "eslint" */

/**
 * A module of the page: its text and its syntax tree.
 * @typedef {object} Module
 * @property {string} text
 * @property {Program} ast
 */

/**
 * Where the page is, as the configuration's settings name it: its folder, and its entry module's
 * path.
 * @param {Rule.RuleContext} context
 * @returns {{ root: string, entry: string }}
 */
export function thePage(context) {
  const page = /** @type {{ root?: unknown, entry?: unknown } | undefined} */ (
    context.settings.page
  );
  const { root, entry } = page ?? {};
  if (typeof root !== "string" || typeof entry !== "string") {
    throw new TypeError(
      `${context.id} needs settings.page.root, the page's folder, and settings.page.entry, ` +
        "the module it loads, in the configuration",
    );
  }
  return { root, entry: path.join(root, entry) };
}

/**
 * Parses a module's text, or gives null where it has a syntax error, which both espree and
 * typescript-estree report with a line number. Any other error is thrown, so that a rule that
 * cannot read the page stops the check rather than passing it having read one module.
 * @param {Linter.Parser} parser
 * @param {string} text
 * @param {Linter.ParserOptions} options
 * @returns {Program | null}
 */
function parsed(parser, text, options) {
  const settings = { ...options, range: true, loc: true };
  try {
    // typescript-eslint's parser offers `parseForESLint` and no `parse`. Both it and espree give
    // an ESTree program.
    return /** @type {Program} */ (
      "parseForESLint" in parser
        ? parser.parseForESLint(text, settings).ast
        : parser.parse(text, settings)
    );
  } catch (error) {
    if (
      typeof error === "object" &&
      error !== null &&
      "lineNumber" in error &&
      typeof error.lineNumber === "number"
    ) {
      return null;
    }
    throw error;
  }
}

/**
 * Each module of the page as last read from disk and parsed, by path: kept until the file changes
 * or another parser is asked to read it, since a tree is walked by its own parser's visitor keys.
 * @type {Map<string, { mtimeMs: number, parser: Linter.Parser, text: string, ast: Program | null }>}
 */
const readFromDisk = new Map();

/**
 * Every module of the page that parses, by path, with its text and syntax tree; and whether every
 * module parsed. The module being linted is taken as ESLint holds it, the others as saved.
 *
 * A module that does not parse is left out. ESLint reports it, naming the file, when it lints that
 * module, rather than this stopping the run against some other module.
 * @param {Rule.RuleContext} context
 * @returns {{ modules: Map<string, Module>, whole: boolean }}
 */
export function pageModules(context) {
  const { root } = thePage(context);
  const { parser, ecmaVersion, sourceType } = context.languageOptions;
  if (parser === undefined) {
    throw new TypeError(`${context.id} was given no parser to read the page's modules with`);
  }
  /** @type {Map<string, Module>} */
  const modules = new Map();
  let whole = true;
  for (const name of readdirSync(root, { recursive: true })) {
    if (!name.endsWith(".js")) {
      continue;
    }
    const file = path.join(root, name);
    const { mtimeMs } = statSync(file);
    let held = readFromDisk.get(file);
    if (held?.mtimeMs !== mtimeMs || held.parser !== parser) {
      const text = readFileSync(file, "utf8");
      held = { mtimeMs, parser, text, ast: parsed(parser, text, { ecmaVersion, sourceType }) };
      readFromDisk.set(file, held);
    }
    if (held.ast === null) {
      whole = false;
    } else {
      modules.set(file, { text: held.text, ast: held.ast });
    }
  }
  modules.set(context.filename, { text: context.sourceCode.text, ast: context.sourceCode.ast });
  return { modules, whole };
}
