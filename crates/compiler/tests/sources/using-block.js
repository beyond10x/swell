// sec-let-and-const-declarations-runtime-semantics-evaluation: a block whose using declarations are disposed in reverse order on every exit
function f(r, s, g) {
  {
    using a = r;
    using b = s;
    g();
  }
  for (;;) {
    using c = r;
    break;
  }
}
