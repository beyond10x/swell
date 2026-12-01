// Written for the tests of swell-test262.
/*---
description: A JSON module's default export is the value of its text.
flags: [module]
---*/

import value from "./json_FIXTURE.json" with { type: "json" };

assert.sameValue(value.n, 7);
assert.sameValue(value.list.length, 3);
assert.sameValue(value.list[1], "two");
assert.sameValue(value.list[2], null);
