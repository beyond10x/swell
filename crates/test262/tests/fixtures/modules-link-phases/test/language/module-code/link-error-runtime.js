// Written for the tests of swell-test262.
/*---
description: A runtime negative fails when its SyntaxError comes from link, not from the body.
flags: [module]
negative:
  phase: runtime
  type: SyntaxError
---*/

import { absent } from "./dep_FIXTURE.js";
