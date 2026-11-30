// Written for the string-limit tests of swell-test262 (tests/run.rs).
/*---
description: HOST-20's script, run under the runner's limits, ends in a RangeError and not in a budget.
flags: [raw]
---*/

var s = "x";
var threw = null;
try {
  while (true) s = s + s;
} catch (e) {
  threw = e;
}
if (!(threw instanceof RangeError)) {
  throw new Error("a RangeError was owed, got " + threw);
}
