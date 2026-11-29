// Written for the tests of swell-test262.
/*---
description: A JSON module whose text is not JSON rejects the graph with a SyntaxError.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import value from "./json_invalid_FIXTURE.json" with { type: "json" };
