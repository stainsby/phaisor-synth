// What the rules' tests share: ESLint's rule tester, reporting each case through Node's test
// runner, and the two pages the cases are linted as part of.

import path from "node:path";
import { describe, it } from "node:test";

import { RuleTester } from "eslint";
import tseslint from "typescript-eslint";

RuleTester.describe = describe;
RuleTester.it = it;

/**
 * A small page made for these tests, in `page/`: each case is linted as one of its modules, or as
 * a module added to it, while the rules read the rest of it from disk.
 */
export const FIXTURE = path.join(import.meta.dirname, "page");

/** The instrument's page. */
export const THE_PAGE = path.join(import.meta.dirname, "..", "..", "ui");

/**
 * The page's settings, as the configuration gives them, for a page in `root`.
 * @param {string} root
 */
export function pageSettings(root) {
  return { page: { root, entry: "js/main.js" } };
}

/**
 * A tester linting each case as a module of a page, parsed as the configuration parses the page,
 * by typescript-eslint's parser. The tester hands a rule every parser wrapped in one that offers
 * `parseForESLint` only, so a rule given a parser that offers `parse`, as ESLint's own espree
 * does, is tested through ESLint's `Linter` instead.
 * @param {string} root The page's folder.
 */
export function testerFor(root) {
  return new RuleTester({
    languageOptions: { ecmaVersion: 2024, sourceType: "module", parser: tseslint.parser },
    settings: pageSettings(root),
  });
}

/**
 * The path of a module of a page, for a case's `filename`.
 * @param {string} root
 * @param {string} name The module's path within the page, such as `js/main.js`.
 */
export function moduleOf(root, name) {
  return path.join(root, name);
}
