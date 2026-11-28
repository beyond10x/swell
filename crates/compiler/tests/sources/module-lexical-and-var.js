// sec-source-text-module-record-initialize-environment: var, let, const and class names are slots of the module environment, a lexical one checked before its declaration and from a function; a block's binding stays a local slot
x;
let x = 1;
const y = x;
var z;
class C {}
function h() { return x + y + z; }
{ let w = 2; w; }
