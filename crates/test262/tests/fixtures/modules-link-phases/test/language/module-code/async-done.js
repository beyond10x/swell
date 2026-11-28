// Written for the tests of swell-test262.
/*---
description: An async module case that calls $DONE from a reaction passes.
flags: [module, async]
---*/

import { x } from "./dep_FIXTURE.js";
Promise.resolve(x).then(function (v) {
  if (v !== 1) throw new Test262Error("x");
}).then($DONE, $DONE);
