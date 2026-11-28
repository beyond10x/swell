// Written for the tests of swell-test262.
/*---
description: A runtime negative fails when the module body completes.
flags: [module]
negative:
  phase: runtime
  type: Test262Error
---*/

var completed = 1;
