var r = []; r.push(f()); function f() { return 1; } ; r.push(g()); function g() { return 2; } ; { function h() { return 3; } r.push(h()); } ;
function outer() { ; return inner(); function inner() { { function deep() { return 1; } return deep(); } } }
var t = outer();
function later() { ; }
later();
r.length + t;
