// Written for the tests of swell-test262.
/*---
description: A .json file imported without the attribute is parsed as source text and fails.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import value from "./named_FIXTURE.json";
