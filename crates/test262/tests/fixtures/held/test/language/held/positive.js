// Written for the tests of swell-test262.
/*---
description: >
  A case whose source holds an `await using` declaration, which the parser held until slice 15,
  parses and runs, and the run passes; it is no refused run.
flags: [noStrict]
---*/

async function g() { await using x = null; }
