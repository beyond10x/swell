// Written for the tests of swell-test262.
/*---
description: The runner's clock reads 0 first in each run and 1 ms more at every read, so a case that waits for the clock to move ends.
---*/

var first = Date.now();
var second = Date.now();
assert.sameValue(first, 0, "the first read of the run");
assert.sameValue(second - first, 1, "two reads in one run");
var start = Date.now();
while (Date.now() - start <= 100) {}
assert(Date.now() - start > 100, "the clock moved past 100 ms");
