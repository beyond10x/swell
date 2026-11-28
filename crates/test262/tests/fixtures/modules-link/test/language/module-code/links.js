// Written for the tests of swell-test262.
/*---
description: The case imports a binding the file beside it exports; the graph links and runs.
flags: [module]
---*/

import { x } from "./links_FIXTURE.js";
if (x !== 7) throw new Test262Error("x is " + x);
