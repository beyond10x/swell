// sec-switch-statement-static-semantics-early-errors: SyntaxError "a using declaration is not allowed directly in a case or default clause"
switch (0) {
  case 0:
    using a = null;
}
