var o = { a: 1 };
with (o) { ; { a; } l: { break l; } }
x: y: { break x; }
function f(n) { ;
 ;
 { }
 if (n) return g(n - 1);
 ;
 return 0; }
function g(n) { try { return f(n); } finally { ; } }
f(3) + o.a;
