// Written for the tests of swell-test262.
/*---
description: A JSON module whose file is missing is rejected with an Error, which the negative names.
flags: [module]
negative:
  phase: resolution
  type: Error
---*/

$DONOTEVALUATE();

import value from "./absent_FIXTURE.json" with { type: "json" };
