// Written for the tests of swell-test262.
/*---
description: A type other than json is refused with a TypeError, which the negative does not name.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import value from "./bad_FIXTURE.json" with { type: "css" };
