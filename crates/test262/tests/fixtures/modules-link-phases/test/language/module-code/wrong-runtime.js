// Written for the tests of swell-test262.
/*---
description: A runtime negative fails when the body throws an error of another name.
flags: [module]
negative:
  phase: runtime
  type: Test262Error
---*/

throw new TypeError("other");
