// Written for the tests of swell-test262.
/*---
description: >
  A held construct inside an indirect eval is thrown as a SyntaxError, which the case catches,
  but the engine counted it as a refusal, so the run fails and is a refused run.
flags: [noStrict]
---*/

try { (0, eval)("async function g() { await using x = null; }"); } catch (e) { if (!(e instanceof SyntaxError)) throw e; }
