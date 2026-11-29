// Written for the tests of swell-test262: test262's json-value-number.js.
/*---
description: A JSON module's number value.
flags: [module]
---*/

import value from "./json-value-number_FIXTURE.json" with { type: "json" };

assert.sameValue(value, -1.2345);
