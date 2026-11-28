// Written for the tests of swell-test262.
/*---
description: A module case with an include.
flags: [module]
includes: [extra.js]
---*/

import "./two_FIXTURE.js";
if (extra !== 1) throw new Test262Error("extra");
