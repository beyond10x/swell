// Written for the tests of swell-test262.
/*---
description: The case file imported as a JSON module is not JSON.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import value from "./self.js" with { type: "json" };
