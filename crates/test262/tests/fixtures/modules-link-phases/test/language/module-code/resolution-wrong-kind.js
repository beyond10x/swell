// Written for the tests of swell-test262.
/*---
description: A resolution negative fails when link throws an error of another name.
flags: [module]
negative:
  phase: resolution
  type: ReferenceError
---*/

$DONOTEVALUATE();

import { absent } from "./dep_FIXTURE.js";
