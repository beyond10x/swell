// Written for the tests of swell-test262.
/*---
description: A JSON module whose file is missing is rejected with an Error, which the negative does not name.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import value from "./absent_FIXTURE.json" with { type: "json" };
