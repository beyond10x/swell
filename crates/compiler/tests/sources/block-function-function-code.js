// sec-web-compat-functiondeclarationinstantiation: a function of a block in a non-strict function body also has a var binding of the function, set from the block's binding where the declaration stands
function g() {
  { f(); function f() {} }
  return f;
}
