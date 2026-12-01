// Written for the tests of swell-test262.
/*---
description: A resolution negative fails when the graph links and the body throws the error.
flags: [module]
negative:
  phase: resolution
  type: SyntaxError
---*/

import { x } from "./dep_FIXTURE.js";
throw new SyntaxError("from the body");
