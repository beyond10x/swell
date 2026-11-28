// Written for the tests of swell-test262.
/*---
description: A module case is parsed as a module and judged on its parse.
flags: [module]
negative:
  phase: parse
  type: SyntaxError
---*/

$DONOTEVALUATE();

export default 1;
export default 2;
