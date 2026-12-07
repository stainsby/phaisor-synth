// Reading syntax trees, for the page's lint rules: walking a tree, and the few shapes the rules ask
// about, a property read by name, a string, an import.

import path from "node:path";

/** @import { Node, Expression, Program, PrivateIdentifier, Super } from "estree" */
/** @import { SourceCode } from "eslint" */

/**
 * Whether a value found under a node is itself a node.
 * @param {unknown} value
 * @returns {value is Node}
 */
function isNode(value) {
  return (
    typeof value === "object" && value !== null && "type" in value && typeof value.type === "string"
  );
}

/**
 * Every node in the tree under `node`, `node` first, following the parser's visitor keys.
 * @param {Node} node
 * @param {SourceCode.VisitorKeys} keys
 * @returns {Generator<Node>}
 */
export function* nodesIn(node, keys) {
  yield node;
  const fields = /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (node));
  for (const key of keys[node.type] ?? []) {
    const child = fields[key];
    for (const each of Array.isArray(child) ? child : [child]) {
      if (isNode(each)) {
        yield* nodesIn(each, keys);
      }
    }
  }
}

/**
 * The name of a property read without computing it, `thing.name`, or null.
 * @param {Node | Expression | Super | PrivateIdentifier | null | undefined} node
 */
export function propertyName(node) {
  return node?.type === "MemberExpression" && !node.computed && node.property.type === "Identifier"
    ? node.property.name
    : null;
}

/**
 * The value of a string literal, or null.
 * @param {Node | null | undefined} node
 */
export function stringIn(node) {
  return node?.type === "Literal" && typeof node.value === "string" ? node.value : null;
}

/**
 * The source of each import in a syntax tree: `import`, `export … from` and `import()`.
 * @param {Program} ast
 * @param {SourceCode.VisitorKeys} keys
 * @returns {Node[]}
 */
export function importsIn(ast, keys) {
  return [...nodesIn(ast, keys)].flatMap((node) =>
    (node.type === "ImportDeclaration" ||
      node.type === "ExportNamedDeclaration" ||
      node.type === "ExportAllDeclaration" ||
      node.type === "ImportExpression") &&
    node.source != null
      ? [node.source]
      : [],
  );
}

/**
 * The file an import names by a relative path, resolved from the importing module, or null.
 * @param {string} from
 * @param {Node | null | undefined} source
 */
export function importedFile(from, source) {
  const named = stringIn(source);
  return named !== null && /^\.\.?\//.test(named) ? path.resolve(path.dirname(from), named) : null;
}
