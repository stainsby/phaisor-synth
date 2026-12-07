// page/getters-read-the-view-of-the-moment: a control's value getter reads the instrument's view at
// the moment it is asked.
//
// Every redraw replaces the view `current()` returns with a new object, so a getter that closed
// over part of an earlier view would read the settings of the moment its control was built: a
// change would reach the audio and the next view, and the control would go on showing where it
// started.
//
// A getter is an arrow taking nothing whose body is an expression reading a property. It must call
// `current()` or `selectedOperator()`, or `constants()`, which never changes while the instrument
// runs and so cannot be read stale; a getter it was handed, which is a parameter called with
// nothing and is checked where its caller writes it; or a function of its own module that takes
// nothing and calls one of the three. A parameter called with something is not a getter but a
// function such as a formatter, and what it is given may be a view captured earlier, so it does not
// count as reading the view.
//
// An arrow that acts rather than reads is not a getter: one given to `addEventListener`, one
// sending a command through `act`, and one acting on the window through `theWindow`. A getter that
// rightly reads something other than the instrument's view is named in the option `notGetters`,
// for the one module it is in.

import { nodesIn, propertyName } from "./syntax.js";

/** @import { Node, SimpleCallExpression } from "estree" */
/** @import { Rule, Scope } from "eslint" */

/**
 * The functions that return the instrument's view as it is at the moment they are called, and the
 * constants, which are the same at every moment.
 */
const THE_VIEW_NOW = new Set(["current", "selectedOperator", "constants"]);

/**
 * The parts of the view that hold controls' values. A copy of one taken while a control is built
 * goes on being read after the next redraw has replaced the view.
 */
const PARTS_HOLDING_VALUES = ["pitch_envelope", "lfo", "operators", "reverb"];

/**
 * The same fault where no getter is involved, as an entry for `no-restricted-syntax`: a part of
 * the view that holds controls' values kept in a name, `const held = current().operators`.
 */
export const HELD_PART_OF_THE_VIEW = {
  selector:
    "VariableDeclarator > MemberExpression.init[object.callee.name='current']" +
    `[property.name=/^(${PARTS_HOLDING_VALUES.join("|")})$/]`,
  message:
    "A copy of part of the view goes on being read after the next redraw has replaced the view. " +
    "Read it through current() where it is needed.",
};

/**
 * A call of a function by its plain name, `name(…)`.
 * @typedef {SimpleCallExpression & { callee: { type: "Identifier", name: string } }} PlainCall
 */

/** @type {Rule.RuleModule} */
export default {
  meta: {
    type: "problem",
    docs: {
      description:
        "require a control's value getter to read the instrument's view when it is asked",
    },
    schema: [
      {
        type: "object",
        properties: { notGetters: { type: "array", items: { type: "string" } } },
        additionalProperties: false,
      },
    ],
    messages: {
      frozen:
        "This getter does not read the instrument's view when it is asked, so it can go on " +
        "reading a view the next redraw has replaced. Read through current() or selectedOperator().",
    },
  },
  create(context) {
    const options = /** @type {[{ notGetters?: string[] }?]} */ (context.options);
    const notGetters = new Set(options[0]?.notGetters ?? []);
    const { sourceCode } = context;
    const keys = sourceCode.visitorKeys;

    /**
     * The plain calls under a node, of any function or of those named.
     * @param {Node} node
     * @param {Set<string>} [names]
     * @returns {PlainCall[]}
     */
    const callsTo = (node, names) =>
      [...nodesIn(node, keys)].filter(
        /** @returns {inside is PlainCall} */
        (inside) =>
          inside.type === "CallExpression" &&
          inside.callee.type === "Identifier" &&
          (names === undefined || names.has(inside.callee.name)),
      );

    /**
     * The variable a name refers to where it is used.
     * @param {Node} node
     * @param {string} name
     */
    const variableAt = (node, name) => {
      /** @type {Scope.Scope | null} */
      let scope = sourceCode.getScope(node);
      while (scope !== null) {
        const variable = scope.set.get(name);
        if (variable !== undefined) {
          return variable;
        }
        scope = scope.upper;
      }
      return undefined;
    };

    /**
     * Whether a plain call, `name()`, reads the view at the moment it is made.
     * @param {PlainCall} call
     */
    const readsTheViewNow = (call) => {
      if (THE_VIEW_NOW.has(call.callee.name)) {
        return true;
      }
      const definition = variableAt(call, call.callee.name)?.defs[0];
      if (definition?.type === "Parameter") {
        return call.arguments.length === 0;
      }
      const helper = definition?.type === "Variable" ? definition.node.init : null;
      return (
        (helper?.type === "ArrowFunctionExpression" || helper?.type === "FunctionExpression") &&
        helper.params.length === 0 &&
        callsTo(helper.body, THE_VIEW_NOW).length > 0
      );
    };

    return {
      /** @param {import("estree").ArrowFunctionExpression & Rule.NodeParentExtension} arrow */
      "ArrowFunctionExpression[params.length=0][body.type!='BlockStatement']"(arrow) {
        const { parent } = arrow;
        const inside = [...nodesIn(arrow.body, keys)];
        const acts =
          (parent.type === "CallExpression" &&
            propertyName(parent.callee) === "addEventListener" &&
            parent.arguments.includes(arrow)) ||
          callsTo(arrow.body, new Set(["act"])).length > 0 ||
          inside.some((node) => node.type === "Identifier" && node.name === "theWindow");
        const named =
          parent.type === "VariableDeclarator" && parent.id.type === "Identifier"
            ? parent.id.name
            : null;
        if (
          acts ||
          (named !== null && notGetters.has(named)) ||
          !inside.some((node) => node.type === "MemberExpression")
        ) {
          return;
        }
        if (!callsTo(arrow.body).some(readsTheViewNow)) {
          context.report({ node: arrow, messageId: "frozen" });
        }
      },
    };
  },
};
