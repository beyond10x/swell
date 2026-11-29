// Written for the tests of swell-test262.
/*---
description: A named import of a JSON module fails to link with a SyntaxError.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import { name } from "./named_FIXTURE.json" with { type: "json" };
