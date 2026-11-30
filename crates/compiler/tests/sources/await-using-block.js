// sec-let-and-const-declarations-runtime-semantics-evaluation: a block with an await using declaration is disposed by a loop of awaits on every exit, and a block with only using declarations is not
async function f(r, s, g) {
  {
    await using a = r;
    using b = s;
    g();
  }
  {
    using c = s;
    g();
  }
}
