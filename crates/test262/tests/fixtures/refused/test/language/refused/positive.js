// Written for the tests of swell-test262.
/*---
description: A case whose source the parser refuses fails.
flags: [noStrict]
---*/

var f = 1; if (f) function g() {}
assert.sameValue(f, 1);
