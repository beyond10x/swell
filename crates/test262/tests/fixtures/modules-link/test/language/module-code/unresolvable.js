// Written for the tests of swell-test262.
/*---
description: An import of a name the fixture does not export is a SyntaxError at link.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

$DONOTEVALUATE();

import { absent } from "./links_FIXTURE.js";
