// sec-for-in-and-for-of-statements: held "await using declaration"
async function f() {
  for await (await using a of []) ;
}
