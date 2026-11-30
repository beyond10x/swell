var out = [];
switch (1) { case 0: function f() { return 1; } case 1: function g() { return 2; } out.push(typeof f); default: out.push(g()); }
switch (0) { default: function k() {} case 5: { function q() {} } }
out.length + typeof k;
