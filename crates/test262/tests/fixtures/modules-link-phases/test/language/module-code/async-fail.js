// Written for the tests of swell-test262.
/*---
description: An async module case whose reaction passes an error to $DONE fails.
flags: [module, async]
---*/

Promise.resolve().then(function () {
  throw new Test262Error("from the reaction");
}).then($DONE, $DONE);
