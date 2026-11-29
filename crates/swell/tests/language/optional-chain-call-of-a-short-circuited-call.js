// sec-optional-chains: normal true
var n = null;
var o = { a: { b: undefined } };
var calls = 0;
function side() { calls += 1; }
var p = { v: 5, m() { return () => this.v; } };
function threw(f) { try { f(); return false; } catch (e) { return e instanceof TypeError; } }
var results = [
  n?.()() === undefined,
  n?.()()() === undefined,
  n?.a()() === undefined,
  n?.a.b()() === undefined,
  n?.()().a['b'] === undefined,
  n?.()(side()) === undefined && calls === 0,
  n?.()()(side()) === undefined && calls === 0,
  o.a.b?.()() === undefined,
  o.a.b?.()?.()() === undefined,
  o.a.b?.()()() === undefined,
  p?.m()() === 5,
  p.m?.()() === 5,
  p.m?.()?.() === 5,
  n?.m()() === undefined,
  threw(() => (o.a.b?.())()),
  threw(() => (n?.a())()),
  threw(() => o.a.b()())
];
results.every(r => r === true);
