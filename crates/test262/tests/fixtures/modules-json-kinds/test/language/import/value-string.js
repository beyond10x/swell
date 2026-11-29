// Written for the tests of swell-test262: test262's json-value-string.js.
/*---
description: A JSON module's string value.
flags: [module]
---*/

import value from "./json-value-string_FIXTURE.json" with { type: "json" };

assert.sameValue(value, "a string value");
