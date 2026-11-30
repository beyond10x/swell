// Written for the tests of swell-test262.
/*---
description: >
  An if-clause function inside an indirect eval is parsed (it was refused before
  story:annexb-if-and-labelled-functions), so the case catches nothing and the engine's count of
  refusals does not move. The eval is indirect: the construct is one of non-strict code, which a
  direct eval in a strict run is not.
---*/

try { (0, eval)("if (0) function f() {}"); } catch (e) { if (!(e instanceof SyntaxError)) throw e; }
