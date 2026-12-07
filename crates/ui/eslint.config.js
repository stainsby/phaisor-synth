// ESLint's settings for the page's JavaScript under `ui/`, its type declarations under `types/`, and
// the lint tooling itself: this file and the page's own rules in `eslint-rules/`. Run with
// `npm run check`, after Prettier and beside the type checks; all of it is development tooling, and
// nothing here is shipped.
//
// Besides ESLint's recommended rules and typescript-eslint's rules on promises, it holds the page's
// own rules, under the `page/` prefix: how the page reads the instrument's view, decides what is
// available and loads its modules, which no general-purpose rule knows.

import path from "node:path";

import js from "@eslint/js";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";

import page, { HELD_PART_OF_THE_VIEW } from "./eslint-rules/index.js";

export default defineConfig([
  js.configs.recommended,
  {
    files: ["**/*.js"],
    languageOptions: {
      ecmaVersion: 2024,
      sourceType: "module",
    },
    linterOptions: {
      reportUnusedDisableDirectives: "error",
    },
    rules: {
      // The type check resolves every name against the browser's or Node's own declarations,
      // which this rule cannot see; the two would disagree about `window`, `document` and the rest.
      "no-undef": "off",
      // A parameter a function does not read is named with a leading underscore, so that one
      // left over after a change is reported rather than kept.
      "no-unused-vars": ["error", { args: "all", argsIgnorePattern: "^_", caughtErrors: "all" }],
      // `x == null` is the one loose comparison allowed: it asks for null and undefined at once.
      eqeqeq: ["error", "always", { null: "ignore" }],
      "no-shadow": ["error", { builtinGlobals: false, hoist: "all" }],
      "no-var": "error",
      "prefer-const": "error",
      "object-shorthand": "error",
      "no-param-reassign": "error",
      "no-implicit-coercion": "error",
      "no-console": ["error", { allow: ["error", "warn"] }],
      curly: ["error", "all"],
      "consistent-return": "error",
      "default-case-last": "error",
      "no-else-return": "error",
      "no-lonely-if": "error",
      "no-useless-return": "error",
      "prefer-arrow-callback": "error",
      "prefer-object-spread": "error",
    },
  },
  {
    // typescript-eslint's rules on promises. They need the types the checker reads from the
    // documentation comments, so they run on its parser with the project in `tsconfig.json`. A
    // promise nothing awaits loses its failure to the console, away from where the action was
    // taken. Left out, as style rather than safety: `promise-function-async`, which asks that a
    // function handing on a promise be marked `async`, as the checker's inferred type already
    // says; and `require-await`, since a screen driver step is `async` because its table's type
    // is, whether or not it awaits.
    files: ["ui/**/*.js", "types/**/*.js"],
    languageOptions: {
      parser: tseslint.parser,
      parserOptions: { projectService: true, tsconfigRootDir: import.meta.dirname },
    },
    plugins: { "@typescript-eslint": tseslint.plugin },
    rules: {
      "@typescript-eslint/await-thenable": "error",
      "@typescript-eslint/no-floating-promises": "error",
      "@typescript-eslint/no-misused-promises": "error",
      "@typescript-eslint/prefer-promise-reject-errors": "error",
      "@typescript-eslint/return-await": "error",
    },
  },
  {
    files: ["ui/**/*.js"],
    plugins: { page },
    settings: {
      page: { root: path.join(import.meta.dirname, "ui"), entry: "js/main.js" },
    },
    rules: {
      "page/availability-decided-once": "error",
      "page/every-module-is-loaded": "error",
      "page/imports-stay-in-the-page": "error",
      "no-restricted-syntax": ["error", HELD_PART_OF_THE_VIEW],
    },
  },
  {
    // The screen driver holds no control and is not run for a player: it reads the screen to
    // measure it, and a copy of the view is what it wants.
    files: ["ui/**/*.js"],
    ignores: ["ui/js/driver/**"],
    rules: {
      "page/getters-read-the-view-of-the-moment": "error",
    },
  },
  {
    files: ["ui/js/dial.js"],
    rules: {
      "page/getters-read-the-view-of-the-moment": [
        "error",
        {
          // The dial's own selected ring, which is the dial's state rather than the instrument's.
          notGetters: ["selectedHere"],
        },
      ],
    },
  },
]);
