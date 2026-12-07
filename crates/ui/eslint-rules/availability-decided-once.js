// page/availability-decided-once: nothing on the page decides one control's availability in two
// places.
//
// A control's availability is a rule, and two places setting it are two rules: whichever runs last
// wins, silently, and neither looks wrong on its own. Clone disabled in one place on both of its
// conditions and enabled in another on one of them would offer cloning where the rule forbids it.
// The two places can be in two modules, so every module of the page is read.

import path from "node:path";

import { pageModules, thePage } from "./page.js";
import { importedFile, nodesIn, propertyName, stringIn } from "./syntax.js";

/** @import { Identifier, Literal, Node, Program } from "estree" */
/** @import { Rule, SourceCode } from "eslint" */
/** @import { Module } from "./page.js" */

/**
 * Where a name a module exports comes from: a name of its own, or a name another module exports.
 * @typedef {{ local: string } | { from: string | null, name: string }} Exported
 */

/**
 * One place a module decides a control's availability.
 * @typedef {object} Decision
 * @property {string} file
 * @property {Node} node
 * @property {string} control The element's id where it can be found, else the module and the
 *   expression.
 */

/**
 * What the rules below need to follow a name through the page.
 * @typedef {object} Following
 * @property {Map<string, Module>} modules
 * @property {SourceCode.VisitorKeys} keys
 * @property {boolean} [exported]
 * @property {Set<string>} [seen]
 */

/**
 * The id an expression looks an element up by, `byId("…")` or `….getElementById("…")`, or null.
 * @param {Node | null | undefined} node
 */
function idLookedUp(node) {
  if (node?.type !== "CallExpression") {
    return null;
  }
  const called = node.callee.type === "Identifier" ? node.callee.name : propertyName(node.callee);
  return called === "byId" || called === "getElementById" ? stringIn(node.arguments[0]) : null;
}

/**
 * The name an import or export specifier gives, written as a name or as a string.
 * @param {Identifier | Literal} node
 */
function specifierName(node) {
  return node.type === "Identifier" ? node.name : String(node.value);
}

/**
 * What a module binds to elements, and what it imports and exports that could carry one:
 *
 * - `bound`: each name bound to an element looked up by id, such as
 *   `const clone = byId("op-clone")`, with that id;
 * - `exported`: each name it exports, with the local name behind it, or with the file and name it
 *   passes on from, as in `export { clone } from "./algorithm.js"`;
 * - `passedOn`: each file whose every export it passes on, `export * from`;
 * - `imported`: each name it imports, with the file and the name it comes from;
 * - `namespaces`: each name it imports a whole module under, `import * as name`, with that file.
 * @param {string} file
 * @param {Program} ast
 * @param {SourceCode.VisitorKeys} keys
 */
function bindingsIn(file, ast, keys) {
  /** @type {Map<string, string>} */
  const bound = new Map();
  for (const node of nodesIn(ast, keys)) {
    if (node.type === "VariableDeclarator" && node.id.type === "Identifier") {
      const id = idLookedUp(node.init);
      if (id !== null && !bound.has(node.id.name)) {
        bound.set(node.id.name, id);
      }
    }
  }
  /** @type {Map<string, Exported>} */
  const exported = new Map();
  /** @type {string[]} */
  const passedOn = [];
  /** @type {Map<string, { from: string, name: string }>} */
  const imported = new Map();
  /** @type {Map<string, string>} */
  const namespaces = new Map();
  for (const statement of ast.body) {
    if (statement.type === "ExportNamedDeclaration") {
      const from = importedFile(file, statement.source);
      const declared =
        statement.declaration?.type === "VariableDeclaration"
          ? statement.declaration.declarations
          : [];
      for (const { id } of declared) {
        if (id.type === "Identifier") {
          exported.set(id.name, { local: id.name });
        }
      }
      for (const specifier of statement.specifiers) {
        const local = specifierName(specifier.local);
        exported.set(
          specifierName(specifier.exported),
          statement.source == null ? { local } : { from, name: local },
        );
      }
    } else if (statement.type === "ExportAllDeclaration" && statement.exported == null) {
      const from = importedFile(file, statement.source);
      if (from !== null) {
        passedOn.push(from);
      }
    } else if (statement.type === "ImportDeclaration") {
      const from = importedFile(file, statement.source);
      if (from === null) {
        continue;
      }
      for (const specifier of statement.specifiers) {
        if (specifier.type === "ImportSpecifier") {
          imported.set(specifier.local.name, { from, name: specifierName(specifier.imported) });
        } else if (specifier.type === "ImportNamespaceSpecifier") {
          namespaces.set(specifier.local.name, from);
        }
      }
    }
  }
  return { bound, exported, passedOn, imported, namespaces };
}

/**
 * The id of the element a module's name stands for, following it through imports and the
 * re-exports between, or null where it is not an element looked up by id.
 *
 * `name` is a name in `file`'s own scope, or, with `exported`, a name `file` exports. `seen` stops
 * a chain of re-exports that comes back on itself.
 * @param {string | null} file
 * @param {string} name
 * @param {Following} following
 * @returns {string | null}
 */
function elementId(file, name, { modules, keys, exported = false, seen = new Set() }) {
  const asked = `${exported ? "export" : "local"} ${name} in ${file}`;
  const there = file === null ? undefined : modules.get(file);
  if (file === null || there === undefined || seen.has(asked)) {
    return null;
  }
  seen.add(asked);
  const theirs = bindingsIn(file, there.ast, keys);
  /**
   * @param {string | null} into
   * @param {string} called
   * @param {boolean} isExported
   */
  const follow = (into, called, isExported) =>
    elementId(into, called, { modules, keys, exported: isExported, seen });
  if (!exported) {
    const bound = theirs.bound.get(name);
    if (bound !== undefined) {
      return bound;
    }
    const imported = theirs.imported.get(name);
    return imported === undefined ? null : follow(imported.from, imported.name, true);
  }
  const out = theirs.exported.get(name);
  if (out !== undefined) {
    return "local" in out ? follow(file, out.local, false) : follow(out.from, out.name, true);
  }
  for (const from of theirs.passedOn) {
    const id = follow(from, name, true);
    if (id !== null) {
      return id;
    }
  }
  return null;
}

/**
 * Every place a module decides a control's availability, with the control: an assignment to its
 * `disabled` property, or a change to its `disabled` attribute.
 *
 * A control is named by the id it was looked up by where that can be found: directly, through a
 * name bound in the module, or through a name imported from the module that binds it, however many
 * modules pass it on, by name or as a namespace. Otherwise it is named by the module and the
 * expression, so that two decisions about one element the page made itself still meet.
 * @param {string} file
 * @param {Map<string, Module>} modules
 * @param {SourceCode.VisitorKeys} keys
 * @param {string} root The page's folder, which a module is named from.
 * @returns {Decision[]}
 */
function availabilityIn(file, modules, keys, root) {
  const held = modules.get(file);
  if (held === undefined) {
    return [];
  }
  const { text, ast } = held;
  const { namespaces } = bindingsIn(file, ast, keys);
  /** @param {Node} element */
  const idOf = (element) => {
    const looked = idLookedUp(element);
    if (looked !== null) {
      return looked;
    }
    if (element.type === "Identifier") {
      return elementId(file, element.name, { modules, keys });
    }
    // `thing.name`: a name the module imported a whole module under, or else taken as the module's
    // own name for the element, as in `controls.clone` beside `const clone = byId("op-clone")`.
    const member = propertyName(element);
    if (member === null || element.type !== "MemberExpression") {
      return null;
    }
    const namespace =
      element.object.type === "Identifier" ? namespaces.get(element.object.name) : undefined;
    return namespace === undefined
      ? elementId(file, member, { modules, keys })
      : elementId(namespace, member, { modules, keys, exported: true });
  };
  /** @type {Decision[]} */
  const decided = [];
  for (const node of nodesIn(ast, keys)) {
    /** @type {Node | null} */
    let element = null;
    if (
      node.type === "AssignmentExpression" &&
      node.left.type === "MemberExpression" &&
      propertyName(node.left) === "disabled"
    ) {
      element = node.left.object;
    } else if (
      node.type === "CallExpression" &&
      node.callee.type === "MemberExpression" &&
      ["setAttribute", "removeAttribute", "toggleAttribute"].includes(
        propertyName(node.callee) ?? "",
      ) &&
      stringIn(node.arguments[0]) === "disabled"
    ) {
      element = node.callee.object;
    }
    if (element === null) {
      continue;
    }
    const named = element.type === "Identifier" ? element.name : propertyName(element);
    const id = idOf(element);
    const control =
      id === null
        ? `${path.relative(root, file)}: ${named ?? text.slice(...(element.range ?? [0, 0]))}`
        : `the element "${id}"`;
    decided.push({ file, node, control });
  }
  return decided;
}

/** @type {Rule.RuleModule} */
export default {
  meta: {
    type: "problem",
    docs: {
      description: "require each control's availability to be decided in one place on the page",
    },
    schema: [],
    messages: {
      twice:
        "The availability of {{control}} is also decided at {{elsewhere}}, so whichever runs " +
        "last wins. Decide it in one place.",
    },
  },
  create(context) {
    const keys = context.sourceCode.visitorKeys;
    return {
      "Program:exit"() {
        const { root } = thePage(context);
        const { modules } = pageModules(context);
        const decided = [...modules.keys()].flatMap((file) =>
          availabilityIn(file, modules, keys, root),
        );
        /**
         * Where a decision is, as `js/module.js:line`.
         * @param {Decision} decision
         */
        const where = ({ file, node }) =>
          `${path.relative(root, file)}:${node.loc?.start.line ?? 0}`;
        for (const one of decided.filter(({ file }) => file === context.filename)) {
          const others = decided.filter((other) => other !== one && other.control === one.control);
          if (others.length > 0) {
            context.report({
              node: one.node,
              messageId: "twice",
              data: { control: one.control, elsewhere: others.map(where).join(", ") },
            });
          }
        }
      },
    };
  },
};
