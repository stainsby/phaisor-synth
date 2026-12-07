// The page's own lint rules, as an ESLint plugin: how the page reads the instrument's view, decides
// what is available and loads its modules, which no general-purpose rule knows. Each rule is in the
// module of its name, and tested in `tests/`.

import availabilityDecidedOnce from "./availability-decided-once.js";
import everyModuleIsLoaded from "./every-module-is-loaded.js";
import gettersReadTheViewOfTheMoment from "./getters-read-the-view-of-the-moment.js";
import importsStayInThePage from "./imports-stay-in-the-page.js";

export { HELD_PART_OF_THE_VIEW } from "./getters-read-the-view-of-the-moment.js";

export default {
  meta: { name: "page" },
  rules: {
    "availability-decided-once": availabilityDecidedOnce,
    "every-module-is-loaded": everyModuleIsLoaded,
    "getters-read-the-view-of-the-moment": gettersReadTheViewOfTheMoment,
    "imports-stay-in-the-page": importsStayInThePage,
  },
};
