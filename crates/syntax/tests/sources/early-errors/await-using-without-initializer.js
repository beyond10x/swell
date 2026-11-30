// sec-let-and-const-declarations-static-semantics-early-errors: SyntaxError "missing initializer in an await using declaration"
async function f() {
  await using a;
}
