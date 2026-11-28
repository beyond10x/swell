// Written for the tests of swell-test262.
/*---
description: A module case is parsed as a module and judged on its parse; `var await` is an error of the module grammar only.
flags: [module]
negative:
  phase: parse
  type: SyntaxError
---*/

$DONOTEVALUATE();

var await;
