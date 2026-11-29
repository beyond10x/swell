// Written for the tests of swell-test262.
/*---
description: A JSON module whose text is not JSON is rejected with a SyntaxError, which the negative names.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import value from "./bad_FIXTURE.json" with { type: "json" };
