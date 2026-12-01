// Written for the tests of swell-test262.
/*---
description: A type other than json is refused by the loader with a TypeError.
flags: [module]
negative:
  phase: resolution
  type: TypeError
---*/

$DONOTEVALUATE();

import value from "./both_FIXTURE.json" with { type: "css" };
