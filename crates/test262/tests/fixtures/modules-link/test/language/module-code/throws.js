// Written for the tests of swell-test262.
/*---
description: A module body that throws rejects the evaluation's promise, judged as a runtime negative.
flags: [module]
negative:
  phase: runtime
  type: Test262Error
---*/

throw new Test262Error();
