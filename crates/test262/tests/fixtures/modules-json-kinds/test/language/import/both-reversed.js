// Written for the tests of swell-test262.
/*---
description: The source text import first, then the JSON import of the same file.
flags: [module]
---*/

import "./both_FIXTURE.json";
import value from "./both_FIXTURE.json" with { type: "json" };

assert.sameValue(value.length, 2);
