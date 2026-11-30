// sec-functiondeclarationinstantiation: normal "true;function,function;number;number"
// A function declaration named like a parameter of a list with patterns replaces that parameter's
// binding (steps 27, 28 and 36); a `var` of the name keeps the parameter's value.
function f(a, [x, y], b, [w, z], c) { function b() { } } f(1, [2, 3], 4, [5, 6], 7);
function g(a, [x, y], b) { function b() { } function x() { } return typeof b + "," + typeof x; }
function h(a, [x, y], b) { var b; return typeof b; }
function k([x], b) { return (() => b())(); function b() { return typeof x; } }
(typeof f === "function") + ";" + g(1, [2, 3], 4) + ";" + h(1, [2, 3], 4) + ";" + k([1], 5);
