// Elements bound to names and exported: one by its own name, one under another.

import { byId } from "./elements.js";

export const clone = byId("op-clone");

const add = byId("op-add");
export { add as adding };
