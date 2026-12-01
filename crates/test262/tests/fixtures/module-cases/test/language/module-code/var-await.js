// Written for the tests of swell-test262.
/*---
description: await is no identifier of module code, a parse error of the module grammar.
flags: [module]
negative:
  phase: parse
  type: SyntaxError
---*/

$DONOTEVALUATE();

var await;
