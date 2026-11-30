// sec-for-in-and-for-of-statements-static-semantics-early-errors: SyntaxError "invalid assignment target"
async function f(o) { "use strict"; for await (f() of o) ; }
