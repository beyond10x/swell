// Written for the tests of swell-test262: test262's json-value-array.js with a wrong value.
/*---
description: A JSON module's array value, its length compared with a wrong value.
flags: [module]
---*/

import value from "./json-value-array_FIXTURE.json" with { type: "json" };

assert(Array.isArray(value), "the exported value is an array");
assert.sameValue(value.length, 7);
