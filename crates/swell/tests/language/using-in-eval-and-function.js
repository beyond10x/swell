// sec-performeval: normal "N,N,N,N,N,S,N,N,S,N"
var AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
var GeneratorFunction = Object.getPrototypeOf(function* () {}).constructor;
var out = [];
function kind(f) {
  try {
    f();
    return "N";
  } catch (e) {
    return e instanceof SyntaxError ? "S" : "O";
  }
}
out.push(kind(function () { eval("{ using x = null; }"); }));
out.push(kind(function () { (0, eval)("{ using x = null; }"); }));
out.push(kind(function () { eval("function f() { using x = null; } 1"); }));
out.push(kind(function () { Function("using x = null;"); }));
out.push(kind(function () { Function("{ using x = null; }"); }));
out.push(kind(function () { AsyncFunction("await using x = null;"); }));
out.push(kind(function () { AsyncFunction("using x = null;"); }));
out.push(kind(function () { GeneratorFunction("using x = null;"); }));
out.push(kind(function () { eval("async function g() { await using x = null; }"); }));
out.push(kind(function () { eval("for (using x of []) ;"); }));
out.join(",");
