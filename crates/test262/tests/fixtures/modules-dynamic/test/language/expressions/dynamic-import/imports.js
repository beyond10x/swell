// Written for the tests of swell-test262.
/*---
description: A script's import() resolves its specifier against the case's directory and is fulfilled with the namespace of the module it loads.
flags: [async]
---*/

import("./imports_FIXTURE.js").then(function (ns) {
  assert.sameValue(ns.value, "from the fixture");
  assert.sameValue(ns.again, "from the fixture");
}).then($DONE, $DONE);
