// sec-let-and-const-declarations: SyntaxError "an await using declaration needs an async function or a module"
function f() {
  await using a = null;
}
