// Written for the tests of swell-test262.
/*---
description: A module case whose assertion holds on the imported value passes.
flags: [module]
---*/

import { x } from "./dep_FIXTURE.js";
assert.sameValue(x, 1);
