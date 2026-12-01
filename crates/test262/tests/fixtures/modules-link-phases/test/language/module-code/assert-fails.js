// Written for the tests of swell-test262.
/*---
description: A module case whose assertion fails on the imported value fails.
flags: [module]
---*/

import { x } from "./dep_FIXTURE.js";
assert.sameValue(x, 2);
