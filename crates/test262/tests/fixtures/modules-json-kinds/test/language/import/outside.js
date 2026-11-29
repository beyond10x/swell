// Written for the tests of swell-test262.
/*---
description: A JSON file outside the case's directory is refused as a source file is.
flags: [module]
---*/

import value from "../outside_FIXTURE.json" with { type: "json" };

assert.sameValue(value, 1);
