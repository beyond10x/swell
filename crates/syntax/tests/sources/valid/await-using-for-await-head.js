// sec-for-in-and-for-of-statements: parses
async function f() {
  for await (await using a of []) ;
}
