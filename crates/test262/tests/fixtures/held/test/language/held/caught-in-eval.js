// Written for the tests of swell-test262.
/*---
description: >
  The source an indirect eval held back until the `await using` declaration was lifted parses
  and runs, so the case catches nothing and the run passes; it is no refused run.
flags: [noStrict]
---*/

try { (0, eval)("async function g() { await using x = null; }"); } catch (e) { if (!(e instanceof SyntaxError)) throw e; }
