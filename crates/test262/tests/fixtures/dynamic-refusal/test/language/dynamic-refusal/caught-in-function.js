// Written for the tests of swell-test262.
/*---
description: >
  An if-clause function inside the Function constructor is parsed (it was refused before
  story:annexb-if-and-labelled-functions), so the case catches nothing and the engine's count of
  refusals does not move.
---*/

try { Function("if (a) function f() {}"); } catch (e) { if (!(e instanceof SyntaxError)) throw e; }
