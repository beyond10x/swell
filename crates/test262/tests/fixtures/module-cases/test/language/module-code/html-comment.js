// Written for the tests of swell-test262.
/*---
description: An HTML-like comment is a SyntaxError in module code.
flags: [module]
negative:
  phase: parse
  type: SyntaxError
---*/

$DONOTEVALUATE();

var f = 1; <!-- an HTML-like comment
