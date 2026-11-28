// Written for the tests of swell-test262.
/*---
description: A resolution negative whose fixture does not parse.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import "./bad_FIXTURE.js";
