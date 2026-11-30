// Written for the tests of swell-test262.
/*---
description: >
  A case whose source holds a construct the parser still holds (an `await using` declaration,
  slice 15) fails, and the run is a refused run.
flags: [noStrict]
---*/

async function g() { await using x = null; }
