// sec-for-in-and-for-of-statements: SyntaxError "an await using declaration needs an async function or a module"
function f() {
  for (await using a of []) ;
}
