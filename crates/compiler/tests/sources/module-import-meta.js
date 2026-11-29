// sec-meta-properties-runtime-semantics-evaluation: import.meta is one instruction with no operand, at the top level and inside a function of the module
var m = import.meta;
function f() { return import.meta.url; }
