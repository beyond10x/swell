// Written for the tests of swell-test262.
/*---
description: One file imported as a JSON module and as source text in one case is two modules.
flags: [module]
---*/

import value from "./both_FIXTURE.json" with { type: "json" };
import "./both_FIXTURE.json";

assert(Array.isArray(value), "the JSON module's value is an array");
assert.sameValue(value[1], 2);
