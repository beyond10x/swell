// Written for the tests of swell-test262.
/*---
description: >
  A refusal of the parser inside eval is thrown as a SyntaxError, which the case catches, but
  the engine counted it, so the run fails. The eval is indirect: the refused construct is one
  of non-strict code, which a direct eval in a strict run is not.
---*/

try { (0, eval)("if (a) function f() {}"); } catch (e) { if (!(e instanceof SyntaxError)) throw e; }
